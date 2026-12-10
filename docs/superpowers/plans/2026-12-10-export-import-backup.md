# Exportar, importar y copia automática — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Desde un «Acerca de» en Ajustes, exportar/importar la base SQLite completa con el selector del sistema (importar pregunta: fusionar/reemplazar/cancelar) y copiar automáticamente al abrir/cerrar cuando pasen los días configurados.

**Architecture:** Toda la lógica (instantánea consistente, validación, fusión transaccional, reemplazo con red `pre-import`, configuración y temporizador) vive en `neifinance-core` sobre rusqlite —mismo core para app y MCP, sin herramientas MCP nuevas—; `src-tauri` solo añade comandos finos, el plugin de diálogo y los ganchos de arranque/cierre; la UI vanilla añade la pestaña Ajustes. La configuración automática es un fichero JSON hermano de la DB (no viaja en la copia portable ni pisa ajustes locales al importar).

**Tech Stack:** Rust (rusqlite 0.32 bundled, serde 1), Tauri v2 (+ `tauri-plugin-dialog` 2), HTML/CSS/JS vanilla sin build, tests `cargo test --workspace` en devcontainer Podman (`./scripts/in-dev.sh`), `node --test tests/` y E2E `tests/e2e-ui.mjs` en el host/contenedor según `AGENTS.md`.

**Spec:** [docs/superpowers/specs/2026-12-10-export-import-backup-design.md](../specs/2026-12-10-export-import-backup-design.md)

## Global Constraints

- Dinero en céntimos enteros y huella existente: la importación no redondea ni convierte nada; copia filas tal cual.
- Una sola lógica en `neifinance-core`; la capa Tauri no duplica reglas, solo envuelve. Sin herramientas MCP nuevas (el contrato sigue en 21; verificar con `bash scripts/mcp-smoke.sh`).
- Ruta de DB única por `db_path()`; la configuración automática vive en `backup-settings.json` junto a esa DB, nunca en la SQLite ni en `localStorage` (prohibido en UI).
- Intervalo de copia automática: entero 1–365 días (defecto 7); fuera de rango ⇒ error y no se guarda.
- Sin red y sin servicios en segundo plano: la app no sube nada a ninguna nube; solo copia/deja de copiar al abrir o al cerrar. Al cerrar, intento con límite de 3 s y abandono seguro —la app siempre abre y siempre cierra—.
- Flatpak con permisos mínimos: **no** añadir `filesystem=home` ni `share=network` en este hito aunque el portal falle entre sesiones (se registra el resultado, decisión del autor).
- Exportar escribe a temporal hermano y renombra al final: un destino preexistente bueno nunca queda sustituido por una copia parcial.
- Reemplazar: guarda `neifinance.db.pre-import-<YYYYMMDD-HHMMSS>` junto a la DB actual antes de sustituir; la UI avisa «Para el agente/MCP antes de reemplazar.» (autorizado por el autor el 2026-12-10 a cambio de no poner cerrojo entre procesos).
- UI y mensajes para el autor en español; datos de usuario solo vía `textContent`; sin CDN ni dependencias npm nuevas en la UI.
- Nada de `cargo`/`rustup` en el host: compilar/testear solo con `./scripts/in-dev.sh '…'`. Commits locales por tarea; push/PR/merges solo a petición expresa del autor. No commitear `target/`, `*.flatpak` ni DBs.

## Review Focus

1. Carpeta de nube lenta o colgada en la ruta automática: al cerrar, la app no se queda esperando más de 3 s, el destino nunca muestra una copia parcial como buena, la copia queda pendiente para la próxima apertura y el aviso se ve al abrir → tests: fallo de exportación no toca destino previo ni `last_success` (Tarea 1/3), corte por timeout en el cierre verificado en vivo (Tarea 4/6).
2. Importar la misma copia dos veces fusionando: la segunda vez inserta 0 filas nuevas en todas las tablas (nada se duplica, cartera incluida) → test de doble fusión (Tarea 2).
3. Copia anterior a la tabla `portfolio_items`: fusiona/reemplaza sin error creando lo que falta; nada de «incompatible» → test con fixture sin esa tabla (Tarea 1/2).
4. Fichero corrupto, no-SQLite o sin tabla `transactions` seleccionado por error: error legible y la DB actual queda con los mismos conteos → tests de rechazo sin escribir (Tarea 1/2).
5. Cierre/kill durante una exportación manual sobre un destino bueno anterior: el destino sigue siendo el anterior completo o pasa a ser el nuevo completo, nunca algo intermedio → test de fallo a mitad con destino centinela intacto (Tarea 1).

## File Structure

- Modify: `crates/neifinance-core/src/lib.rs` — tipos y funciones públicas de backup (`BackupInfo`, `MergeReport`, `BackupSettings`, `BackupOutcome`, `ImportPreview`), utilidades de tiempo ISO-8601, tests en el `mod tests` existente. Es el único fichero del core (patrón actual del repo; no se parte en módulos en este hito).
- Modify: `src-tauri/Cargo.toml` — dependencia `tauri-plugin-dialog = "2"` (y `Cargo.lock` regenerado por la build en devcontainer).
- Create: `src-tauri/capabilities/default.json` — permisos mínimos del diálogo (`dialog:allow-open`, `dialog:allow-save`) para la ventana `main`, solo si la verificación de la Tarea 4 muestra que sin él el plugin queda denegado.
- Modify: `src-tauri/src/main.rs` — 8 comandos Tauri nuevos + registro del plugin + gancho de cierre (3 s) en el bucle de eventos.
- Modify: `ui/index.html` — pestaña «Ajustes» con el «Acerca de» (versión, enlaces, exportar/importar, copia automática) y el diálogo de vista previa con fusionar/reemplazar/cancelar.
- Modify: `tests/ui.test.mjs` — forma de los invokes/ids nuevos. Modify: `tests/e2e-ui.mjs` — puente mockeado con `dialog` y `app.getVersion` falsos y flujos exportar/importar.
- Modify: `AGENTS.md` — API pública de core nueva y estado; el contrato MCP no cambia. Modify: spec — estado final con el resultado de la verificación del portal.

---

### Task 1: Core — instantánea (`export_db`), conteos e inspección (`inspect_backup`)

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (junto al resto de la API pública; tests en su `mod tests`)
- Test: tests en `crates/neifinance-core/src/lib.rs` (DBs temporales con `std::env::temp_dir`, patrón de `db_path_from` para funciones puras)

**Interfaces:**
- Consumes: `open_db(&Path) -> Result<Connection, String>`, esquema actual de `open_db`.
- Produces:
  - `pub struct BackupInfo { transactions: i64, tx_min_date: Option<String>, tx_max_date: Option<String>, budget_months: i64, budget_items: i64, equivalences: i64, portfolio_items: i64 }` (serde `Serialize`)
  - `pub fn export_db(conn: &Connection, dest: &Path) -> Result<(), String>` — instantánea consistente vía API de backup de rusqlite (`conn.backup(DatabaseName::Main, &mut dest_conn, DatabaseName::Main)`; si la firma de rusqlite 0.32 difiere, ajustar a la que compile, la interfaz pública no cambia). Escribe a temporal hermano `<destino>.tmp-<pid>` y renombra sobre el destino al completar (en Windows: renombrar destino existente a temporal, renombrar el nuevo, borrar el viejo; rollback si falla el segundo renombre).
  - `pub fn db_counts(conn: &Connection) -> Result<BackupInfo, String>` — conteos y rango `MIN(date)/MAX(date)` de movimientos de una conexión ya abierta.
  - `pub fn inspect_backup(path: &Path) -> Result<BackupInfo, String>` — abre en solo lectura (`OpenFlags::SQLITE_OPEN_READ_ONLY`, **sin** pasar por `open_db` para no crear tablas en el fichero ajeno); `PRAGMA integrity_check` debe dar `ok`; `transactions` obligatoria con las columnas que inserta `add_transaction`; de las otras cuatro tablas, si existen deben tener todas las columnas que el core lee/escribe hoy, si no existen cuentan 0. Cualquier desviación ⇒ `Err` legible.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn export_then_inspect_roundtrip_keeps_everything() {
    // DB temporal con 1 movimiento + 1 partida de cartera; export_db a otro
    // temporal; inspect_backup(exportada) == db_counts(origen) en conteos y fechas.
}

#[test]
fn export_failure_leaves_previous_destination_intact() {
    // Destino preexistente con contenido centinela; provocar fallo (directorio
    // destino inexistente) ⇒ Err y el centinela sigue byte a byte; y sin
    // destino previo, el fallo no deja fichero en la ruta destino.
}

#[test]
fn inspect_rejects_corrupt_and_missing_transactions() {
    // Fichero de texto random ⇒ Err. SQLite válida sin tabla transactions ⇒ Err.
    // SQLite sin portfolio_items (schema mínimo a mano) ⇒ Ok con ese conteo a 0.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `./scripts/in-dev.sh 'cargo test -p neifinance-core backup'`
Expected: FAIL (funciones no definidas).

- [ ] **Step 3: Implement `export_db`, `db_counts`, `inspect_backup` and `BackupInfo` in `crates/neifinance-core/src/lib.rs`**

Approach: la instantánea se hace con la API de backup de SQLite entre conexiones (nunca `fs::copy` del fichero vivo, el MCP puede estar escribiendo), destino = temporal hermano + renombre al terminar, con el orden Windows de arriba. Columnas esperadas: leer las definiciones actuales de `open_db`/`add_transaction` y de cada `SELECT` del core; no inventar nombres.

- [ ] **Step 4: Run tests to verify they pass**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS (suite completa, sin regresiones).

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs
git commit -m "feat(core): export_db e inspect_backup con instantánea consistente"
```

---

### Task 2: Core — importar: fusionar (transaccional) y reemplazar (con `pre-import`)

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs`
- Test: tests en `crates/neifinance-core/src/lib.rs` (temporales; dos DBs origen/destino por fichero, nunca `:memory:` para la copia)

**Interfaces:**
- Consumes: `inspect_backup`, `db_counts`, `export_db` (Tarea 1); cálculo de `id` de `budget_items`/`equivalences` tal como lo hacen hoy `upsert_budget_item`/`upsert_equivalence` (leerlo y reutilizar el mismo helper si existe; si está inline, extraerlo sin cambiar su resultado).
- Produces:
  - `pub struct MergeReport { transactions_inserted: i64, transactions_skipped: i64, budget_months_inserted: i64, budget_months_skipped: i64, budget_items_inserted: i64, budget_items_skipped: i64, equivalences_inserted: i64, equivalences_skipped: i64, portfolio_items_inserted: i64, portfolio_items_skipped: i64 }` (serde `Serialize`)
  - `pub fn merge_backup(conn: &Connection, path: &Path) -> Result<MergeReport, String>` — valida con `inspect_backup`, lee todas las filas de la copia (solo lectura) y dentro de **una** transacción inserta solo lo ausente: `transactions` por `fingerprint`/`id`; `budget_months` por `month`; `budget_items` por (`month`,`section`,`name`); `equivalences` por (`pattern`,`section`); `portfolio_items` por fila completa. Lo existente nunca se sobrescribe. Las filas de movimientos conservan su `source` y `created_at` originales. Cualquier error ⇒ rollback (0 escrituras netas). El llamador pasa la conexión del destino ya abierta con `open_db`; la transacción es la única escritura.
  - `pub fn replace_backup(path: &Path) -> Result<(), String>` — valida; error si `path` canonicalizado es el propio `db_path()`; si existe DB actual: fingerprint (longitud + `modified`) antes, instantánea `pre-import` con `export_db` a `neifinance.db.pre-import-<YYYYMMDD-HHMMSS>` junto a la actual, re-fingerprint y aborto sin sustituir si cambió; copia el origen a temporal hermano de la actual y renombra sobre ella (mismo orden Windows de la Tarea 1). Implementar como `replace_backup_inner(target: &Path, source: &Path, between: impl FnOnce())` para que el test de carrera inyecte una escritura entre la copia y el renombre; `replace_backup` delega con `db_path()` y closure vacía.
  - `fn now_stamp() -> String` — `<YYYYMMDD-HHMMSS>` UTC para el nombre `pre-import`, reutilizando el conversor de la Tarea 3 (en esta tarea basta un helper local si la Tarea 3 aún no existe; la Tarea 3 lo unifica sin cambiar salidas).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn merge_dedupes_and_never_overwrites_existing() {
    // Origen: 1 movimiento repetido + 1 nuevo, salario de un mes ya presente
    // en destino con otro importe, 1 equivalencia repetida, 1 partida
    // repetida + 1 nueva. Resultado: inserted/skipped por tabla exactos y el
    // salario/concepto del destino intactos.
}

#[test]
fn merge_twice_inserts_nothing_the_second_time() {
    // Misma copia dos veces ⇒ segundo MergeReport todo skipped, conteos iguales.
}

#[test]
fn merge_of_older_backup_without_portfolio_table_works() {
    // Origen sin portfolio_items ⇒ fusiona el resto, 0 en esa tabla, sin error.
}

#[test]
fn replace_swaps_db_and_keeps_pre_import_copy() {
    // Destino con datos A, origen con datos B ⇒ tras reemplazar, db_path del
    // test contiene B y existe exactamente un `*.pre-import-*` con A.
}

#[test]
fn replace_aborts_when_db_changes_midway() {
    // Closure `between` escribe un movimiento en la DB actual ⇒ Err, la DB
    // actual conserva A (+ el movimiento inyectado) y no se sustituyó.
}

#[test]
fn import_rejects_corrupt_file_without_touching_current_db() {
    // merge_backup y replace_backup sobre fichero corrupto ⇒ Err y conteos
    // del destino idénticos antes/después.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `./scripts/in-dev.sh 'cargo test -p neifinance-core backup'`
Expected: FAIL (funciones no definidas).

- [ ] **Step 3: Implement `merge_backup`, `replace_backup(_inner)` and `MergeReport`**

Approach: leer primero todas las filas del origen a memoria (DB personal, pequeña) y aplicar en una transacción con `INSERT` condicionado por `SELECT 1 … WHERE` de la clave de cada tabla —nada de `INSERT OR REPLACE`—, reutilizando el helper de transacción `Immediate` no anidada que ya usa el core (el `Transaction::new_unchecked(conn, TransactionBehavior::Immediate)` existente junto a `apply_actuals_to_plan`), de ahí que `merge_backup` tome `&Connection`; en `replace_backup_inner`, el `between` se invoca tras crear el `pre-import` y antes del renombre, y la comprobación de fingerprint se hace inmediatamente antes de renombrar.

- [ ] **Step 4: Run tests to verify they pass**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs
git commit -m "feat(core): importar fusionando o reemplazando con red de seguridad"
```

---

### Task 3: Core — configuración de copia automática y `backup_if_due`

**Files:**
- Modify: `crates/neifinance-core/src/lib.rs` (necesita `serde_json` en `[dependencies]`, hoy solo en `[dev-dependencies]`: mover la versión `1` a `[dependencies]`)
- Test: tests en `crates/neifinance-core/src/lib.rs` con rutas explícitas (sin tocar env en paralelo)

**Interfaces:**
- Consumes: `export_db` (Tarea 1), `db_path()` (patrón `db_path_from` existente).
- Produces:
  - `pub struct BackupSettings { pub enabled: bool, pub destination: Option<String>, pub interval_days: u32, pub last_success: Option<String> }` (serde `Serialize + Deserialize`; defecto `enabled:false, destination:None, interval_days:7, last_success:None`)
  - `pub fn backup_settings_path() -> PathBuf` = hermana de `db_path()`: `backup-settings.json` en el mismo directorio (puro: `backup_settings_path_from(db: &Path)`)
  - `pub fn load_backup_settings() -> Result<BackupSettings, String>` / `load_backup_settings_from(path: &Path)` — fichero ausente ⇒ defecto sin error; fichero corrupto ⇒ `Err` legible (nunca pisarlo en silencio)
  - `pub fn save_backup_settings(settings: &BackupSettings) -> Result<(), String>` / `save_backup_settings_to(path, settings)` — valida `interval_days ∈ 1..=365` (fuera ⇒ `Err`, no escribe), normaliza destino vacío/espacios a `None`, escribe a temporal hermano y renombra
  - `pub fn mark_backup_success(settings: &mut BackupSettings, now_iso: &str) -> Result<(), String>` — `last_success = now_iso` y guarda (lo usa la exportación manual)
  - `pub enum BackupOutcome { Done, NotDue, NotConfigured, Failed(String) }` (serde `Serialize`)
  - `pub fn backup_if_due(conn: &Connection, settings: &mut BackupSettings, now_iso: &str) -> Result<BackupOutcome, String>` — `!enabled` o sin destino ⇒ `NotConfigured`; `last_success` parseable y `now − last < interval_days` ⇒ `NotDue` (sin `last_success` ⇒ toca); si toca, `export_db`: éxito ⇒ `mark_backup_success(now)` y `Done`; fallo ⇒ `Failed(msg)` sin tocar `last_success`
  - `pub fn now_iso8601() -> String` y `fn format_iso8601(secs: i64) -> String` / `fn parse_iso8601(s: &str) -> Option<i64>` — UTC `YYYY-MM-DDTHH:MM:SSZ`, sin dependencia nueva de fechas (algoritmo civil-from-days de Howard Hinnant para formatear; parseo por campos fijos con el mismo converso inverso). `now_stamp()` de la Tarea 2 pasa a derivar de `now_iso8601()`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn settings_roundtrip_and_missing_file_defaults() {
    // save+load en temporal ⇒ iguales; load de ruta inexistente ⇒ defecto
    // (7 días, deshabilitado). save con 0 y con 366 días ⇒ Err y sin escribir.
}

#[test]
fn corrupt_settings_file_is_an_error_not_a_reset() {
    // JSON roto ⇒ Err legible; el fichero sigue tal cual tras el intento.
}

#[test]
fn iso8601_format_parse_roundtrip() {
    // 0 ⇒ "1970-01-01T00:00:00Z"; ida y vuelta en varios instantes; basura ⇒ None.
}

#[test]
fn backup_if_due_decides_by_injected_now() {
    // now fijo: nunca configurado ⇒ NotConfigured; configurado sin última
    // copia ⇒ Done y destino existe con conteos correctos y last_success=now;
    // repetir con now+1d e intervalo 7 ⇒ NotDue; now+7d ⇒ Done otra vez;
    // destino en directorio inexistente ⇒ Failed(..) y last_success intacto.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `./scripts/in-dev.sh 'cargo test -p neifinance-core backup'`
Expected: FAIL (tipos/funciones no definidos).

- [ ] **Step 3: Implement settings, time helpers and `backup_if_due`**

Approach: `serde_json::to_string_pretty` para el fichero (legible a mano si hay que tocarlo); la comparación de fechas se hace en segundos epoch tras parsear, nunca comparando strings. El conversor civil-from-days:

```text
z = secs.div_euclid(86400) + 719468
era = z.div_euclid(146097); doe = z - era*146097
yoe = (doe - doe/1460 + doe/36524 - doe/146096) / 365
y = yoe + era*400; doy = doe - (365*yoe + yoe/4 - yoe/100)
mp = (5*doy + 2)/153; d = doy - (153*mp+2)/5 + 1; m = if mp < 10 { mp+3 } else { mp-9 }
y += if m <= 2 { 1 } else { 0 }   // hora de secs.rem_euclid(86400) aparte
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/neifinance-core/src/lib.rs crates/neifinance-core/Cargo.toml Cargo.lock
git commit -m "feat(core): configuración de copia automática y temporizador"
```

---

### Task 4: Tauri — comandos, diálogo del sistema y ganchos al abrir/cerrar

**Files:**
- Modify: `src-tauri/Cargo.toml` (`tauri-plugin-dialog = "2"`), `Cargo.lock` vía build
- Modify: `src-tauri/src/main.rs` (comandos nuevos + `generate_handler!` + bucle de eventos)
- Create (condicional): `src-tauri/capabilities/default.json`

**Interfaces:**
- Consumes: `export_db`, `db_counts`, `inspect_backup`, `merge_backup`, `replace_backup`, `backup_if_due`, `mark_backup_success`, load/save settings (Tareas 1–3); `ImportPreview` se compone en esta capa: `struct ImportPreview { current: BackupInfo, incoming: BackupInfo }`.
- Produces (comandos, todos `Result<_, String>` y con validación de string no vacío antes de abrir nada, patrón `require_non_empty` existente):
  - `export_backup(dest: String) -> Result<String, String>` — `export_db` + `mark_backup_success(now)`; devuelve la ruta
  - `import_preview(path: String) -> Result<ImportPreview, String>` — `db_counts(conn actual)` + `inspect_backup(path)`, sin escribir
  - `merge_import(path: String) -> Result<MergeReport, String>`
  - `replace_import(path: String) -> Result<(), String>` — core ya incluye la advertencia lógica; la UI muestra el aviso antes de invocar
  - `get_backup_settings() -> Result<BackupSettings, String>`
  - `save_backup_settings(settings: BackupSettings) -> Result<BackupSettings, String>` — devuelve lo guardado (normalizado)
  - `maybe_run_due_backup() -> Result<BackupOutcome, String>` — carga settings, abre conn, `backup_if_due(now_iso8601())`
- Plugin: `.plugin(tauri_plugin_dialog::init())` en el builder.
- Cierre: pasar de `.run(...)` a `Builder::build(...)` + `app.run(|handle, event| …)`; en `RunEvent::ExitRequested`, lanzar en un hilo `maybe_run_due_backup` equivalente (función Rust interna compartida con el comando) y esperar el resultado por canal con `recv_timeout(Duration::from_secs(3))`; timeout ⇒ seguir cerrando (hilo abandonado; el destino solo se publica por renombre, ver Tarea 1). Sin `prevent_close` ni diálogos al cerrar.
- Apertura: la comprobación la dispara la UI al cargar llamando `maybe_run_due_backup` (Tarea 5), no el `setup`: el resultado puede mostrarse. `Failed(msg)` no bloquea la carga.

- [ ] **Step 1: Write the failing check**

Esta tarea no añade tests Rust nuevos (los comandos son envoltorios finos sobre el core ya testeado en las Tareas 1–3; sus asserts de invokes llegan con la UI en la Tarea 5). El ciclo rojo/verde aquí es la compilación: añadir las referencias a `tauri_plugin_dialog` y a los comandos en `generate_handler!` debe compilar; antes de implementar, `cargo build` en devcontainer es hoy verde sin plugin, así que el primer fallo esperado es de dependencia/símbolos al tocar `Cargo.toml`/`main.rs`:

Run: `./scripts/in-dev.sh 'cargo build -p neifinance'`
Expected: FAIL tras añadir la dependencia sin registrar el plugin (o los comandos referenciados sin definir).

- [ ] **Step 3: Implement the commands, plugin registration and exit hook**

Approach: comandos finos siguiendo el patrón actual (`open_db(&db_path())` por comando, validación antes de abrir). Si al probar en la app el plugin responde «permission denied», crear `capabilities/default.json` con `{"$schema":"../gen/schemas/desktop-schema.json","identifier":"default","description":"Diálogo de archivos para exportar/importar","windows":["main"],"permissions":["dialog:allow-open","dialog:allow-save"]}` y re-verificar que todos los invokes previos siguen funcionando (checkpoint: cargar la app y abrir Presupuesto antes de seguir).

- [ ] **Step 4: Run tests to verify they pass**

Run: `./scripts/in-dev.sh 'cargo test --workspace && cargo build --release'`
Expected: PASS y binarios release en `target/` (los necesita la Tarea 6). Los asserts de invokes son de la Tarea 5.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/ Cargo.lock
git commit -m "feat(tauri): comandos de backup, diálogo del sistema y copia al cerrar"
```

---

### Task 5: UI — pestaña «Ajustes» con «Acerca de», exportar/importar y copia automática

**Files:**
- Modify: `ui/index.html` (nav + panel nuevo + JS; reutilizar el sistema de pestañas y de mensajes existente)
- Modify: `tests/ui.test.mjs`, `tests/e2e-ui.mjs`

**Interfaces:**
- Consumes: comandos de la Tarea 4; selector del sistema vía `window.__TAURI__.dialog.save({ defaultPath: "neifinance.db", filters:[{name:"Base de datos SQLite", extensions:["db"]}] })` y `.open({ multiple:false, filters:[…] })` (devuelven `null` si se cancela ⇒ no invocar nada); versión vía `window.__TAURI__.app.getVersion()` con respaldo «—» si falla.
- Produces (contrato visible):
  - Botón de pestaña «Ajustes» (`data-tab="ajustes"`) tras «Movimientos» y panel `panel-ajustes` con: `<span id="about-version">`, enlaces `https://github.com/Neikon/neifinance` y `https://github.com/Neikon/neifinance/releases` (`target="_blank" rel="noopener"`), sección Copia de seguridad y sección Copia automática.
  - Exportar: botón `exportar` ⇒ `save` ⇒ `invoke("export_backup", { dest })` ⇒ mensaje éxito/error en un elemento de aviso (`textContent`).
  - Importar: botón `importar` ⇒ `open` ⇒ `invoke("import_preview", { path })` ⇒ panel de vista previa con dos bloques de conteos (actual/copia: movimientos con rango de fechas si hay, salarios, conceptos, equivalencias, partidas) y botones «Fusionar», «Reemplazar todo», «Cancelar»; bajo «Reemplazar todo», el texto exacto «Para el agente/MCP antes de reemplazar. Se guardará antes una copia pre-import de tu base actual.» Cancelar/cerrar ⇒ cero invokes de escritura.
  - Copia automática: checkbox `copia-auto-activada`, ruta visible `copia-auto-ruta` + botón «Elegir ruta…» (mismo `save` de arriba, una sola vez al configurar), número `copia-auto-dias` (1–365), texto «Última copia: …» o «nunca», botón guardar ⇒ `invoke("save_backup_settings", { settings })`; error del core ⇒ mensaje legible sin guardar.
  - Al cargar la UI: `invoke("maybe_run_due_backup")`; si `Failed`, mostrar el aviso en Ajustes sin romper la carga del resto de pestañas. Tras fusionar/reemplazar: refrescar con la misma función de recarga que usa el resto de mutaciones.

- [ ] **Step 1: Write the failing tests**

```js
// tests/ui.test.mjs: ids nuevos y los 7 invokes de la Tarea 4 presentes.
// tests/e2e-ui.mjs (mock con dialog.save→"/tmp/export.db", dialog.open→"/tmp/copia.db",
// app.getVersion→"0.0.0-test", import_preview con conteos fijos):
//  - exportar: aviso contiene la ruta y se llamó export_backup con ella;
//  - importar→Fusionar llama merge_import una vez; importar→Cancelar no llama ni merge ni replace;
//  - reemplazar muestra el aviso «Para el agente/MCP» antes de llamar replace_import;
//  - guardar copia automática con 0 días muestra error y no invoca save con ese valor.
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `node --test tests/ui.test.mjs`
Expected: FAIL (ids/invokes ausentes).

- [ ] **Step 3: Implement the Ajustes tab in `ui/index.html`**

Approach: seguir el patrón de pestañas existente (`data-tab`/`panel-*`, `hidden`, `aria-selected`) y el de mensajes de error de la UI; todo dato vía `textContent`; los conteos de la vista previa se pintan desde el `ImportPreview` recibido, sin recalcular en JS. El objeto `settings` que la UI envía a `save_backup_settings` usa exactamente los nombres de campo serde del core (`enabled`, `destination`, `interval_days`, `last_success`) y los resultados se leen con esos mismos nombres.

- [ ] **Step 4: Run tests to verify they pass**

Run: `node --test tests/`
Expected: PASS.

Run: `./scripts/in-dev.sh 'npm install --cache /tmp/npm-cache && HOME=/tmp node tests/e2e-ui.mjs'`
Expected: PASS (primeros 4 flujos nuevos incluidos).

- [ ] **Step 5: Commit**

```bash
git add ui/index.html tests/ui.test.mjs tests/e2e-ui.mjs
git commit -m "feat(ui): pestaña Ajustes con Acerca de, exportar/importar y copia automática"
```

---

### Task 6: Docs, verificación completa y prueba del portal Flatpak

**Files:**
- Modify: `AGENTS.md` (añadir a la API pública de core las funciones/tipos de las Tareas 1–3; añadir al Estado una línea del hito; el contrato MCP no cambia: mantener «21 herramientas»)
- Modify: `docs/superpowers/specs/2026-12-10-export-import-backup-design.md` (estado final con fecha y resultado del portal)

**Interfaces:**
- Consumes: todo lo anterior. Sin cambios de código salvo que la verificación destape un fallo (entonces: fix mínimo + test que lo fije + commit `fix:` separado).

- [ ] **Step 1: Full automated verification**

Run: `./scripts/in-dev.sh 'cargo test --workspace'`
Expected: PASS.

Run: `node --test tests/`
Expected: PASS.

Run: `./scripts/in-dev.sh 'HOME=/tmp node tests/e2e-ui.mjs'`
Expected: PASS.

Run: `bash scripts/mcp-smoke.sh`
Expected: PASS con 21 herramientas exactas (sin contrato nuevo).

- [ ] **Step 2: Live verification in Flatpak with a throwaway DB**

Rebuild and reinstall: `./packaging/build-flatpak.sh && flatpak install --user --reinstall ./neifinance.flatpak`. Apartar antes la DB real del sandbox (`neifinance.db` → `.bak`) y trabajar con una fresca; restaurar al acabar y comprobar con `sqlite3` que la DB del autor quedó intacta. Flujo: abrir la app ⇒ Ajustes ⇒ exportar eligiendo una ruta **fuera** del sandbox (p. ej. `~/Descargas/neifinance.db` en el host) ⇒ el fichero existe en el host con los conteos esperados (`sqlite3`); importar esa copia sobre otra DB fresca ⇒ «Fusionar» suma, «Reemplazar» deja el `pre-import` junto a la DB del sandbox; configurar copia automática (1 día, esa misma ruta externa), cerrar la app y reabrir ⇒ la copia externa se ha refrescado sin tocar el selector.

- [ ] **Step 3: Record the portal outcome**

Si el paso anterior funciona entre sesiones, anotarlo en `AGENTS.md`/spec y listo. Si el acceso concedido por el portal no persiste entre sesiones y la copia automática externa falla al reabrir (aviso visible, app abre normal): **no** conceder `filesystem=home`; anotar en `AGENTS.md` (Deuda conocida) y en la spec el comportamiento real en Linux/Flatpak, que la ruta automática externa exige re-elegirla en ese caso, y que en Windows/Linux nativo la ruta elegida vale tal cual. Commitear esa nota con la documentación.

- [ ] **Step 4: Update docs**

`AGENTS.md`: línea de Estado del hito (2026-12-10) y API de core nueva en la lista existente. Spec: primera línea de Estado ⇒ «implementado y verificado el …; portal Flatpak: <funciona entre sesiones | no persiste, ver nota>».

- [ ] **Step 5: Commit**

```bash
git add AGENTS.md docs/superpowers/specs/2026-12-10-export-import-backup-design.md
git commit -m "docs: hito de backup exportar/importar en AGENTS y spec"
```

---
