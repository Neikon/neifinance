# Orden de conceptos en Presupuesto — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (elección del autor vía «implementalo» + mockup aprobado). Steps use checkbox (`- [ ]`) syntax.

**Goal:** En la pestaña Presupuesto, cada sección puede ordenarse por € planeado/real o A–Z (vista temporal) y reordenarse a mano arrastrando un icono ↕, persistiendo ambos.

**Architecture:** El orden manual pasa a ser una columna `sort_order` en `budget_items` (migración aditiva en `open_db`); el core expone `reorder_budget_items` y la app Tauri un comando espejo. El orden por €/A–Z es solo presentación en la UI, con el modo por sección guardado en `ui-settings.json` (`budget_sort`). Sin herramienta MCP nueva: el contrato sigue en 19.

**Tech Stack:** Rust (core, rusqlite), Tauri v2, HTML/CSS/JS vanilla en `ui/index.html`, tests node + e2e Playwright.

**Spec:** mockup aprobado en chat (2026-12-15): selector junto a «+ concepto» a la izquierda; icono ↕ polivalente (arrastrar + ↑/↓ teclado) al principio de fila; «Otros» sintético siempre último y sin icono.

## Global Constraints

- Dinero en céntimos; el orden no toca importes ni la huella de movimientos.
- `sort_order` es presentación: nunca entra en la huella ni en `id` de concepto.
- UI: datos solo vía `textContent`/`h()`; preferencias en backend, sin storage web.
- Compilar/testear solo en el devcontainer (`./scripts/in-dev.sh`); node en el host.
- Cambio de contrato core ⇒ actualizar `AGENTS.md` en el mismo commit; push/PR/merge solo a petición del autor.

## Review Focus

- DB antigua sin `sort_order`: el orden visible no cambia al migrar (backfill por `rowid`).
- Reordenar con lista que no coincide con los conceptos del mes/sección: error sin escribir nada.
- Arrastre en curso mientras un refresco repinta Presupuesto: el commit sale de la lista viva, nunca de una captura anterior.
- Backup antiguo (sin columna) al fusionar: los conceptos nuevos van tras los existentes, en su orden de origen.
- Modo por € activo: el icono ↕ no debe arrastrar (evita pelearse con el orden manual guardado).

---

### Task 1: Core — `sort_order`, migración y `reorder_budget_items`

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (esquema ~316, migración ~487, `budget_view_dated` ~1047, `ensure_month_conn` ~1326, `upsert_budget_item` ~1404, merge ~2256, `read_source_rows` ~2145, tests)

**Interfaces:**
- Produces: `pub fn reorder_budget_items(conn: &Connection, month: &str, section: &str, names: &[String]) -> Result<(), String>` — valida mes/sección; `names` debe ser exactamente el conjunto de conceptos del mes/sección (comparación normalizada); en una transacción fija `sort_order` = índice. Error ⇒ cero escritura.
- `budget_view_dated` y `effective_plan_items` ordenan `ORDER BY sort_order ASC, rowid ASC`.
- Alta nueva en `upsert_budget_item`: `sort_order = MAX+1` del grupo (mes, sección); actualización conserva.
- Copia de mes (`ensure_month_conn`) lee en orden `sort_order` y copia el valor.
- Merge: lee origen en `sort_order, rowid` si la columna existe; inserta con `MAX(destino)+1` secuencial por grupo.
- Export/import «Reemplazar» no cambia (la columna viaja con el fichero; `open_db` migra).

- [ ] Tests que fallan: reorder cambia `budget_view`; alta nueva va última y editar importe no mueve; mismatch no escribe; migración desde esquema viejo conserva orden de inserción; copia de mes conserva orden; merge de backup viejo añade al final; `budget_sort` en `UiSettings` (default vacío, legacy sin campo = manual, modo/sección inválidos rechazados sin escribir).
- [ ] Implementar hasta verde: `./scripts/in-dev.sh 'cargo test --workspace'`.
- [ ] Commit: `feat(core): orden manual de conceptos con sort_order`.

### Task 2: Tauri — comando `reorder_budget_items`

**Files:**
- Modify: `src-tauri/src/main.rs` (import, comando tras `delete_budget_item`, registro en `invoke_handler!`)

**Interfaces:**
- Consumes: Task 1. Produces: `#[tauri::command] fn reorder_budget_items(month: String, section: String, names: Vec<String>) -> Result<(), String>` con validación previa (mes, sección, nombres no vacíos).

- [ ] Compila con la suite; smoke MCP intacto (19 herramientas).
- [ ] Commit junto a la Task 3.

### Task 3: UI — selector por sección, icono ↕ arrastrable y modos €/A–Z

**Files:**
- Modify: `ui/index.html` (CSS `.crow`/`.foot`/`.drag-handle`, `itemRow` ~1687, pie de bucket ~2072, `sortBudgetItems` puro)
- Test: `tests/ui.test.mjs` (extrae `sortBudgetItems` y lo ejercita), `tests/e2e-ui.mjs` (mock del comando nuevo + escenario teclado ↑/↓)

**Interfaces:**
- Consumes: Task 2; `uiSettings.budget_sort` (mapa sección→modo, default `manual`).
- `sortBudgetItems(items, mode)`: pura; `manual` devuelve tal cual; €/A–Z ordenan una copia; el sintético «Otros» va siempre último.
- Pie de cada bucket: `.foot` flex — izquierda selector `Orden:` + pista, derecha `+ concepto`.
- Icono ↕ en `itemRow` (salvo sintético): botón con `pointerdown`→`draggable`, `dragover` inserta antes/después, `dragend` recolecta nombres de la lista viva e invoca `reorder_budget_items`; ↑/↓ con foco hacen lo mismo vía array. Desactivado si el modo de su sección no es `manual`.
- Ingresos usa el mismo `itemRow`: arrastra igual; su selector no se añade (fuera del mockup aprobado).

- [ ] Tests que fallan primero (node: modos y «Otros» último; e2e: tecla ↓ reordena y persiste vía mock).
- [ ] Implementar hasta verde: `node --test tests/` + e2e en devcontainer.
- [ ] Commit: `feat(ui): ordenar conceptos por € o arrastrando`.

### Task 4: Docs y cierre

- `AGENTS.md`: estado del hito + API core (`reorder_budget_items`, `budget_sort`) en el mismo commit; sin cambio de herramientas MCP.
- Reindexar codebase-memory con persistencia y commitear el `.zst`.
- Verificación: suite completa, smoke MCP, e2e; sin push (espera al autor).
