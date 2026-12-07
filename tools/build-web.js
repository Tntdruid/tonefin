#!/usr/bin/env node
'use strict';

/**
 * Builds the page for the Tauri app into dist-web/:
 *  - bridge.js: src/tauri/bridge.js with the shared modules (Jellyfin client, reporter, DLNA), bundled;
 *  - the renderer files as they are, except that index.html loads bridge.js first and leaves the CSP
 *    to Tauri (tauri.conf.json).
 *
 *   node tools/build-web.js
 */

const fs = require('node:fs');
const path = require('node:path');
const esbuild = require('esbuild');

const ROOT = path.join(__dirname, '..');
const OUT = path.join(ROOT, 'dist-web');
const RENDERER = path.join(ROOT, 'src', 'renderer');

// Node built-ins must not sneak into the webview bundle.
const noNode = {
  name: 'no-node',
  setup(build) {
    build.onResolve({ filter: /^(node:|dgram$|fs$|path$|crypto$|child_process$)/ }, (args) => ({
      errors: [{ text: `${args.path} is not available in the Tauri webview` }],
    }));
  },
};

async function main() {
  fs.rmSync(OUT, { recursive: true, force: true });
  fs.mkdirSync(OUT, { recursive: true });

  await esbuild.build({
    entryPoints: [path.join(ROOT, 'src', 'tauri', 'bridge.js')],
    bundle: true,
    format: 'iife',
    platform: 'browser',
    target: 'es2022',
    outfile: path.join(OUT, 'bridge.js'),
    plugins: [noNode],
    minify: true,
    legalComments: 'none',
    logLevel: 'warning',
  });

  for (const f of fs.readdirSync(RENDERER)) {
    if (f !== 'index.html') fs.copyFileSync(path.join(RENDERER, f), path.join(OUT, f));
  }
  fs.copyFileSync(path.join(ROOT, 'assets', 'icon.png'), path.join(OUT, 'icon.png'));

  let html = fs.readFileSync(path.join(RENDERER, 'index.html'), 'utf8');
  const before = html;
  html = html.replace(/\s*<meta http-equiv="Content-Security-Policy"[\s\S]*?>/, '');
  html = html.replaceAll('../../assets/icon.png', 'icon.png');
  html = html.replace('<script src="i18n.js"></script>', '<script src="bridge.js"></script>\n  <script src="i18n.js"></script>');
  if (html === before || !html.includes('bridge.js') || html.includes('Content-Security-Policy')) {
    throw new Error('index.html did not have the expected CSP meta tag and i18n.js script');
  }
  fs.writeFileSync(path.join(OUT, 'index.html'), html);

  const size = fs.statSync(path.join(OUT, 'bridge.js')).size;
  console.log(`dist-web ready (bridge.js ${(size / 1024).toFixed(0)} KB)`);
}

main().catch((err) => {
  console.error(err.message || err);
  process.exit(1);
});
