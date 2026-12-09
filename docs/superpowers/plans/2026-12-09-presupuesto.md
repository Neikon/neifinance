# Presupuesto mensual — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Primera sección real de NeiFinance: presupuesto mensual con foto por mes (copia del anterior, editable siempre), sueldo + ingresos adicionales, tres bloques 50/20/30 con desviación plan-vs-real en vivo, equivalencias editables (UI + MCP) y botón «convertir datos reales en plan».

**Architecture:** Todo el cálculo nuevo vive en `neifinance-core` (mismo patrón que la PoC): tablas `budget_months`/`budget_items`/`equivalences` en la misma SQLite; la vista de presupuesto se calcula pura desde movimientos + plan efectivo (sin persistir al leer). MCP y Tauri exponen las mismas operaciones; la UI aplica el layout B del mockup (tarjeta por bloque) con los tokens de `docs/history/mockup.html`.

**Tech Stack:** Rust (rusqlite bundled, serde/schemars ya en core) · rmcp · Tauri v2 · HTML/CSS/JS vanilla sin build · tests `cargo test` en devcontainer Podman + `node --test tests/` en host · Flatpak manual (`packaging/build-flatpak.sh`).

**Spec:** [docs/superpowers/specs/2026-12-09-presupuesto-design.md](../specs/2026-12-09-presupuesto-design.md) · **Rama:** `presupuesto` (desde `poc-tauri-mcp`; la PR de la PoC sigue abierta).

## Global Constraints

- Importes en céntimos enteros en DB (`CHECK > 0` donde aplique); euros como texto en UI/MCP, convertidos una sola vez (`parse_amount_to_cents`). Nunca floats.
- Ninguna lógica fuera de `neifinance-core`: MCP y Tauri solo envuelven; UI solo pinta.
- Lecturas puras: `budget_view`/`list_*` **no crean filas** (ni meses ni items). Solo las mutaciones persisten (llaman a `ensure_month`).
- Todo mes es editable (pasado, vigente, futuro), plan y datos reales.
- `validate_new_tx` antes de abrir la DB en altas (regla existente, intacta).
- Dedup por huella existente intacto; al reetiquetar en `assign_unassigned` se recalcula `id`/`fingerprint` y colisión = fusión (descartar la reetiquetada).
- UI: datos solo vía `textContent`; sin cookies/`localStorage`; oscuro solo por `@media (prefers-color-scheme: dark)`; polling cada 2 s reusando la firma anti-repintado existente (extenderla a la vista de presupuesto si hace falta: repintar solo si cambia la firma).
- Sin toolchain en el host: builds/tests solo vía `./scripts/in-dev.sh` (Podman, volumen `:z`). Node en host solo para `node --test tests/` (ya presente).
- **Al probar con la app en el escritorio del autor: lanzarla con `timeout`, cerrarla al acabar (por PID) y verificar con `pgrep` que no queda ninguna instancia abierta.** No acumular ventanas.

## Review Focus

1. Mirar un mes futuro (UI ‹ › o `get_budget`) **no crea** filas en `budget_months`/`budget_items` — la cadena de copia no se contamina.
2. Renombrar un concepto deja su histórico real visible en «Sin asignar», nunca perdido ni contado dos veces.
3. `apply_actuals_to_plan` con plan vacío no inventa conceptos; con sueldo real > 0 sí fija `salary_cents` (los objetivos no quedan con el sueldo copiado).
4. `assign_unassigned` cuya huella nueva colisiona con una fila existente fusiona sin duplicar el total (suma de categorías asignadas = suma real).
5. Mes con ingresos planificados 0: objetivo 0, % consumido 0, sin división por cero ni NaN en UI.

---

### Task 1: Core — esquema presupuesto + vista calculada (lectura pura)

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (tablas en `open_db`; tipos y `budget_view` nuevos)
- Test: tests inline en el mismo fichero

**Interfaces:**
- Consumes: `open_db` existente (Task 2 le añade tablas, no cambia su firma).
- Produces:
  - Tablas: `budget_months(month TEXT PK, salary_cents INTEGER NOT NULL DEFAULT 0)`, `budget_items(id TEXT PK, month TEXT NOT NULL, section TEXT NOT NULL, name TEXT NOT NULL, planned_cents INTEGER NOT NULL CHECK(planned_cents>0))`, `equivalences(id TEXT PK, pattern TEXT NOT NULL, concept_name TEXT NOT NULL, section TEXT NOT NULL)`.
  - `pub struct BudgetItemView { section: String, name: String, planned_cents: i64, real_cents: i64 }`
  - `pub struct BucketView { section: String, target_cents: i64, planned_cents: i64, real_cents: i64, consumed_pct: i64, remaining_cents: i64 }`
  - `pub struct UnassignedGroup { category: String, kind: String, total_cents: i64, count: i64 }`
  - `pub struct BudgetView { month: String, salary_planned_cents: i64, salary_real_cents: i64, planned_income_cents: i64, items: Vec<BudgetItemView>, buckets: Vec<BucketView>, unassigned: Vec<UnassignedGroup> }`
  - `pub fn budget_view(conn: &Connection, month: &str) -> Result<BudgetView, String>` — valida formato `YYYY-MM` (mes 01–12); resuelve plan efectivo sin escribir; match real por `normalize(category)` + kind coherente con la sección; objetivo = `planned_income * pct / 100` entero; `consumed_pct = real*100/target` (0 si target 0); `remaining = target - real`.
  - `pub fn current_month(conn: &Connection) -> Result<String, String>` (`strftime('%Y-%m','now')`).

- [x] **Step 1: Tests que fallan** — (a) vista vacía: todo a 0, buckets con target 0, y `budget_months`/`budget_items` siguen vacías tras leer; (b) copia: mes 2026-12 con sueldo 180000 e item needs/Alquiler 75000 → vista 2027-01 muestra lo mismo sin crear fila de 2027-01; (c) match real: txs income «Sueldo» 180000, expense «Alquiler» 75000, expense «Comida» sin concepto → items/servicios: sueldo real 180000, Alquiler real 75000, Comida en unassigned; (d) objetivos: ingresos plan 225000 → targets 112500/67500/45000, % y remaining correctos; (e) kind incoherente (income con categoría «Alquiler») cae en Sin asignar, no en el concepto.
- [x] **Step 2: Run → FAIL.** `./scripts/in-dev.sh 'cargo test -p neifinance-core'`
- [x] **Step 3: Implementar** esquema + `budget_view` + `current_month` (matching en Rust sobre las filas del mes; los totales reales salen de `transactions`).
- [x] **Step 4: Run → PASS.** Commit: `feat(presupuesto): core budget schema and pure budget view`

### Task 2: Core — mutaciones de presupuesto y equivalencias

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs`
- Test: tests inline

**Interfaces:**
- Consumes: Task 1 (esquema, `budget_view`, `normalize`, `fingerprint*`).
- Produces:
  - `pub fn set_salary(conn, month: &str, amount_text: &str) -> Result<(), String>` (ensure_month + parse; acepta 0 a diferencia de gastos).
  - `pub fn upsert_budget_item(conn, month, section, name, amount_text) -> Result<(), String>` — valida sección ∈ {income_extra, needs, wants, savings}, nombre no vacío tras trim, nombre normalizado ≠ `sueldo`, sin duplicado normalizado en otra sección del mismo mes; upsert por id determinista de la spec.
  - `pub fn delete_budget_item(conn, month, section, name) -> Result<(), String>`
  - `pub struct ApplySummary { updated_items: usize, salary_updated: bool, unassigned_groups: usize }`
    `pub fn apply_actuals_to_plan(conn, month) -> Result<ApplySummary, String>` — ensure_month; salary si real > 0; planned=real por item con real > 0.
  - `pub struct Equivalence { id: String, pattern: String, concept_name: String, section: String }`
    `list_equivalences(conn)`, `upsert_equivalence(conn, pattern, concept_name, section)` (patrón no vacío tras trim; id determinista), `delete_equivalence(conn, pattern, section)`.
  - `pub struct AssignSummary { retagged: usize, merged: usize, created_item: bool }`
    `pub fn assign_unassigned(conn, month, from_category, concept_name, section) -> Result<AssignSummary, String>` — ámbito solo `month`; actualiza `category` de los movimientos de ese mes con esa categoría+kind coherente, recalcula `id`/`fingerprint` (con sonda legada vía `existing_id`), colisión → borra la reetiquetada y cuenta `merged`; crea item en el plan del mes si falta (planned = total real asignado); guarda equivalencia patrón=`from_category` (texto tal cual) → concepto/sección, idempotente.

- [x] **Step 1: Tests que fallan** — set_salary/upsert/delete persisten y `ensure_month` copia del anterior solo al escribir; upsert rechaza nombre duplicado entre secciones y nombre `sueldo`; apply_actuals fija planned=real y salary, y no inventa items en mes vacío; equivalencias upsert/delete idempotentes y patrón vacío rechazado; assign: retag solo del mes dado (otro mes intacto), huella recalculada (reimportar lo mismo deduplica), colisión fusiona sin perder el total, item creado con planned=real, equivalencia guardada.
- [x] **Step 2: Run → FAIL.** **Step 3: Implementar.** **Step 4: Run → PASS.**
- [x] **Step 5: Commit:** `feat(presupuesto): core budget mutations, equivalences, assign and apply-actuals`

### Task 3: MCP — herramientas de presupuesto (14 en total)

**Files:**
- Modify: `crates/neifinance-mcp/src/main.rs`
- Modify: `crates/neifinance-mcp/tests/contract.rs` (escenario presupuesto + conteo exacto de herramientas)
- Modify: `scripts/mcp-smoke.sh` (su aserción «exactamente 4 herramientas» pasa a 14 en esta misma tarea)

**Interfaces:**
- Consumes: Tasks 1–2 (core tal cual).
- Produces herramientas (nombres exactos): `get_budget{month?}`, `set_salary{month, amount}`, `upsert_budget_item{month, section, name, amount}`, `delete_budget_item{month, section, name}`, `apply_actuals_to_plan{month}`, `list_equivalences{}`, `upsert_equivalence{pattern, concept_name, section}`, `delete_equivalence{pattern, section}`, `list_unassigned{month?}`, `assign_unassigned{month, from_category, concept_name, section}`. Mes por defecto: `current_month` del core. Errores como hasta ahora: `isError` + texto, nada escrito si la validación falla (pre-validar con core).

- [x] **Step 1: Extender el test de contrato** — lista exacta de 14 herramientas (como conjunto); escenario: set_salary 1800 `2026-12`, upsert needs Alquiler 750, add_transaction expense Alquiler, get_budget refleja plan/real/objetivos, add_transaction con categoría SEGCAIXA → list_unassigned lo muestra → assign_unassigned crea item+equivalencia → get_budget ya lo cuenta en Necesidades; apply_actuals_to_plan fija planned a real.
- [x] **Step 2: Run → FAIL.** **Step 3: Implementar las 10 herramientas y actualizar el conteo del smoke a 14.** **Step 4: Run → PASS** (`cargo test -p neifinance-mcp` + `bash scripts/mcp-smoke.sh` OK).
- [x] **Step 5: Commit:** `feat(presupuesto): MCP budget and equivalence tools`

### Task 4: Tauri + UI — shell por pestañas y pantalla Presupuesto (layout B)

**Files:**
- Modify: `src-tauri/src/main.rs` (comandos espejo de Task 3, mismos nombres de payload)
- Modify: `ui/index.html` (shell con nav; sección Presupuesto completa; Movimientos queda como segunda pestaña reusando su markup/lógica actual)

**Interfaces:**
- Consumes: Tasks 1–3 (contrato de herramientas/payloads).
- Produces comandos: `get_budget{month}`, `set_salary{month, amount}`, `upsert_budget_item{month, section, name, amount}`, `delete_budget_item{month, section, name}`, `apply_actuals_to_plan{month}`, `list_equivalences{}`, `upsert_equivalence{pattern, concept_name, section}`, `delete_equivalence{pattern, section}`, `list_unassigned{month}`, `assign_unassigned{month, from_category, concept_name, section}`.
- UI Presupuesto (tokens del mockup: `--bg/--surface/--ink/--accent/--expense/--radius`, oscuro por media query):
  - Cabecera: selector ‹ mes ›, resumen de ingresos del plan (sueldo + extras, editables inline), botón «Convertir datos reales en plan».
  - Tres tarjetas (Necesidades/Caprichos/Ahorro): nombre+%, objetivo €, barra, tres datos (% consumido, quedan/faltan, exceso si lo hay en rojo), lista de conceptos (nombre, plan, real, diferencia), botón «+ concepto» por tarjeta (fila inline nombre+importe), borrar concepto (×).
  - Ingresos adicionales: lista editable igual (nombre + importe) en la cabecera de ingresos.
  - Panel «Sin asignar» bajo las tarjetas: grupos categoría/kind/total/count con acción Asignar (selector de concepto existente o nuevo nombre + sección) que llama a `assign_unassigned`.
  - Polling 2 s + foco solo con la pestaña Presupuesto activa, repintando solo si cambia la firma de la vista.

- [x] **Step 1: Test de contrato HTML/JS mínimo** — extender `tests/ui.test.mjs` con: existen los ids de la shell (`tab-presupuesto`, `tab-equivalencias`, `tab-movimientos`) y el handler de presupuesto referencia `get_budget`/`apply_actuals_to_plan` (presencia literal, sin ejecutar DOM).
- [x] **Step 2: Run → FAIL** (node). **Step 3: Implementar comandos + UI.** **Step 4:** `cargo build` en contenedor OK + `node --test tests/` PASS.
- [x] **Step 5: Commit:** `feat(presupuesto): tauri commands and budget tab UI (layout B)`

### Task 5: UI — pestaña Equivalencias + cierre de la shell

**Files:**
- Modify: `ui/index.html`, `tests/ui.test.mjs`

**Interfaces:**
- Consumes: Task 4 (shell, comandos `list/upsert/delete_equivalence`).
- Produces: pestaña Equivalencias con tabla (patrón → concepto · sección), alta inline (texto del extracto, concepto, sección) y borrado; nota «el agente mantiene esta tabla vía MCP; los cambios se aplican al asignar/importar». Movimientos conserva comportamiento actual (lista, alta, polling).

- [x] **Step 1: Test node** — ids de equivalencias presentes en el HTML. **Step 2: Run → FAIL.** **Step 3: Implementar.** **Step 4: PASS** (node + build contenedor).
- [x] **Step 5: Commit:** `feat(presupuesto): equivalences tab UI`

### Task 6: Verificación en vivo, Flatpak, docs y subida

**Files:**
- Modify: `AGENTS.md` (contrato MCP ampliado, comandos), `docs/poc-unsloth-test.md` (nota del nuevo flujo de presupuesto), este plan (marcar casillas).
- Re-generar: `neifinance.flatpak` (gitignorado), `.codebase-memory/graph.db.zst` (re-indexar con persistencia).

- [x] **Step 1:** Suite completa: `./scripts/in-dev.sh 'cargo test --workspace'` + `node --test tests/` + `bash scripts/mcp-smoke.sh` (el smoke sigue pasando con 14 herramientas: si asserta lista exacta de 4, actualizarlo a conjunto esperado nuevo).
- [x] **Step 2:** `cargo build --release` en contenedor → `./packaging/build-flatpak.sh` → `flatpak install --user --reinstall`.
- [x] **Step 3: Verificación en vivo con limpieza:** lanzar la app con `timeout`, alta manual por MCP de un par de movimientos + equivalencia, captura con `spectacle` comprobando tarjetas B, Sin asignar vacío tras asignar, `apply_actuals_to_plan` por botón; **cerrar la app por PID y comprobar con `pgrep` que no queda ninguna ventana**; borrar filas de prueba de la DB del sandbox. *(Desviaciones anotadas por el revisor de Task 6: «Sin asignar» no quedó vacío —las 3 filas preexistentes del autor, correctamente intactas— y el botón se ejercitó vía MCP, no por clic en UI.)*
- [ ] **Step 4:** Re-indexar codebase-memory con persistencia; commit(s) docs/artefacto; `git push` de la rama `presupuesto` y PR contra `poc-tauri-mcp`. (Lo ejecuta el controlador tras Task 6.)

## Self-review (spec ↔ plan)

- Spec §decisiones → Tasks 4–5 (UI B, pestañas, sin asignar, botón); §modelo → Tasks 1–2; §herramientas → Task 3 (+espejo Tauri en 4); riesgos spec 1–5 → Review Focus con test en Tasks 1–2.
- Tipos consistentes: `BudgetView/BucketView/BudgetItemView/UnassignedGroup/Equivalence/ApplySummary/AssignSummary` y nombres de herramienta nacen en Tasks 1–3 y no se renombran en 4–5. `month` siempre `YYYY-MM` string.
- Fuera de la spec a propósito: nada de importación CSV (Task 3 solo expone operaciones; el flujo de extractos es entrega posterior).
