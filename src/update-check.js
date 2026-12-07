'use strict';
/**
 * Which file in a GitHub release is Tonefin's exe, and whether a download URL may be used.
 * Downloading, checking the SHA-256 and swapping the exe happen in Rust (src-tauri/src/update.rs).
 */

const DOWNLOAD_PREFIX = 'https://github.com/Tntdruid/tonefin/releases/download/';
const ASSET_NAME = /^Tonefin-\d+\.\d+\.\d+-portable\.exe$/;

/** The portable exe in a GitHub release: { name, url, size, sha256 } or null. */
function pickAsset(release) {
  for (const a of (release && release.assets) || []) {
    if (!ASSET_NAME.test(a.name || '')) continue;
    const m = /^sha256:([0-9a-f]{64})$/i.exec(a.digest || '');
    return { name: a.name, url: a.browser_download_url, size: a.size, sha256: m ? m[1].toLowerCase() : null };
  }
  return null;
}

/** Only Tonefin's own GitHub releases (plus a test server when one is configured). */
function downloadAllowed(url, extraPrefix) {
  const u = String(url || '');
  return u.startsWith(DOWNLOAD_PREFIX) || (!!extraPrefix && u.startsWith(extraPrefix));
}

module.exports = { pickAsset, downloadAllowed, ASSET_NAME, DOWNLOAD_PREFIX };
