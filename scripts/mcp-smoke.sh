#!/usr/bin/env bash
# Smoke test for the neifinance-mcp stdio server: raw JSON-RPC in, grep out.
# Expects the binary already built (host has no cargo):
#   ./scripts/in-dev.sh 'cargo build -p neifinance-mcp'
# Override the binary with NEIFINANCE_MCP_BIN, or the whole command with
# NEIFINANCE_MCP_CMD (word-split, e.g. for the Flatpak sandbox:
#   NEIFINANCE_MCP_CMD='flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance'
#   NEIFINANCE_MCP_USE_DEFAULT_DB=1   # leave NEIFINANCE_DB unset -> sandbox DB;
#                                     # otherwise a temp DB is used as before.
# NOTE: with the default (sandbox) DB the count==1 assertions require a
# fresh/empty DB; wipe ~/.var/app/<app-id>/data/neifinance before re-running.
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="${NEIFINANCE_MCP_BIN:-$PWD/target/debug/neifinance-mcp}"
MCP_CMD="${NEIFINANCE_MCP_CMD:-$BIN}"
if [ -z "${NEIFINANCE_MCP_CMD:-}" ] && [ ! -x "$BIN" ]; then
  echo "FAIL: binary not found at $BIN (build it first: ./scripts/in-dev.sh 'cargo build -p neifinance-mcp')" >&2
  exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
OUT="$TMP/out.jsonl"

ADD='{"date":"2026-12-09","kind":"expense","amount":"12,50","concept":"Comida","section":"needs"}'
BAD='{"date":"2026-12-09","kind":"expense","amount":"abc","concept":"Comida"}'

# Two sequential server processes over the SAME db file: rmcp dispatches
# requests concurrently within one session (responses can arrive out of
# order), so a single piped session cannot prove add-before-summary order.
# Phase A inserts; phase B (started only after A exits) dedupes/reads.
run_mcp() {
  # Word-splitting of $MCP_CMD is intentional (see header).
  if [ -n "${NEIFINANCE_MCP_USE_DEFAULT_DB:-}" ]; then
    # shellcheck disable=SC2086
    env -u NEIFINANCE_DB $MCP_CMD
  else
    # shellcheck disable=SC2086
    env NEIFINANCE_DB="$TMP/t.db" $MCP_CMD
  fi
}
run_mcp <<EOF >"$OUT"
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"0.1.0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"ping","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"add_transaction","arguments":$ADD}}
EOF

run_mcp <<EOF >>"$OUT"
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"0.1.0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"add_transaction","arguments":$ADD}}
{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"add_transaction","arguments":$BAD}}
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"list_transactions","arguments":{"limit":20}}}
{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"get_summary","arguments":{}}}
EOF

cat "$OUT"
# Tool results are JSON text embedded (escaped) inside the JSON-RPC envelope;
# unescape quotes so the assertions below read plainly.
CLEAN="$TMP/clean.jsonl"
sed 's/\\"/"/g' "$OUT" >"$CLEAN"

fail() { echo "FAIL: $1" >&2; exit 1; }
check() { grep -qF "$2" "$CLEAN" || fail "$1 (missing: $2)"; }

for tool in ping add_transaction update_transaction delete_transaction restore_transaction \
  list_transactions get_summary get_budget \
  upsert_budget_item delete_budget_item apply_actuals_to_plan list_equivalences \
  upsert_equivalence delete_equivalence list_unassigned \
  list_portfolio add_portfolio_item update_portfolio_item delete_portfolio_item; do
  check "tools/list contains $tool" "\"$tool\""
done
# Exactly 19 tools (a plain name-presence loop would pass with a 20th).
# Count only tool entries ("name":"<tool>"), not schema properties named
# "name" (budget-item inputs), which would inflate a plain '"name":' count.
n_tools=$(grep -F '"id":2,' "$CLEAN" | grep -o '"name":"[a-z_]*"' | wc -l)
[ "$((n_tools))" -eq 19 ] || fail "tools/list returned $n_tools tools, expected exactly 19"
# Bind pong to the id:3 response itself (tools/list text also mentions pong).
grep -F '"id":3,' "$CLEAN" | grep -qF '"text":"pong"' || fail "ping response (id 3) is not pong"
# Dedupe must return the SAME id as the first insert.
grep -F '"id":4,' "$CLEAN" | grep -qF '"inserted":true' || fail "first add (id 4) not inserted:true"
grep -F '"id":5,' "$CLEAN" | grep -qF '"inserted":false' || fail "second add (id 5) not inserted:false"
id_first=$(grep -F '"id":4,' "$CLEAN" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
id_second=$(grep -F '"id":5,' "$CLEAN" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
[ -n "$id_first" ] && [ "$id_first" = "$id_second" ] || fail "dedupe id mismatch: first='$id_first' second='$id_second'"
check "invalid amount is a legible tool error" "invalid amount: abc"
check "list shows the stored expense" '"amount_cents":1250'
check "list shows the stored section" '"section":"needs"'
check "list shows the stored concept" '"concept":"Comida"'
check "summary expense cents" '"expenseCents":1250'
check "summary count is 1 (dup + invalid wrote nothing)" '"count":1'

echo "SMOKE OK"
