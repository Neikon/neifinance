# Sección en movimientos Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Cada movimiento guarda su sección (`ingresos|needs|wants|savings|non_countable|null`), Presupuesto suma por sección+categoría con «Otros» y «Sin asignar» plano, desaparecen el sueldo especial, `income_extra`, la categoría «No contable» y las equivalencias como lógica de la app, y el MCP queda en 19 herramientas.

**Architecture:** Todo el comportamiento vive en `neifinance-core` (esquema, migración en `open_db`, `budget_view`, backups); MCP y Tauri son envoltorios finos que solo validan antes de abrir la DB y delegan; la UI pinta lo que `get_budget`/listados devuelven. La sección no entra en la huella de dedupe.

**Tech Stack:** Rust (rusqlite, rmcp, Tauri v2), SQLite, HTML/CSS/JS vanilla sin build, tests en el devcontainer (`./scripts/in-dev.sh`), node para tests de UI.

**Spec:** `docs/superpowers/specs/2026-12-15-movimientos-seccion-design.md`

## Global Constraints

- Dinero solo en céntimos enteros; euros solo como texto vía `parse_amount_to_cents`/`parse_planned_cents`. Importe inválido ⇒ error sin escribir.
- Huella intacta: `date|type|amount_cents|category_norm|note_norm`; la sección **no** entra. Cambiar solo la sección no cambia el `id`.
- Valores de sección de movimiento: `ingresos` (solo `income`), `needs|wants|savings` (solo `expense`), `non_countable` (ambos tipos), `null` = sin asignar. Secciones de plan/equivalencia: solo `ingresos|needs|wants|savings`.
- `non_countable` nunca suma: ni `summary`, ni bloques, ni número grande, ni «Sin asignar». Sin conceptos de plan.
- Contrato MCP final: 19 herramientas exactas, sin `set_salary` ni `assign_unassigned`. Stdio limpio: nada a stdout salvo JSON-RPC; errores ⇒ tool error legible, nunca panic.
- Compilar/testear Rust solo en devcontainer: `./scripts/in-dev.sh 'cargo test --workspace'`. UI: `node --test tests/` en el host y e2e con `./scripts/in-dev.sh 'npm install --cache /tmp/npm-cache && HOME=/tmp node tests/e2e-ui.mjs'` (primera vez). Smoke MCP: `bash scripts/mcp-smoke.sh`.
- UI segura: datos solo por `textContent`, sin `innerHTML` con datos, sin storage web, sin CDNs.
- No commits de `target/`, `.cargo-home/`, `*.flatpak`, DBs. Push/PR solo a petición expresa (no hacer).
- Actualizar en el commit de implementación: `AGENTS.md`, `docs/poc-unsloth-test.md` y reindexar el grafo con persistencia.

## Review Focus

- Backup antiguo (sin columna `section`, con `salary_cents`, secciones `income_extra`/`salary`) fusionado en DB nueva: totales de Presupuesto idénticos a los del backup, sin filas perdidas ni duplicadas.
- Movimiento creado *después* de migrar con `category: "No contable"` o `"sueldo"` y sin sección: comportamiento normal (sin asignar / «Otros»), nunca trato mágico heredado.
- Movimiento con `effective_date` en otro mes cuyo plan difiere: la vista real (MCP) no cambia de totales tras migrar; la vista efectiva puede reclasificarlo a «Otros» (excepción documentada, con test).
- Concepto creado por el usuario llamado literalmente «Otros»: su fila fusiona originario + sintético, sin duplicar cabecera ni movimientos en la UI.
- Cliente/agente antiguo que llame a `set_salary`/`assign_unassigned` o mande secciones incoherentes: error legible de herramienta/comando y cero escritura.

---

### Task 1: Core — sección en movimientos (tipos, validación, CRUD)

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (NewTx/Tx:9-48, validate_new_tx:370-382, add/update/delete/restore/list:384-564, validate_deleted_tx:493-513)
- Test: tests en el mismo `lib.rs` (módulo `#[cfg(test)]`)

**Interfaces:**
- Produces: `NewTx.section: Option<String>` (`#[serde(default)]`), `Tx.section: Option<String>`; `pub fn validate_tx_section(section: Option<&str>, kind: &str) -> Result<Option<String>, String>` (normaliza trim+minúsculas; `None` ⇒ `Ok(None)`; valor fuera del conjunto o tipo incoherente ⇒ `Err`; `Some("")` ⇒ `Err`).
- Consumes: nada nuevo.

- [ ] **Step 1: Tests que fallan**

```rust
#[test]
fn section_must_be_coherent_with_kind_and_keeps_id_when_only_section_changes() {
    let c = open_db_mem();
    let mut t = tx("2026-12-01", "expense", "10", "Ryuu");
    t.section = Some("income".into()); // valor inexistente
    assert!(add_transaction(&c, &t, "manual").is_err());
    t.section = Some("ingresos".into()); // ingreso-section con gasto
    assert!(add_transaction(&c, &t, "manual").is_err());
    t.section = Some("needs".into());
    let id = match add_transaction(&c, &t, "manual").unwrap() { AddOutcome::Inserted(id) => id, _ => panic!() };
    let mut moved = t.clone(); moved.section = Some("wants".into());
    let updated = update_transaction(&c, &id, &moved).unwrap();
    assert_eq!(updated.id, id); // la sección no entra en la huella
    assert_eq!(updated.section.as_deref(), Some("wants"));
}
```

- [ ] **Step 2: Verificar que falla**

Run: `./scripts/in-dev.sh 'cargo test --workspace section_must_be_coherent'`
Expected: FAIL (campo `section` inexistente / aserciones).

- [ ] **Step 3: Implementar**

Añadir `section` a `NewTx`/`Tx`; `validate_tx_section` y llamada desde `validate_new_tx` y `validate_deleted_tx`; columna `section TEXT` en el `CREATE TABLE` y `ALTER TABLE ... ADD COLUMN` si falta (patrón `effective_date`, líneas 193-203); incluir `section` en INSERT/UPDATE/SELECT de add/update/delete/restore/list. No tocar fingerprint ni `budget_view` todavía.

- [ ] **Step 4: Verificar**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS (suite existente + test nuevo; `section: None` por defecto en helpers de test).

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs
git commit -m "Añade sección a los movimientos en core"
```

### Task 2: Core — migración de esquema, vocabulario y `budget_view`

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (`open_db`:166-263, `summary`:590-608, vistas:610-686, `budget_view_dated`:790-1000, validaciones de sección/concepto:1023-1061, `ensure_month_conn`:1114-1161, `set_salary`:1207-1218, `apply_actuals`:1283-1335, `assign_unassigned*`+`validate_assign_unassigned`+`AssignSummary`:1410-1571)
- Test: mismo `lib.rs`

**Interfaces:**
- Produces: `BudgetView { month, planned_income_cents, items, buckets, unassigned: Vec<BudgetMovementView>, non_countable }` (sin `salary_*`); `BudgetMovementView` gana `kind: String`; `ApplySummary { updated_items, unassigned_count }`; `validate_budget_section`/`validate_equivalence_section` aceptan solo `ingresos|needs|wants|savings`; eliminados `set_salary`, `assign_unassigned(_dated)`, `validate_assign_unassigned`, `AssignSummary`, `UnassignedGroup`, `NON_COUNTABLE_CATEGORY`, `is_non_countable_category`, `validate_equivalence_concept` (los wrappers pasan a `validate_concept_name`, que ya no rechaza «sueldo»); `section_kind`: `ingresos→income`, resto igual.
- Consumes: `section` de Task 1; helper de relleno `backfill_sections(&Connection) -> Result<usize,String>` (también lo usará Task 3).

- [ ] **Step 1: Tests que fallan** (nombres exactos a crear/actualizar)

```rust
#[test] fn migration_backfills_sections_and_turns_salary_into_item() { /* DB vieja en memoria: salary_cents=180000, item income_extra, tx sueldo/Ryuu/No contable/intruso ⇒ secciones ingresos(Sueldo item creado)/needs/non_countable/null; ids intactos */ }
#[test] fn budget_view_otros_counts_in_section_and_unassigned_is_flat() { /* gasto needs sin concepto ⇒ item Otros planned 0 real>0 en buckets; gasto sin sección ⇒ unassigned plano con kind; ingreso ingresos categoría Extra sin concepto ⇒ Otros de ingresos */ }
#[test] fn non_countable_is_section_not_category() { /* category "teléfono" + section non_countable ⇒ fuera de summary/buckets; category "No contable" sin sección ⇒ ya no es non_countable */ }
#[test] fn incoherent_legacy_row_falls_to_unassigned_not_otros() { /* UPDATE directo section='ingresos' en gasto ⇒ unassigned */ }
#[test] fn dated_view_edge_tx_reclassified_but_real_view_totals_hold() { /* efectiva en otro mes con otro plan: real_view igual que antes de migrar */ }
```

- [ ] **Step 2: Verificar que fallan**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: FAIL (campos/funciones viejos).

- [ ] **Step 3: Implementar migración en `open_db`**

Orden: (a) crear/añadir columna `section`; (b) renombrar `budget_items.section`/`equivalences.section` `income_extra|salary→ingresos` recalculando ids (`budget_item_id`/`equivalence_id`); (c) por cada `budget_months.salary_cents>0` sin item (`month`,`ingresos`,nombre norm `sueldo`): insertar item «Sueldo» — nombre literal `Sueldo`; (d) recrear `budget_months` sin `salary_cents` (patrón `budget_items_new` líneas 242-261); (e) `backfill_sections`: reglas 1 `no contable→non_countable`, 2 ingreso `sueldo→ingresos`, 3 match concepto del plan del mes de **fecha real** (el suyo o anterior almacenado) con tipo coherente, 4 `NULL`. Idempotente: solo rellena filas con `section IS NULL` que cumplan regla (las ya migradas no se reescriben).
Después: reescribir `budget_view_dated` (precedencia: sección `non_countable` → apartado; sección `NULL` o tipo incoherente → `unassigned` plano; sección válida → concepto si match norm+sección+tipo, si no «Otros» sintético por sección —fusionado con un item real llamado «Otros» si existe—; `planned_income_cents` = suma `ingresos`), `summary` (`section IS DISTINCT FROM 'non_countable'` — en SQL: `NOT (section = 'non_countable')` cuidando NULLs: `COALESCE(section,'') <> 'non_countable'`), `apply_actuals_*` sin salario, `ensure_month_conn` sin salario, borrar funciones listed. Actualizar los ~48 tests existentes afectados (`salary_*`, `income_extra`, grupos, `tx()` helper con `section: None`).

- [ ] **Step 4: Verificar**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs
git commit -m "Migra el presupuesto a la sección en movimientos"
```

### Task 3: Core — backups (formato nuevo y traducción de antiguos)

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (`TX_COLUMNS`:1815-1817, `db_counts`:1819-1863, `SourceRows`/`read_source_rows`:2051-2151, `merge_backup`:2160-2300)
- Test: mismo `lib.rs` (tests de backup existentes:4025+)

**Interfaces:**
- Produces: `db_counts` exige en `budget_months` solo `month` (salario opcional al inspeccionar backups viejos); `SourceRows.transactions` gana `section: Option<String>` leída si la columna existe; `translate_section(&str) -> &str` (`income_extra|salary→ingresos`).
- Consumes: `backfill_sections` de Task 2 (misma firma, usable dentro de la tx de merge vía `&Connection`).

- [ ] **Step 1: Test que falla**

```rust
#[test]
fn merge_old_format_backup_translates_salary_sections_and_backfills() {
    // Construir backup viejo con SQL crudo (salary_cents, income_extra,
    // equivalencia salary, tx sin columna section): merge ⇒ item Sueldo
    // en ingresos, equivalencia en ingresos, tx sueldo/normal con sección
    // rellenada, totales de budget_view iguales a los del origen.
}
```

- [ ] **Step 2: Verificar que falla** — Run: `./scripts/in-dev.sh 'cargo test --workspace merge_old_format'` — Expected: FAIL.

- [ ] **Step 3: Implementar**

`read_source_rows`: `eff_expr` análogo para `section` (`NULL` si falta); `budget_months` leer `month` siempre y `salary_cents` si existe (si no, 0). `merge_backup`: insertar meses sin salario; traducir cada `budget_items.section`/`equivalences.section` con `translate_section` **antes** de comprobar duplicados e insertar (ids siempre recalculados, como ya se hace); por cada mes del origen con salario > 0 insertar item «Sueldo»/`ingresos` si no existe (cuenta como `budget_items_inserted`); insertar transacciones con su `section` tal cual (NULL en viejos) y, al final de la misma tx, llamar `backfill_sections(&tx)`. `inspect_backup`/`db_counts`: `TX_COLUMNS` no incluye `section` (opcional), `budget_months` want solo `["month"]`.

- [ ] **Step 4: Verificar** — Run: `./scripts/in-dev.sh 'cargo test --workspace'` — Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs
git commit -m "Traduce backups antiguos al fusionar"
```

### Task 4: MCP — contrato de 19 herramientas con `section`

**Files:**
- Modify: `crates/neifinance-mcp/src/main.rs` (imports, params:28-155, tools:192-430), `crates/neifinance-mcp/tests/contract.rs`, `scripts/mcp-smoke.sh`

**Interfaces:**
- Consumes: Task 1-2 (`NewTx.section`, `BudgetView` nuevo, sin `assign_unassigned*`/`set_salary`).
- Produces: herramientas finales (19): ping, add/update/delete/restore/list_transactions, get_summary, get_budget, upsert/delete_budget_item, apply_actuals_to_plan, list/upsert/delete_equivalences, list_unassigned, list/add/update/delete_portfolio_item. `UpdateTransactionParams.section` y `RestoreTransactionParams.section`: `Option<String>` con `#[serde(default)]`.

- [ ] **Step 1: Tests que fallan**

```rust
// contract.rs: tools/list == 19 nombres exactos sin set_salary/assign_unassigned;
// add_transaction con section="needs" aparece en list con section;
// add con section incoherente ⇒ isError y cero filas; get_budget sin salary_*.
```

- [ ] **Step 2: Verificar que falla** — Run: `./scripts/in-dev.sh 'cargo test --workspace --test contract'` — Expected: FAIL.

- [ ] **Step 3: Implementar**

Borrar `SetSalaryParams`, `AssignUnassignedParams` y sus `#[tool]`; `section` en update/restore params y paso a `NewTx`; descripciones actualizadas (add: mencionar `section` y coherencia; equivalencias: vocabulario `ingresos|needs|wants|savings`; get_budget: sin sueldo especial). `list_unassigned` devuelve `budget_view(...).unassigned` (plano). Validaciones previas a abrir DB se mantienen vía `validate_new_tx` (ya valida sección). Actualizar `scripts/mcp-smoke.sh` a 19 herramientas manteniendo aserciones ligadas a `id` (añadir una alta con `section` y cambio de sección con id estable si cabe sin alargar el smoke).

- [ ] **Step 4: Verificar**

Run: `./scripts/in-dev.sh 'cargo test --workspace'` y `bash scripts/mcp-smoke.sh`
Expected: PASS ambos.

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-mcp scripts/mcp-smoke.sh
git commit -m "Actualiza el contrato MCP a 19 herramientas con sección"
```

### Task 5: Tauri — comandos alineados con el nuevo core

**Files:**
- Modify: `src-tauri/src/main.rs` (imports, comandos `set_salary`:105, `list_unassigned`:206, `assign_unassigned`:212-229, registro en `invoke_handler`:~322)

**Interfaces:**
- Produces: lista de comandos invocables por la UI sin `set_salary` ni `assign_unassigned`; `list_unassigned(month) -> Vec<BudgetMovementView>`.

- [ ] **Step 1:** Sin test nuevo propio: el contrato queda fijado por los tests de core/MCP y los de UI de Task 6. Verificación = compilación en Task 6.

- [ ] **Step 2: Implementar**

Borrar comandos y su registro; `list_unassigned` devuelve `Vec<BudgetMovementView>`; equivalencias: sustituir `validate_equivalence_concept` por `validate_concept_name`; limpiar imports (`AssignSummary`, `UnassignedGroup`, `validate_assign_unassigned`).

- [ ] **Step 3: Verificar** — Run: `./scripts/in-dev.sh 'cargo test --workspace'` — Expected: PASS (el workspace incluye `src-tauri` si compila en el contenedor; si no, `cargo build` del paquete según AGENTS.md).

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/main.rs
git commit -m "Alinea los comandos Tauri con el nuevo core"
```

### Task 6: UI — columna de sección, Ingresos, «Otros», «Sin asignar» plano

**Files:**
- Modify: `ui/index.html` (HTML salario:449-496, tabs/formularios:567-660, `renderMovements`:1218+, labels de sección:1489-1495, filas de concepto:1597-1800, `renderBudget`:1913-2560, handlers de sueldo:2682-2760, equivalencias:2844-3065, undo:880-960), tests en `tests/` (node) y `tests/e2e-ui.mjs` según aserciones existentes.

**Interfaces:**
- Consumes: `Tx.section`, `BudgetView` nuevo de Task 2/5.
- Produces: `SECTION_LABELS = { ingresos:"Ingresos", needs:"Necesidades", wants:"Caprichos", savings:"Ahorro", non_countable:"No contable" }`; selector `<select id="tx-section">` con valores `""`(Sin asignar)/`ingresos`/`needs`/`wants`/`savings`/`non_countable`.

- [ ] **Step 1: Tests que fallan**

```js
// e2e-ui.mjs (o test node equivalente): la lista muestra "Necesidades / Ryuu / pienso";
// alta con sección No contable y categoría teléfono se guarda y no suma;
// Presupuesto muestra bloque Ingresos con concepto Sueldo, fila Otros con su
// movimiento, y Sin asignar como lista plana del mes (sin formulario de asignación).
```

- [ ] **Step 2: Verificar que fallan** — Run: `node --test tests/` — Expected: FAIL en las aserciones nuevas.

- [ ] **Step 3: Implementar por zonas**

1. HTML: quitar bloque de sueldo (input `salary-input`, CTA «Escribir sueldo»), quitar `value="salary"` del select de equivalencias y renombrar `income_extra`→`ingresos` («Ingresos») en selects; añadir selector `tx-section` al alta/edición de movimientos.
2. `renderMovements` y fila de edición: columna sección (`SECTION_LABELS[tx.section] ?? "Sin asignar"`), rellenar selector al editar, enviar `section: value || null`; filtro «Ver no contables» por `tx.section`; quitar texto de ayuda de equivalencias/categoría reservada en el alta (sustituir por ayuda breve de sección); quitar sugerencias de equivalencias (`knownConcepts` solo desde `view.items`; borrar preview de equivalencias del alta de movimientos).
3. `renderBudget`: borrar toda la lógica `salary_*` (input, ratio, CTA, handlers, undo `type:"salary"`); Ingresos como sección más con `signedCents` para `section==="ingresos"`; textos del número grande con totales de ingresos; «Otros» se pinta como item normal (el sintético viene de core); «Sin asignar» plano: una fila por movimiento (`BudgetMovementView` con `kind`) reutilizando el render de detalle y lápiz existentes, sin grupos ni formulario `assign_unassigned`; borrar handlers de asignar (UI ≈2216-2560 y 3027) y el comando invocado.
4. Equivalencias: solo cambia el vocabulario de sección. Undo de equivalencias/sueldo: eliminar rama `salary`, mantener el resto.

- [ ] **Step 4: Verificar**

Run: `node --test tests/` y `./scripts/in-dev.sh 'npm install --cache /tmp/npm-cache && HOME=/tmp node tests/e2e-ui.mjs'`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add ui/index.html tests
git commit -m "Muestra la sección en Movimientos y el nuevo Presupuesto"
```

### Task 7: Documentación, smoke final y reindexado

**Files:**
- Modify: `AGENTS.md`, `docs/poc-unsloth-test.md`, `scripts/mcp-smoke.sh` (si quedó algo de Task 4)

- [ ] **Step 1:** Actualizar `AGENTS.md`: estado (novedad), contrato MCP (19 herramientas, `section` en tx, `get_budget` sin `salary_*`, `unassigned` plano, `apply_actuals` nuevo resumen), API pública de core (fuera `set_salary`/`assign_unassigned`/`validate_assign_unassigned`/`validate_equivalence_concept`/`NON_COUNTABLE_CATEGORY`/`is_non_countable_category`; entra `validate_tx_section`), reglas duras si cambia alguna redacción (huella: aclarar que la sección no entra), y conteo de tests.
- [ ] **Step 2:** Actualizar la tabla/herramientas en `docs/poc-unsloth-test.md` (19 herramientas).
- [ ] **Step 3: Verificación completa**

Run: `./scripts/in-dev.sh 'cargo test --workspace'` ; `node --test tests/` ; `bash scripts/mcp-smoke.sh`
Expected: todo PASS.

- [ ] **Step 4:** Reindexar el grafo (`index_repository` con `persistence: true` vía codebase-memory) y commitear el `.zst` junto con la documentación en el mismo commit.

```bash
git add AGENTS.md docs/poc-unsloth-test.md .codebase-memory/graph.db.zst .codebase-memory/artifact.json
git commit -m "Actualiza la documentación al nuevo modelo de secciones"
```
