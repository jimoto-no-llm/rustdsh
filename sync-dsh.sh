#!/bin/sh
# Keep the original dsh in step with upstream releases (rdsh itself needs no
# rebuild: it delegates by exec). Safe by default: verify after update,
# roll back to the previous version on any failure.
# A user-owned tree outside npm's global root (the ~/.local/opt install layout)
# is refreshed in place through the prefix that owns it, after a full backup.
# Usage: sync-dsh.sh [--check-only] [--channel rc|any]  (default channel: rc)
# Release checklist ref (Issue #7, docs only): after `cargo publish`, the new
# rdsh release binary is picked up here on the next run (step 6); use
# --check-only to preview without installing.
# rdsh self-update prefers a prebuilt release binary; source builds run only with
# RDSH_SYNC_FROM_SOURCE=1 (under nice/ionice). Regress always runs sandboxed.
# The run ends by refreshing the provider model catalogs (step 7); set
# RDSH_MODELS_SYNC=0 to skip that step, and its failure never fails the run.
# Before any of that it replaces its own installed copy with the current script
# from main (step 0); set RDSH_SYNC_SELF_UPDATE=0 to run the copy as it is.
# Release integrity: the archive must match the digest pinned in the repository
# release-digests.tsv (canonical origin), never an <asset>.sha256 from the base.
set -u
# Trusted digest registry for released archives. Keep this canonical origin
# independent of RDSH_RELEASE_BASE and of every other environment value (#303).
RELEASE_DIGESTS_URL="https://raw.githubusercontent.com/jimoto-no-llm/rustdsh/main/release-digests.tsv"
CHANNEL="rc"
CHECK_ONLY=0
for a in "$@"; do
  case "$a" in
    --check-only) CHECK_ONLY=1 ;;
    --channel=*) CHANNEL="${a#--channel=}" ;;
    -h|--help) echo "usage: sync-dsh.sh [--check-only] [--channel rc|any]"; echo "  env: RDSH_SYNC_FROM_SOURCE=1 (rebuild rdsh from source instead of release binary)"; echo "       RDSH_MUSL=1 (prefer the static musl build), RDSH_SYNC_VERSION=VER (pin release)"; echo "       DSH_PKG_ROOT=DIR (use DIR as the @deepseek-ai/dsh package root instead of discovering it), NPM_BIN=npm"; echo "       RDSH_SYNC_SELF_UPDATE=0 (keep this copy of the script), RDSH_SYNC_SCRIPT_URL=URL (self-update origin)"; exit 0 ;;
    *) echo "unknown arg: $a" >&2; exit 2 ;;
  esac
done
case "$CHANNEL" in
  rc|any) ;;
  *) echo "unsupported channel: $CHANNEL (use rc or any)" >&2; exit 2 ;;
esac
LOGDIR="${HOME}/.local/share/rdsh"
LOCK="$LOGDIR/sync.lock"
mkdir -p "$LOGDIR"
log() { printf "%s %s\n" "$(date -u +%FT%TZ)" "$*" | tee -a "$LOGDIR/sync.log"; }
if command -v flock >/dev/null 2>&1; then
  exec 9>"$LOCK" || exit 1
  flock -n 9 || { log "another sync is running; exit"; exit 0; }
fi
# install.sh leaves a copy of this script on the machine, so a fix merged on main
# would otherwise never reach it: the daily timer re-runs its own old copy. Fetch
# the current script and re-exec it once when it changed. A digest pin cannot
# apply to the script itself, so the origin is https-only, the payload must be a
# valid shell script, and any doubt keeps the running copy. A copy inside a git
# checkout is never touched (RDSH_SYNC_FROM_SOURCE=1 says the same thing).
SELF_UPDATE_URL="${RDSH_SYNC_SCRIPT_URL:-https://raw.githubusercontent.com/jimoto-no-llm/rustdsh/main/sync-dsh.sh}"
SELF_DIR="$(cd "$(dirname "$0")" 2>/dev/null && pwd)"
SELF_PATH=""
[ -n "$SELF_DIR" ] && SELF_PATH="$SELF_DIR/$(basename "$0")"
self_update() { # $1 = running script; 0 = replaced (the caller re-execs), 1 = keep it
  _target="$1"
  _dir="$(cd "$(dirname "$_target")" 2>/dev/null && pwd)" || _dir=""
  if [ -z "$_dir" ] || [ ! -w "$_dir" ]; then
    log "self-update skipped (cannot write next to $_target)"
    return 1
  fi
  if [ ! -f "$_target" ] || [ -L "$_target" ] || [ "$(head -n 1 "$_target" 2>/dev/null)" != "#!/bin/sh" ]; then
    log "self-update skipped (not this script: $_target)"
    return 1
  fi
  if [ -e "$_dir/.git" ]; then
    log "self-update skipped (git checkout)"
    return 1
  fi
  _tmp="$(mktemp "$_dir/.sync-dsh.XXXXXX" 2>/dev/null || true)"
  if [ -z "$_tmp" ]; then
    log "self-update skipped (no temporary file in $_dir)"
    return 1
  fi
  _fetched=0
  case "$SELF_UPDATE_URL" in
    https://*)
      curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL -o "$_tmp" "$SELF_UPDATE_URL" && _fetched=1 ;;
    *)
      # RDSH_SYNC_SCRIPT_URL exists for local fixtures and mirrors; a non-https
      # origin is accepted only under the same guard as a release base.
      if [ "${RDSH_TEST_INSECURE_BASE:-0}" = 1 ]; then
        log "RDSH_TEST_INSECURE_BASE=1: using non-https self-update origin: $SELF_UPDATE_URL"
        curl -fsSL -o "$_tmp" "$SELF_UPDATE_URL" && _fetched=1
      else
        log "refusing non-https self-update origin: $SELF_UPDATE_URL (RDSH_TEST_INSECURE_BASE=1 is for local tests only)"
      fi ;;
  esac
  if [ "$_fetched" != 1 ]; then
    log "self-update skipped (could not fetch $SELF_UPDATE_URL)"
    rm -f "$_tmp"
    return 1
  fi
  if [ ! -s "$_tmp" ] || [ "$(head -c 2 "$_tmp" 2>/dev/null)" != "#!" ] || ! sh -n "$_tmp" 2>/dev/null; then
    log "self-update skipped (fetched file is not a shell script)"
    rm -f "$_tmp"
    return 1
  fi
  if cmp -s "$_tmp" "$_target"; then
    log "self-update current (no change at $SELF_UPDATE_URL)"
    rm -f "$_tmp"
    return 1
  fi
  _new="$_dir/.sync-dsh.new.$$"
  if ! install -m755 "$_tmp" "$_new" 2>/dev/null || ! mv -f "$_new" "$_target" 2>/dev/null; then
    log "self-update skipped (could not replace $_target)"
    rm -f "$_tmp" "$_new"
    return 1
  fi
  rm -f "$_tmp"
  export RDSH_SYNC_SELF_UPDATED=1
  log "self-update: installed the current script from $SELF_UPDATE_URL; re-executing"
  return 0
}
if [ "${RDSH_SYNC_SELF_UPDATE:-1}" = 0 ]; then
  log "self-update skipped (RDSH_SYNC_SELF_UPDATE=0)"
elif [ "${RDSH_SYNC_SELF_UPDATED:-0}" = 1 ]; then
  log "self-update skipped (already re-executed)"
elif [ "$CHECK_ONLY" = 1 ]; then
  log "self-update skipped (--check-only)"
elif [ "${RDSH_SYNC_FROM_SOURCE:-0}" = 1 ]; then
  log "self-update skipped (RDSH_SYNC_FROM_SOURCE=1)"
elif [ -z "$SELF_PATH" ]; then
  log "self-update skipped (cannot resolve $0)"
elif ! command -v curl >/dev/null 2>&1; then
  log "self-update skipped (curl not found)"
elif self_update "$SELF_PATH"; then
  exec "$SELF_PATH" "$@"
fi
# Resolve the newest locally-installed node-v* tree (same "latest matching
# tree" rule rdsh itself uses) instead of a pinned version dir.
node_tree_bin() {
  _os="$(uname -s 2>/dev/null | tr 'A-Z' 'a-z')"
  _arch="$(uname -m 2>/dev/null)"
  case "$_arch" in
    aarch64|arm64) _arch=arm64 ;;
    x86_64) _arch=x64 ;;
  esac
  # macOS/linux dirnames follow node-vX.Y.Z-<os>-<arch>; pick the latest by
  # numeric sort (sort -V is GNU-only and absent on macOS).
  _best=""; _bestv=""
  for d in "$HOME"/.local/opt/node-v*-"$_os"-"$_arch"; do
    [ -d "$d" ] || continue
    _v="${d##*/node-v}"; _v="${_v%%-*}"
    if [ -z "$_best" ] || [ "$(printf '%s\n%s\n' "$_v" "$_bestv" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n1)" = "$_v" ]; then
      _best="$d"; _bestv="$_v"
    fi
  done
  [ -n "$_best" ] && printf '%s' "$_best/bin"
}
NODEBIN="$(node_tree_bin || true)"
if [ -n "$NODEBIN" ]; then
  export PATH="$HOME/.local/bin:$NODEBIN:$HOME/.cargo/bin:$PATH"
else
  export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
fi
write_state() {
  # A no-op is not an update event. A rebuilt binary can have different bytes
  # while reporting the same version label; that is a payload replacement, not
  # "v1 -> v1", so it is recorded without a from version and the banner renders
  # it as a plain "updated to <version>" confirmation.
  [ -n "$3" ] || return 0
  node - "$LOGDIR/update-state.json" "$1" "$2" "$3" "$(date +%s)000" <<'JSON'
const fs = require('node:fs');
const [target, kind, from, to, at] = process.argv.slice(2);
const timestamp = Number(at);
if (!Number.isSafeInteger(timestamp)) process.exit(1);
const temporary = `${target}.${process.pid}.tmp`;
const record = from === to
  ? { updated: true, kind, to, at: timestamp, replaced: true }
  : { updated: true, kind, from, to, at: timestamp };
let created = false;
let fd;
try {
  fd = fs.openSync(temporary, 'wx', 0o600);
  created = true;
  fs.writeFileSync(fd, `${JSON.stringify(record)}\n`);
  fs.closeSync(fd);
  fd = undefined;
  fs.renameSync(temporary, target);
  created = false;
} catch (error) {
  if (fd !== undefined) try { fs.closeSync(fd); } catch {}
  if (created) try { fs.unlinkSync(temporary); } catch {}
  process.stderr.write(`failed to write update state: ${error.message}\n`);
  process.exitCode = 1;
}
JSON
}
FROM_SOURCE="${RDSH_SYNC_FROM_SOURCE:-0}"
PREFIX_BIN="${PREFIX_BIN:-$HOME/.local/bin}"
lowprio_run() {
  # Run "$@" at idle I/O + lowest CPU priority when nice/ionice exist.
  if command -v ionice >/dev/null 2>&1 && command -v nice >/dev/null 2>&1; then
    ionice -c3 nice -n 19 "$@"
  elif command -v nice >/dev/null 2>&1; then
    nice -n 19 "$@"
  else
    "$@"
  fi
}
sandboxed_regress() {
  # Run regress with a throwaway HOME/DSH_HOME (issue #85 item 8).
  sb="$(mktemp -d 2>/dev/null || mktemp -d -t rdsh-sync-regress)"
  mkdir -p "$sb/home" "$sb/dsh"
  if env -i PATH="$PATH" HOME="$sb/home" DSH_HOME="$sb/dsh" BIN="$1" sh "$REPO/tests/regress.sh" >> "$LOGDIR/sync.log" 2>&1; then
    rc=0
  else
    rc=1
  fi
  rm -rf "$sb"
  return $rc
}
is_musl_host() {
  # Musl-based Linux (Alpine, ...) cannot run the glibc build at all.
  # musl ldd reports its version on stderr, so both streams are inspected.
  if [ -e /lib/ld-musl-x86_64.so.1 ] || [ -e /lib/ld-musl-aarch64.so.1 ]; then
    return 0
  fi
  if command -v ldd >/dev/null 2>&1 && ldd --version 2>&1 | grep -qi musl; then
    return 0
  fi
  return 1
}
rdsh_release_asset() {
  # Print the prebuilt asset name for this host (musl on Linux/x86_64 when
  # RDSH_MUSL=1, on musl hosts, or glibc < 2.34); fail when no binary exists.
  os="$(uname -s 2>/dev/null || echo unknown)"
  arch="$(uname -m 2>/dev/null || echo unknown)"
  case "$os/$arch" in
    Linux/x86_64)
      if [ "${RDSH_MUSL:-0}" = 1 ] || is_musl_host; then echo "rdsh-linux-x64-musl.tar.gz"; return 0; fi
      gv="$(ldd --version 2>/dev/null | head -n 1 | grep -oE "[0-9]+\.[0-9]+(\.[0-9]+)?" | tail -n 1)"
      if [ -n "$gv" ] && awk -v a="$gv" -v b="2.34" 'BEGIN { n=split(a,aa,"."); m=split(b,bb,"."); k=(n>m?n:m); for(i=1;i<=k;i++){x=(aa[i]==""?0:aa[i]); y=(bb[i]==""?0:bb[i]); if(x<y) exit 0; if(x>y) exit 1;} exit 1; }'; then
        echo "rdsh-linux-x64-musl.tar.gz"
      else
        echo "rdsh-linux-x64.tar.gz"
      fi
      ;;
    Darwin/arm64) echo "rdsh-macos-arm64.tar.gz" ;;
    Darwin/x86_64) echo "rdsh-macos-x64.tar.gz" ;;
    *) return 1 ;;
  esac
}
verify_sha256() {
  # Same check as install.sh: $2 is the pinned sha256 of $1 (case-insensitive).
  # A missing or malformed pin fails.
  file="$1"
  want="$2"
  case "$want" in
    ''|*[!0123456789abcdefABCDEF]*) log "invalid pinned SHA-256"; return 1 ;;
  esac
  if [ "${#want}" -ne 64 ]; then log "invalid pinned SHA-256 length"; return 1; fi
  if command -v sha256sum >/dev/null 2>&1; then
    out="$(sha256sum "$file")"
  elif command -v shasum >/dev/null 2>&1; then
    out="$(shasum -a 256 "$file")"
  else
    log "no sha256sum or shasum available"
    return 1
  fi
  got="${out%% *}"
  lwant="$(printf %s "$want" | tr A-F a-f)"
  lgot="$(printf %s "$got" | tr A-F a-f)"
  if [ -n "$lgot" ] && [ "$lwant" = "$lgot" ]; then
    log "checksum ok"
    return 0
  fi
  log "CHECKSUM MISMATCH"
  return 1
}
release_version() {
  case "$1" in
    v*) printf '%s' "$1" ;;
    *) printf 'v%s' "$1" ;;
  esac
}
validate_release_digest_manifest() {
  awk '
    BEGIN { FS = "[ \t]+"; bad = 0; latest_count = 0 }
    /^[ \t]*#/ || NF == 0 { next }
    function valid_version(v) { return v ~ /^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$/ }
    function valid_asset(a) {
      return a == "rdsh-linux-x64.tar.gz" || a == "rdsh-linux-x64-musl.tar.gz" ||
        a == "rdsh-macos-arm64.tar.gz" || a == "rdsh-macos-x64.tar.gz"
    }
    $1 == "latest" {
      if (NF != 2 || !valid_version($2) || $2 ~ /-/ || latest_count++) bad = 1
      latest = $2
      next
    }
    {
      if (NF != 3 || !valid_version($1) || !valid_asset($2) || length($3) != 64 || $3 ~ /[^0-9a-fA-F]/) {
        bad = 1
        next
      }
      key = $1 SUBSEP $2
      if (seen[key]++) bad = 1
      versions[$1] = 1
      if ($1 == latest) latest_assets++
    }
    END {
      if (bad || latest_count != 1 || !versions[latest] || latest_assets != 4) exit 1
    }
  ' "$1"
}
latest_release_version() {
  awk '$1 == "latest" { print $2 }' "$1"
}
expected_release_sha256() {
  awk -v wanted_version="$2" -v wanted_asset="$3" '
    $1 == wanted_version && $2 == wanted_asset { print $3; matches++ }
    END { if (matches != 1) exit 1 }
  ' "$1"
}
# `latest` in the pinned registry can lag a published release. Compare the
# stable target's numeric core with the installed version before downloading.
# Node is already required for DSH synchronization; no SemVer package is needed.
automatic_release_order() {
  node - "$PREFIX_BIN/rdsh" "$1" <<'RDSH_ORDER'
const {execFileSync} = require('node:child_process');
try {
  const [binary, target] = process.argv.slice(2);
  const installed = execFileSync(binary, ['--version'], {
    encoding: 'utf8', timeout: 2000, killSignal: 'SIGKILL', maxBuffer: 4096,
    stdio: ['ignore', 'pipe', 'ignore'],
  }).trim();
  const current = /^rdsh (0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.exec(installed);
  const next = /^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.exec(target);
  if (!current || !next) process.exit(1);
  // The registry's latest row is stable, which is at least as new as a
  // prerelease with the same core; build metadata never changes precedence.
  for (let i = 1; i <= 3; i++) {
    const a = BigInt(current[i]), b = BigInt(next[i]);
    if (a !== b) { console.log(a > b ? 'older' : 'eligible'); process.exit(0); }
  }
  console.log('eligible');
} catch { process.exit(1); }
RDSH_ORDER
}
fetch_rdsh_release() {
  # Install the prebuilt release rdsh binary to $1 after checking it against the
  # digest registry pinned to the repository, never against an
  # <asset>.sha256 fetched from the same origin as the artifact (issue #303).
  # Honors RDSH_RELEASE_BASE (tests) and RDSH_SYNC_VERSION (default: latest).
  # The registry URL above is deliberately not overridable from the environment.
  dest="$1"
  base="${RDSH_RELEASE_BASE:-https://github.com/jimoto-no-llm/rustdsh/releases}"
  case "$base" in
    https://*) ;;
    *)
      # A pinned digest still protects the payload, but a plain-http base can be
      # made to serve an older pinned release (downgrade) or nothing at all.
      if [ "${RDSH_TEST_INSECURE_BASE:-0}" != 1 ]; then
        log "refusing non-https release base: $base (RDSH_TEST_INSECURE_BASE=1 is for local tests only)"
        return 1
      fi
      log "RDSH_TEST_INSECURE_BASE=1: using non-https release base: $base"
      ;;
  esac
  ver="${RDSH_SYNC_VERSION:-latest}"
  asset="$(rdsh_release_asset)" || { log "no prebuilt rdsh binary for this host; set RDSH_SYNC_FROM_SOURCE=1 to build"; return 1; }
  tmpd="$(mktemp -d 2>/dev/null || mktemp -d -t rdsh-sync-fetch)"
  if ! curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL -o "$tmpd/release-digests.tsv" "$RELEASE_DIGESTS_URL"; then
    log "could not fetch the trusted release digest registry; refusing update"
    rm -rf "$tmpd"; return 1
  fi
  if ! validate_release_digest_manifest "$tmpd/release-digests.tsv"; then
    log "trusted release digest registry is invalid; refusing update"
    rm -rf "$tmpd"; return 1
  fi
  if [ "$ver" = "latest" ]; then version="$(latest_release_version "$tmpd/release-digests.tsv")"; else version="$(release_version "$ver")"; fi
  if ! printf '%s\n' "$version" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$'; then
    log "invalid release version: $version"; rm -rf "$tmpd"; return 1
  fi
  if ! expected="$(expected_release_sha256 "$tmpd/release-digests.tsv" "$version" "$asset")"; then
    log "no pinned checksum for release $version asset $asset; refusing update"
    rm -rf "$tmpd"; return 1
  fi
  if [ "$ver" = "latest" ] && [ -e "$PREFIX_BIN/rdsh" ]; then
    if ! order="$(automatic_release_order "$version")"; then
      log "cannot compare the installed rdsh version; refusing automatic update"
      rm -rf "$tmpd"; return 1
    fi
    if [ "$order" = "older" ]; then
      log "refusing automatic rdsh downgrade to $version; installed binary and notice state preserved"
      rm -rf "$tmpd"; return 1
    fi
  fi
  url="$base/download/$version/$asset"
  log "fetching rdsh release: $version/$asset"
  # A configured https base must not be bounced onto plain http either.
  if ! curl --proto-redir '=https' -fsSL -o "$tmpd/pkg.tgz" "$url"; then rm -rf "$tmpd"; return 1; fi
  if ! verify_sha256 "$tmpd/pkg.tgz" "$expected"; then rm -rf "$tmpd"; return 1; fi
  if ! tar -xzf "$tmpd/pkg.tgz" -C "$tmpd"; then rm -rf "$tmpd"; return 1; fi
  if [ ! -x "$tmpd/rdsh" ]; then rm -rf "$tmpd"; return 1; fi
  install -m755 "$tmpd/rdsh" "$dest"
  rc=$?
  rm -rf "$tmpd"
  return $rc
}
install_rdsh_binary() {
  # Replace $2 with $1 only after the copy beside $2 runs; $2 never goes missing.
  # The replaced binary stays at $2.prev for manual rollback.
  _staged="$(mktemp "$(dirname "$2")/.rdsh.new.XXXXXX")" || return 1
  if ! install -m755 "$1" "$_staged" || ! "$_staged" --version >/dev/null 2>&1; then
    log "new rdsh binary failed to run from $(dirname "$2")"
    rm -f "$_staged"
    return 1
  fi
  if [ -f "$2" ] && ! { rm -f "$2.prev" && cp -p "$2" "$2.prev"; }; then
    log "cannot back up $2"
    rm -f "$_staged"
    return 1
  fi
  if ! mv -f "$_staged" "$2"; then
    rm -f "$_staged"
    return 1
  fi
}
NPM=""
for cand in "${NPM_BIN:-}" "$HOME/.local/bin/npm" "$NODEBIN/npm" "$(command -v npm 2>/dev/null)"; do
  if [ -n "$cand" ] && [ -x "$cand" ]; then NPM="$cand"; break; fi
done
if [ -z "$NPM" ]; then log "npm not found; set NPM_BIN"; exit 1; fi
log "using npm: $NPM"
# The npm that owns the running dsh is not necessarily the npm first on PATH:
# rdsh is a passthrough launcher, so the tree can live under
# $HOME/.local/opt/<dir>/lib/node_modules while `npm root -g` names a different
# prefix. Try, in order: the DSH_PKG_ROOT override, npm's own global root, the
# newest $HOME/.local/opt/* tree, then the older per-user prefixes. The first
# candidate whose package.json is readable wins.
NPM_ROOT="$("$NPM" root -g 2>/dev/null || true)"
OPT_TREE=""
for d in "$HOME"/.local/opt/*/lib/node_modules/@deepseek-ai/dsh; do
  [ -f "$d/package.json" ] || continue
  # -nt needs no GNU-only sort and keeps paths with spaces intact.
  if [ -z "$OPT_TREE" ] || [ "$d" -nt "$OPT_TREE" ]; then OPT_TREE="$d"; fi
done
PKGROOT=""
for cand in "${DSH_PKG_ROOT:-}" "${NPM_ROOT:+$NPM_ROOT/@deepseek-ai/dsh}" "$OPT_TREE" \
  "$HOME/.npm-global/lib/node_modules/@deepseek-ai/dsh" "$HOME/.local/lib/node_modules/@deepseek-ai/dsh"; do
  if [ -n "$cand" ] && [ -f "$cand/package.json" ]; then PKGROOT="$cand"; break; fi
done
# `npm install -g` writes into npm's own global root, so a tree found anywhere
# else (the $HOME/.local/opt layout) cannot be updated that way; re-reading it
# after an install there would only report a false verification failure.
DSH_MANAGED=1
if [ -n "$PKGROOT" ] && { [ -z "$NPM_ROOT" ] || [ "${PKGROOT#"$NPM_ROOT"/}" = "$PKGROOT" ]; }; then
  DSH_MANAGED=0
fi
if [ -z "$PKGROOT" ]; then
  # A tree we cannot locate is a reporting gap, not a failed sync: rdsh itself
  # still updates from the release below, and a layout that keeps moving must
  # not make the daily run and its notification fail forever.
  log "dsh tree not found; DSH skipped, rdsh release update continues"
else
log "using dsh tree: $PKGROOT"
INSTALLED="$(node -p "require(process.argv[1]).version" "$PKGROOT/package.json" 2>/dev/null)"
if [ -z "$INSTALLED" ]; then log "cannot read installed version"; exit 1; fi
ALL="$("$NPM" view @deepseek-ai/dsh versions --json 2>/dev/null || true)"
if [ -z "$ALL" ]; then log "registry unreachable; try later"; exit 0; fi
# SemVer 2.0.0 precedence: stable follows its prereleases, numeric identifiers
# compare numerically, build metadata has no precedence. Use the Node runtime
# already required above, without a new package or GNU-only sort dependency.
pick() {
  node - "$INSTALLED" "$CHANNEL" "$ALL" <<'SEMVER'
const [installed, channel, versions] = process.argv.slice(2);
function parse(value) {
  const match = /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/.exec(value);
  if (!match) return null;
  const pre = match[4]?.split('.') || [];
  if (pre.some(part => /^[0-9]+$/.test(part) && part.length > 1 && part[0] === '0')) return null;
  return {value, core:match.slice(1,4).map(BigInt), pre};
}
function compare(a,b) {
  for (let i=0;i<3;i++) if (a.core[i] !== b.core[i]) return a.core[i] > b.core[i] ? 1 : -1;
  if (!a.pre.length || !b.pre.length) return a.pre.length ? -1 : b.pre.length ? 1 : 0;
  for (let i=0;i<Math.max(a.pre.length,b.pre.length);i++) {
    const x=a.pre[i], y=b.pre[i];
    if (x === undefined || y === undefined) return x === undefined ? -1 : 1;
    if (x === y) continue;
    const nx=/^[0-9]+$/.test(x), ny=/^[0-9]+$/.test(y);
    if (nx && ny) return BigInt(x) > BigInt(y) ? 1 : -1;
    if (nx !== ny) return nx ? -1 : 1;
    return x > y ? 1 : -1;
  }
  return 0;
}
const current=parse(installed);
if (!current) {console.error('Installed DSH version is not valid SemVer'); process.exit(1);}
let candidates;
try {
  const data=JSON.parse(versions);
  candidates=Array.isArray(data) ? data : typeof data === 'string' ? [data] : null;
  if (!candidates || candidates.some(value => typeof value !== 'string')) throw new Error('Expected version strings');
} catch {
  console.error('Registry DSH versions are not valid JSON version strings'); process.exit(1);
}
let latest;
for (const value of candidates) {
  const candidate=parse(value);
  if (!candidate || (channel === 'rc' && candidate.pre.length && !/^rc\.(0|[1-9][0-9]*)$/.test(candidate.pre.join('.')))) continue;
  if (!latest || compare(candidate,latest) > 0) latest=candidate;
}
if (!latest) {console.error('No valid DSH version in selected channel'); process.exit(1);}
console.log(`${latest.value}|${compare(latest,current)}`);
SEMVER
}
SELECTED="$(pick)" || { log "cannot compare DSH versions; binaries untouched"; exit 1; }
LATEST="${SELECTED%|*}"
PRECEDENCE="${SELECTED##*|}"
log "installed=$INSTALLED latest($CHANNEL)=$LATEST"
DSH_CHANGED=0
if [ "$PRECEDENCE" -le 0 ]; then
  log "dsh up to date (no newer SemVer in selected channel)"
else
  DSH_CHANGED=1
  if [ "$CHECK_ONLY" = 1 ]; then log "dsh update available: $LATEST"; fi
fi
MANAGED=0
restore_backup() { # $1 = backup dir; put the previous tree back over a failed install
  if [ -n "$1" ] && [ -d "$1" ]; then
    rm -rf "$PKGROOT"
    if mv "$1" "$PKGROOT"; then
      log "restored the previous dsh tree"
    else
      log "dsh restore failed; previous tree kept at $1 for manual recovery"
    fi
  fi
}
update_dsh_tree() { # $1 = log label; $2.. = extra npm args (e.g. --prefix=DIR);
  # MANAGED=0 updates a tree outside npm's global root, so keep a full copy for
  # a real rollback: the run continues on failure instead of leaving a
  # half-updated tree or aborting the whole sync. MANAGED=1 keeps the historical
  # abort-on-failure behavior of the npm-managed path.
  _label="$1"
  shift
  _backup=""
  if [ "$MANAGED" = 0 ]; then
    _backup="$(dirname "$PKGROOT")/.dsh-bak.$$"
    if ! cp -a "$PKGROOT" "$_backup"; then
      log "cannot back up $PKGROOT; keeping $INSTALLED; continuing with the rest of the sync"
      return 1
    fi
  fi
  log "updating $INSTALLED -> $LATEST$_label"
  if ! "$NPM" install -g "@deepseek-ai/dsh@$LATEST" "$@" >> "$LOGDIR/sync.log" 2>&1; then
    if [ "$MANAGED" = 1 ]; then
      log "npm install failed; kept $INSTALLED"; exit 1
    fi
    log "npm install failed; restoring $INSTALLED"
    restore_backup "$_backup"
    log "in-place update failed; continuing with the rest of the sync"
    return 1
  fi
  GOT="$(node -p "require(process.argv[1]).version" "$PKGROOT/package.json" 2>/dev/null)"
  ORIG_BIN="$(command -v dsh-orig 2>/dev/null || printf "%s" "$HOME/.local/bin/dsh-orig")"
  if [ "$GOT" = "$LATEST" ] && [ -x "$ORIG_BIN" ] && "$ORIG_BIN" --version >/dev/null 2>&1; then
    log "updated OK: $GOT (orig binary answers)"
    write_state "dsh" "$INSTALLED" "$GOT"
    [ -z "$_backup" ] || rm -rf "$_backup"
    return 0
  fi
  log "verify failed (got=$GOT); rolling back to $INSTALLED"
  if [ "$MANAGED" = 1 ]; then
    "$NPM" install -g "@deepseek-ai/dsh@$INSTALLED" "$@" >> "$LOGDIR/sync.log" 2>&1 || true
    log "rollback done"
    exit 1
  fi
  restore_backup "$_backup"
  log "in-place update failed; continuing with the rest of the sync"
  return 1
}
if [ "$DSH_CHANGED" = 1 ] && [ "$CHECK_ONLY" = 0 ]; then
  if [ "$DSH_MANAGED" = 1 ]; then
    MANAGED=1
    update_dsh_tree ""
  else
    # A tree outside npm's global root (install.sh's --opt layout or any other
    # <prefix>/lib/node_modules copy) is still ours to refresh in place when the
    # owning prefix is user-writable and not a git checkout. npm installs
    # globals under <prefix>/lib/node_modules, so the prefix that owns $PKGROOT
    # is four levels up; resolve both sides through pwd to see through symlinks.
    IN_PLACE_PREFIX="$(cd "$PKGROOT/../../../.." 2>/dev/null && pwd || true)"
    if [ -n "$IN_PLACE_PREFIX" ] && [ -w "$IN_PLACE_PREFIX" ] \
      && [ ! -e "$IN_PLACE_PREFIX/.git" ] \
      && [ "$(cd "$PKGROOT/../.." 2>/dev/null && pwd)" = "$(cd "$IN_PLACE_PREFIX/lib/node_modules" 2>/dev/null && pwd)" ]; then
      MANAGED=0
      update_dsh_tree " (in place: $IN_PLACE_PREFIX)" --prefix="$IN_PLACE_PREFIX"
    else
      log "dsh tree $PKGROOT is outside npm's global root (${NPM_ROOT:-unknown}) and its prefix is not a user-writable tree; DSH update skipped, tree left as is"
    fi
  fi
fi
# Closes the dsh tree update; an empty PKGROOT skipped it above.
fi
REPO="$(cd "$(dirname "$0")" && pwd)"
if [ "$CHECK_ONLY" = 0 ] && [ -x "$REPO/target/release/rdsh" ] && [ -f "$REPO/tests/regress.sh" ]; then
  if sandboxed_regress "$REPO/target/release/rdsh"; then
    log "post-update regress: ALL PASS"
  else
    log "post-update regress: FAILURES (see above); dsh itself is updated, rdsh compat needs a look"
  fi
fi
if [ "$FROM_SOURCE" = 1 ]; then
  if [ ! -d "$REPO/.git" ] || ! command -v git >/dev/null 2>&1; then
    log "rdsh repo unavailable; skipping source build"
  elif ! git -C "$REPO" fetch origin main >> "$LOGDIR/sync.log" 2>&1; then
    log "rdsh fetch failed; try later"
  else
    LOCAL="$(git -C "$REPO" rev-parse HEAD 2>/dev/null)"
    REMOTE="$(git -C "$REPO" rev-parse origin/main 2>/dev/null)"
    if [ -z "$LOCAL" ] || [ -z "$REMOTE" ]; then
      log "rdsh ref lookup failed"
    elif [ "$LOCAL" = "$REMOTE" ]; then
      log "rdsh up to date ($LOCAL)"
    elif [ "$CHECK_ONLY" = 1 ]; then
      log "rdsh update available: $REMOTE"
    elif [ -n "$(git -C "$REPO" status --porcelain 2>/dev/null)" ]; then
      log "rdsh tree dirty; skipping auto-update"
    elif ! git -C "$REPO" merge --ff-only "origin/main" >> "$LOGDIR/sync.log" 2>&1; then
      log "rdsh fast-forward failed; skipping"
    elif ! command -v cargo >/dev/null 2>&1; then
      log "cargo not found; pulled but not rebuilt"
    elif (cd "$REPO" && lowprio_run cargo build --release >> "$LOGDIR/sync.log" 2>&1) \
      && sandboxed_regress "$REPO/target/release/rdsh" \
      && install_rdsh_binary "$REPO/target/release/rdsh" "$PREFIX_BIN/rdsh"; then
      if "$PREFIX_BIN/dsh" doctor 2>&1 | grep -q "rdsh"; then
        TMP="$PREFIX_BIN/.dsh.new.$$"
        install -m755 "$PREFIX_BIN/rdsh" "$TMP" && mv -f "$TMP" "$PREFIX_BIN/dsh"
      fi
      write_state "rdsh-source" "$LOCAL" "$REMOTE"
      log "rdsh updated OK: $REMOTE (source build, regress passed, binaries refreshed)"
    else
      log "rdsh build/regress/install failed; binaries untouched"
    fi
  fi
else
  if [ "$CHECK_ONLY" = 1 ]; then
    log "rdsh update check: release channel (RDSH_SYNC_VERSION=${RDSH_SYNC_VERSION:-latest})"
  else
    NEWBIN="$(mktemp 2>/dev/null || mktemp -t rdsh-sync-new)"
    rm -f "$NEWBIN"
    if ! fetch_rdsh_release "$NEWBIN"; then
      log "rdsh release fetch failed; binaries untouched"
    elif ! "$NEWBIN" --version >/dev/null 2>&1; then
      log "rdsh release binary failed to run; binaries untouched"
    elif cmp -s "$NEWBIN" "$PREFIX_BIN/rdsh"; then
      # Checking again is not a new update; keep the original notice cadence.
      log "rdsh up to date (release binary unchanged)"
    elif [ -f "$REPO/tests/regress.sh" ] && ! sandboxed_regress "$NEWBIN"; then
      log "rdsh release regress failed; binaries untouched"
    else
      OLD_RDSH="$("$PREFIX_BIN/rdsh" --version 2>/dev/null || echo unknown)"
      NEW_RDSH="$("$NEWBIN" --version 2>/dev/null || echo unknown)"
      if ! install_rdsh_binary "$NEWBIN" "$PREFIX_BIN/rdsh"; then
        log "rdsh release install failed; binaries untouched"
      else
        if "$PREFIX_BIN/dsh" doctor 2>&1 | grep -q "rdsh"; then
          TMP="$PREFIX_BIN/.dsh.new.$$"
          install -m755 "$PREFIX_BIN/rdsh" "$TMP" && mv -f "$TMP" "$PREFIX_BIN/dsh"
        fi
        write_state "rdsh-release" "$OLD_RDSH" "$NEW_RDSH"
        log "rdsh updated OK via release binary ($NEW_RDSH; regress passed, binaries refreshed)"
      fi
    fi
    rm -f "$NEWBIN"
  fi
fi
# Model catalogs follow the same daily run: a model released after the build
# reaches the picker without editing rdsh.json by hand. `rdsh features off
# models_sync` or RDSH_MODELS_SYNC=0 for one run turns it off. Nothing here may
# write during --check-only or fail the run, so every path logs one line and
# continues.
if [ "${RDSH_MODELS_SYNC:-1}" = 0 ]; then
  log "models sync skipped (RDSH_MODELS_SYNC=0)"
elif [ ! -x "$PREFIX_BIN/rdsh" ]; then
  log "models sync skipped (no executable at $PREFIX_BIN/rdsh)"
elif [ "$CHECK_ONLY" = 1 ]; then
  log "models sync skipped (--check-only)"
elif "$PREFIX_BIN/rdsh" models sync --auto >> "$LOGDIR/sync.log" 2>&1; then
  log "models sync done"
else
  log "models sync failed; model catalogs left as is"
fi
log "done"
