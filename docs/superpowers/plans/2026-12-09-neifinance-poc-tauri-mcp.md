# NeiFinance PoC Tauri + MCP en Flatpak — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prueba de concepto mínima — app Tauri que lista/añade movimientos desde SQLite, servidor MCP por stdio con 4 herramientas, todo empaquetado en un Flatpak instalable — para comprobar si Unsloth puede usar el MCP `flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance` y meter datos de verdad.

**Architecture:** Workspace Cargo con tres piezas y una sola lógica compartida: `neifinance-core` (SQLite, conversión a céntimos, huella anti-duplicados) es usada tanto por la app Tauri (`src-tauri`, webview WebKitGTK, UI vanilla sin build) como por el binario MCP (`neifinance-mcp`, rmcp sobre stdio). Ambos abren el mismo fichero SQLite (misma ruta por defecto o `NEIFINANCE_DB`). El Flatpak se ensambla a mano con los comandos `flatpak build-*` de la propia CLI de Flatpak (sin `flatpak-builder`, que no está instalado): runtime `org.gnome.Platform//50`, ya presente en esta máquina.

**Tech Stack:** Rust estable en devcontainer sobre Podman (imagen `rust:bookworm` + deps de sistema Tauri) · Tauri v2 · rusqlite (SQLite *bundled*) · rmcp (transporte stdio) · HTML/CSS/JS vanilla sin dependencias npm · Flatpak (runtime GNOME 50, ensamblado con la CLI del host) · tests con `cargo test` y smoke JSON-RPC por stdin.

**Spec:** [docs/superpowers/specs/2026-12-09-neifinance-design.md](../specs/2026-12-09-neifinance-design.md) — ⚠️ las secciones de almacenamiento web (`localStorage`), GitHub Pages y las tres vías web quedan **superadas** por la decisión del 2026-12-09 («solo Tauri + Flatpak + MCP, sin versión web»). Sobreviven: importes en céntimos enteros, oscuro automático, sin cookies, UI en español. La reescritura completa de la spec es post-PoC.

## Global Constraints

- **Solo Tauri**: no hay versión web ni `localStorage`. Único almacén: fichero SQLite en disco.
- Importes: enteros en céntimos (`amount_cents > 0`) en DB; euros solo como **texto** (`"12,50"`/`"12.5"`) en UI/MCP, convertidos una sola vez por `parse_amount_to_cents`. Nunca floats, nunca redondeo silencioso.
- Dedupe determinista: `fingerprint = fnv1a64(date|type|amount_cents|category_norm|note_norm)` (norm = trim + minúsculas), `UNIQUE` en DB. Reimportar lo mismo inserta 0 filas.
- DB path: `NEIFINANCE_DB` si está definida; si no `$XDG_DATA_HOME/neifinance/neifinance.db`; si no `~/.local/share/neifinance/neifinance.db`. En Flatpak esa ruta cae dentro del sandbox (mismo fichero para app y MCP lanzado con `flatpak run --command=`).
- MCP por **stdio, sin puertos abiertos**. El agente nunca ejecuta SQL: solo llama herramientas tipadas.
- **Sin toolchain en el host**: nada de `cargo`/`rustup`/`flatpak-builder` instalados en el sistema. Compilación y tests corren **solo** dentro del devcontainer sobre Podman (`.devcontainer/`, ejecutado con `podman run` vía `scripts/in-dev.sh`; no hay CLI de devcontainer instalada). El empaquetado Flatpak usa la CLI de Flatpak ya presente en el host (sin instalar nada nuevo) sobre los binarios que salen del contenedor a `target/`.
- Runtime Flatpak: `org.gnome.Platform//50` (WebKitGTK 4.1 viene de ahí; ya instalado y compartido en esta máquina — descarga cero).
- Tema oscuro automático solo por `@media (prefers-color-scheme: dark)` (sin JS, sin persistir preferencia). Sin cookies: la UI no usa `document.cookie` ni almacenamiento web alguno.
- UI en español. Alcance PoC: sin presupuestos, sin recurrentes, sin confirmación humana por lote, sin repo Flatpak en GitHub Pages (eso es post-PoC; aquí basta un `.flatpak` instalable con `flatpak install --user`).

## Review Focus

1. **Compilar Tauri en el devcontainer**: sin `webkit2gtk-4.1`/`gtk3` en `pkg-config` dentro de la imagen, o sin red para crates, la Task 1 se detiene y se documenta la imagen alternativa (base distinta) en vez de improvisar.
2. **Ventana en blanco en Flatpak**: WebKitGTK dentro de sandbox puede fallar (bwrap anidado/DMABUF). Si pasa: probar `--env=WEBKIT_DISABLE_DMABUF_RENDERER=1` en `build-finish` antes de tocar código.
3. **MCP y app sobre el mismo `.db`**: si el MCP escribe y la UI no lo refleja tras pulsar *Actualizar*, la ruta de DB difiere entre procesos (revisar `NEIFINANCE_DB`/sandbox) — es el fallo nº1 esperado de la PoC.
4. **Unsloth no llama herramientas** (o no soporta MCP): fallo del cliente, no del servidor. Por eso Task 3 verifica el servidor con JSON-RPC crudo *antes* de culpar a Unsloth; Task 6 registra en qué capa falla.
5. **Importe del LLM mal copiado** (`"12,5O"`, `0`, negativo): la tool devuelve error claro y no escribe nada; la DB queda intacta.

---

### Task 1: Devcontainer sobre Podman + nota de decisión en la spec

**Files:**
- Create: `.devcontainer/Dockerfile` — `FROM rust:1-bookworm` + `apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev pkg-config sqlite3 git` (deps de sistema de Tauri v2 en Linux; sin rustup: la imagen ya trae `cargo`)
- Create: `.devcontainer/devcontainer.json` — mínimo: `name`, `build.dockerfile`, `workspaceFolder: /work`, `customizations` vacío. (Declarativo para editores; la ejecución real es Podman vía el wrapper.)
- Create: `scripts/in-dev.sh` — wrapper único de ejecución:

```bash
#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec podman run --rm --userns=keep-id -e CARGO_HOME=/work/.cargo-home \
  -v "$PWD:/work" -w /work neifinance-dev bash -c "$*"
```

- Create: `.gitignore` (`/.cargo-home/`, `/target/`, `/*.flatpak`, `/build-app/`, `/.superpowers/`)
- Modify: `docs/superpowers/specs/2026-12-09-neifinance-design.md` (cabecera: nota de 3 líneas «superada por decisión Tauri 2026-12-09, ver plan PoC»)

**Interfaces:**
- Produces: comando de build canónico para todas las tareas: `./scripts/in-dev.sh '<orden>'` (p. ej. `./scripts/in-dev.sh 'cargo test'`). `--userns=keep-id` para que `target/` no quede propiedad de root en el host. `CARGO_HOME` en el workspace (montado) para cachear crates entre ejecuciones.

- [ ] **Step 1: Crear Dockerfile, devcontainer.json, wrapper, .gitignore y la nota en la spec.**

- [ ] **Step 2: Construir la imagen y verificar toolchain + librerías**

Run: `podman build -t neifinance-dev .devcontainer && ./scripts/in-dev.sh 'cargo --version && pkg-config --modversion webkit2gtk-4.1 gtk+-3.0 glib-2.0 && rustc --version'`
Expected: versiones sin error. Si `webkit2gtk-4.1` falta en `rust:bookworm`: parar y reportar BLOCKED con la salida — no cambiar de imagen por tu cuenta.

- [ ] **Step 3: Commit**

```bash
git add .devcontainer scripts/in-dev.sh .gitignore docs/superpowers/specs/2026-12-09-neifinance-design.md
git commit -m "chore(poc): podman devcontainer toolchain and spec superseded note"
```

### Task 2: `neifinance-core` — SQLite, céntimos y huella (con tests)

**Files:**
- Create: `Cargo.toml` (workspace: `crates/neifinance-core`, `crates/neifinance-mcp`, `src-tauri`)
- Create: `crates/neifinance-core/Cargo.toml` (deps: `rusqlite` con feature `bundled`)
- Create: `crates/neifinance-core/src/lib.rs`

**Interfaces:**
- Produces:
  - `parse_amount_to_cents(s: &str) -> Result<i64, String>` — acepta `"12,50"`, `"12.5"`, `"12"`; rechaza `0`, negativos, `"abc"`, `"12.999"`, vacío.
  - `db_path() -> PathBuf` — regla `NEIFINANCE_DB` → `$XDG_DATA_HOME/neifinance/neifinance.db` → `~/.local/share/neifinance/neifinance.db`.
  - `open_db(path: &Path) -> Result<Connection, String>` — crea `transactions(id TEXT PRIMARY KEY, fingerprint TEXT UNIQUE NOT NULL, date TEXT NOT NULL, type TEXT NOT NULL, amount_cents INTEGER NOT NULL CHECK(amount_cents>0), category TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', source TEXT NOT NULL, created_at TEXT NOT NULL)` si no existe.
  - `struct NewTx { date: String, kind: String /*income|expense*/, amount: String /*euros texto*/, category: String, note: String }`
  - `add_transaction(&Connection, &NewTx, source: &str) -> Result<AddOutcome, String>`; `enum AddOutcome { Inserted(String /*id*/), Duplicate(String /*id existente*/) }`. Valida fecha `YYYY-MM-DD` real, convierte importe una vez, calcula huella.
  - `list_transactions(&Connection, limit: i64) -> Result<Vec<Tx>, String>`; `struct Tx { id, date, kind, amount_cents, category, note, source }` (orden `created_at DESC`).
  - `summary(&Connection) -> Result<Summary, String>`; `struct Summary { income_cents: i64, expense_cents: i64, count: i64 }`.

- [ ] **Step 1: Escribir los tests que fallan**

```rust
#[test] fn cents_from_euro_text() {
    assert_eq!(parse_amount_to_cents("12,50").unwrap(), 1250);
    assert_eq!(parse_amount_to_cents("12.5").unwrap(), 1250);
    for bad in ["0", "-5", "abc", "12.999", ""] {
        assert!(parse_amount_to_cents(bad).is_err(), "{bad}");
    }
}
#[test] fn duplicate_fingerprint_inserts_once() {
    let c = open_db_in_memory();
    let tx = NewTx{ date:"2026-12-09".into(), kind:"expense".into(),
        amount:"12,50".into(), category:"Comida".into(), note:"Super".into() };
    assert!(matches!(add_transaction(&c,&tx,"agent").unwrap(), AddOutcome::Inserted(_)));
    assert!(matches!(add_transaction(&c,&tx,"agent").unwrap(), AddOutcome::Duplicate(_)));
    assert_eq!(summary(&c).unwrap().expense_cents, 1250);
}
```

- [ ] **Step 2: Run → FAIL** (módulo inexistente). `./scripts/in-dev.sh 'cargo test -p neifinance-core'`

- [ ] **Step 3: Implementar `lib.rs`** (huella FNV-1a 64 escrita a mano sobre `date|kind|amount_cents|category_norm|note_norm`, sin crate de hash; id = la huella en hex).

- [ ] **Step 4: Run → PASS.** Commit: `feat(poc): core crate with sqlite, cents and fingerprint dedupe`

### Task 3: `neifinance-mcp` — servidor MCP stdio mínimo

**Files:**
- Create: `crates/neifinance-mcp/Cargo.toml` (deps: `neifinance-core` por path, `rmcp` con feature `server`+`transport-io`)
- Create: `crates/neifinance-mcp/src/main.rs`
- Create: `scripts/mcp-smoke.sh`

**Interfaces:**
- Produces: binario `neifinance-mcp` (stdio, JSON-RPC MCP) con herramientas:
  - `ping()` → `"pong"`
  - `add_transaction{date, kind, amount, category, note?}` → texto JSON `{"id": "...", "inserted": true|false}`; error legible y **sin escribir** si la validación falla. Escribe con `source="agent"`.
  - `list_transactions{limit?=20}` → JSON array de `Tx`.
  - `get_summary{}` → JSON `{"incomeCents":…, "expenseCents":…, "count":…}`.
- Consumes: `neifinance-core` (Task 2) tal cual; abre `open_db(&db_path())` por llamada (WAL no hace falta en PoC: escrituras cortas y secuenciales).

- [ ] **Step 1: Implementar el servidor** siguiendo el ejemplo stdio de `rmcp` fijado en su README (transporte `std::io::stdio`); nombres y esquemas de herramienta exactamente como arriba — es el contrato que probará Task 6.

- [ ] **Step 2: Smoke sin cliente (verificación determinista del servidor)**

Escribir `scripts/mcp-smoke.sh`: envía por stdin `initialize`, `notifications/initialized`, `tools/list`, `tools/call ping`, `tools/call add_transaction` (gasto `12,50`, categoría `Comida`), `tools/call get_summary` contra `NEIFINANCE_DB=$(mktemp -d)/t.db`, y grep-ea las respuestas.
Run: `bash scripts/mcp-smoke.sh` → Expected: 4 herramientas listadas, `pong`, `inserted:true`, `expenseCents:1250`. Repetir el `add` → `inserted:false` (dedupe).

- [ ] **Step 3: Commit** `feat(poc): minimal MCP stdio server with 4 tools`

### Task 4: App Tauri mínima (`src-tauri` + `ui/`)

**Files:**
- Create: `src-tauri/Cargo.toml` (deps: `tauri` v2, `neifinance-core` por path), `src-tauri/build.rs`, `src-tauri/src/main.rs`, `src-tauri/tauri.conf.json` (`frontendDist: "../ui"`, sin bundler: `bundle.active=false`)
- Create: `ui/index.html` (único fichero de UI, CSS incl. oscuro automático de Task global)

**Interfaces:**
- Produces comandos Tauri que envuelven core 1:1: `list_transactions(limit:i64)`, `add_transaction(input: NewTxLike) -> AddOutcome`, `get_summary()`. `source="manual"` desde UI.
- UI: título *NeiFinance (PoC)*; línea de resumen (gastos/ingresos/nº); lista `<ul>` de movimientos (fecha, categoría, nota, importe con signo e `€`); formulario (fecha, tipo select, importe texto, categoría, nota); botón *Añadir* y botón *Actualizar*. Todo texto de datos vía `textContent`. Sin almacenamiento web de ningún tipo.

- [ ] **Step 1: Esqueleto Tauri** que compile: `./scripts/in-dev.sh 'cargo build -p neifinance'` (comando canónico de Task 1). Expected: binario `target/debug/neifinance`.

- [ ] **Step 2: Comandos + UI** según interfaces. Sin framework JS: `window.__TAURI__.core.invoke`.

- [ ] **Step 3: Verificar a mano**: `./scripts/in-dev.sh 'cargo run -p neifinance'` **no vale para abrir ventana** (sin display en el contenedor): compilar en el contenedor y ejecutar el binario en el host (`./target/debug/neifinance`, enlazado contra WebKitGTK del host vía runtime… si el host no tiene `libwebkit2gtk-4.1` fuera de Flatpak, la verificación visual se hace en Task 5 dentro del Flatpak y aquí basta que el binario exista y arranque hasta crear la ventana). Alta manual aparece en lista y en `sqlite3` sobre el fichero de `db_path()`; repetir alta idéntica no duplica; con el sistema en oscuro la ventana cambia sola (media query).

- [ ] **Step 4: Commit** `feat(poc): minimal tauri app over shared core`

### Task 5: Flatpak manual instalable (`build-*`, sin flatpak-builder)

**Files:**
- Create: `packaging/io.github.Neikon.NeiFinance.desktop`, `packaging/io.github.Neikon.NeiFinance.metainfo.xml`, `packaging/build-flatpak.sh`
- Create: `packaging/icon.svg` (placeholder simple 128×128)

**Interfaces:**
- Produces: `neifinance.flatpak` instalable con `flatpak install --user ./neifinance.flatpak`; app id `io.github.Neikon.NeiFinance`; dentro del sandbox: `/app/bin/neifinance` y `/app/bin/neifinance-mcp` (por eso el MCP se lanza con `flatpak run --command=neifinance-mcp`).

- [ ] **Step 1: Ensamblar árbol `/app`** en `build-app/`: copiar binarios *release* compilados en Task 4/3 en el devcontainer (`./scripts/in-dev.sh 'cargo build --release'`), `.desktop` (Exec=neifinance), metainfo, icono a `share/icons/hicolor/128x128/apps/`. (El ensamblado `flatpak build-*` de Step 2 corre en el host con su CLI ya instalada.)

- [ ] **Step 2: Exportar y empaquetar** (CLI de Flatpak, sin binario extra):

```bash
flatpak build-init build-app io.github.Neikon.NeiFinance org.gnome.Platform org.gnome.Sdk//50
# …copiar árbol a build-app/files…
flatpak build-finish --command=neifinance --share=ipc --socket=wayland --socket=fallback-x11 --device=dri build-app
flatpak build-export repo build-app
flatpak build-bundle repo neifinance.flatpak io.github.Neikon.NeiFinance
```

Expected: `neifinance.flatpak` creado. (Si ventana en blanco → añadir `--env=WEBKIT_DISABLE_DMABUF_RENDERER=1`, ver Review Focus 2.)

- [ ] **Step 3: Verificar sandbox = mismo mundo**: `flatpak install --user --reinstall ./neifinance.flatpak`; abrir la app; ejecutar el smoke de Task 3 con el comando MCP cambiado a `flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance` y `NEIFINANCE_DB` **sin** definir (debe caer en la data del sandbox); pulsar *Actualizar* en la app → el movimiento del MCP aparece. Si no: Review Focus 3.

- [ ] **Step 4: Commit** `feat(poc): manual flatpak assembly and bundle`

### Task 6: Prueba con Unsloth + acta de resultados (ejecuta el humano)

**Files:**
- Create: `docs/poc-unsloth-test.md` (guión + resultados; no commitear la DB de prueba)

**Interfaces:**
- Produces: veredicto PoC — qué capa funciona/falla (servidor MCP / Flatpak / cliente Unsloth / modelo no llama herramientas).

- [ ] **Step 1 (agente, antes de entregar):** dejar en el guión la configuración exacta para Unsloth: servidor MCP stdio con comando `flatpak run --command=neifinance-mcp io.github.Neikon.NeiFinance` (y variante con binario directo de `target/release/` como fallback de depuración, avisando que ahí la DB es la del host, no la del sandbox).

- [ ] **Step 2 (humano, en Unsloth):** tres prompts en orden, anotando resultado de cada uno:
  1. «Usa la herramienta `ping` y dime qué responde.»
  2. «Añade un gasto de 12,50 € en Comida hoy, nota Supermercado.»
  3. «¿Cuánto he gastado en total? Usa `get_summary`.»
  Expected: (1) `pong`, (2) la app muestra el movimiento al pulsar *Actualizar*, (3) `1250` céntimos = 12,50 €.

- [ ] **Step 3 (humano/agente):** rellenar la tabla de resultados del guión clasificando cualquier fallo: servidor (reproducir con `scripts/mcp-smoke.sh`), Flatpak (reproducir Step 3 de Task 5), cliente/modelo (Unsloth no descubre o no invoca herramientas → pivote documentado: probar OpenCode como cliente antes de tocar código).

- [ ] **Step 4: Commit** `docs(poc): unsloth test script and results`

## Self-review (spec ↔ plan)

- Decisión «solo Tauri+Flatpak+MCP» → Tasks 3–5; oscuro automático/sin cookies → Global Constraints + Task 4 verificada a mano; céntimos enteros y dedupe → Task 2 con tests; «misma DB app/Agente» → Task 5 Step 3. Fuera de la PoC a propósito: repo Flatpak en Pages/*flatpak-builder* declarativo, confirmación por lote, perfil de banco/CSV, reescritura de la spec.
- Riesgos: los 5 de Review Focus tienen task que los ejercita (1→Task 1, 2→Task 5, 3→Task 5, 4→Tasks 3+6, 5→Task 2/3).
- Tipos consistentes: `NewTx`, `AddOutcome::{Inserted,Duplicate}`, `Tx`, `Summary`, `parse_amount_to_cents`, `db_path()`, `open_db()` se definen en Task 2 y no se renombran en 3–4. Nombres de herramientas MCP idénticos en Tasks 3 y 6.
