# NeiFinance Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Web app estática local-first de finanzas personales (GitHub Pages, datos en `localStorage`) con panel, movimientos y tres vías validadas para que un agente/LLM meta datos.

**Architecture:** Vanilla HTML/CSS/JS con módulos ES, sin build ni dependencias. Un único *store* en memoria con persistencia en `localStorage`; la UI renderiza desde agregados puros. La lógica (dinero, validación, agregados, import/export) es JS puro testeable con `node --test`; la UI es fina y no decide nada que la lógica no valide. Los agentes usan CLI sobre el JSON exportado, la API `window.NeiFinance` o enlaces `#add=` con confirmación — nunca escritura silenciosa.

**Tech Stack:** HTML/CSS/JS vanilla (ES modules) · Node ≥20 solo para tests y CLI · GitHub Pages (sirve la raíz del repo) · sin npm dependencies.

**Spec:** [docs/superpowers/specs/2026-12-09-neifinance-design.md](../specs/2026-12-09-neifinance-design.md) · Mockup previo aprobado: [`mockup.html`](../../../mockup.html)

## Global Constraints

- Importes: enteros en céntimos (`amountCents > 0`) en datos; euros solo como texto en UI/CLI/API, convertidos una vez por `parseAmountToCents`.
- Clave `localStorage`: `neifinance.v1`; backup pre-import en `neifinance.v1.backup`. Esquema export `version: 1`.
- Ninguna vía externa (import, API de agente, `#add=`) escribe sin validar el documento completo y, si viene de fuera de la página, sin confirmación explícita del usuario.
- Datos de usuario se pintan con `textContent` (prohibido `innerHTML` con datos de usuario).
- Validación única y compartida: UI, API y CLI llaman a las mismas funciones de `js/model.js`.
- Sin dependencias npm. Tests: `node --test` (Node ≥20).
- **Tema automático:** claro/oscuro solo por `@media (prefers-color-scheme: …)` con tokens CSS; sin JS de tema y sin persistir preferencia. Contraste AA en ambos temas.
- **Sin cookies:** prohibido `document.cookie`, librerías de analytics y cualquier CDN que establezca cookies. Único almacenamiento: `localStorage`. Verificación en Task 8: grep `document.cookie` = 0 resultados y ninguna respuesta `Set-Cookie` al servir la app.

## Review Focus

1. `"12,50"`, `"12.5"`, `0`, `-5`, `"abc"`, `12.999` como importe → céntimos correctos o rechazo claro; nunca float ni redondeo silencioso.
2. Fichero/enlace de import corrupto, con ids duplicados o filas inválidas → cero escritura, errores por fila, backup intacto.
3. `localStorage` corrupto/lleno al arrancar → aviso y arranque vacío recuperable, sin pantalla en blanco.
4. Enlace `#add=` ajeno → vista previa con origen visible; guardar solo tras clic.
5. Nota con `<script>`/HTML → se muestra literal, no se ejecuta.

## File Structure

- `index.html` — shell y paneles (Panel / Movimientos / Datos y agente), sin lógica.
- `styles.css` — tokens y layout del mockup aprobado.
- `js/model.js` — tipos, validación, `parseAmountToCents`, creación de movimientos. *Puro, sin DOM/storage.*
- `js/store.js` — estado + persistencia `localStorage` + agregados (saldos, meses, categorías). *Sin DOM.*
- `js/importexport.js` — export/import JSON v1, CSV, deep-link `#add=` (encode/decode + validación atómica).
- `js/agent-api.js` — `window.NeiFinance`, evento `neifinance:data-changed`, banner de confirmación `#add=`.
- `js/ui.js` — render del panel/lista/formulario/datos; escucha el store.
- `scripts/neifinance.mjs` — CLI para agentes sobre el fichero exportado.
- `tests/*.test.mjs` — `node --test`, solo lógica pura (model/store/importexport/CLI).
- `schema/neifinance.schema.json`, `AGENTS.md`, `llms.txt` — contrato para agentes.
- `.github/workflows/pages.yml` — despliegue a GitHub Pages al hacer push a `main`.

### Task 1: Shell estático + Pages

**Files:** Create `index.html`, `styles.css`, `.github/workflows/pages.yml`
**Interfaces:** Consumes: mockup aprobado. Produces: esqueleto con las 3 vistas y `<script type="module" src="js/ui.js">` (Task 6 lo rellena).

- [ ] Crear el shell desde `mockup.html` (misma estructura/tokens; fuera datos ficticios y el `<script>` del mockup).
- [ ] Workflow de Pages con `actions/deploy-pages` sobre la raíz del repo.
- [ ] Verificar: `python3 -m http.server` + abrir `index.html` → se ven las 3 pestañas sin errores de consola.
- [ ] Commit: `feat: static shell and github pages deploy`

### Task 2: Modelo y dinero (`js/model.js`)

**Files:** Create `js/model.js`, Test `tests/model.test.mjs`
**Interfaces:**
- Produces: `parseAmountToCents(str) -> int` (lanza `Error` con mensaje claro), `formatCents(cents) -> "12,50 €"`, `createTransaction(input, {source}) -> tx`, `validateTransaction(tx) -> {ok, errors[]}`, `isValidDate("2026-12-09")`.
- `input`: `{date, type, amount: string|number, categoryId, accountId, note}` → `tx` con `amountCents`, `id` uuid, `source`, timestamps.

- [ ] Test que falla: céntimos desde `"12,50"`/`"12.5"` = 1250/1250; rechaza `0`, negativos, `"abc"`, `"12.999"`; `createTransaction` rechaza fecha inválida y tipo desconocido.
- [ ] Run: `node --test tests/model.test.mjs` → FAIL (módulo inexistente).
- [ ] Implementar `model.js` (la conversión euros→céntimos es el único sitio con decimales).
- [ ] Run: `node --test tests/model.test.mjs` → PASS. Commit: `feat: money model in integer cents`

### Task 3: Store + persistencia (`js/store.js`)

**Files:** Create `js/store.js`, Test `tests/store.test.mjs`
**Interfaces:**
- Consumes: Task 2. Produces: `createStore(storage?) -> store` con `load()`, `save()`, `add(tx)`, `update(id, patch)`, `remove(id)`, `all(filter?)`, `summary(month) -> {incomeCents, expenseCents, savedCents, byCategory[], balanceByAccount[]}`, `exportData()`, y evento/suscripción `on('change', fn)`.
- `storage` inyectable (`{getItem,setItem}`) para tests; por defecto `localStorage`. Claves `neifinance.v1` / `.backup`.

- [ ] Test que falla: add→summary cuadra (ingresos−gastos, saldo inicial por cuenta); guardar y recargar conserva; storage corrupto → `load()` no lanza y devuelve vacío con flag `recovered:true`.
- [ ] Run → FAIL. Implementar store (agregados puros sobre la lista). Run → PASS.
- [ ] Commit: `feat: store with localStorage persistence and summaries`

### Task 4: Import/export JSON+CSV y deep-link (`js/importexport.js`)

**Files:** Create `js/importexport.js`, `schema/neifinance.schema.json`, Test `tests/importexport.test.mjs`
**Interfaces:**
- Consumes: Tasks 2–3 (`validateTransaction`, forma del export v1 de la spec).
- Produces: `validateImport(data) -> {ok, errors[]}` (atómica: documento completo, ids únicos, categorías/cuentas conocidas o creables), `applyImport(store, data, mode)` (`merge` por defecto; guarda backup antes), `toCSV(transactions) -> string`, `encodeAddLink(txInput) -> "#add=..."`, `decodeAddLink(hash) -> input|null`.

- [ ] Test que falla: round-trip export→import idéntico; fila inválida ⇒ `ok:false` y store intacto; id duplicado ⇒ error; `merge` no duplica al reimportar; CSV con coma y comillas escapadas; deep-link round-trip.
- [ ] Run → FAIL. Implementar + escribir el JSON Schema v1. Run → PASS.
- [ ] Commit: `feat: atomic JSON import/export, CSV and add-link codec`

### Task 5: API para agentes (`js/agent-api.js`)

**Files:** Create `js/agent-api.js`, Test `tests/agent-api.test.mjs` (contra store con storage en memoria, sin DOM)
**Interfaces:**
- Consumes: Tasks 2–4. Produces: `installAgentApi(store) -> window.NeiFinance` con `addTransaction(input)`, `addTransactions(list)` (atómico), `listTransactions(filter)`, `updateTransaction(id,patch)`, `deleteTransaction(id)`, `getSummary(month)`, `exportData()`, `importData(data,{mode})`. Todo devuelve `{ok:true,data}` o `{ok:false,error}` (nunca lanza hacia fuera). Emite `neifinance:data-changed` tras cada escritura. Marca `source:"agent"`.

- [ ] Test que falla: alta vía API persiste y aparece en `listTransactions`; lote con una fila mala ⇒ nada escrito; error no lanza excepción.
- [ ] Run → FAIL. Implementar. Run → PASS.
- [ ] Commit: `feat: window.NeiFinance agent API`

### Task 6: UI (panel, lista, formulario) (`js/ui.js`)

**Files:** Create `js/ui.js`, Modify `index.html`, `styles.css`
**Interfaces:** Consumes: store + agent-api (Tasks 3, 5). Produces: render del Panel (saldo, mes, gráfico 6 meses, categorías), lista filtrable con editar/borrar, formulario de alta/edición en panel lateral, vista previa y confirmación de `#add=` al arrancar si existe el hash.

- [ ] Cablear render desde `summary()`; formulario valida con `model.js` y muestra el error junto al campo.
- [ ] Banner `#add=`: decodifica, muestra «Un agente quiere añadir: …», botones *Añadir* / *Descartar*; sin clic no hay escritura (Review Focus 4–5: todo con `textContent`).
- [ ] Verificar en navegador: alta manual, filtro, edición, borrado, recarga conserva; nota con `<b>` se ve literal.
- [ ] Commit: `feat: dashboard, movements list and add/edit UI`

### Task 7: Vista Datos + CLI + docs para agentes

**Files:** Create `scripts/neifinance.mjs`, `AGENTS.md`, `llms.txt`, Test `tests/cli.test.mjs`; Modify `index.html` (vista Datos), `js/ui.js`
**Interfaces:**
- Consumes: Tasks 2–5 (el CLI reutiliza `model.js`/`importexport.js` vía import desde Node; sin DOM).
- CLI: `add --file F.json --amount 12.50 --category Comida --note … --date … [--type income]`, `list --file F.json [--month 2026-12]`, `summary --file F.json [--month …]`, `export-csv --file F.json`, `link --amount … …` (imprime el `#add=`). Crea categorías si no existen; sale con código ≠0 y mensaje claro si el fichero es inválido. Sin `--file`, usa `neifinance-export.json`.
- Vista Datos: exportar JSON/CSV (descarga), importar con preview + confirmación, y caja «para tu agente» con el comando CLI/enlace generados desde un alta rápida.

- [ ] Test que falla: `add` sobre fichero temporal → `list` lo muestra con céntimos correctos; fichero corrupto → exit ≠0 sin tocar el fichero; `summary` cuadra.
- [ ] Run → FAIL. Implementar CLI. Run → PASS (`node --test tests/` completo).
- [ ] Escribir `AGENTS.md` (flujo agente: export → CLI/API/link → import con confirmación; reglas: céntimos en JSON, euros en CLI/UI, nunca borrar el fichero del usuario sin copia) y `llms.txt`.
- [ ] Verificar extremo a extremo: exportar → `node scripts/neifinance.mjs add …` → importar en la UI → el movimiento aparece con `source: agent`.
- [ ] Commit: `feat: data view, agent CLI and agent docs`

### Task 8: Cierre (responsive, aviso de backup, Pages en producción)

**Files:** Modify `styles.css`, `index.html`, `README.md` (crear: qué es, cómo servirlo, cómo dar de alta datos un agente)
**Interfaces:** Consumes: Tasks 1–7.

- [ ] Móvil (<640px) sin desbordes; foco visible y contraste AA según tokens del mockup.
- [ ] Tema oscuro automático: emular `prefers-color-scheme: dark` y comprobar que toda la UI cambia sin recargar ni tocar storage; repetir con `light`. Grep `document.cookie` en todo el repo = 0 resultados (salvo esta mención en la verificación).
- [ ] Aviso persistente y amable si `localStorage` está vacío hace >30 días sin export (guardar `neifinance.lastExport` al exportar).
- [ ] Push a `main` → comprobar la URL de Pages carga y persiste tras recargar.
- [ ] Commit: `docs: readme, responsive polish and backup reminder`

## Self-review (spec ↔ plan)

- Spec §objetivos → Tasks 3 (panel/agregados), 6 (UI/lista), 4+7 (backup). §Agentes → Tasks 4, 5, 7. §Riesgos → Review Focus con test en Tasks 2 (importes), 4 (import atómico), 3 (storage corrupto), 6 (confirmación + XSS).
- Tipos consistentes: `amountCents`, `source`, `summary().incomeCents/expenseCents` se definen en Tasks 2–3 y se reutilizan sin renombrar en 4–7. Sin tareas fuera de la spec (presupuestos/recurrentes quedan como fase 2).
