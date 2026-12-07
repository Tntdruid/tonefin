'use strict';
// Downloading, the SHA-256 check and swapping the exe are tested in Rust (src-tauri/src/update.rs).
const test = require('node:test');
const assert = require('node:assert');
const { pickAsset, downloadAllowed } = require('../src/update-check');

const SHA = 'a'.repeat(64);
const URL_OK = 'https://github.com/Tntdruid/tonefin/releases/download/v9.9.9/Tonefin-9.9.9-portable.exe';

test('the portable exe and its checksum are found in a GitHub release', () => {
  const a = pickAsset({
    assets: [
      { name: 'notes.txt', browser_download_url: 'x' },
      { name: 'Tonefin-0.7.0-portable.exe', browser_download_url: URL_OK, size: 10, digest: `sha256:${SHA.toUpperCase()}` },
    ],
  });
  assert.deepStrictEqual(a, { name: 'Tonefin-0.7.0-portable.exe', url: URL_OK, size: 10, sha256: SHA });
  assert.strictEqual(pickAsset({ assets: [{ name: 'evil.exe' }] }), null);
  assert.strictEqual(pickAsset({ assets: [{ name: 'Tonefin-0.7.0-portable.exe', digest: 'md5:x' }] }).sha256, null);
  assert.strictEqual(pickAsset(null), null);
});

test('downloads only come from Tonefin’s own GitHub releases', () => {
  assert.ok(downloadAllowed(URL_OK));
  assert.ok(!downloadAllowed('https://github.com/someone/else/releases/download/v1/Tonefin-1.0.0-portable.exe'));
  assert.ok(!downloadAllowed('https://evil.example/Tonefin-9.9.9-portable.exe'));
  assert.ok(downloadAllowed('http://localhost:8097/__asset', 'http://localhost:8097/'));
});
