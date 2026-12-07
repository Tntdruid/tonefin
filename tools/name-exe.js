#!/usr/bin/env node
'use strict';
// Copies the built exe to dist/Tonefin-<version>-portable.exe, the name self-update looks for.
const fs = require('node:fs');
const path = require('node:path');
const ROOT = path.join(__dirname, '..');
const { version } = require('../package.json');
const src = path.join(ROOT, 'src-tauri', 'target', 'release', 'Tonefin.exe');
const out = path.join(ROOT, 'dist', `Tonefin-${version}-portable.exe`);
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.copyFileSync(src, out);
console.log(`${path.relative(ROOT, out)} (${(fs.statSync(out).size / 1048576).toFixed(1)} MB)`);
