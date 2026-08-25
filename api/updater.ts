// Vercel Edge Function — GET /api/updater
// Tauri's updater plugin polls this endpoint and expects the exact shape
// documented at https://v2.tauri.app/plugin/updater/#update-server-json-format
export const config = { runtime: "edge" };

const GITHUB_REPO = "your-org/offlinebridge"; // <-- change to your repo

interface GitHubAsset {
  name: string;
  browser_download_url: string;
}

interface GitHubRelease {
  tag_name: string;
  body: string | null;
  published_at: string;
  assets: GitHubAsset[];
}

export default async function handler(): Promise<Response> {
  const ghRes = await fetch(
    `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`,
    {
      headers: {
        Accept: "application/vnd.github+json",
        ...(process.env.GITHUB_TOKEN && {
          Authorization: `Bearer ${process.env.GITHUB_TOKEN}`,
        }),
      },
      // Cache at the edge for 5 minutes — avoids hammering GitHub's API
      // on every user's update check while still staying reasonably fresh.
      next: { revalidate: 300 },
    }
  );

  if (!ghRes.ok) {
    return new Response(JSON.stringify({ error: "GitHub release lookup failed" }), {
      status: 502,
      headers: { "content-type": "application/json" },
    });
  }

  const release: GitHubRelease = await ghRes.json();

  const msiAsset = release.assets.find((a) => a.name.endsWith(".msi"));
  const sigAsset = release.assets.find((a) => a.name.endsWith(".msi.sig"));

  if (!msiAsset || !sigAsset) {
    return new Response(JSON.stringify({ error: "Release is missing .msi or .sig asset" }), {
      status: 404,
      headers: { "content-type": "application/json" },
    });
  }

  const signature = await fetch(sigAsset.browser_download_url).then((r) => r.text());

  const payload = {
    version: release.tag_name.replace(/^v/, ""),
    notes: release.body ?? "",
    pub_date: release.published_at,
    platforms: {
      "windows-x86_64": {
        signature,
        url: msiAsset.browser_download_url,
      },
    },
  };

  return new Response(JSON.stringify(payload), {
    headers: { "content-type": "application/json" },
  });
}
