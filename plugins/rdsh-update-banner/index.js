import { homedir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { accessSync, constants, readFileSync, realpathSync, lstatSync } from "node:fs";
import { readFile, writeFile, mkdir, lstat, rename, unlink } from "node:fs/promises";
import { watch } from "node:fs";
import { randomUUID } from "node:crypto";
import { execFile } from "node:child_process";
import { fileURLToPath } from "node:url";

export const inject = ["webServer", "connection"];

const PLUGIN_DIRECTORY = dirname(realpathSync(fileURLToPath(import.meta.url)));
const DEFAULT_SYNC_SCRIPT = resolve(PLUGIN_DIRECTORY, "../../sync-dsh.sh");
const RUN_TIMEOUT_MS = 5 * 60 * 1000;
const updateDirectory = () => join(homedir(), ".local", "share", "rdsh");
const closePath = () => join(updateDirectory(), "update-notice-close.json");
// Same bar as `rdsh update auto`; Windows mode bits do not reflect its ACLs.
const writableByOthers = (file) => process.platform !== "win32" && (file.mode & 0o022) !== 0;
// An applied rdsh record is a confirmation, not a standing alert. Records older
// than this are ignored so a stale update-state.json cannot keep announcing an
// update nobody remembers.
export const APPLIED_STATE_TTL_MS = 24 * 60 * 60 * 1000;
const shortText = (value) => typeof value === "string" && value.length > 0 && value.length <= 512;
const validTarget = (s) => shortText(s?.to) && typeof s?.kind === "string" && s.kind.length > 0 &&
  s.kind.length <= 64 && (s.from === undefined || s.from === null || shortText(s.from));
const validClose = (s) => validTarget(s) && typeof s.id === "string" && /^[a-f0-9-]{36}$/.test(s.id) &&
  (Number.isFinite(s.closedAt) || Number.isFinite(s.at));
function normalizeClose(value) {
  if (!validClose(value)) return null;
  const at = Number(value.at);
  const closedAt = Number(value.closedAt);
  const time = Number.isFinite(closedAt) && closedAt > 0 ? closedAt
    : Number.isFinite(at) && at > 0 ? at : Date.now();
  return {
    id: value.id,
    kind: value.kind,
    from: typeof value.from === "string" ? value.from : null,
    to: value.to,
    at: Number.isFinite(at) && at > 0 ? at : time,
    closedAt: time,
  };
}

// Feature switches live in $DSH_HOME/rdsh.json. An absent id (or a missing,
// unreadable or corrupt file) keeps the fallback; an explicit false removes the
// capability without throwing.
function featureEnabled(id, fallback, env = process.env) {
  try {
    const path = join(env.DSH_HOME || join(homedir(), ".dsh"), "rdsh.json");
    const value = JSON.parse(readFileSync(path, "utf8"))?.features?.[id];
    return typeof value === "boolean" ? value : fallback;
  } catch {
    return fallback;
  }
}

async function readClose() {
  try {
    const file = await lstat(closePath());
    if (!file.isFile() || file.isSymbolicLink() || file.nlink !== 1 || file.size > 4096) return null;
    const value = JSON.parse(await readFile(closePath(), "utf8"));
    return normalizeClose(value);
  } catch { return null; }
}

async function writeClose(value) {
  const directory = updateDirectory();
  await mkdir(directory, { recursive: true, mode: 0o700 });
  const folder = await lstat(directory);
  if (!folder.isDirectory() || folder.isSymbolicLink()) throw new Error("invalid notification directory");
  try {
    const file = await lstat(closePath());
    if (!file.isFile() || file.isSymbolicLink() || file.nlink !== 1) throw new Error("invalid close record");
  } catch (error) { if (error.code !== "ENOENT") throw error; }
  const temporary = join(directory, ".update-close-" + randomUUID() + ".tmp");
  try {
    await writeFile(temporary, JSON.stringify(value), { flag: "wx", mode: 0o600 });
    // Replacing the leaf is atomic and never follows a planted leaf link.
    await rename(temporary, closePath());
  } finally { await unlink(temporary).catch(() => {}); }
}

function notificationStream(getState) {
  const clients = new Set();
  const ready = new Set();
  let disposed = false, poll, heartbeat, watcher, debounce, refreshing, pending = false;
  let current = { ok: true, updated: false }, fingerprint, lastClose;
  function stop() {
    clearInterval(poll); clearInterval(heartbeat); clearTimeout(debounce);
    watcher?.close(); watcher = poll = heartbeat = debounce = undefined;
  }
  function remove(res) { ready.delete(res); clients.delete(res); if (!clients.size) stop(); }
  function send(res, event, value) {
    if (!clients.has(res)) return;
    try {
      if (!res.write(event ? `event: ${event}\ndata: ${JSON.stringify(value)}\n\n` : ": keepalive\n\n")) {
        remove(res); res.destroy();
      }
    } catch { remove(res); res.destroy(); }
  }
  function emit(event, value) {
    for (const res of clients) if (event !== "close" || ready.has(res)) send(res, event, value);
  }
  async function refresh() {
    if (disposed) return;
    if (refreshing) { pending = true; return refreshing; }
    refreshing = (async () => {
      do {
        pending = false;
        const state = await getState();
        if (disposed) return;
        if (state.ok) {
          const key = JSON.stringify(state);
          current = state;
          if (key !== fingerprint) { fingerprint = key; emit("state", state); }
        }
        const close = await readClose();
        if (disposed) return;
        if (lastClose !== undefined && close && close.id !== lastClose) emit("close", close);
        lastClose = close?.id || null;
      } while (pending && !disposed);
    })();
    try { await refreshing; } finally { refreshing = undefined; }
  }
  function observe() {
    if (watcher || disposed || !clients.size) return;
    try {
      watcher = watch(updateDirectory(), { persistent: false }, (_event, filename) => {
        if (filename && !["update-state.json", "update-notice-close.json"].includes(String(filename))) return;
        clearTimeout(debounce);
        debounce = setTimeout(() => { void refresh(); }, 25);
      });
      watcher.on("error", () => { watcher?.close(); watcher = undefined; });
    } catch { /* The periodic check also discovers a directory created later. */ }
  }
  return {
    get full() { return clients.size >= 32; },
    async subscribe(res) {
      clients.add(res);
      res.once("close", () => remove(res));
      res.once("error", () => remove(res));
      if (!poll) {
        poll = setInterval(() => { observe(); void refresh(); }, 1000); poll.unref?.();
        heartbeat = setInterval(() => emit(null), 15000); heartbeat.unref?.();
      }
      observe();
      await refresh();
      if (!disposed) { send(res, "state", current); if (clients.has(res)) ready.add(res); }
    },
    close(value) { lastClose = value.id; emit("close", value); },
    dispose() {
      disposed = true; stop();
      for (const res of clients) res.end();
      clients.clear();
      ready.clear();
    },
  };
}

function json(res, status, value) {
  const body = JSON.stringify(value);
  res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", "content-length": Buffer.byteLength(body) });
  res.end(body);
}

function authorize(ctx, req, res) {
  const status = typeof ctx.connection?.requestRejection === "function"
    ? ctx.connection.requestRejection(req) : 503;
  if (status === undefined) return true;
  res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" });
  res.end(JSON.stringify({ ok: false, error: status === 401 ? "unauthorized" : status === 403 ? "forbidden" : "authentication-unavailable" }));
  return false;
}

async function runSync(syncScript) {
  let file;
  try {
    file = await lstat(syncScript);
  } catch (error) {
    if (error.code === "ENOENT") {
      return { ok: false, message: "updater not found; install from a local rustdsh checkout or set syncScript" };
    }
    return { ok: false, message: "could not inspect updater; check the local rustdsh installation" };
  }
  const uid = typeof process.getuid === "function" ? process.getuid() : undefined;
  if (!file.isFile() || file.isSymbolicLink() || file.nlink !== 1 || uid === undefined || file.uid !== uid) {
    return { ok: false, message: "updater must be a regular file owned by the current user" };
  }
  if (writableByOthers(file)) {
    return { ok: false, message: "updater is group/world-writable; run chmod go-w on it" };
  }
  return new Promise((resolve) => {
    let child;
    try {
      child = execFile(
        "/bin/sh",
        [syncScript],
        { timeout: RUN_TIMEOUT_MS, maxBuffer: 256 * 1024 },
        (err, stdout, stderr) => {
          const tail = (chunk) => String(chunk || "").split("\n").slice(-6).join("\n").trim();
          if (err) {
            // The reason can be written to stderr only; keep both so it is not lost.
            const reason = [tail(stdout), tail(stderr)].filter((part) => part !== "").join("\n");
            resolve({ ok: false, message: "update failed: " + reason });
            return;
          }
          resolve({ ok: true, message: tail(stdout) || "update finished" });
        },
      );
    } catch (e) {
      resolve({ ok: false, message: "could not start updater" });
      return;
    }
    child.on("error", () => resolve({ ok: false, message: "could not start updater" }));
  });
}

export function apply(ctx, config) {
  const updateCheck = featureEnabled("update_check", true);
  const updateNotifications = featureEnabled("update_notifications", true);
  const demo = config && config.demo === true;
  const configuredSyncScript = typeof config?.syncScript === "string" && config.syncScript.trim()
    ? resolve(PLUGIN_DIRECTORY, config.syncScript.trim())
    : DEFAULT_SYNC_SCRIPT;
  return ctx.effect(() => {
    if (!ctx.webServer) return;
    if (!updateCheck) return;
    const demoState = { ok: true, updated: true, kind: "demo", from: "0.2.0-rc.2", to: "0.2.1-rc.1", at: Date.now(), demo: true };
    // getState stays the applied rdsh/rustxng record used to validate a
    // dismissal; getClientState is what the browser reads and what the stream
    // pushes, so the dsh availability travels with the same payload.
    const getState = () => demo ? Promise.resolve(demoState) : readState();
    const getClientState = async () => {
      if (demo) return getState();
      const state = await readState();
      if (!state.ok) return state;
      let dsh;
      try { dsh = await readDshStatus(); } catch { dsh = null; }
      return dsh ? { ...state, dsh } : state;
    };
    const stream = notificationStream(getClientState);
    const off1 = ctx.webServer.register({
      kind: "exact",
      path: "/api/rdsh-update/run",
      handler: async (req, res) => {
        if (!authorize(ctx, req, res)) return;
        if (req.method !== "POST") {
          res.writeHead(405, { "content-type": "application/json" });
          res.end(JSON.stringify({ error: "method-not-allowed" }));
          return;
        }
        try {
          const out = await runSync(configuredSyncScript);
          const body = JSON.stringify(out);
          res.writeHead(200, {
            "content-type": "application/json; charset=utf-8",
            "cache-control": "no-store",
            "content-length": Buffer.byteLength(body),
          });
          res.end(body);
        } catch (err) {
          res.writeHead(500, { "content-type": "application/json; charset=utf-8" });
          res.end(JSON.stringify({ ok: false }));
        }
      },
    });
    const off2 = ctx.webServer.register({
      kind: "exact",
      path: "/api/rdsh-update",
      handler: async (req, res) => {
        if (!authorize(ctx, req, res)) return;
        if (req.method !== "GET" && req.method !== "HEAD") {
          res.writeHead(405, { "content-type": "application/json" });
          res.end(JSON.stringify({ error: "method-not-allowed" }));
          return;
        }
        try {
          const body = JSON.stringify(await getClientState());
          res.writeHead(200, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", "content-length": Buffer.byteLength(body) });
          res.end(body);
        } catch (err) {
          res.writeHead(500, { "content-type": "application/json; charset=utf-8" });
          res.end(JSON.stringify({ ok: false }));
        }
      },
    });
    const offDsh = ctx.webServer.register({
      kind: "exact",
      path: "/api/rdsh-update/dsh/run",
      handler: async (req, res) => {
        if (!authorize(ctx, req, res)) return;
        if (req.method !== "POST") return json(res, 405, { ok: false, error: "method-not-allowed" });
        try {
          const status = await readDshStatus();
          if (!status.available || !status.to) return json(res, 200, { ok: false, message: "no dsh update available" });
          json(res, 200, await runDshUpdate(status.to));
        } catch (error) {
          json(res, 500, { ok: false });
        }
      },
    });
    const offRustxng = ctx.webServer.register({
      kind: "exact",
      path: "/api/rdsh-update/rustxng/run",
      handler: async (req, res) => {
        if (!authorize(ctx, req, res)) return;
        if (req.method !== "POST") return json(res, 405, { ok: false, error: "method-not-allowed" });
        try {
          json(res, 200, await runRustxngUpdate(findRdshBinary()));
        } catch (error) {
          json(res, 500, { ok: false });
        }
      },
    });
    const off3 = ctx.webServer.register({
      kind: "exact",
      path: "/api/rdsh-update/dismiss",
      handler: async (req, res) => {
        if (!authorize(ctx, req, res)) return;
        if (req.method !== "POST") return json(res, 405, { ok: false, error: "method-not-allowed" });
        let input;
        try {
          let size = 0; const chunks = [];
          for await (const chunk of req) {
            const bytes = Buffer.from(chunk);
            size += bytes.length;
            if (size > 4096) throw new Error("body too large");
            chunks.push(bytes);
          }
          input = JSON.parse(Buffer.concat(chunks).toString("utf8"));
          if (!validTarget(input)) throw new Error("invalid target");
        } catch (error) { return json(res, 400, { ok: false, error: "invalid-target" }); }
        try {
          let current;
          if (input.kind === "dsh") {
            // A dsh notice is availability, not an applied update-state.json
            // record. Validate against the same live target the card shows:
            // either a newer release is advertised, or the running install is
            // exactly that release and only a restart is missing. The release
            // (to) is the identity; "from" is display-only, so a stale client
            // version cannot widen what this close matches.
            const status = await readDshStatus();
            const pending = Boolean(status.available);
            const installed = Boolean(status.from && status.from === status.to);
            // Npm may have installed the release while this host still runs the
            // old build (a restart is pending): the package on disk proves it.
            const onDisk = status.installPrefix ? installedDshVersion(status.installPrefix) : null;
            if (!status.to || status.to !== input.to || !(pending || installed || onDisk === status.to)) {
              return json(res, 409, { ok: false, error: "update-changed" });
            }
            current = { kind: "dsh", from: null, to: status.to, at: status.at };
          } else {
            const state = await getState();
            if (!state.updated || state.to !== input.to || state.kind !== input.kind ||
                (input.from !== undefined && input.from !== null && state.from !== input.from)) {
              return json(res, 409, { ok: false, error: "update-changed" });
            }
            current = { kind: state.kind, from: state.from ?? null, to: state.to, at: state.at };
          }
          const close = { id: randomUUID(), kind: current.kind, from: current.from ?? null,
            to: current.to, at: current.at, closedAt: Date.now() };
          if (!validClose(close)) return json(res, 400, { ok: false, error: "invalid-target" });
          if (!demo) await writeClose(close);
          stream.close(close);
          json(res, 200, { ok: true });
        } catch (error) { json(res, 500, { ok: false, error: "dismiss-failed" }); }
      },
    });
    // Without notifications the client keeps polling /api/rdsh-update.
    const off4 = updateNotifications ? ctx.webServer.register({
      kind: "exact", path: "/api/rdsh-update/events",
      handler: async (req, res) => {
        if (!authorize(ctx, req, res)) return;
        if (req.method !== "GET") return json(res, 405, { ok: false, error: "method-not-allowed" });
        if (stream.full) return json(res, 429, { ok: false, error: "too-many-streams" });
        res.writeHead(200, { "content-type": "text/event-stream; charset=utf-8", "cache-control": "no-store, no-transform",
          "x-content-type-options": "nosniff" });
        res.flushHeaders?.();
        await stream.subscribe(res);
      },
    }) : undefined;
    return () => {
      stream.dispose();
      try {
        if (typeof off1 === "function") off1();
      } catch (e) {}
      try {
        if (typeof off2 === "function") off2();
      } catch (e) {}
      try { if (typeof offDsh === "function") offDsh(); } catch (e) {}
      try { if (typeof offRustxng === "function") offRustxng(); } catch (e) {}
      try { if (typeof off3 === "function") off3(); } catch (e) {}
      try { if (typeof off4 === "function") off4(); } catch (e) {}
    };
  });
}

// ---- dsh update availability ---------------------------------------------
// The rdsh banner watches an update that already happened; this half watches
// the published dsh release so the same card can offer the upgrade.
const DSH_REFRESH_MS = 12 * 60 * 60 * 1000;
const DSH_QUERY_TIMEOUT_MS = 25 * 1000;
const VERSION_PATTERN = /^[0-9]+(\.[0-9]+)*(?:-[0-9A-Za-z.-]+)?$/;
let dshRefreshing = false;

const dshCachePath = () => join(homedir(), ".cache", "rdsh-desktop", "update-check.json");

function parseVersion(value) {
  const match = /^([0-9]+(?:\.[0-9]+)*)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(String(value));
  if (!match) return null;
  return { base: match[1].split(".").map((part) => Number(part)), pre: match[2] ? match[2].split(".") : [] };
}

// SemVer precedence, including numeric prerelease identifiers: 1.0.0-alpha.10
// sorts above 1.0.0-alpha.2. Build metadata is ignored.
export function compareVersions(left, right) {
  const a = parseVersion(left);
  const b = parseVersion(right);
  if (!a || !b) return String(left) === String(right) ? 0 : String(left) < String(right) ? -1 : 1;
  const length = Math.max(a.base.length, b.base.length);
  for (let index = 0; index < length; index += 1) {
    const x = a.base[index] || 0;
    const y = b.base[index] || 0;
    if (x !== y) return x < y ? -1 : 1;
  }
  if (a.pre.length === 0 || b.pre.length === 0) {
    return a.pre.length === b.pre.length ? 0 : a.pre.length === 0 ? 1 : -1;
  }
  const count = Math.max(a.pre.length, b.pre.length);
  for (let index = 0; index < count; index += 1) {
    const x = a.pre[index];
    const y = b.pre[index];
    if (x === undefined) return -1;
    if (y === undefined) return 1;
    if (x === y) continue;
    const numericX = /^[0-9]+$/.test(x);
    const numericY = /^[0-9]+$/.test(y);
    if (numericX && numericY) {
      const difference = Number(x) - Number(y);
      if (difference !== 0) return difference < 0 ? -1 : 1;
      continue;
    }
    if (numericX !== numericY) return numericX ? -1 : 1;
    return x < y ? -1 : 1;
  }
  return 0;
}

const isPrerelease = (value) => String(value).includes("-");

// Choose a target from npm dist-tags rather than the maximum of every published
// version. Stable users only ever see stable releases; a user already on a
// prerelease may continue on the next channel when it is newer.
export function selectDshTarget(tags, versions, active) {
  const list = (Array.isArray(versions) ? versions : []).filter((item) => typeof item === "string" && VERSION_PATTERN.test(item));
  const stable = list.filter((item) => !isPrerelease(item));
  const newestStable = stable.length
    ? stable.reduce((best, item) => (compareVersions(item, best) > 0 ? item : best), stable[0]) : null;
  const latest = typeof tags?.latest === "string" && VERSION_PATTERN.test(tags.latest) ? tags.latest : newestStable;
  const next = typeof tags?.next === "string" && VERSION_PATTERN.test(tags.next) ? tags.next : null;
  const activeIsPrerelease = typeof active === "string" && VERSION_PATTERN.test(active) && isPrerelease(active);
  let target = latest && !isPrerelease(latest) ? latest : newestStable;
  let channel = target ? (isPrerelease(target) ? "prerelease" : "stable") : null;
  if (activeIsPrerelease && next && (!target || compareVersions(next, target) > 0)) {
    target = next;
    channel = "next";
  }
  if (target && !activeIsPrerelease && isPrerelease(target)) {
    target = newestStable;
    channel = target ? "stable" : null;
  }
  return target ? { target, channel } : null;
}

async function writeDshCache(value) {
  const path = dshCachePath();
  await mkdir(dirname(path), { recursive: true });
  const temporary = path + "." + randomUUID() + ".tmp";
  try {
    await writeFile(temporary, JSON.stringify(value), { flag: "wx", mode: 0o600 });
    await rename(temporary, path);
  } finally { await unlink(temporary).catch(() => {}); }
}

async function readDshCache() {
  try {
    const path = dshCachePath();
    const file = await lstat(path);
    if (!file.isFile() || file.isSymbolicLink() || file.nlink !== 1 || file.size > 4096) return null;
    const value = JSON.parse(await readFile(path, "utf8"));
    const newest = typeof value?.newest === "string" ? value.newest : "";
    if (!VERSION_PATTERN.test(newest)) return null;
    let channel = typeof value?.channel === "string" ? value.channel : "";
    if (!["stable", "prerelease", "next"].includes(channel)) {
      // An old cache entry without a channel may have been produced by the
      // max-of-every-version logic. A prerelease there is not trusted.
      if (isPrerelease(newest)) return null;
      channel = "stable";
    }
    return { newest, checkedAt: Number(value?.checkedAt) || 0, channel };
  } catch (error) {
    return null;
  }
}

function queryPublishedDsh(active) {
  return new Promise((resolve) => {
    execFile("npm", ["view", "@deepseek-ai/dsh", "dist-tags", "versions", "--json"], { timeout: DSH_QUERY_TIMEOUT_MS, maxBuffer: 1024 * 1024 }, async (error, stdout) => {
      if (error) { resolve(null); return; }
      try {
        const parsed = JSON.parse(stdout);
        const tags = parsed && !Array.isArray(parsed) ? (parsed["dist-tags"] ?? parsed.distTags ?? {}) : {};
        const versions = Array.isArray(parsed) ? parsed : Array.isArray(parsed?.versions) ? parsed.versions : [];
        const chosen = selectDshTarget(tags, versions, active);
        if (!chosen) { resolve(null); return; }
        try {
          await writeDshCache({ checkedAt: Date.now(), newest: chosen.target, channel: chosen.channel });
        } catch (writeError) {}
        resolve(chosen);
      } catch (parseError) {
        resolve(null);
      }
    });
  });
}

// Returns { version, prefix, managed, packageDir } for the dsh install that is
// actually running. The prefix matters because npm's global prefix is often
// /usr/local (root), while this harness lives in a user-owned directory. The
// package lives at <prefix>/node_modules/@scope/pkg in the installer layout and
// at <prefix>/lib/node_modules/@scope/pkg in the npm-global layout.
function findDshPackage() {
  const candidates = [];
  try {
    if (process.argv[1]) candidates.push(realpathSync(process.argv[1]));
  } catch (error) {}
  try {
    const url = import.meta.resolve("@deepseek-ai/dsh/package.json");
    if (url) candidates.push(fileURLToPath(url));
  } catch (error) {}
  for (const candidate of candidates) {
    let directory = dirname(candidate);
    for (let depth = 0; depth < 10; depth += 1) {
      try {
        const value = JSON.parse(readFileSync(join(directory, "package.json"), "utf8"));
        if (value.name === "@deepseek-ai/dsh" && typeof value.version === "string" && VERSION_PATTERN.test(value.version)) {
          return { version: value.version, packageDir: directory };
        }
      } catch (error) {}
      const parent = dirname(directory);
      if (parent === directory) break;
      directory = parent;
    }
  }
  return null;
}

// Map a package directory to the npm prefix that owns it. Supports scoped and
// unscoped packages under both <prefix>/node_modules and
// <prefix>/lib/node_modules.
export function installPrefixFor(packageDir) {
  let directory = dirname(packageDir);
  if (basename(directory).startsWith("@")) directory = dirname(directory);
  if (basename(directory) !== "node_modules") return null;
  const parent = dirname(directory);
  return basename(parent) === "lib" ? dirname(parent) : parent;
}

export function activeDshInstall() {
  const found = findDshPackage();
  const environmentVersion = typeof process.env.DSH_VERSION === "string" && VERSION_PATTERN.test(process.env.DSH_VERSION)
    ? process.env.DSH_VERSION : "";
  return {
    version: environmentVersion || found?.version || "",
    prefix: found ? installPrefixFor(found.packageDir) : null,
    managed: found !== null,
    environmentVersion: Boolean(environmentVersion),
    packageDir: found?.packageDir || null,
  };
}

// Re-read on every call: the cache file and the installed package can change
// under a running GUI, and a memoized status would keep offering a stale target.
export async function readDshStatus() {
  const install = activeDshInstall();
  const cache = await readDshCache();
  const stale = !cache || !cache.checkedAt || Date.now() - cache.checkedAt > DSH_REFRESH_MS;
  if (stale && process.env.RDSH_DESKTOP_UPDATE_CHECK !== "0" && !dshRefreshing) {
    dshRefreshing = true;
    queryPublishedDsh(install.version).catch(() => {}).finally(() => { dshRefreshing = false; });
  }
  const newest = cache ? cache.newest : "";
  const active = install.version;
  return {
    available: Boolean(newest && active && compareVersions(newest, active) > 0),
    from: active || null,
    to: newest || null,
    at: cache?.checkedAt || null,
    checkedAt: cache?.checkedAt || null,
    channel: cache?.channel || (newest ? (isPrerelease(newest) ? "prerelease" : "stable") : null),
    command: newest ? dshInstallCommand(install, newest) : null,
    details: newest ? "https://www.npmjs.com/package/@deepseek-ai/dsh/v/" + newest : null,
    installPrefix: install.prefix,
    managed: install.managed,
  };
}

function dshInstallCommand(install, version) {
  const target = "@deepseek-ai/dsh@" + version;
  if (install.prefix) return "npm install --prefix " + install.prefix + " " + target;
  if (install.managed || install.environmentVersion) return null;
  return "npm install -g " + target;
}

function execNpm(args, timeout = RUN_TIMEOUT_MS) {
  return new Promise((resolve) => {
    execFile("npm", args, { timeout, maxBuffer: 1024 * 1024 }, (error, stdout, stderr) => {
      const tail = String(stderr || stdout || "").trim().split("\n").slice(-3).join(" ");
      resolve({ ok: !error, stdout: String(stdout || ""), stderr: String(stderr || ""), message: tail });
    });
  });
}

function installedDshVersion(root) {
  if (!root) return null;
  try {
    const value = JSON.parse(readFileSync(join(root, "node_modules", "@deepseek-ai", "dsh", "package.json"), "utf8"));
    return typeof value?.version === "string" && VERSION_PATTERN.test(value.version) ? value.version : null;
  } catch (error) {
    return null;
  }
}

async function runDshUpdate(version) {
  if (!VERSION_PATTERN.test(version)) return { ok: false, message: "invalid version" };
  const install = activeDshInstall();
  let root;
  let args;
  if (install.managed) {
    if (!install.prefix) {
      return { ok: false, message: "could not determine the running dsh install prefix; update it with your installer and restart the DSH web service" };
    }
    if (!isWritable(install.prefix)) {
      return { ok: false, message: "the install directory is not writable; run: " + dshInstallCommand(install, version) };
    }
    root = install.prefix;
    args = ["install", "--prefix", root, "@deepseek-ai/dsh@" + version];
  } else if (install.environmentVersion) {
    // The host knows its version but not where the package lives. Falling back
    // to "npm install -g" here would update a different install than the one
    // the running web service uses.
    return { ok: false, message: "could not locate the running dsh installation; update it with your installer and restart the DSH web service" };
  } else {
    const prefix = await execNpm(["root", "-g"], 30 * 1000);
    if (!prefix.ok || !prefix.stdout.trim()) return { ok: false, message: prefix.message || "could not resolve the global npm prefix" };
    root = prefix.stdout.trim();
    args = ["install", "-g", "@deepseek-ai/dsh@" + version];
  }
  const result = await execNpm(args);
  if (!result.ok) return { ok: false, message: result.message || "npm failed" };
  const installed = installedDshVersion(root);
  if (installed !== version) {
    return { ok: false, message: "npm finished but the installed dsh is " + (installed || "unknown") + "; expected " + version };
  }
  return {
    ok: true,
    restartRequired: true,
    version,
    prefix: root,
    message: "installed dsh " + version + " into " + root + "; restart the DSH web service to use it",
  };
}

function isWritable(directory) {
  try {
    accessSync(directory, constants.W_OK);
    return true;
  } catch (error) {
    return false;
  }
}

async function readState() {
  try {
    const path = join(updateDirectory(), "update-state.json");
    const file = await lstat(path);
    if (!file.isFile() || file.isSymbolicLink() || file.nlink !== 1 || file.size > 4096) return { ok: false };
    if (writableByOthers(file)) return { ok: false };
    const raw = await readFile(path, "utf8");
    const s = JSON.parse(raw);
    if (!s?.updated) return { ok: true, updated: false };
    const kind = typeof s.kind === "string" && s.kind ? s.kind : "update";
    const from = typeof s.from === "string" && s.from.length > 0 ? s.from.slice(0, 512) : null;
    if (!validTarget({ kind, to: s.to, from })) return { ok: false };
    // A record whose from and to are the same version would render "v1 to v1".
    if (from !== null && from === s.to) return { ok: true, updated: false, suppressed: "same-version" };
    const timestamp = Number(s.at);
    const at = Number.isFinite(timestamp) && timestamp > 0 && timestamp <= file.mtimeMs + 60000
      ? timestamp : Math.floor(file.mtimeMs);
    // An applied update is only a confirmation; old state must not resurrect it.
    if (Date.now() - at > APPLIED_STATE_TTL_MS) return { ok: true, updated: false, suppressed: "stale" };
    // A rustxng record is meaningless when the managed sidecar binary is gone.
    if (kind === "rustxng" && !findRdshBinary()) return { ok: true, updated: false, suppressed: "rustxng-binary-missing" };
    return { ok: true, updated: true, kind, from, to: s.to, at };
  } catch (e) {
    return e.code === "ENOENT" ? { ok: true, updated: false } : { ok: false };
  }
}

// ---- rustxng sidecar update ----------------------------------------------
// rdsh writes an applied record into update-state.json whenever its sidecar
// update check/apply succeeds. The runner below remains an authenticated,
// accounted-for "run it again" action for callers that still need it.

function findRdshBinary(env) {
  const platform = process.platform;
  const names = platform === 'win32' ? ['rdsh.exe', 'rdsh.cmd', 'rdsh.bat'] : ['rdsh', 'rdsh.exe'];
  const directories = String((env ?? process.env).PATH ?? '').split(platform === 'win32' ? ';' : ':');
  for (const directory of directories) {
    if (!directory) continue;
    for (const name of names) {
      try {
        const candidate = join(directory, name);
        const file = lstatSync(candidate);
        if (!(file.isFile() || (platform === 'win32' && file.isSymbolicLink() === false))) continue;
        if (typeof process.getuid === 'function' && file.uid !== process.getuid()) continue;
        return realpathSync(candidate);
      } catch (error) {}
    }
  }
  return null;
}

function runRustxngUpdate(binary) {
  if (!binary) {
    return Promise.resolve({ ok: false, message: 'rdsh not found in PATH; run: rdsh rustxng update' });
  }
  return new Promise((resolvePromise) => {
    execFile(binary, ['rustxng', 'update'], { timeout: RUN_TIMEOUT_MS, maxBuffer: 1024 * 1024 }, (error, stdout, stderr) => {
      const tail = String(stderr || stdout || '').trim().split('\n').slice(-4).join(' ');
      if (error) {
        resolvePromise({ ok: false, message: tail || String(error.message || 'rdsh rustxng update failed') });
        return;
      }
      resolvePromise({ ok: true, message: tail || 'rdsh finished; the next search uses the new sidecar' });
    });
  });
}
