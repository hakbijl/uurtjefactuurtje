// The installer's file name holds the version, so ask GitHub for the current one.
const LATEST = "https://api.github.com/repos/hakbijl/uurtjefactuurtje/releases/latest";

async function startDownload() {
  const response = await fetch(LATEST);
  if (!response.ok) throw new Error(`Latest release not available: HTTP ${response.status}`);
  const release = await response.json();
  const installer = release.assets.find((asset) => asset.name.endsWith("-setup.exe"));
  if (!installer) throw new Error(`Release ${release.tag_name} has no installer`);
  location.assign(installer.browser_download_url);
}

startDownload();
