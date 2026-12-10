#!/usr/bin/env python3
"""Genera las dos páginas de GitHub Pages y los ficheros .flatpakrepo/.flatpakref.

Recibe un directorio de salida que ya contiene repo/ (el repo OSTree firmado)
y, opcionalmente, el bundle .flatpak; escribe a su lado la portada
(index.html), la página del propio repo (repo/index.html) y los descriptor
para `flatpak remote-add --from` / instalación directa. Adaptado del patrón
de kinetic_sol (scripts/prepare_flatpak_pages.py).
"""
from __future__ import annotations

import argparse
import html
from pathlib import Path

CSS = """
:root{color-scheme:dark;--bg:#14161f;--panel:#1d2130;--text:#f2f4fa;--muted:#a9b2c9;
--accent:#ffb86b;--border:rgba(255,255,255,.09)}
*{box-sizing:border-box}
body{margin:0;font-family:"Noto Sans",system-ui,sans-serif;color:var(--text);
background:radial-gradient(circle at 20% 0%,rgba(255,184,107,.16),transparent 40%),
linear-gradient(180deg,#1a1d2b,var(--bg))}
main{width:min(920px,calc(100% - 32px));margin:0 auto;padding:48px 0 64px}
.hero{background:rgba(255,255,255,.03);border:1px solid var(--border);border-radius:24px;
padding:28px;box-shadow:0 18px 60px rgba(0,0,0,.3)}
h1{font-size:clamp(2rem,3vw,3rem);margin:4px 0 12px}
h2{font-size:1.1rem;color:var(--accent);margin:0 0 10px}
p,li{color:var(--muted);line-height:1.6}
strong{color:var(--text)} a{color:var(--accent)}
pre{background:#10121b;border-radius:14px;padding:14px;overflow-x:auto;white-space:pre-wrap}
code{font-family:"JetBrains Mono",monospace;font-size:.92rem}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:16px;margin-top:24px}
.card{background:var(--panel);border:1px solid var(--border);border-radius:18px;padding:18px}
.card h2{margin-top:0}
.eyebrow{color:var(--accent);font-weight:700;letter-spacing:.08em;text-transform:uppercase;font-size:.8rem}
"""

FEATURES = [
    "Movimientos de ingresos y gastos en euros, guardados en local (SQLite).",
    "Presupuesto mensual con objetivos 50/30/20 y equivalencias de conceptos.",
    "Inversiones: ahorros y cartera con totales y porcentajes por bloque.",
    "Servidor MCP por stdio (21 herramientas) que un agente puede usar para "
    "consultar y dar de alta movimientos sobre la misma base de datos.",
]


def page(title: str, body: str) -> str:
    return (
        "<!DOCTYPE html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n"
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
        f"<title>{html.escape(title)}</title>\n<style>{CSS}</style>\n</head>\n"
        f"<body>\n<main><section class=\"hero\">\n{body}\n</section></main>\n</body>\n</html>\n"
    )


def build_flatpakrepo(*, repo_url: str, homepage: str, gpg_key_b64: str, branch: str) -> str:
    return "\n".join([
        "[Flatpak Repo]",
        "Title=NeiFinance",
        f"Url={repo_url}",
        f"Homepage={homepage}",
        "Comment=Repositorio Flatpak de NeiFinance (GitHub Pages)",
        "Description=Repositorio Flatpak firmado de NeiFinance, publicado desde GitHub Actions.",
        f"DefaultBranch={branch}",
        f"GPGKey={gpg_key_b64}",
        "",
    ])


def build_flatpakref(*, app_id: str, repo_url: str, homepage: str, gpg_key_b64: str,
                       remote_name: str, runtime_repo_url: str, branch: str) -> str:
    return "\n".join([
        "[Flatpak Ref]",
        "Version=1",
        f"Name={app_id}",
        f"Branch={branch}",
        "Title=NeiFinance",
        f"Url={repo_url}",
        f"SuggestRemoteName={remote_name}",
        f"Homepage={homepage}",
        f"RuntimeRepo={runtime_repo_url}",
        "IsRuntime=false",
        f"GPGKey={gpg_key_b64}",
        "",
    ])


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--output-dir", required=True)
    p.add_argument("--app-id", default="io.github.Neikon.NeiFinance")
    p.add_argument("--app-version", required=True)
    p.add_argument("--pages-base-url", required=True, help="p. ej. https://neikon.github.io/neifinance")
    p.add_argument("--homepage-url", required=True)
    p.add_argument("--remote-name", default="neifinance")
    p.add_argument("--runtime-repo-url", default="https://flathub.org/repo/flathub.flatpakrepo")
    p.add_argument("--gpg-key-base64", required=True)
    p.add_argument("--commit", default="")
    p.add_argument("--bundle-name", default="neifinance.flatpak")
    p.add_argument("--branch", default="main", help="rama OSTree publicada (no la rama git)")
    args = p.parse_args()
    esc = html.escape

    out = Path(args.output_dir)
    out.mkdir(parents=True, exist_ok=True)
    (out / "repo").mkdir(exist_ok=True)
    base = args.pages_base_url.rstrip("/")
    repo_url = f"{base}/repo/"
    flatpakrepo_name = f"{args.remote_name}.flatpakrepo"
    flatpakref_name = f"{args.app_id}.flatpakref"
    flatpakrepo_url = f"{base}/{flatpakrepo_name}"
    flatpakref_url = f"{base}/{flatpakref_name}"
    remote_add = f"flatpak remote-add --if-not-exists --from {args.remote_name} {flatpakrepo_url}"
    install = f"flatpak install {args.remote_name} {args.app_id}//{args.branch}"
    install_ref = f"flatpak install {flatpakref_url}"
    update = f"flatpak update {args.app_id}"
    short_sha = args.commit[:7]
    version_line = f"Versión actual: <strong>{esc(args.app_version)}</strong>"
    if short_sha:
        version_line += f" · commit <code>{esc(short_sha)}</code>"

    (out / flatpakrepo_name).write_text(
        build_flatpakrepo(repo_url=repo_url, homepage=args.homepage_url,
                          gpg_key_b64=args.gpg_key_base64, branch=args.branch), encoding="utf-8")
    (out / flatpakref_name).write_text(
        build_flatpakref(app_id=args.app_id, repo_url=repo_url,
                         homepage=args.homepage_url, gpg_key_b64=args.gpg_key_base64,
                         remote_name=args.remote_name,
                         runtime_repo_url=args.runtime_repo_url, branch=args.branch), encoding="utf-8")
    (out / ".nojekyll").write_text("", encoding="utf-8")

    features = "".join(f"<li>{esc(f)}</li>" for f in FEATURES)
    bundle_card = ""
    if (out / args.bundle_name).exists():
        bundle_card = (
            f'<li><a href="{esc(args.bundle_name)}">{esc(args.bundle_name)}</a> '
            "(bundle único, instalación directa)</li>"
        )

    index_body = f"""
<p class="eyebrow">Finanzas personales · Linux · Flatpak</p>
<h1>NeiFinance</h1>
<p>App personal de finanzas en euros: registra ingresos y gastos en local y
los conecta con un agente de IA mediante MCP. Tus datos viven en una base
SQLite en tu equipo; nada sale a ningún servidor.</p>
<ul>{features}</ul>
<p>{version_line}</p>
<div class="grid">
  <div class="card">
    <h2>1 · Añade el repositorio</h2>
    <pre><code>{esc(remote_add)}</code></pre>
    <p>El remote va firmado con GPG: no necesitas ninguna bandera especial.</p>
  </div>
  <div class="card">
    <h2>2 · Instala la app</h2>
    <pre><code>{esc(install)}</code></pre>
    <p>O directamente, sin remote, desde el fichero de referencia:</p>
    <pre><code>{esc(install_ref)}</code></pre>
  </div>
</div>
<div class="grid">
  <div class="card">
    <h2>Archivos</h2>
    <ul>
      <li><a href="{esc(flatpakrepo_name)}">{esc(flatpakrepo_name)}</a></li>
      <li><a href="{esc(flatpakref_name)}">{esc(flatpakref_name)}</a></li>
      {bundle_card}
      <li><a href="repo/">Repositorio OSTree en repo/</a></li>
    </ul>
  </div>
  <div class="card">
    <h2>Notas</h2>
    <ul>
      <li>Runtime y SDK (org.gnome.Platform//50) se resuelven desde Flathub.</li>
      <li>Para actualizar: <code>{esc(update)}</code></li>
      <li>Código y pipeline:
        <a href="{esc(args.homepage_url)}">github.com/Neikon/neifinance</a></li>
    </ul>
  </div>
</div>
"""
    (out / "index.html").write_text(page("NeiFinance · Flatpak", index_body), encoding="utf-8")

    repo_body = f"""
<p class="eyebrow">Repositorio Flatpak</p>
<h1>repo/</h1>
<p>Esta página vive dentro del propio repositorio OSTree que sirve
<code>{esc(repo_url)}</code>: el mismo directorio que lee Flatpak al
instalar o actualizar. Está firmado con GPG y lo regenera GitHub Actions
en cada push a <code>main</code>/<code>presupuesto</code>.</p>
<p>{version_line}</p>
<div class="grid">
  <div class="card">
    <h2>Usar este repo</h2>
    <pre><code>{esc(remote_add)}</code></pre>
    <pre><code>{esc(install)}</code></pre>
  </div>
  <div class="card">
    <h2>Contenido publicado</h2>
    <ul>
      <li><a href="../{esc(flatpakrepo_name)}">{esc(flatpakrepo_name)}</a></li>
      <li><a href="../{esc(flatpakref_name)}">{esc(flatpakref_name)}</a></li>
      {bundle_card}
      <li><a href="../">← Volver a la presentación</a></li>
    </ul>
    <p>El grueso (config, refs, objetos y deltas) está en las carpetas
    <code>config/</code>, <code>refs/</code> y <code>objects/</code> de este
    mismo directorio.</p>
  </div>
</div>
"""
    (out / "repo" / "index.html").write_text(
        page("NeiFinance · repo Flatpak", repo_body), encoding="utf-8")


if __name__ == "__main__":
    main()
