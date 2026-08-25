# OfflineBridge

Offline, Wi-Fi-only file transfer between a Windows PC and an iPhone. No
internet, no cloud, no cables — scan a QR code, and Safari on the phone
talks directly to a local server running inside the desktop app.

---

## 1. Project structure

```
offlinebridge/
├── src/                        # React + TypeScript frontend (the desktop UI)
│   ├── components/
│   │   ├── StatusBadge.tsx      # "server live / starting" pill
│   │   ├── QRPanel.tsx          # QR code + copyable URL
│   │   └── TransferLog.tsx      # recent-files list
│   ├── lib/utils.ts             # formatting helpers
│   ├── App.tsx                  # dashboard + silent update-check wiring
│   ├── main.tsx
│   └── index.css                # design tokens (Tailwind layer)
│
├── src-tauri/                  # Rust backend (Tauri v2)
│   ├── src/
│   │   ├── main.rs              # binary entrypoint
│   │   ├── lib.rs               # app setup, Tauri commands, plugin wiring
│   │   ├── network.rs           # LAN IPv4 discovery (skips virtual NICs)
│   │   └── server.rs            # Axum server: /, /files, /download, /upload
│   ├── assets/mobile.html       # page served to the iPhone's Safari browser
│   ├── capabilities/default.json
│   ├── Cargo.toml
│   ├── build.rs
│   └── tauri.conf.json
│
├── api/updater.ts               # Vercel edge function → Tauri updater feed
├── vercel.json
├── .github/
│   ├── workflows/release.yml    # CI: build signed .msi on git tag
│   └── dependabot.yml
├── package.json
├── vite.config.ts
├── tailwind.config.js
└── tsconfig.json
```

**How data flows:** the Rust process binds an Axum HTTP server to
`0.0.0.0:0` (OS picks a free port) on app launch, resolves the machine's
real LAN/hotspot IPv4 (filtering out Hyper-V/VPN/Docker virtual adapters),
and pushes `{ ip, port, url }` to the React window via a Tauri event. React
renders that URL as a QR code. The iPhone camera opens it in Safari, which
loads `assets/mobile.html` — a small vanilla-JS page (no build step needed
for it) that lists PC files for download and lets you drop files to upload.
Everything happens on the LAN; the only outbound internet call anywhere in
the app is the background update check.

---

## 2. Prerequisites

Install these once, in order:

1. **Rust** — https://rustup.rs (choose the MSVC toolchain on Windows)
2. **Node.js 20+** — https://nodejs.org
3. **pnpm** — `npm install -g pnpm`
4. **Tauri v2 system dependencies (Windows)** — Visual Studio 2022 Build
   Tools with the "Desktop development with C++" workload, and the
   WebView2 runtime (pre-installed on Windows 11; downloadable for
   Windows 10 from Microsoft).
5. **Tauri CLI** — comes in as a devDependency, no separate install needed.

## 3. Run it locally

```bash
pnpm install
pnpm tauri dev
```

This opens the desktop window, starts the embedded server, and shows the
QR code. Put your Windows PC and iPhone on the **same network** — either
your home Wi-Fi, or turn on Windows' Mobile Hotspot and connect the iPhone
to it directly for a true zero-router, zero-internet transfer. Scan the QR
code with the iPhone Camera app; it'll prompt to open the link in Safari.

## 4. Build the production installer

```bash
pnpm tauri build
```

Output lands in `src-tauri/target/release/bundle/msi/OfflineBridge_1.0.0_x64_en-US.msi`.

---

## 5. Setting up auto-updates

### 5.1 Generate a signing keypair (once)

```bash
pnpm tauri signer generate -w ~/.tauri/offlinebridge.key
```

This prints a **public key** — paste it into `src-tauri/tauri.conf.json`
under `plugins.updater.pubkey`, replacing the placeholder. Keep the
private key file and the password you set on it completely secret — never
commit them.

### 5.2 Add GitHub secrets

In your GitHub repo: **Settings → Secrets and variables → Actions**, add:

| Secret | Value |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | contents of `~/.tauri/offlinebridge.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | the password you chose in 5.1 |

### 5.3 Deploy the updater endpoint to Vercel

```bash
npm install -g vercel
vercel login
vercel --prod
```

Edit `api/updater.ts` and set `GITHUB_REPO` to your actual `owner/repo`.
If your repo is private, also add a `GITHUB_TOKEN` environment variable in
the Vercel project settings (a classic PAT with `repo` read scope is
enough). Then update `src-tauri/tauri.conf.json` →
`plugins.updater.endpoints` with your real Vercel URL.

### 5.4 Cut a release

```bash
git tag v1.0.1
git push origin v1.0.1
```

The `release.yml` workflow builds the signed `.msi`, attaches it (plus the
`.sig`) to a draft GitHub Release, and once you publish that release, the
Vercel endpoint will start serving it to existing installs automatically.

---

## 6. Microsoft Store submission — full walkthrough for a first-time individual developer

You don't need to be a Microsoft employee or an existing "contributor" —
anyone can register a **Microsoft Store developer account** and publish
apps through **Partner Center**. Here's the exact path from zero to a
listed app.

### Step 1 — Create a Microsoft account (if you don't already use one)
Any outlook.com/hotmail.com address works, or you can use an existing
Gmail/other address registered as a Microsoft account at
https://account.microsoft.com.

### Step 2 — Register as an individual developer in Partner Center
1. Go to https://partner.microsoft.com/dashboard/registration and sign in.
2. Choose **Individual** account type (not Company) — this is the right
   choice for a solo/personal submission and needs no business
   registration documents.
3. Fill in your legal name, address, and phone number exactly as they
   appear on a government ID — Microsoft verifies this during identity
   checks.
4. As of Microsoft's current policy, individual developer registration is
   **free** (the historical one-time fee was removed). Confirm the fee
   shown at checkout before paying anything — pricing pages do change.
5. Complete identity verification — Microsoft may ask for a phone
   verification code and, occasionally, a photo ID upload.

### Step 3 — Reserve your app name
1. In Partner Center, go to **Apps and Games → New product → MSIX or PWA
   app**.
2. Reserve the name "OfflineBridge" (or your chosen name) — this locks the
   name for you and generates your **Package/Identity Name** and
   **Publisher ID** (something like `CN=XXXXXXXX-XXXX-...`). Copy both;
   you'll need them in the next step.

### Step 4 — Align your MSIX identity with Partner Center
This is the step most first-time submitters get wrong. Your local build's
package identity **must exactly match** what Partner Center reserved.

Open `src-tauri/tauri.conf.json` and update:
```json
"identifier": "<Package/Identity Name from Partner Center>"
```
And when you generate/package the MSIX (see `msix packaging` note in
`.github/workflows/release.yml`), the `AppxManifest.xml`'s
`<Identity Name="..." Publisher="..." />` must use the exact strings
Partner Center gave you — not a value you invented.

### Step 5 — Add required MSIX capabilities
Because OfflineBridge binds a local HTTP server and touches the
filesystem, add these to your `AppxManifest.xml` `<Capabilities>` block —
without them, the Store's sandbox blocks your own local server:
```xml
<Capabilities>
  <Capability Name="internetClientServer" />
  <rescap:Capability Name="privateNetworkClientServer" />
</Capabilities>
```
(`rescap` is the restricted-capabilities namespace already declared in a
standard MSIX manifest header.)

### Step 6 — Test the loopback exemption locally before submitting
MSIX-packaged (Store) apps are sandboxed and can't reach `localhost`/LAN
by default, even with the manifest capability above, until the exemption
is applied on the test machine:
```powershell
CheckNetIsolation LoopbackExempt -a -n=<your-package-family-name>
```
Install your locally-built MSIX (`Add-AppxPackage -Path .\OfflineBridge.msix`)
and confirm the QR flow still works end-to-end before uploading anything.

### Step 7 — Build the submission package
```bash
pnpm tauri build --bundles msi
# then package the release output into an MSIX using either:
#  - the MSIX Packaging Tool (GUI, easiest for a first submission):
#    https://apps.microsoft.com/detail/9n5lw3jbcxkf
#  - or `makeappx pack` from the Windows SDK (see the commented step
#    in .github/workflows/release.yml once your manifest is ready)
```

### Step 8 — Fill out the Store listing in Partner Center
Under your reserved app → **Store listings**, you'll need:
- Description, at least one **1366×768 screenshot**, and a square icon
  (Partner Center will list exact size requirements per asset type).
- **Age rating** questionnaire — answer honestly; a file-transfer utility
  with no user-generated content sharing typically rates very low.
- **Privacy policy URL** — mandatory even for offline apps, since you
  handle user files. A simple static page stating you don't collect or
  transmit any file data is sufficient; host it anywhere (GitHub Pages
  works fine).
- **Category** — Utilities & Tools fits best.

### Step 9 — Upload and submit
1. Go to **Packages**, upload your `.msix` (or `.msixbundle` if you built
   for multiple architectures).
2. Set pricing (Free, or a price tier) and market availability.
3. Click **Submit for certification**.

### Step 10 — Certification wait
Microsoft's automated + manual certification typically takes anywhere
from a few hours to a few days. Common first-submission rejections to
watch for:
- Package identity mismatch (Step 4)
- Missing privacy policy URL
- Local network capability not declared (Step 5), causing the
  certification test pass to flag your server as blocked/broken

If rejected, Partner Center gives a specific failure reason per test case
— fix and resubmit; there's no penalty for multiple attempts.

### Step 11 — After it's live
- Push app updates by uploading a new package with an incremented version
  number under the same app listing — the Store handles delivery to
  existing installs (this runs alongside, not instead of, the custom
  Tauri updater above, which is what handles updates for anyone who
  installed the `.msi` directly outside the Store).
- Partner Center's dashboard shows install counts, crash reports, and
  ratings once traffic starts coming in.

---

## 7. Security notes

- **Path traversal**: `server.rs::safe_resolve` rejects `..`/absolute/
  drive-prefixed path components outright, then canonicalizes both the
  share root and the requested path and confirms the result is still a
  descendant — this also defeats a symlink planted inside the share
  folder pointing outside it.
- **Memory safety on large files**: both directions stream in bounded
  chunks (`ReaderStream` for downloads, `Multipart` field iteration for
  uploads) — nothing is ever buffered whole into a `Vec<u8>`, so a
  multi-gigabyte 4K video transfers with flat, low RAM usage.
- **Upload body limit**: capped at 20 GiB per request via
  `DefaultBodyLimit` to prevent a runaway or malicious client from
  filling the disk in one request.
- **Filename sanitization**: uploaded filenames are reduced to their
  final path component before ever touching `PathBuf::join`, and
  colliding filenames are deduplicated (`name (1).ext`) instead of
  silently overwriting existing files.

## 8. Extending this project

- Add a folder picker (`@tauri-apps/plugin-dialog`) so the user can choose
  which PC folder to share, instead of the hardcoded Downloads\OfflineBridge
  default.
- Add a "select PC files to send" flow via the same dialog plugin so the
  desktop side can push files, not just serve whatever's already in the
  share folder.
- Swap the polling `/files` endpoint on the mobile page for a WebSocket if
  you want the file list to update instantly instead of every 4 seconds.
