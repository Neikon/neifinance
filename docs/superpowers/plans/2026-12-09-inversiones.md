# Inversiones y ahorros Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Nueva pestaña «Inversiones» con la foto fija de ahorros y cartera del autor (entidad, concepto, importe), total y porcentajes calculados, editable en la UI y por el agente vía 4 herramientas MCP nuevas.

**Architecture:** Una tabla nueva `portfolio_items` y CRUD + vista en `neifinance-core` (lógica única, céntimos enteros), expuesta tal cual por MCP (stdio) y por comandos Tauri espejo. La UI añade una cuarta pestaña que deriva los porcentajes desde los céntimos (presentación; nada de floats en core/DB). Sin historial: el importe guardado es el valor actual y se edita directamente.

**Tech Stack:** Rust (rusqlite/SQLite, rmcp), Tauri v2, HTML/CSS/JS vanilla sin build, tests `cargo test` en devcontainer Podman + `node --test`, Flatpak ensamblado a mano.

**Spec:** [docs/superpowers/specs/2026-12-09-inversiones-design.md](../specs/2026-12-09-inversiones-design.md) — los nombres, la tabla, las 4 herramientas y los textos de esta spec son los que este plan implementa; ante cualquier duda, manda la spec.

## Global Constraints

- Dinero en **céntimos enteros** (`amount_cents > 0` en DB); euros solo como **texto** en UI/MCP, convertidos una sola vez con `parse_amount_to_cents`. Nunca floats para dinero, nunca redondeo silencioso: importe inválido ⇒ error y cero escritura.
- **Una sola lógica:** todo cuelga de `neifinance-core`; el agente nunca ejecuta SQL, solo herramientas tipadas nuevas.
- **Validación antes de abrir la DB** (`validate_portfolio_item` + `parse_amount_to_cents` en la capa MCP/Tauri): entrada inválida ni siquiera crea el fichero DB.
- MCP por stdio, stdout limpio; errores ⇒ error de herramienta legible (`isError`), nunca panic ni error de protocolo.
- UI segura: datos de usuario solo vía `textContent` (prohibido `innerHTML` con datos), sin `localStorage`/cookies/CDN/analytics, oscuro solo por `@media (prefers-color-scheme: dark)`.
- Compilar/testear solo en el devcontainer: `./scripts/in-dev.sh '<orden>'`. Tests de UI con `node --test tests/` en el host. Nada de toolchain en el host.
- UI y docs para el autor en español; código/comentarios en el estilo del repo (inglés técnico breve).
- Cambios de contrato MCP: actualizar `AGENTS.md` **y** `docs/poc-unsloth-test.md` en el mismo commit que las herramientas.
- Verificación en vivo: capturas **solo de la ventana de la app** (nunca del escritorio completo), lanzar con `timeout`, cerrar por PID **y** por binario (`pgrep` sin residuos), borrar las filas de prueba y dejar la DB del autor intacta.
- Un commit por tarea, con sus tests. No commitear `target/`, `*.flatpak` ni la DB.

## Review Focus

1. **Total 0 o bloque vacío:** la vista devuelve totales 0 y la UI muestra «0,0 %» y «Nada apuntado en este bloque todavía.» — nunca NaN, Infinity ni división por cero. (Tests: core con la tabla vacía en Task 1; aserción de formato en Task 4.)
2. **Entradas inválidas por MCP/Tauri** (importe «abc»/«0»/«-5», sección «crypto», entidad/concepto vacíos tras trim): error legible y **cero escritura** — ni siquiera se crea la DB. (Tests: Task 1 validación core, Task 2 contrato MCP.)
3. **Id inexistente en update/delete:** error legible («portfolio item not found»), nunca un `{"ok":true}` silencioso sin efecto. (Test: Task 1.)
4. **Mover una partida de bloque editando su sección:** recalcula subtotal de ambos bloques, total y los % de todas las filas. (Test: Task 1 update cruzando de sección.)
5. **Texto con HTML/comillas en entidad o concepto** (`<b>X</b>`, `a"b`): se guarda recortado (trim) y literal, y la UI lo pinta solo vía `textContent`. (Tests: Task 1 guarda literal; Task 4 aserción de que el render nuevo no usa `innerHTML`.)

---

### Task 1: Core — tabla `portfolio_items`, validación, CRUD y vista

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (esquema en `open_db` ~L155-170 junto a `budget_items`; tipos y funciones nuevas junto a las de presupuesto ~L461+; tests en el `#[cfg(test)]` del mismo fichero)

**Interfaces:**
- Consumes: `open_db`, `begin_write_tx`, `parse_amount_to_cents` existentes.
- Produces (exacto, lo consumen Tasks 2 y 3):
  - `pub struct PortfolioItem { pub id: i64, pub section: String, pub entity: String, pub concept: String, pub amount_cents: i64 }` con `#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]` y `#[serde(rename_all = "camelCase")]` (JSON: `amountCents`).
  - `pub struct PortfolioView { pub total_cents: i64, pub savings_cents: i64, pub investments_cents: i64, pub items: Vec<PortfolioItem> }` (JSON camelCase: `totalCents`, `savingsCents`, `investmentsCents`).
  - `pub fn validate_portfolio_item(section: &str, entity: &str, concept: &str, amount_cents: i64) -> Result<(), String>`
  - `pub fn add_portfolio_item(conn: &Connection, section: &str, entity: &str, concept: &str, amount_cents: i64) -> Result<PortfolioItem, String>`
  - `pub fn update_portfolio_item(conn: &Connection, id: i64, section: &str, entity: &str, concept: &str, amount_cents: i64) -> Result<PortfolioItem, String>`
  - `pub fn delete_portfolio_item(conn: &Connection, id: i64) -> Result<PortfolioItem, String>`
  - `pub fn portfolio_view(conn: &Connection) -> Result<PortfolioView, String>`

- [ ] **Step 1: Write the failing tests**

En el `#[cfg(test)]` de `crates/neifinance-core/src/lib.rs`, tres tests (DB en memoria con `open_db` sobre `:memory:` según el patrón existente del fichero):

```rust
#[test]
fn portfolio_add_list_totals_by_section() {
    let conn = open_db(&Path::new(":memory:")).unwrap();
    assert_eq!(portfolio_view(&conn).unwrap().total_cents, 0); // tabla vacía: ceros, sin NaN
    let a = add_portfolio_item(&conn, "savings", "Banco", "Fondo emergencia", 200_000).unwrap();
    let b = add_portfolio_item(&conn, "investments", "MyInvestor", "MSCI World", 30_000).unwrap();
    let c = add_portfolio_item(&conn, "investments", "Indexa", "Renta fija", 70_000).unwrap();
    let v = portfolio_view(&conn).unwrap();
    assert_eq!(v.total_cents, 300_000);
    assert_eq!(v.savings_cents, 200_000);
    assert_eq!(v.investments_cents, 100_000);
    assert_eq!(v.items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![a.id, b.id, c.id]); // orden de inserción
    assert_eq!(v.items[1].entity, "MyInvestor");
}

#[test]
fn portfolio_update_moves_section_and_delete_returns_item() {
    let conn = open_db(&Path::new(":memory:")).unwrap();
    let b = add_portfolio_item(&conn, "investments", "MyInvestor", "MSCI World", 30_000).unwrap();
    // Mover de bloque editando la sección recalcula totales de ambos bloques.
    let moved = update_portfolio_item(&conn, b.id, "savings", "MyInvestor", "MSCI World", 50_000).unwrap();
    assert_eq!(moved.section, "savings");
    assert_eq!(moved.amount_cents, 50_000);
    let v = portfolio_view(&conn).unwrap();
    assert_eq!((v.savings_cents, v.investments_cents, v.total_cents), (50_000, 0, 50_000));
    // Update/delete de id inexistente: error legible, nunca ok silencioso.
    assert!(update_portfolio_item(&conn, 999, "savings", "X", "Y", 1).is_err());
    assert!(delete_portfolio_item(&conn, 999).is_err());
    // Delete devuelve la partida borrada.
    let gone = delete_portfolio_item(&conn, b.id).unwrap();
    assert_eq!(gone, moved);
    assert_eq!(portfolio_view(&conn).unwrap().items.len(), 0);
}

#[test]
fn portfolio_validation_rejects_without_writing() {
    let conn = open_db(&Path::new(":memory:")).unwrap();
    for (section, entity, concept, cents) in [
        ("crypto", "E", "C", 100),
        ("savings", "   ", "C", 100),
        ("savings", "E", "", 100),
        ("investments", "E", "C", 0),
        ("investments", "E", "C", -5),
    ] {
        assert!(add_portfolio_item(&conn, section, entity, concept, cents).is_err(),
            "must reject {section:?} {entity:?} {concept:?} {cents}");
    }
    assert_eq!(portfolio_view(&conn).unwrap().items.len(), 0);
    // Recorte (trim) al guardar y texto literal con HTML/comillas.
    let it = add_portfolio_item(&conn, "savings", "  Banco X  ", "<b>Colchón</b>", 100).unwrap();
    assert_eq!(it.entity, "Banco X");
    assert_eq!(it.concept, "<b>Colchón</b>");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `./scripts/in-dev.sh 'cargo test -p neifinance-core portfolio'`
Expected: FAIL — nombres no definidos (`cannot find function ... portfolio_view`).

- [ ] **Step 3: Implement in `crates/neifinance-core/src/lib.rs`**

- Esquema: añadir al mismo `execute_batch` de `open_db` (junto a `budget_items`):
  `CREATE TABLE IF NOT EXISTS portfolio_items(id INTEGER PRIMARY KEY AUTOINCREMENT, section TEXT NOT NULL CHECK(section IN ('savings','investments')), entity TEXT NOT NULL, concept TEXT NOT NULL, amount_cents INTEGER NOT NULL CHECK(amount_cents>0));`
- `validate_portfolio_item`: sección ∈ {`savings`, `investments`}; entidad y concepto no vacíos tras `trim()`; `amount_cents > 0`. Mensajes legibles en el estilo del fichero (p. ej. `"invalid portfolio section (expected savings|investments): {section}"`, `"entity must not be empty"`).
- `add_portfolio_item`: validar → `begin_write_tx` → INSERT con entidad/concepto recortados → construir el item con `tx.last_insert_rowid()` → commit.
- `update_portfolio_item`: validar → UPDATE de las 4 columnas → si `rows == 0`, `Err(format!("portfolio item not found: {id}"))` (rollback por drop) → re-leer la fila y devolverla.
- `delete_portfolio_item`: SELECT por id (si no existe, mismo error) → DELETE → devolver la fila leída.
- `portfolio_view`: SELECT `ORDER BY id ASC`, acumular totales por sección en Rust; nunca escribe.

- [ ] **Step 4: Run test to verify it passes**

Run: `./scripts/in-dev.sh 'cargo test -p neifinance-core'`
Expected: PASS (los tres tests nuevos + los existentes del core).

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs
git commit -m "feat(core): portfolio items (savings/investments snapshot) + CRUD"
```

### Task 2: MCP — 4 herramientas `*_portfolio_item` / `list_portfolio`

**Files:**
- Modify: `crates/neifinance-mcp/src/main.rs` (imports ~L5-12, structs de params junto a `UpsertBudgetItemParams` ~L40, métodos en el `#[tool_router]` junto a los de presupuesto ~L324+)
- Test: `crates/neifinance-mcp/tests/contract.rs` (mismo helper de spawn stdio que ya usa)
- Modify: `scripts/mcp-smoke.sh` (lista de herramientas ~L73 y recuento exacto L75-79: 17 → 21)

**Interfaces:**
- Consumes: Task 1 (`add/update/delete_portfolio_item`, `portfolio_view`, `validate_portfolio_item`, `PortfolioItem`) + `parse_amount_to_cents` del core.
- Produces (contrato MCP, espejo en Task 3):
  - `list_portfolio` sin args → JSON de `PortfolioView` (`totalCents`, `savingsCents`, `investmentsCents`, `items[]` camelCase).
  - `add_portfolio_item {section, entity, concept, amount}` → `{"id": N}`
  - `update_portfolio_item {id, section, entity, concept, amount}` → JSON del `PortfolioItem` (camelCase)
  - `delete_portfolio_item {id}` → JSON del `PortfolioItem` borrado

- [ ] **Step 1: Write the failing test**

En `crates/neifinance-mcp/tests/contract.rs`, un test nuevo (reutilizando el spawn/helper existente, DB temporal):

```rust
#[test]
fn portfolio_tools_roundtrip_and_invalid_no_write() {
    // spawn del servidor contra DB temporal (helper existente del fichero)
    // 1) tools/list contiene los 4 nombres nuevos.
    // 2) add savings {section:"savings", entity:"Banco", concept:"Fondo emergencia", amount:"2.000,00"} -> {"id":N}
    //    add investments {section:"investments", entity:"MyInvestor", concept:"MSCI World", amount:"300,00"} -> {"id":M}
    // 3) list_portfolio -> totalCents == 230000, savingsCents == 200000, investmentsCents == 30000
    //    y el item M con amountCents == 30000 (forma camelCase).
    // 4) update {id:M, section:"investments", entity:"MyInvestor", concept:"MSCI World", amount:"350,00"}
    //    -> amountCents == 35000; list -> totalCents == 235000.
    // 5) delete {id:M} -> devuelve el item con id M; list -> items.len() == 1.
    // 6) inválidos sin escribir (cada uno isError, y list sin cambios al final):
    //    add amount:"abc" · add amount:"0,00" · add section:"crypto" · add entity:"  " · update id:999
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `./scripts/in-dev.sh 'cargo test -p neifinance-mcp portfolio'`
Expected: FAIL — las herramientas no existen (la lista no las contiene / error de método desconocido).

- [ ] **Step 3: Implement in `crates/neifinance-mcp/src/main.rs`**

- Imports: añadir los símbolos de Task 1 + `parse_amount_to_cents` como `core_parse_amount` (alias con prefijo `core_` como el resto).
- Params: `AddPortfolioItemParams { section: String, entity: String, concept: String, amount: String }`, `UpdatePortfolioItemParams { id: i64, ..mismos campos }`, `DeletePortfolioItemParams { id: i64 }`, con `#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]` y comentarios `///` en inglés breve (generan el schema).
- Cada método sigue el patrón de `upsert_budget_item`: **validar antes de `open_db`** — `let cents = core_parse_amount(&p.amount)?; validate_portfolio_item(&p.section, &p.entity, &p.concept, cents)?;` y solo entonces abrir y llamar al core. `add` devuelve `serde_json::json!({"id": item.id}).to_string()` vía el helper de texto existente; `update`/`delete` usan `json_or_error(&item)`; `list` usa `json_or_error(&core_portfolio_view(&conn)?)`.
- Descripciones `#[tool(description = "...")]` en inglés, una línea, con la forma de retorno (estilo de las existentes).
- `scripts/mcp-smoke.sh`: añadir los 4 nombres al array de la comprobación ~L73 y cambiar el recuento exacto 17 → 21 (L75-79, incluido el comentario).

- [ ] **Step 4: Run tests + smoke**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS (core + contrato MCP nuevo).
Run: `./scripts/in-dev.sh 'cargo build --release' && bash scripts/mcp-smoke.sh`
Expected: smoke OK contra el binario del host con DB temporal (21 herramientas exactas).

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-mcp/src/main.rs crates/neifinance-mcp/tests/contract.rs scripts/mcp-smoke.sh
git commit -m "feat(mcp): portfolio tools (list/add/update/delete) — 21 tools"
```

### Task 3: Tauri — comandos espejo `*_portfolio`

**Files:**
- Modify: `src-tauri/src/main.rs` (imports ~L5-8, comandos junto a `upsert_budget_item` ~L113-128, registro en `invoke_handler!` ~L200)

**Interfaces:**
- Consumes: Task 1 (core) + `parse_amount_to_cents` + `validate_portfolio_item`.
- Produces (llamadas planas, **sin** objeto `input:` anidado — a diferencia de `update_transaction`; la UI de Task 4 depende de esta forma exacta):
  - `list_portfolio() -> Result<PortfolioView, String>`
  - `add_portfolio_item(section: String, entity: String, concept: String, amount: String) -> Result<i64, String>` (devuelve el id)
  - `update_portfolio_item(id: i64, section: String, entity: String, concept: String, amount: String) -> Result<PortfolioItem, String>`
  - `delete_portfolio_item(id: i64) -> Result<PortfolioItem, String>`

- [ ] **Step 1: Implement the four commands**

Sin test nuevo propio (el patrón del repo: los comandos Tauri se verifican compilando aquí y con los tests de forma de la UI en Task 4; el comportamiento ya lo cubren Tasks 1-2). Cada comando de escritura: `let cents = parse_amount_to_cents(&amount)?; validate_portfolio_item(&section, &entity, &concept, cents)?;` **antes** de `open_db(&db_path())`, y delegar en el core. Registrar los 4 en `invoke_handler!` junto a los de presupuesto.

- [ ] **Step 2: Run tests to verify it compiles and passes**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS (compila también el crate Tauri; suites en verde).

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/main.rs
git commit -m "feat(tauri): portfolio commands mirror MCP tools"
```

### Task 4: UI — pestaña «Inversiones» (con skill `impeccable`)

**Files:**
- Modify: `ui/index.html` (nav de pestañas ~L130-133, sección nueva tras `panel-presupuesto`, render junto al resto de renders, gate de polling ~L555)
- Test: `tests/ui.test.mjs` (mismo estilo de aserciones sobre el HTML ya existente)

**Interfaces:**
- Consumes: Task 3 (los 4 invokes planos).
- Produces: pestaña `data-tab="inversiones"` entre Presupuesto y Equivalencias; `section#panel-inversiones` con `role="tabpanel"`; titular con total y reparto; paneles Ahorros (`savings`) y Cartera (`investments`) con subtotal, filas (entidad — concepto, importe, % total, % bloque, barrita proporcional al bloque), alta por bloque, edición inline (con select de sección para mover de bloque) y borrado con el patrón de confirmación habitual. Textos: «Nada apuntado en este bloque todavía.», botón «Añadir».

- [ ] **Step 1: Cargar diseño**

Invocar la skill `impeccable` antes de tocar la UI de esta pestaña y seguir `DESIGN.md`/`PRODUCT.md` (tokens existentes, ritmo de sección 24px, oscuro automático). Sin tokens nuevos: si hiciera falta uno, se añade a `DESIGN.md` en esta misma tarea.

- [ ] **Step 2: Write the failing tests**

En `tests/ui.test.mjs` (estilo de aserciones de string sobre `ui/index.html` ya presente):

```js
test("inversiones tab exists between presupuesto and equivalencias", () => {
  const iP = html.indexOf('data-tab="presupuesto"');
  const iI = html.indexOf('data-tab="inversiones"');
  const iE = html.indexOf('data-tab="equivalencias"');
  assert.ok(iP >= 0 && iI > iP && iE > iI);
  assert.match(html, /id="panel-inversiones"[^>]*role="tabpanel"/);
});

test("inversiones uses the four flat portfolio invokes", () => {
  assert.match(html, /invoke\("list_portfolio"\)/);
  assert.match(html, /invoke\("add_portfolio_item", \{ section, entity, concept, amount \}\)/);
  assert.match(html, /invoke\("update_portfolio_item", \{ id, section, entity, concept, amount \}\)/);
  assert.match(html, /invoke\("delete_portfolio_item", \{ id \}\)/);
});

test("inversiones render never paints user text as HTML", () => {
  // El bloque de render de la pestaña no debe contener innerHTML.
  const render = html.slice(html.indexOf("function renderPortfolio"));
  assert.ok(!render.includes(".innerHTML"), "portfolio render must use textContent only");
});

test("inversiones formats zero-total percentages as 0,0 %", () => {
  assert.match(html, /"0,0 %"/);
});
```

(Ajustar el punto de corte a la función real que cree el implementador; la aserción que importa es: ningún `innerHTML` en el render nuevo.)

- [ ] **Step 3: Run test to verify it fails**

Run: `node --test tests/`
Expected: FAIL — no existe `data-tab="inversiones"` ni los invokes.

- [ ] **Step 4: Implement in `ui/index.html`**

- Botón `<button role="tab" id="tab-inversiones" data-tab="inversiones" aria-selected="false" aria-controls="panel-inversiones" tabindex="-1">Inversiones</button>` entre Presupuesto y Equivalencias (el roving-tabindex/flechas existente recorre `[data-tab]`, no hay que tocar esa lógica).
- Sección `panel-inversiones` con la rejilla de sección existente: panel titular (total en grande + línea de reparto por bloque con %), panel Ahorros y panel Cartera (subtotal en cabecera, filas, formulario de alta con 3 inputs y botón).
- Render con `createElement`/`textContent` exclusivamente (patrón del resto de la UI). Cada fila: «entidad — concepto», importe formateado como el resto de la UI, `%` sobre el total, `%` dentro del bloque y `.bar` con `style.width` = % dentro del bloque. Porcentajes con un decimal y coma; total o bloque en 0 ⇒ `0,0 %` y barra a 0.
- Alta: `invoke("add_portfolio_item", { section, entity, concept, amount })` con el bloque del formulario; tras guardar, refrescar (patrón de mensajes `showOk/showError` existente).
- Edición inline de fila (inputs entidad/concepto/importe + `select` de sección `savings|investments` + Guardar/Cancelar, patrón de la edición de movimientos) → `invoke("update_portfolio_item", { id, section, entity, concept, amount })`. Borrado con la confirmación habitual de la UI → `invoke("delete_portfolio_item", { id })`.
- Refresco: sumar `list_portfolio` al ciclo existente respetando el gate anti-repintado mientras se edita en `panel-inversiones` (mismo criterio que el gate de Movimientos `.edit-input`).

- [ ] **Step 5: Run tests to verify it passes**

Run: `node --test tests/`
Expected: PASS (los 3 nuevos + los existentes).
Run: `./scripts/in-dev.sh 'cargo build --release'`
Expected: OK (binario release para Task 5).

- [ ] **Step 6: Commit**

```bash
git add ui/index.html tests/ui.test.mjs DESIGN.md
git commit -m "feat(ui): inversiones tab with totals, percentages and inline editing"
```

### Task 5: Docs de contrato, Flatpak y verificación en vivo

**Files:**
- Modify: `AGENTS.md` (tabla de contrato MCP: +4 filas; recuentos «17 herramientas» que queden obsoletos en Estado/Notas; lista de API pública de core: +5 símbolos de Task 1)
- Modify: `docs/poc-unsloth-test.md` (sección breve nueva con las 4 herramientas y el flujo del agente)
- Re-indexar codebase-memory con persistencia y commitear `.codebase-memory/graph.db.zst` actualizado (si el ejecutor no tiene la herramienta MCP, lo hace el controlador tras la tarea, en commit aparte `chore: refresh persisted codebase-memory artifact`)

**Interfaces:**
- Consumes: Tasks 1-4 completas.
- Produces: contrato documentado (21 herramientas), bundle Flatpak reinstalado y verificación en vivo con limpieza.

- [ ] **Step 1: Documentar el contrato**

`AGENTS.md`: añadir a la tabla las filas `list_portfolio`, `add_portfolio_item`, `update_portfolio_item`, `delete_portfolio_item` con entradas/salidas de Task 2; actualizar «17 herramientas» → «21» donde sea presente (Estado, Notas del smoke) y la API pública de core con `validate_portfolio_item`, `add/update/delete_portfolio_item`, `portfolio_view`. `docs/poc-unsloth-test.md`: sección corta «Inversiones y ahorros» con las 4 herramientas y un ejemplo de flujo (agente apunta «MyInvestor — MSCI World — 300 €» y lee totales/porcentajes).

- [ ] **Step 2: Suites completas**

Run: `./scripts/in-dev.sh 'cargo test --workspace' && node --test tests/`
Expected: todo PASS.
Run: `bash scripts/mcp-smoke.sh`
Expected: OK (21 herramientas exactas contra el binario del host).

- [ ] **Step 3: Rebuild y reinstalar el Flatpak**

Run: `./packaging/build-flatpak.sh && flatpak install --user --reinstall -y ./neifinance.flatpak`
Expected: bundle OK e «Instalación completada».

- [ ] **Step 4: Verificación en vivo (captura solo de ventana)**

- Anotar el estado previo: `sqlite3` sobre la DB del sandbox (recuento de `transactions`, `portfolio_items`).
- Smoke MCP dentro del Flatpak con DB fresca según el procedimiento de `AGENTS.md` (apartar `neifinance.db` → smoke con `NEIFINANCE_MCP_USE_DEFAULT_DB=1` → restaurar), o altas de prueba vía MCP contra la DB real **borrándolas después** con `delete_portfolio_item`.
- Lanzar la app con `timeout 60 flatpak run io.github.Neikon.NeiFinance`, capturar **únicamente la ventana activa**: `spectacle -a -b -o /tmp/opencode/inversiones.png`, y comprobar en la imagen la pestaña Inversiones, el total y los % de las filas de prueba.
- Cerrar por PID del `timeout` **y** verificar `pgrep` sin binarios `neifinance` residuales (matar también el hijo si queda).
- Limpiar las filas de prueba y confirmar con `sqlite3` que los recuentos vuelven al estado previo (DB del autor intacta).

- [ ] **Step 5: Commit**

```bash
git add AGENTS.md docs/poc-unsloth-test.md
git commit -m "docs: portfolio MCP contract (21 tools) in AGENTS + poc runbook"
```
(Si el re-indexado dejó el artefacto cambiado, commit aparte del controlador: `chore: refresh persisted codebase-memory artifact`.)
