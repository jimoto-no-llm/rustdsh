#!/usr/bin/env bash
# Issue #303: sync-dsh.sh must check the release archive against the pinned
# repository digest registry, not against an <asset>.sha256 served by the same
# release base, and must refuse a non-https release base outside the explicit
# RDSH_TEST_INSECURE_BASE=1 test mode.
#
# The DSH tree is discovered by candidate instead of `npm root -g` alone, a
# missing tree leaves the rdsh release update a success, and a tree npm cannot
# manage is reported instead of half-updated. The installed copy also replaces
# itself from the origin and re-execs once; those scenarios keep the step on and
# every other scenario pins the step off so it tests its own revision.
#
# SYNC_SCRIPT points the same harness at another revision of the script (used to
# show that an older revision installs the hostile archive); SCENARIOS selects a
# subset of the names below.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SYNC_SCRIPT="${SYNC_SCRIPT:-$ROOT/sync-dsh.sh}"
SCENARIOS="${SCENARIOS:-all}"
REGISTRY_URL="https://raw.githubusercontent.com/jimoto-no-llm/rustdsh/main/release-digests.tsv"
ASSETS=(rdsh-linux-x64.tar.gz rdsh-linux-x64-musl.tar.gz rdsh-macos-arm64.tar.gz rdsh-macos-x64.tar.gz)

TEST_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/sync-integrity.XXXXXX")"
HTTP_PID=""
BASE=""
stop_http() {
  if [ -n "$HTTP_PID" ]; then
    kill "$HTTP_PID" 2>/dev/null || true
    wait "$HTTP_PID" 2>/dev/null || true
    HTTP_PID=""
  fi
}
cleanup() {
  stop_http
  rm -rf "$TEST_ROOT"
}
trap cleanup EXIT INT TERM

REAL_CURL="$(command -v curl || true)"
REAL_NODE="$(command -v node || true)"
if [ -z "$REAL_CURL" ] || [ -z "$REAL_NODE" ]; then
  echo "FAIL: curl and node are required" >&2
  exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
  sum_file() { sha256sum "$1" | awk '{print $1}'; }
elif command -v shasum >/dev/null 2>&1; then
  sum_file() { shasum -a 256 "$1" | awk '{print $1}'; }
else
  echo "FAIL: sha256sum or shasum is required" >&2
  exit 1
fi

REL="$TEST_ROOT/rel"
PKG="$TEST_ROOT/pkg"
SHIM="$TEST_ROOT/shim"
REPO="$TEST_ROOT/repo"
LOGS="$TEST_ROOT/logs"
HOME_DIR="$TEST_ROOT/home"
OUT="$TEST_ROOT/out"
NPMROOT="$TEST_ROOT/npmroot"
MANIFEST="$TEST_ROOT/release-digests.tsv"
CURL_LOG="$TEST_ROOT/curl.log"
mkdir -p "$REL/latest/download" "$REL/download/v9.9.9" "$PKG/good" "$PKG/evil" "$SHIM" \
  "$REPO" "$LOGS" "$HOME_DIR/.local/bin" "$OUT" "$NPMROOT/@deepseek-ai/dsh" "$TEST_ROOT/tmp"
: >"$CURL_LOG"
# Run from a copy so the script finds no tests/ or target/ next to itself.
cp "$SYNC_SCRIPT" "$REPO/sync-dsh.sh"

failures=0
ok() { echo "ok: $1"; }
fail() { echo "FAIL: $1" >&2; failures=$((failures + 1)); }
show() { sed 's/^/    /' "$1" >&2; }

# npm/node/host shims: the update path only needs version answers, never a real
# dsh package or a real install.
printf '{"version":"1.0.0"}\n' >"$NPMROOT/@deepseek-ai/dsh/package.json"
cat >"$HOME_DIR/.local/bin/npm" <<NPM_EOF
#!/bin/sh
case "\$1" in
  root) echo "\${RDSH_TEST_NPM_ROOT:-$NPMROOT}" ;;
  view) echo '["1.0.0"]' ;;
  install)
    # Emulate a global install into --prefix (the in-place update path) or the
    # fixture npm root, so an out-of-root DSH tree can be updated in place.
    _prefix=""
    for _a in "\$@"; do
      case "\$_a" in --prefix=*) _prefix="\${_a#--prefix=}" ;; esac
    done
    _dest="\${_prefix:-\${RDSH_TEST_NPM_ROOT:-$NPMROOT}}/lib/node_modules/@deepseek-ai/dsh"
    mkdir -p "\$_dest"
    printf '{"version":"1.0.0"}\\n' >"\$_dest/package.json"
    ;;
  *) exit 1 ;;
esac
NPM_EOF
cat >"$HOME_DIR/.local/bin/node" <<NODE_EOF
#!/bin/sh
exec "$REAL_NODE" "\$@"
NODE_EOF
chmod +x "$HOME_DIR/.local/bin/npm" "$HOME_DIR/.local/bin/node"
# The in-place update verifies through dsh-orig, as the installed copy does.
cat >"$HOME_DIR/.local/bin/dsh-orig" <<ORIG_EOF
#!/bin/sh
echo "1.0.0"
ORIG_EOF
chmod +x "$HOME_DIR/.local/bin/dsh-orig"

# Fixture curl: the canonical registry URL is served from a local manifest, so
# this test needs no network and proves the updater never asks the release base
# for a checksum. RDSH_TEST_REGISTRY=off makes the registry unreachable.
cat >"$SHIM/curl" <<CURL_EOF
#!/bin/sh
printf '%s\n' "\$*" >>"$CURL_LOG"
out=""
prev=""
url=""
for arg in "\$@"; do
  [ "\$prev" = "-o" ] && out="\$arg"
  prev="\$arg"
  url="\$arg"
done
if [ -n "\$out" ] && [ "\$url" = "$REGISTRY_URL" ]; then
  [ "\${RDSH_TEST_REGISTRY:-fixture}" != off ] || exit 22
  cp "$MANIFEST" "\$out"
  exit 0
fi
exec "$REAL_CURL" "\$@"
CURL_EOF
chmod +x "$SHIM/curl"

make_archive() { tar -czf "$2" -C "$1" rdsh; }

# Same bytes at both URL shapes: latest/download/<asset> (old revision) and
# download/<version>/<asset> (pinned revision), each with a matching sidecar so
# a sidecar-trusting revision would accept them.
stage_release() {
  for dir in "$REL/latest/download" "$REL/download/v9.9.9"; do
    for asset in "${ASSETS[@]}"; do
      cp "$1" "$dir/$asset"
      printf '%s  %s\n' "$(sum_file "$1")" "$asset" >"$dir/$asset.sha256"
    done
  done
}

write_manifest() { # $1 = sha256 for every asset, $2 = latest version
  version="${2:-v9.9.9}"
  {
    printf '# local fixture\nlatest %s\n' "$version"
    for asset in "${ASSETS[@]}"; do printf '%s %s %s\n' "$version" "$asset" "$1"; done
  } >"$MANIFEST"
}

make_stub() { # $1 = dir, $2 = marker
  mkdir -p "$1"
  cat >"$1/rdsh" <<STUB_EOF
#!/bin/sh
case "\${1:-}" in
  --version) echo "rdsh stub $2" ;;
  *) echo "rdsh stub $2" ;;
esac
STUB_EOF
  chmod +x "$1/rdsh"
}

reset_prefix() { rm -rf "$OUT/bin"; mkdir -p "$OUT/bin"; }

# Self-update fixture: an installed copy one revision behind the origin it should
# fetch. The step stays enabled, and both origins are file://, so it runs offline.
SELF_REPO="$TEST_ROOT/selfrepo"
SELF_ORIGIN="$TEST_ROOT/self-origin.sh"
write_older_copy() {
  mkdir -p "$SELF_REPO"
  { head -n 1 "$REPO/sync-dsh.sh"; printf '# an installed copy, one revision behind\n'; tail -n +2 "$REPO/sync-dsh.sh"; } \
    >"$SELF_REPO/sync-dsh.sh"
  chmod +x "$SELF_REPO/sync-dsh.sh"
  cp "$SELF_REPO/sync-dsh.sh" "$TEST_ROOT/self-before.sh"
}
self_sync() { # $1 = log, $2 = 0|1 self-update, rest = script args
  log_file="$1"; mode="$2"; shift 2
  : >"$CURL_LOG"
  SYNC_RC=0
  if ! env -u RDSH_SYNC_FROM_SOURCE -u RDSH_MUSL \
    HOME="$HOME_DIR" NPM_BIN="$HOME_DIR/.local/bin/npm" PREFIX_BIN="$OUT/bin" \
    TMPDIR="$TEST_ROOT/tmp" RDSH_RELEASE_BASE="$BASE" RDSH_TEST_INSECURE_BASE=1 \
    RDSH_SYNC_SELF_UPDATE="$mode" RDSH_SYNC_SCRIPT_URL="file://$SELF_ORIGIN" \
    PATH="$SHIM:$PATH" sh "$SELF_REPO/sync-dsh.sh" "$@" >"$log_file" 2>&1; then
    SYNC_RC=1
    echo "note: self-update fixture exited non-zero for $log_file" >&2
  fi
}

run_sync() { # $1 = log, $2 = registry mode, $3 = RDSH_TEST_INSECURE_BASE, $4 = RDSH_SYNC_VERSION, rest = extra VAR=VALUE
  log_file="$1"; registry="$2"; insecure="$3"; version="${4:-}"
  if [ "$#" -gt 4 ]; then shift 4; else shift "$#"; fi
  : >"$CURL_LOG"
  SYNC_RC=0
  # Every scenario here pins one revision of the script (SYNC_SCRIPT); it must
  # not replace itself from the origin mid-scenario. scenario_self_update runs
  # its own copy with the step enabled.
  if ! env -u RDSH_SYNC_FROM_SOURCE -u RDSH_MUSL \
    RDSH_SYNC_SELF_UPDATE=0 \
    HOME="$HOME_DIR" NPM_BIN="$HOME_DIR/.local/bin/npm" PREFIX_BIN="$OUT/bin" \
    TMPDIR="$TEST_ROOT/tmp" RDSH_RELEASE_BASE="$BASE" RDSH_TEST_INSECURE_BASE="$insecure" \
    RDSH_TEST_REGISTRY="$registry" RDSH_SYNC_VERSION="${version:-latest}" \
    "$@" \
    PATH="$SHIM:$PATH" sh "$REPO/sync-dsh.sh" >"$log_file" 2>&1; then
    SYNC_RC=1
    echo "note: sync-dsh.sh exited non-zero for $log_file" >&2
  fi
}

start_http() { # $1 = directory to serve, $2 = plain|redirect; sets HTTP_PORT
  stop_http
  rm -f "$TEST_ROOT/port"
  python3 - "$1" "$TEST_ROOT/port" "${2:-plain}" >"$TEST_ROOT/http.log" 2>&1 <<'PY' &
import http.server, os, socketserver, sys
os.chdir(sys.argv[1])
mode = sys.argv[3]
class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        # Bounce the version-pinned path onto the latest/ path, which serves the
        # same bytes, so a followed redirect still installs.
        if mode == "redirect" and self.path.startswith("/download/"):
            self.send_response(302)
            self.send_header("Location", "/latest/download/" + self.path.rsplit("/", 1)[-1])
            self.end_headers()
            return
        super().do_GET()
class Server(socketserver.TCPServer):
    allow_reuse_address = True
with Server(("127.0.0.1", 0), Handler) as server:
    with open(sys.argv[2], "w") as port_file:
        port_file.write(str(server.server_address[1]))
    server.serve_forever()
PY
  HTTP_PID=$!
  i=0
  while [ ! -s "$TEST_ROOT/port" ]; do
    i=$((i + 1))
    if [ "$i" -ge 50 ] || ! kill -0 "$HTTP_PID" 2>/dev/null; then
      fail "http fixture did not start"
      return 1
    fi
    sleep 0.1
  done
  HTTP_PORT="$(cat "$TEST_ROOT/port")"
}

# A same-origin archive plus its own sidecar cannot authorize an update; only
# the repository pin can, and it still pins the genuine archive here.
scenario_hostile() {
  make_stub "$PKG/good" good
  make_stub "$PKG/evil" evil
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  make_archive "$PKG/evil" "$TEST_ROOT/evil.tar.gz"
  stage_release "$TEST_ROOT/evil.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/hostile.log" fixture 1
  if [ -e "$OUT/bin/rdsh" ]; then
    show "$LOGS/hostile.log"
    fail "hostile same-origin archive was installed"
    return 0
  fi
  if ! grep -q "CHECKSUM MISMATCH" "$LOGS/hostile.log"; then
    show "$LOGS/hostile.log"
    fail "hostile same-origin archive was not reported as a checksum mismatch"
    return 0
  fi
  ok "hostile same-origin archive with a self-computed sidecar is refused"
}

# Control for scenario_hostile: the pinned archive alone installs.
scenario_pinned() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/pinned.log" fixture 1
  if [ ! -x "$OUT/bin/rdsh" ] || ! cmp -s "$OUT/bin/rdsh" "$PKG/good/rdsh"; then
    show "$LOGS/pinned.log"
    fail "pinned release archive was not installed"
    return 0
  fi
  if ! grep -q "checksum ok" "$LOGS/pinned.log" || ! grep -q "rdsh updated OK via release binary" "$LOGS/pinned.log"; then
    show "$LOGS/pinned.log"
    fail "pinned release archive installed without the expected log"
    return 0
  fi
  ok "pinned release archive installs (control)"
}

# Plain http is refused before anything is fetched; the same base works in the
# explicit test mode, which proves the scheme is the only reason for refusal.
scenario_http() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  start_http "$REL" || return 0
  BASE="http://127.0.0.1:$HTTP_PORT"
  reset_prefix
  run_sync "$LOGS/http.log" fixture 0
  if [ -e "$OUT/bin/rdsh" ]; then
    show "$LOGS/http.log"
    fail "plain http release base was accepted outside test mode"
    return 0
  fi
  if ! grep -q "refusing non-https release base" "$LOGS/http.log"; then
    show "$LOGS/http.log"
    fail "plain http release base was not refused by name"
    return 0
  fi
  if [ -s "$CURL_LOG" ]; then
    show "$CURL_LOG"
    fail "plain http release base was refused after a fetch"
    return 0
  fi
  ok "plain http release base is refused before any fetch"
  reset_prefix
  run_sync "$LOGS/http-test.log" fixture 1
  if [ ! -x "$OUT/bin/rdsh" ] || ! grep -q "rdsh updated OK via release binary" "$LOGS/http-test.log"; then
    show "$LOGS/http-test.log"
    fail "RDSH_TEST_INSECURE_BASE=1 control did not install from the same base"
    return 0
  fi
  ok "RDSH_TEST_INSECURE_BASE=1 control installs from the same base"
}

# The configured scheme is not the only way a fetch lands on plain http: a
# redirect target must stay https too.
scenario_redirect() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  start_http "$REL" redirect || return 0
  BASE="http://127.0.0.1:$HTTP_PORT"
  if ! "$REAL_CURL" -fsSL -o /dev/null "$BASE/latest/download/rdsh-linux-x64.tar.gz"; then
    fail "redirect fixture target is not reachable"
    return 0
  fi
  reset_prefix
  run_sync "$LOGS/redirect.log" fixture 1
  if [ -e "$OUT/bin/rdsh" ]; then
    show "$LOGS/redirect.log"
    fail "update followed a redirect onto a non-https URL"
    return 0
  fi
  if ! grep -q "rdsh release fetch failed" "$LOGS/redirect.log"; then
    show "$LOGS/redirect.log"
    fail "refused redirect was not reported as a failed fetch"
    return 0
  fi
  ok "a release fetch redirected onto plain http is not followed"
}

scenario_registry_unreachable() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/registry-off.log" off 1
  if [ -e "$OUT/bin/rdsh" ] || ! grep -q "could not fetch the trusted release digest registry" "$LOGS/registry-off.log"; then
    show "$LOGS/registry-off.log"
    fail "unreachable digest registry did not refuse the update"
    return 0
  fi
  ok "unreachable digest registry refuses the update"
}

scenario_registry_invalid() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  printf 'v9.9.9 rdsh-linux-x64.tar.gz not-a-digest\n' >"$MANIFEST"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/registry-bad.log" fixture 1
  if [ -e "$OUT/bin/rdsh" ] || ! grep -q "trusted release digest registry is invalid" "$LOGS/registry-bad.log"; then
    show "$LOGS/registry-bad.log"
    fail "invalid digest registry did not refuse the update"
    return 0
  fi
  ok "invalid digest registry refuses the update"
}

scenario_unpinned() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/unpinned.log" fixture 1 v9.9.8
  if [ -e "$OUT/bin/rdsh" ] || ! grep -q "no pinned checksum for release v9.9.8" "$LOGS/unpinned.log"; then
    show "$LOGS/unpinned.log"
    fail "release without a registry row did not refuse the update"
    return 0
  fi
  ok "release without a registry row refuses the update"
}

# The trusted origin must stay a literal constant, and the archive URL must name
# the pinned version instead of the redirecting latest/download path.
scenario_downgrade() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  BASE="file://$REL"
  for installed in 10.0.0 9.10.0-rc.1 9.9.10 9.9.9 9.9.9-rc.1 9.9.9+fixture 9.9.8 unknown; do
    reset_prefix
    printf '#!/bin/sh\necho "rdsh %s"\n' "$installed" > "$OUT/bin/rdsh"
    chmod +x "$OUT/bin/rdsh"
    cp "$OUT/bin/rdsh" "$TEST_ROOT/before-rdsh"
    mkdir -p "$HOME_DIR/.local/share/rdsh"
    printf '{"fixture_notice":true}\n' > "$HOME_DIR/.local/share/rdsh/update-state.json"
    run_sync "$LOGS/downgrade-$installed.log" fixture 1
    case "$installed" in
      10.0.0|9.10.0-rc.1|9.9.10|unknown)
        if ! cmp -s "$OUT/bin/rdsh" "$TEST_ROOT/before-rdsh" || grep -q '/download/' "$CURL_LOG" \
          || ! grep -qx '{"fixture_notice":true}' "$HOME_DIR/.local/share/rdsh/update-state.json"; then
          fail "automatic sync replaced or fetched over $installed"
        else
          ok "automatic sync preserves $installed before archive download"
        fi ;;
      *)
        if cmp -s "$OUT/bin/rdsh" "$PKG/good/rdsh"; then
          ok "automatic sync allows stable target over $installed"
        else
          show "$LOGS/downgrade-$installed.log"
          fail "automatic sync incorrectly refused $installed"
        fi ;;
    esac
  done
  reset_prefix
  printf '#!/bin/sh\necho "rdsh 10.0.0"\n' > "$OUT/bin/rdsh"
  chmod +x "$OUT/bin/rdsh"
  run_sync "$LOGS/downgrade-explicit.log" fixture 1 v9.9.9
  if cmp -s "$OUT/bin/rdsh" "$PKG/good/rdsh"; then
    ok "an explicitly pinned older release remains an intentional rollback"
  else
    fail "explicit release pin could not roll back"
  fi
}

# The DSH tree is not always the one `npm root -g` names: rdsh runs a tree
# from $HOME/.local/opt. Discovery must find it there (newest tree first) and
# still update rdsh from the release.
reset_dsh_trees() { rm -rf "$HOME_DIR/.local/opt" "$HOME_DIR/.npm-global" "$HOME_DIR/.local/lib"; }

scenario_tree_opt() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  mkdir -p "$TEST_ROOT/npmroot-empty"
  reset_dsh_trees
  old_tree="$HOME_DIR/.local/opt/dsh-old/lib/node_modules/@deepseek-ai/dsh"
  new_tree="$HOME_DIR/.local/opt/dsh-new/lib/node_modules/@deepseek-ai/dsh"
  mkdir -p "$old_tree" "$new_tree"
  printf '{"version":"1.0.0"}\n' >"$old_tree/package.json"
  printf '{"version":"2.0.0"}\n' >"$new_tree/package.json"
  touch -t 202001010000 "$old_tree"
  touch -t 203001010000 "$new_tree"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/tree-opt.log" fixture 1 "" RDSH_TEST_NPM_ROOT="$TEST_ROOT/npmroot-empty"
  reset_dsh_trees
  if [ "$SYNC_RC" -ne 0 ]; then
    show "$LOGS/tree-opt.log"
    fail "a DSH tree under ~/.local/opt failed the sync"
    return 0
  fi
  if ! grep -qF "using dsh tree: $new_tree" "$LOGS/tree-opt.log" || ! grep -q "installed=2.0.0" "$LOGS/tree-opt.log"; then
    show "$LOGS/tree-opt.log"
    fail "DSH tree discovery did not take the newest ~/.local/opt tree"
    return 0
  fi
  if ! grep -q "rdsh updated OK via release binary" "$LOGS/tree-opt.log"; then
    show "$LOGS/tree-opt.log"
    fail "DSH tree discovery stopped the rdsh release update"
    return 0
  fi
  ok "the newest ~/.local/opt DSH tree is discovered without npm root -g"
}

# DSH_PKG_ROOT is the explicit override and wins over the other candidates.
scenario_tree_override() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_dsh_trees
  override="$TEST_ROOT/dsh-override"
  mkdir -p "$override"
  printf '{"version":"3.0.0"}\n' >"$override/package.json"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/tree-override.log" fixture 1 "" DSH_PKG_ROOT="$override"
  if [ "$SYNC_RC" -ne 0 ] || ! grep -qF "using dsh tree: $override" "$LOGS/tree-override.log" \
    || ! grep -q "installed=3.0.0" "$LOGS/tree-override.log"; then
    show "$LOGS/tree-override.log"
    fail "DSH_PKG_ROOT did not select the override tree"
    return 0
  fi
  ok "DSH_PKG_ROOT selects the tree to inspect"
}

# A tree outside npm's global root cannot be updated by `npm install -g`; the
# sync must say so instead of installing somewhere else and failing the verify.
# A user-owned tree outside npm's global root (install.sh's --opt layout) is
# refreshed in place through its own prefix with the previous tree kept for
# rollback, and the rdsh release update still runs afterwards.
scenario_tree_unmanaged() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  mkdir -p "$TEST_ROOT/npmroot-empty"
  reset_dsh_trees
  tree="$HOME_DIR/.local/opt/dsh-manual/lib/node_modules/@deepseek-ai/dsh"
  mkdir -p "$tree"
  printf '{"version":"0.5.0"}\n' >"$tree/package.json"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/tree-unmanaged.log" fixture 1 "" RDSH_TEST_NPM_ROOT="$TEST_ROOT/npmroot-empty"
  reset_dsh_trees
  if [ "$SYNC_RC" -ne 0 ]; then
    show "$LOGS/tree-unmanaged.log"
    fail "an npm-unmanaged DSH tree failed the whole sync"
    return 0
  fi
  if ! grep -q "in place:" "$LOGS/tree-unmanaged.log" \
    || ! grep -q "updated OK: 1.0.0" "$LOGS/tree-unmanaged.log" \
    || grep -q "in-place update failed" "$LOGS/tree-unmanaged.log"; then
    show "$LOGS/tree-unmanaged.log"
    fail "an npm-unmanaged DSH tree was not updated in place"
    return 0
  fi
  if [ ! -x "$OUT/bin/rdsh" ] || ! grep -q "rdsh updated OK via release binary" "$LOGS/tree-unmanaged.log"; then
    show "$LOGS/tree-unmanaged.log"
    fail "an npm-unmanaged DSH tree stopped the rdsh release update"
    return 0
  fi
  ok "an npm-unmanaged DSH tree is refreshed in place through its prefix"
}

# A tree whose owning prefix is not a standard <prefix>/lib/node_modules layout
# cannot be updated in place; the sync reports it, leaves the tree untouched,
# and still updates the rdsh release.
scenario_tree_unmanaged_preserved() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_dsh_trees
  tree="$TEST_ROOT/dsh-flat/node_modules/@deepseek-ai/dsh"
  mkdir -p "$tree"
  printf '{"version":"0.5.0"}\n' >"$tree/package.json"
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/tree-preserved.log" fixture 1 "" DSH_PKG_ROOT="$tree"
  if [ "$SYNC_RC" -ne 0 ]; then
    show "$LOGS/tree-preserved.log"
    fail "a non-prefix DSH tree failed the whole sync"
    return 0
  fi
  if ! grep -qF "outside npm's global root" "$LOGS/tree-preserved.log" \
    || ! grep -qF '{"version":"0.5.0"}' "$tree/package.json"; then
    show "$LOGS/tree-preserved.log"
    fail "a non-prefix DSH tree was touched"
    return 0
  fi
  if ! grep -q "rdsh updated OK via release binary" "$LOGS/tree-preserved.log"; then
    show "$LOGS/tree-preserved.log"
    fail "a non-prefix DSH tree stopped the rdsh release update"
    return 0
  fi
  ok "a non-prefix DSH tree is reported and left alone"
}

# No DSH tree anywhere: the release update is still the run's success, and the
# script says what it skipped instead of failing (the reported banner failure).
scenario_tree_missing() {
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  mkdir -p "$TEST_ROOT/npmroot-empty"
  reset_dsh_trees
  reset_prefix
  BASE="file://$REL"
  run_sync "$LOGS/tree-missing.log" fixture 1 "" RDSH_TEST_NPM_ROOT="$TEST_ROOT/npmroot-empty"
  if [ "$SYNC_RC" -ne 0 ]; then
    show "$LOGS/tree-missing.log"
    fail "a missing DSH tree failed the sync"
    return 0
  fi
  if ! grep -q "dsh tree not found" "$LOGS/tree-missing.log" || ! grep -q "DSH skipped" "$LOGS/tree-missing.log"; then
    show "$LOGS/tree-missing.log"
    fail "a missing DSH tree was not reported as skipped"
    return 0
  fi
  if grep -q "dsh package not found" "$LOGS/tree-missing.log"; then
    show "$LOGS/tree-missing.log"
    fail "a missing DSH tree still reported the old hard failure"
    return 0
  fi
  if [ ! -x "$OUT/bin/rdsh" ] || ! cmp -s "$OUT/bin/rdsh" "$PKG/good/rdsh" \
    || ! grep -q "rdsh updated OK via release binary" "$LOGS/tree-missing.log"; then
    show "$LOGS/tree-missing.log"
    fail "a missing DSH tree blocked the rdsh release update"
    return 0
  fi
  ok "a missing DSH tree skips DSH and still installs the release"
}

# An installed copy keeps itself current: the origin replaces it, and the new
# copy runs to completion after exactly one re-exec. Both other outcomes leave
# the copy untouched: RDSH_SYNC_SELF_UPDATE=0 and --check-only.
scenario_self_update() {
  if ! grep -q '^SELF_UPDATE_URL=' "$REPO/sync-dsh.sh"; then
    ok "self-update fixture: this revision (SYNC_SCRIPT) has no self-update step, scenario skipped"
    return 0
  fi
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  BASE="file://$REL"
  mkdir -p "$SELF_REPO"
  cp "$REPO/sync-dsh.sh" "$SELF_ORIGIN"
  write_older_copy
  self_sync "$LOGS/self-on.log" 1
  if [ "$SYNC_RC" -ne 0 ]; then
    show "$LOGS/self-on.log"
    fail "the self-update run failed"
    return 0
  fi
  if ! cmp -s "$SELF_REPO/sync-dsh.sh" "$SELF_ORIGIN"; then
    show "$LOGS/self-on.log"
    fail "the outdated copy was not replaced by the origin"
    return 0
  fi
  if [ "$(grep -c 'self-update: installed the current script' "$LOGS/self-on.log")" != 1 ] \
    || [ "$(grep -c "file://$SELF_ORIGIN" "$CURL_LOG")" != 1 ]; then
    show "$LOGS/self-on.log"
    fail "the updated script did not fetch and re-exec exactly once"
    return 0
  fi
  if ! grep -q "using npm:" "$LOGS/self-on.log" \
    || ! tail -n 1 "$LOGS/self-on.log" | grep -q " done$"; then
    show "$LOGS/self-on.log"
    fail "the re-executed script did not finish the ordinary run"
    return 0
  fi
  ok "an outdated copy is replaced and re-executed once"

  write_older_copy
  self_sync "$LOGS/self-off.log" 0
  if [ "$SYNC_RC" -ne 0 ] || ! cmp -s "$SELF_REPO/sync-dsh.sh" "$TEST_ROOT/self-before.sh" \
    || ! grep -q "self-update skipped (RDSH_SYNC_SELF_UPDATE=0)" "$LOGS/self-off.log"; then
    show "$LOGS/self-off.log"
    fail "RDSH_SYNC_SELF_UPDATE=0 did not keep the installed copy"
    return 0
  fi
  ok "RDSH_SYNC_SELF_UPDATE=0 keeps the installed copy"

  write_older_copy
  self_sync "$LOGS/self-check.log" 1 --check-only
  if [ "$SYNC_RC" -ne 0 ] || ! cmp -s "$SELF_REPO/sync-dsh.sh" "$TEST_ROOT/self-before.sh" \
    || ! grep -q "self-update skipped (--check-only)" "$LOGS/self-check.log" \
    || [ -s "$CURL_LOG" ]; then
    show "$LOGS/self-check.log"
    fail "--check-only replaced the copy or fetched the origin"
    return 0
  fi
  ok "--check-only leaves the copy as it is"
}

# musl ldd answers on stderr with a non-zero status; the updater must still
# pick the static archive instead of the glibc one.
scenario_musl_host() {
  if [ "$(uname -s)/$(uname -m)" != "Linux/x86_64" ]; then
    ok "musl detection is Linux/x86_64 only, scenario skipped"
    return 0
  fi
  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  reset_prefix
  BASE="file://$REL"
  printf '#!/bin/sh\necho "musl libc (x86_64)" >&2\nexit 1\n' >"$SHIM/ldd"
  chmod +x "$SHIM/ldd"
  run_sync "$LOGS/musl-host.log" fixture 1
  rm -f "$SHIM/ldd"
  if ! grep -q '/download/v9\.9\.9/rdsh-linux-x64-musl\.tar\.gz' "$CURL_LOG" \
    || [ ! -x "$OUT/bin/rdsh" ]; then
    show "$LOGS/musl-host.log"
    fail "a musl host did not install the musl archive"
    return 0
  fi
  ok "a musl host picks the musl archive"
}

# The staged copy beside the installed binary must run before it replaces it.
# The stub fails only under its staging name, as a noexec or broken copy would.
scenario_atomic_swap() {
  mkdir -p "$PKG/staged-fail"
  cat >"$PKG/staged-fail/rdsh" <<'STUB_EOF'
#!/bin/sh
case "$0" in */.rdsh.new.*) exit 1 ;; esac
echo "rdsh stub staged-fail"
STUB_EOF
  chmod +x "$PKG/staged-fail/rdsh"
  make_archive "$PKG/staged-fail" "$TEST_ROOT/staged-fail.tar.gz"
  stage_release "$TEST_ROOT/staged-fail.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/staged-fail.tar.gz")"
  reset_prefix
  printf '#!/bin/sh\necho "rdsh 9.0.0"\n' >"$OUT/bin/rdsh"
  chmod +x "$OUT/bin/rdsh"
  cp "$OUT/bin/rdsh" "$TEST_ROOT/before-rdsh"
  rm -f "$HOME_DIR/.local/share/rdsh/update-state.json"
  BASE="file://$REL"
  run_sync "$LOGS/swap-fail.log" fixture 1
  if ! cmp -s "$OUT/bin/rdsh" "$TEST_ROOT/before-rdsh" \
    || ! grep -q "rdsh release install failed; binaries untouched" "$LOGS/swap-fail.log" \
    || [ -e "$HOME_DIR/.local/share/rdsh/update-state.json" ] \
    || [ -n "$(find "$OUT/bin" -name '.rdsh.new.*')" ]; then
    show "$LOGS/swap-fail.log"
    fail "a staged binary that cannot run still changed the install"
    return 0
  fi
  ok "a staged binary that cannot run leaves the installed one in place"

  make_stub "$PKG/good" good
  make_archive "$PKG/good" "$TEST_ROOT/good.tar.gz"
  stage_release "$TEST_ROOT/good.tar.gz"
  write_manifest "$(sum_file "$TEST_ROOT/good.tar.gz")"
  run_sync "$LOGS/swap-ok.log" fixture 1
  if ! cmp -s "$OUT/bin/rdsh" "$PKG/good/rdsh" \
    || ! cmp -s "$OUT/bin/rdsh.prev" "$TEST_ROOT/before-rdsh" \
    || [ -n "$(find "$OUT/bin" -name '.rdsh.new.*')" ]; then
    show "$LOGS/swap-ok.log"
    fail "a successful swap did not keep the previous binary"
    return 0
  fi
  ok "a successful swap keeps the previous binary as rdsh.prev"
}

scenario_static() {
  if ! grep -q "^RELEASE_DIGESTS_URL=\"$REGISTRY_URL\"\$" "$REPO/sync-dsh.sh"; then
    fail "digest registry URL is not the canonical literal"
    return 0
  fi
  if grep -q "RELEASE_DIGESTS_URL:-" "$REPO/sync-dsh.sh"; then
    fail "digest registry URL is environment-overridable"
    return 0
  fi
  if grep -q "latest/download" "$REPO/sync-dsh.sh"; then
    fail "release URL still uses the redirecting latest/download path"
    return 0
  fi
  if grep -q '^SELF_UPDATE_URL=' "$REPO/sync-dsh.sh" \
    && ! grep -q '^SELF_UPDATE_URL="${RDSH_SYNC_SCRIPT_URL:-https://raw.githubusercontent.com/jimoto-no-llm/rustdsh/main/sync-dsh.sh}"$' "$REPO/sync-dsh.sh"; then
    fail "self-update origin is not the canonical literal"
    return 0
  fi
  ok "digest registry origin is a fixed literal and archives are version-pinned"
}

for name in hostile pinned http redirect registry_unreachable registry_invalid unpinned downgrade tree_opt tree_override tree_unmanaged tree_unmanaged_preserved tree_missing self_update musl_host atomic_swap static; do
  case "$SCENARIOS" in
    all | *"$name"*) "scenario_$name" ;;
  esac
done

if [ "$failures" -ne 0 ]; then
  echo "sync-release-integrity: $failures failure(s)" >&2
  exit 1
fi
echo "sync-release-integrity: ALL PASS"
