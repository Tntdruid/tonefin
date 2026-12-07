'use strict';
/**
 * Tauri shell: gives the page the same `window.jf` API the Electron preload used to, so app.js,
 * player.js and remote.js run unchanged. Reporting to Jellyfin, the Jellyfin client and the DLNA
 * control are the same tested modules as before; HTTP goes through Tauri's http plugin (no CORS
 * limits) and a few native things through Rust commands (src-tauri/src).
 */

const { invoke } = require('@tauri-apps/api/core');
const { listen } = require('@tauri-apps/api/event');
const { getVersion } = require('@tauri-apps/api/app');
const { getCurrentWindow } = require('@tauri-apps/api/window');
const { fetch: tauriFetch } = require('@tauri-apps/plugin-http');
const { openUrl, revealItemInDir } = require('@tauri-apps/plugin-opener');

const { JellyfinClient, normalizeServer } = require('../jellyfin');
const { Reporter } = require('../reporter');
const dlna = require('../dlna');
const { isNewer } = require('../version');
const { pickAsset, downloadAllowed } = require('../update-check');

const PROGRESS_INTERVAL_MS = 10 * 1000;
const RELEASES_URL = 'https://api.github.com/repos/Tntdruid/tonefin/releases/latest';
const RELEASE_PAGE = /^https:\/\/github\.com\/Tntdruid\/tonefin\/releases\//;
const TOKEN_KEY = 'jellyfin-token';

// ---- small helpers ----

const listeners = { status: [], resume: [], media: [], progress: [] };
const emit = (name, ...args) => listeners[name].forEach((fn) => fn(...args));

function log(msg) {
  invoke('log_line', { line: `${new Date().toISOString()} ${msg}` }).catch(() => {});
}

/** Settings file (settings.json in Tonefin-data). The access token is kept in Windows Credential Manager. */
const settings = {
  data: {},
  async load() {
    try {
      this.data = JSON.parse((await invoke('settings_read')) || '{}');
    } catch {
      this.data = {};
    }
    // The Electron versions encrypted the token into this file with a key Tauri can't read: log in again.
    if (this.data.token) delete this.data.token;
    if (!this.data.deviceId) this.data.deviceId = crypto.randomUUID().replace(/-/g, '');
    await this.save();
  },
  save() {
    return invoke('settings_write', { json: JSON.stringify(this.data, null, 2) }).catch((e) => log(`could not save settings: ${e}`));
  },
  set(values) {
    Object.assign(this.data, values);
    return this.save();
  },
};

const secret = {
  get: () => invoke('secret_get', { key: TOKEN_KEY }),
  set: (token) => invoke('secret_set', { key: TOKEN_KEY, token }),
  delete: () => invoke('secret_delete', { key: TOKEN_KEY }),
};

// ---- state ----

let env = {};
let version = '0.0.0';
let deviceName = 'Windows';
let client = null;
let reporter = null;
let renderer = null; // DLNA renderer we play on, or null for this computer
const renderers = new Map();

function makeClient(server, token) {
  return new JellyfinClient({ server, token, deviceId: settings.data.deviceId, deviceName, version, fetch: tauriFetch });
}

function sessionInfo() {
  if (!client || !client.token) return null;
  return { server: client.server, token: client.token, userId: settings.data.userId, userName: settings.data.userName, deviceId: settings.data.deviceId };
}

function announce(reason) {
  if (!client || !client.token) return;
  client.reportCapabilities().catch(() => {});
  reporter.kick(reason);
}

async function finishLogin(c, res, how) {
  if (client && client.token) await reporter.stop();
  client = c;
  await settings.set({ server: c.server, userId: res.userId, userName: res.userName, lastUsername: res.userName });
  await secret.set(res.token);
  log(`logged in to ${c.server} as ${res.userName} (${how})`);
  announce('login');
  return sessionInfo();
}

// ---- startup ----

async function start() {
  [env, version, deviceName] = await Promise.all([invoke('env_config'), getVersion(), invoke('device_name')]);
  await settings.load();
  log(`Tonefin ${version} (Tauri) starting on ${deviceName}`);

  dlna.useFetch(tauriFetch);
  dlna.useSearch((timeoutMs) => invoke('ssdp_search', { timeoutMs }));

  reporter = new Reporter({
    send: (p, body) => (client && client.token ? client.request('POST', p, { body }) : Promise.reject(new Error('E_NOT_LOGGED_IN'))),
    log,
    onStatus: (s) => emit('status', s),
  });
  setInterval(() => reporter.tick(), PROGRESS_INTERVAL_MS);

  const token = await secret.get().catch(() => null);
  if (settings.data.server && token) {
    client = makeClient(settings.data.server, token);
    announce('startup');
  }

  // Sleep is noticed as a gap in time: the timer below fires every few seconds while the PC is awake.
  let last = Date.now();
  setInterval(() => {
    const now = Date.now();
    if (now - last > 30 * 1000) {
      log(`computer woke up (gap of ${Math.round((now - last) / 1000)} s)`);
      for (const ms of [1000, 4000, 12000]) setTimeout(() => announce('resume from sleep'), ms);
      emit('resume');
    }
    last = now;
  }, 5000);

  await listen('media-command', (e) => emit('media', e.payload));
  await listen('update-progress', (e) => emit('progress', e.payload));

  // Report the stop (and stop a network player) before the window closes, but never hang on it.
  const win = getCurrentWindow();
  await win.onCloseRequested(async (event) => {
    if (!reporter.current && !reporter.pendingStops.length && !renderer) return;
    event.preventDefault();
    log('closing, reporting stop');
    await shutdown();
    await win.destroy();
  });
}

async function shutdown() {
  const stopRenderer = renderer ? renderer.stop().catch(() => {}) : null;
  await Promise.race([Promise.all([reporter.stop(), stopRenderer]), new Promise((r) => setTimeout(r, 3000))]);
}

const ready = start().catch((e) => log(`startup failed: ${e && e.message ? e.message : e}`));

// ---- the API the page uses ----

const after = (fn) => async (...args) => {
  await ready;
  return fn(...args);
};
const need = () => {
  if (!renderer) throw new Error('E_DLNA_NONE');
  return renderer;
};

let quick = null;
let latestAsset = null;

window.jf = {
  getSession: after(() => sessionInfo()),
  loginDefaults: after(() => ({ server: settings.data.server || '', username: settings.data.lastUsername || '' })),
  login: after(async (server, username, password) => {
    const c = makeClient(normalizeServer(server), null);
    return finishLogin(c, await c.login(username, password), 'password');
  }),
  quickStart: after(async (server) => {
    const c = makeClient(normalizeServer(server), null);
    const { code, secret: s } = await c.quickConnectStart();
    quick = { client: c, secret: s };
    return code;
  }),
  quickCheck: after(async () => {
    if (!quick) throw new Error('E_QC_NOT_STARTED');
    if (!(await quick.client.quickConnectAuthorized(quick.secret))) return null;
    const { client: c, secret: s } = quick;
    quick = null;
    return finishLogin(c, await c.quickConnectFinish(s), 'quick connect');
  }),
  quickCancel: async () => {
    quick = null;
  },
  logout: after(async () => {
    await reporter.stop();
    if (client) await client.request('POST', '/Sessions/Logout').catch(() => {});
    client = null;
    await secret.delete().catch(() => {});
    log('logged out');
  }),
  api: after((path, query, method = 'GET', body) => {
    if (!client) throw new Error('E_NOT_LOGGED_IN');
    return client.request(method, path, { query, body });
  }),
  playerUpdate: (state) => ready.then(() => reporter.update(state)),
  playerStop: (positionTicks) => ready.then(() => reporter.stop(positionTicks)),
  online: () => ready.then(() => announce('network online')),
  reportStatus: after(() => reporter.status),
  openLog: after(async () => revealItemInDir(await invoke('log_path'))),
  appVersion: after(() => version),

  checkUpdate: after(async () => {
    const res = await tauriFetch(env.updateUrl || RELEASES_URL, {
      headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'Tonefin' },
      signal: AbortSignal.timeout(10000),
    });
    if (!res.ok) throw new Error(`E_GITHUB ${res.status}`);
    const release = await res.json();
    const latest = String(release.tag_name || '').replace(/^v/i, '');
    const newer = isNewer(latest, version);
    if (newer) log(`update available: ${latest} (running ${version})`);
    latestAsset = newer ? pickAsset(release) : null;
    const extra = env.updateUrl ? new URL(env.updateUrl).origin + '/' : null;
    const canInstall = !!(newer && latestAsset && latestAsset.sha256 && downloadAllowed(latestAsset.url, extra));
    return { current: version, latest, newer, url: release.html_url, canInstall };
  }),
  openRelease: async (url) => {
    if (RELEASE_PAGE.test(String(url))) await openUrl(url);
  },
  installUpdate: after(async () => {
    if (!latestAsset) throw new Error('E_UPDATE_NO_ASSET');
    log(`downloading ${latestAsset.name}`);
    const file = await invoke('update_download', { asset: latestAsset });
    log(`downloaded and verified ${latestAsset.name}, restarting into it`);
    await shutdown();
    await invoke('update_restart', { file });
  }),
  onUpdateProgress: (fn) => listeners.progress.push(fn),
  onReportStatus: (fn) => listeners.status.push(fn),
  onResume: (fn) => listeners.resume.push(fn),
  thumbar: (state) => invoke('thumbar_set', { state }).catch(() => {}),
  onMediaCommand: (fn) => listeners.media.push(fn),

  dlna: {
    discover: after(async () => {
      // Players used before are also asked directly, in case the network search's UDP answers get lost.
      const known = Array.isArray(settings.data.knownRenderers) ? settings.data.knownRenderers : [];
      const found = await dlna.discover(3000, [...new Set([...(env.extraRenderers || []), ...known])]);
      for (const d of found) renderers.set(d.id, d);
      log(`network players found: ${found.map((d) => `${d.name} (${d.model})`).join(', ') || 'none'}`);
      return found.map(({ id, name, model, sinkTypes }) => ({ id, name, model, sinkTypes }));
    }),
    select: after(async (id) => {
      if (renderer) await renderer.stop().catch(() => {});
      renderer = id && renderers.has(id) ? new dlna.Renderer(renderers.get(id)) : null;
      log(renderer ? `playing on ${renderer.d.name}` : 'playing on this computer');
      if (renderer) {
        const known = (settings.data.knownRenderers || []).filter((l) => l !== renderer.d.location);
        await settings.set({ knownRenderers: [renderer.d.location, ...known].slice(0, 10) });
      }
      return renderer ? { id: renderer.d.id, name: renderer.d.name, sinkTypes: renderer.d.sinkTypes } : null;
    }),
    // The renderer fetches the stream from Jellyfin itself: the original file if it can play the format, else MP3.
    load: after(async (media) => {
      const r = need();
      if (!client || !client.token) throw new Error('E_NOT_LOGGED_IN');
      const fmt = media.transcode ? dlna.pickFormat('', r.d.sinkTypes) : dlna.pickFormat(media.container, r.d.sinkTypes);
      const q = new URLSearchParams({ ApiKey: client.token, DeviceId: settings.data.deviceId, PlaySessionId: media.playSessionId || '', MediaSourceId: media.itemId });
      if (fmt.direct) q.set('static', 'true');
      else {
        q.set('AudioCodec', 'mp3');
        q.set('AudioBitrate', '320000');
      }
      const url = `${client.server}/Audio/${encodeURIComponent(media.itemId)}/stream.${fmt.container}?${q}`;
      await r.load({ url, mime: fmt.mime, title: media.title, artist: media.artist, album: media.album, cover: media.cover, durationSec: media.durationSec });
      log(`${r.d.name}: ${media.title} (${fmt.direct ? `original ${fmt.container}` : 'mp3 from Jellyfin'})`);
      return { direct: fmt.direct };
    }),
    play: after(() => need().play()),
    pause: after(() => need().pause()),
    stop: after(() => need().stop()),
    seek: after((sec) => need().seek(sec)),
    volume: after((pct) => need().setVolume(pct)),
    getVolume: after(() => need().getVolume()),
    status: after(() => need().status()),
  },
};

// The page's own title bar buttons (the window has no Windows frame).
window.tonefinWindow = {
  minimize: () => getCurrentWindow().minimize(),
  toggleMaximize: () => getCurrentWindow().toggleMaximize(),
  close: () => getCurrentWindow().close(),
  isMaximized: () => getCurrentWindow().isMaximized(),
  onResized: (fn) => getCurrentWindow().onResized(fn),
};
