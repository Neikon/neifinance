#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec podman run --rm --userns=keep-id -e CARGO_HOME=/work/.cargo-home \
  -v "$PWD:/work" -w /work neifinance-dev bash -c "$*"
