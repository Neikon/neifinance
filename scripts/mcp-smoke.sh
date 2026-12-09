#!/usr/bin/env bash
# Smoke test for the neifinance-mcp stdio server: raw JSON-RPC in, grep out.
# Expects the binary already built (host has no cargo):
#   ./scripts/in-dev.sh 'cargo build -p neifinance-mcp'
# Override the binary with NEIFINANCE_MCP_BIN.
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="${NEIFINANCE_MCP_BIN:-$PWD/target/debug/neifinance-mcp}"
if [ ! -x "$BIN" ]; then
  echo "FAIL: binary not found at $BIN (build it first: ./scripts/in-dev.sh 'cargo build -p neifinance-mcp')" >&2
  exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
OUT="$TMP/out.jsonl"

ADD='{"date":"2026-12-09","kind":"expense","amount":"12,50","category":"Comida"}'
BAD='{"date":"2026-12-09","kind":"expense","amount":"abc","category":"Comida"}'

NEIFINANCE_DB="$TMP/t.db" "$BIN" <<EOF >"$OUT"
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"0.1.0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"ping","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"add_transaction","arguments":$ADD}}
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

for tool in ping add_transaction list_transactions get_summary; do
  check "tools/list contains $tool" "\"$tool\""
done
check "ping replies pong" "pong"
check "first add inserted" '"inserted":true'
check "second add deduped" '"inserted":false'
check "invalid amount is a legible tool error" "invalid amount: abc"
check "list shows the stored expense" '"amount_cents":1250'
check "summary expense cents" '"expenseCents":1250'
check "summary count is 1 (dup + invalid wrote nothing)" '"count":1'

echo "SMOKE OK"
