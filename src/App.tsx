import { useEffect, useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check as checkForUpdate } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { RefreshCw, FolderOpen } from "lucide-react";

import { StatusBadge } from "@/components/StatusBadge";
import { QRPanel } from "@/components/QRPanel";
import { TransferLog, TransferLogEntry } from "@/components/TransferLog";

interface ConnectionInfo {
  ip: string;
  port: number;
  url: string;
}

type UpdateBannerState =
  | { status: "idle" }
  | { status: "available"; version: string }
  | { status: "downloading"; progress: number }
  | { status: "ready" };

export default function App() {
  const [connection, setConnection] = useState<ConnectionInfo | null>(null);
  const [log, setLog] = useState<TransferLogEntry[]>([]);
  const [updateState, setUpdateState] = useState<UpdateBannerState>({ status: "idle" });

  // Pull the connection info the moment the window mounts, and also listen
  // for the "server-ready" event in case the Rust server was still binding
  // its port when this component first rendered.
  useEffect(() => {
    invoke<ConnectionInfo>("get_connection_info")
      .then(setConnection)
      .catch(() => {
        /* server not ready yet — the event listener below will catch it */
      });

    const unlistenReady = listen<ConnectionInfo>("server-ready", (e) => {
      setConnection(e.payload);
    });

    const unlistenFile = listen<{ name: string; size: number }>("file-received", (e) => {
      setLog((prev) =>
        [
          { name: e.payload.name, size: e.payload.size, timestamp: Date.now(), direction: "received" as const },
          ...prev,
        ].slice(0, 50)
      );
    });

    return () => {
      unlistenReady.then((f) => f());
      unlistenFile.then((f) => f());
    };
  }, []);

  // Silent background update check — the only network call this app ever
  // makes on its own. Runs once on launch; the user can also retrigger it.
  const runUpdateCheck = useCallback(async () => {
    try {
      const update = await checkForUpdate();
      if (!update?.available) return;

      setUpdateState({ status: "available", version: update.version });
      let downloaded = 0;
      let contentLength = 0;

      await update.downloadAndInstall((event) => {
        switch (event.event) {
          case "Started":
            contentLength = event.data.contentLength ?? 0;
            break;
          case "Progress":
            downloaded += event.data.chunkLength;
            setUpdateState({
              status: "downloading",
              progress: contentLength ? Math.round((downloaded / contentLength) * 100) : 0,
            });
            break;
          case "Finished":
            setUpdateState({ status: "ready" });
            break;
        }
      });
    } catch {
      // Offline, or update endpoint unreachable — fail silently, this is
      // a background convenience feature, not something to interrupt the UX.
      setUpdateState({ status: "idle" });
    }
  }, []);

  useEffect(() => {
    runUpdateCheck();
  }, [runUpdateCheck]);

  const openUploadsFolder = useCallback(() => {
    invoke("open_upload_folder").catch(() => {});
  }, []);

  return (
    <div className="min-h-screen bg-background flex flex-col items-center justify-center p-8 gap-8">
      <header className="text-center space-y-1">
        <h1 className="text-2xl font-semibold tracking-tight">OfflineBridge</h1>
        <p className="text-muted-foreground text-sm">
          Transfer files with your iPhone — no internet, no cloud, no cables.
        </p>
      </header>

      <StatusBadge connected={!!connection} peerCount={log.length} />

      {connection ? (
        <QRPanel url={connection.url} />
      ) : (
        <div className="h-[280px] flex items-center justify-center text-muted-foreground text-sm">
          Waiting for local server to bind a port…
        </div>
      )}

      <TransferLog entries={log} />

      <button
        onClick={openUploadsFolder}
        className="flex items-center gap-2 text-sm text-muted-foreground hover:text-foreground transition-colors"
      >
        <FolderOpen className="w-4 h-4" />
        Open received-files folder
      </button>

      {updateState.status !== "idle" && (
        <div className="fixed bottom-5 right-5 bg-card border border-border rounded-lg px-4 py-3 text-sm flex items-center gap-3 shadow-lg">
          <RefreshCw
            className={`w-4 h-4 text-accent ${
              updateState.status === "downloading" ? "animate-spin" : ""
            }`}
          />
          {updateState.status === "available" && <span>Update {updateState.version} found — downloading…</span>}
          {updateState.status === "downloading" && <span>Downloading update… {updateState.progress}%</span>}
          {updateState.status === "ready" && (
            <>
              <span>Update installed.</span>
              <button
                onClick={() => relaunch()}
                className="text-accent font-medium hover:underline"
              >
                Restart now
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}
