use axum::{
    extract::{Multipart, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use tauri::Emitter;
use tokio::{fs::File, io::AsyncWriteExt};
use tower_http::cors::CorsLayer;

const MOBILE_PAGE: &str = include_str!("../assets/mobile.html");

/// Shared state handed to every request handler. `share_dir` is what the
/// iPhone can browse/download from; `upload_dir` is where iPhone uploads
/// land (the Windows Downloads\OfflineBridge folder by default).
#[derive(Clone)]
pub struct ServerState {
    pub share_dir: PathBuf,
    pub upload_dir: PathBuf,
    pub app_handle: tauri::AppHandle,
}

#[derive(Deserialize)]
pub struct DownloadQuery {
    file: String,
}

#[derive(Serialize)]
struct FileEntry {
    name: String,
    size: u64,
}

/// Resolves a user-supplied relative path against `root` and guarantees the
/// result cannot escape it — the single most important security boundary
/// in this server. Two layers of defense:
///   1. Reject any path component that is `..`, an absolute root, or a
///      Windows drive prefix, before touching the filesystem at all.
///   2. Canonicalize both the root and the candidate and confirm the
///      candidate is still a descendant — this also defeats a symlink
///      planted inside share_dir that points outside of it.
fn safe_resolve(root: &Path, requested: &str) -> Result<PathBuf, StatusCode> {
    let requested_path = Path::new(requested);

    for component in requested_path.components() {
        match component {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(StatusCode::FORBIDDEN)
            }
            _ => {}
        }
    }

    let candidate = root.join(requested_path);

    let canonical_root = root.canonicalize().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let canonical_candidate = candidate.canonicalize().map_err(|_| StatusCode::NOT_FOUND)?;

    if !canonical_candidate.starts_with(&canonical_root) {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(canonical_candidate)
}

async fn mobile_page() -> Html<&'static str> {
    Html(MOBILE_PAGE)
}

/// Lists files directly inside `share_dir` (non-recursive by design — keeps
/// the surface area small and avoids accidentally exposing nested folders).
async fn list_files(State(state): State<Arc<ServerState>>) -> Response {
    let mut entries = vec![];
    let mut read_dir = match tokio::fs::read_dir(&state.share_dir).await {
        Ok(rd) => rd,
        Err(_) => return Json::<Vec<FileEntry>>(vec![]).into_response(),
    };

    while let Ok(Some(entry)) = read_dir.next_entry().await {
        if let Ok(metadata) = entry.metadata().await {
            if metadata.is_file() {
                entries.push(FileEntry {
                    name: entry.file_name().to_string_lossy().to_string(),
                    size: metadata.len(),
                });
            }
        }
    }

    Json(entries).into_response()
}

async fn download_handler(
    State(state): State<Arc<ServerState>>,
    Query(q): Query<DownloadQuery>,
) -> Response {
    let path = match safe_resolve(&state.share_dir, &q.file) {
        Ok(p) => p,
        Err(status) => return status.into_response(),
    };

    match File::open(&path).await {
        Ok(file) => {
            let stream = tokio_util::io::ReaderStream::new(file);
            let body = axum::body::Body::from_stream(stream);
            let filename = path.file_name().unwrap_or_default().to_string_lossy();

            Response::builder()
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .header(
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{}\"", filename),
                )
                .body(body)
                .unwrap()
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Streams each multipart field straight to disk in fixed-size chunks —
/// never buffers a whole file into memory, so multi-gigabyte video uploads
/// stay flat on RAM regardless of file size.
async fn upload_handler(State(state): State<Arc<ServerState>>, mut multipart: Multipart) -> Response {
    while let Ok(Some(mut field)) = multipart.next_field().await {
        let original_name = field
            .file_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("upload-{}", uuid::Uuid::new_v4()));

        // Strip any path components from the client-supplied filename —
        // never trust it enough to join it directly onto a disk path.
        let safe_name = Path::new(&original_name)
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        let dest_path = dedupe_path(&state.upload_dir, &safe_name);

        let mut file = match File::create(&dest_path).await {
            Ok(f) => f,
            Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        };

        let mut total_bytes: u64 = 0;
        while let Some(chunk) = field.next().await {
            match chunk {
                Ok(bytes) => {
                    total_bytes += bytes.len() as u64;
                    if let Err(e) = file.write_all(&bytes).await {
                        let _ = tokio::fs::remove_file(&dest_path).await;
                        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
                    }
                }
                Err(e) => {
                    let _ = tokio::fs::remove_file(&dest_path).await;
                    return (StatusCode::BAD_REQUEST, e.to_string()).into_response();
                }
            }
        }
        let _ = file.flush().await;

        let final_name = dest_path.file_name().unwrap_or_default().to_string_lossy().to_string();

        // Fire a UI event so the dashboard's transfer log updates live
        // without any polling from the React side.
        let _ = state.app_handle.emit(
            "file-received",
            serde_json::json!({ "name": final_name, "size": total_bytes }),
        );
    }

    StatusCode::OK.into_response()
}

/// If `name` already exists in `dir`, appends " (1)", " (2)", etc. before
/// the extension so a re-upload never silently clobbers an existing file.
fn dedupe_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }

    let stem = Path::new(name).file_stem().unwrap_or_default().to_string_lossy().to_string();
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_string());

    for i in 1..10_000 {
        let attempt_name = match &ext {
            Some(ext) => format!("{stem} ({i}).{ext}"),
            None => format!("{stem} ({i})"),
        };
        let attempt = dir.join(&attempt_name);
        if !attempt.exists() {
            return attempt;
        }
    }

    // Extremely unlikely fallback
    dir.join(format!("{stem}-{}", uuid::Uuid::new_v4()))
}

/// Binds to an OS-assigned free port on all interfaces and starts serving.
/// Returns the bound port so the caller can advertise it via the QR code.
pub async fn start_server(state: ServerState) -> u16 {
    let shared = Arc::new(state);

    let app = Router::new()
        .route("/", get(mobile_page))
        .route("/files", get(list_files))
        .route("/download", get(download_handler))
        .route(
            "/upload",
            post(upload_handler)
                // Hard ceiling on a single request body — guards against a
                // malicious or buggy client trying to exhaust disk space
                // in one shot. 20 GiB comfortably covers 4K video files.
                .layer(axum::extract::DefaultBodyLimit::max(20 * 1024 * 1024 * 1024)),
        )
        .layer(CorsLayer::permissive())
        .with_state(shared);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:0")
        .await
        .expect("failed to bind local server port");
    let addr: SocketAddr = listener.local_addr().expect("failed to read bound address");
    let port = addr.port();

    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            eprintln!("OfflineBridge server error: {e}");
        }
    });

    port
}
