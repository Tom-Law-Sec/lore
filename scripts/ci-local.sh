#!/usr/bin/env bash
# Lore Phase 1 local CI verification (plan §7, §9.8).
#
# Runs the IDENTICAL checks that .forgejo/workflows/ci.yml runs, so we have real
# green evidence on the dev host while the Forgejo Actions runner is still being
# set up by the owner (workflow-file-only decision, 2026-12-19).
#
#   rust job      -> steps 1-5 below (fmt, clippy x2, test, trunk build)
#   playwright job-> step 6 below (Playwright visual + PWA baselines at 390x844)
#
# Fail-fast: the first failing step prints FAIL and exits non-zero.
#
# Usage:  scripts/ci-local.sh          (from the repo root or anywhere)
#
# Notes:
#  - A `trunk serve` is usually already running on 127.0.0.1:8881 (dev server).
#    The Playwright config has reuseExistingServer:true, so step 6 REUSES it and
#    does NOT start a second server. If it is not running, Playwright starts one.
#  - `trunk build` (step 5) writes lore-web/dist/ and coexists with `trunk serve`
#    (verified: no lock conflict). It proves the production build CI uploads works.
set -uo pipefail

# Resolve the repo root (parent of this script's directory) so it works from anywhere.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$REPO_ROOT"

PASS=0
FAIL=0

# step <name> <command...> — run a command, report PASS/FAIL, abort on failure.
step() {
  local name="$1"; shift
  local rc=0
  echo ""
  echo "==================================================================="
  echo "▶ $name"
  echo "==================================================================="
  "$@" || rc=$?
  if [ "$rc" -eq 0 ]; then
    echo "✅ PASS: $name"
    PASS=$((PASS + 1))
  else
    echo "❌ FAIL: $name (exit $rc)"
    FAIL=$((FAIL + 1))
    echo ""
    echo "Aborting: $FAIL failure(s) so far. Fix this before continuing."
    exit "$rc"
  fi
}

echo "Lore Phase 1 local CI — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "Repo: $REPO_ROOT"
echo "rustc: $(rustc --version 2>/dev/null || echo 'not found') | cargo: $(cargo --version 2>/dev/null || echo 'not found') | trunk: $(trunk --version 2>/dev/null || echo 'not found')"

# --- rust job checks ---------------------------------------------------------
step "cargo fmt --all --check" \
  cargo fmt --all --check

step "cargo clippy (workspace, native) -D warnings" \
  cargo clippy --workspace -- -D warnings

step "cargo clippy (lore-web wasm32) -D warnings" \
  cargo clippy -p lore-web --target wasm32-unknown-unknown -- -D warnings

step "cargo test --workspace" \
  cargo test --workspace

step "trunk build (lore-web -> dist/)" \
  bash -c 'cd lore-web && trunk build'

# --- playwright job checks ---------------------------------------------------
# Mirrors CI: serve the built app on loopback:8881 and run the visual + PWA
# baselines. Locally we reuse the already-running `trunk serve` (reuseExistingServer:
# true); if none is running, Playwright starts one. We do NOT kill anything here.
step "Playwright visual + PWA baselines (390x844)" \
  bash -c 'cd tests/visual && npx playwright test'

echo ""
echo "==================================================================="
echo "Lore Phase 1 local CI — DONE"
echo "  passed: $PASS"
echo "  failed: $FAIL"
echo "==================================================================="
[ "$FAIL" -eq 0 ]