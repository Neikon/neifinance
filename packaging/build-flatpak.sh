#!/usr/bin/env bash
# Manual Flatpak assembly with the host flatpak CLI only (no flatpak-builder).
# Prereq: release binaries built in the devcontainer:
#   ./scripts/in-dev.sh 'cargo build --release'
# Output: ./neifinance.flatpak (gitignored), installable with
#   flatpak install --user ./neifinance.flatpak
# Blank window in the sandbox? Re-run with FLATPAK_WEBKIT_FIX=1 to add
# --env=WEBKIT_DISABLE_DMABUF_RENDERER=1 to build-finish.
set -euo pipefail
cd "$(dirname "$0")/.."

APP_ID=io.github.Neikon.NeiFinance
for bin in target/release/neifinance target/release/neifinance-mcp; do
  [ -x "$bin" ] || { echo "FAIL: $bin missing (run ./scripts/in-dev.sh 'cargo build --release' first)" >&2; exit 1; }
done

rm -rf build-app repo neifinance.flatpak
# build-init arg order is SDK then RUNTIME (see `flatpak build-init --help`),
# the reverse of the order in the Task 5 brief; verified against the metadata.
flatpak build-init build-app "$APP_ID" org.gnome.Sdk//50 org.gnome.Platform//50

files=build-app/files
install -Dm755 target/release/neifinance "$files/bin/neifinance"
install -Dm755 target/release/neifinance-mcp "$files/bin/neifinance-mcp"
install -Dm644 packaging/$APP_ID.desktop "$files/share/applications/$APP_ID.desktop"
install -Dm644 packaging/$APP_ID.metainfo.xml "$files/share/metainfo/$APP_ID.metainfo.xml"
install -Dm644 packaging/icon.svg "$files/share/icons/hicolor/scalable/apps/$APP_ID.svg"

finish_args=(--command=neifinance --share=ipc --socket=wayland --socket=fallback-x11 --device=dri)
[ "${FLATPAK_WEBKIT_FIX:-}" = 1 ] && finish_args+=(--env=WEBKIT_DISABLE_DMABUF_RENDERER=1)
# OJO: este ensamblado manual no genera share/app-info (lo hace flatpak-builder
# en CI con io.github.Neikon.NeiFinance.json). Sin appstream, GNOME Software
# muestra el ID de la app en vez de su nombre; un bundle local no se ve afectado
# salvo en las tiendas de software.
command -v appstream-compose >/dev/null 2>&1 || command -v appstreamcli-compose >/dev/null 2>&1 || \
  echo "AVISO: sin appstream-compose no se genera appstream; usa el pipeline de CI para publicar" >&2
flatpak build-finish "${finish_args[@]}" build-app

# La rama por defecto es master a propósito: el bundle manual va sin firmar
# y Flatpak no deja pisar la rama main firmada del remoto (GPG verification).
# CI publica main con flatpak-builder; esto solo afecta al ensamblado local.
flatpak build-export repo build-app "${FLATPAK_BRANCH:-master}"
flatpak build-bundle repo neifinance.flatpak "$APP_ID" "${FLATPAK_BRANCH:-master}"
echo "OK: neifinance.flatpak"
