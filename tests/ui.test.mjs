// UI logic test: extract formatCents from ui/index.html and exercise it.
// Run on the host (node is already there): node --test tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const html = readFileSync(new URL("../ui/index.html", import.meta.url), "utf8");
const match = html.match(/function formatCents\(cents\) \{[\s\S]*?\n  \}/);
assert.ok(match, "formatCents not found in ui/index.html");
const formatCents = new Function(`${match[0]}; return formatCents;`)();

test("shell has the three tab ids and budget invoke names", () => {
  for (const id of ["tab-presupuesto", "tab-equivalencias", "tab-movimientos"]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  for (const cmd of ["get_budget", "apply_actuals_to_plan"]) {
    assert.ok(html.includes(`"${cmd}"`), `missing invoke "${cmd}"`);
  }
  // Corte limpio: sin sueldo especial ni asignación por retag.
  assert.ok(!html.includes('"assign_unassigned"'), "assign_unassigned must be gone from the UI");
  assert.ok(!html.includes('"set_salary"'), "set_salary must be gone from the UI");
});

test("equivalences tab has form ids and invoke names", () => {
  for (const id of [
    "equivalences-list",
    "equivalence-form",
    "equivalence-pattern",
    "equivalence-concept",
    "equivalence-section",
  ]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  for (const cmd of ["list_equivalences", "upsert_equivalence", "delete_equivalence"]) {
    assert.ok(html.includes(`"${cmd}"`), `missing invoke "${cmd}"`);
  }
});

test("critique fix ids: headline, movements table, hoy and undo", () => {
  for (const id of ["headline-balance", "movements-table", "month-today", "undo-btn", "budget-freshness"]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  assert.ok(html.includes('id="list"'), "missing movements tbody #list");
});

test("round-2 fix ids: bulk bar, headline cta, apply confirm, filters, help", () => {
  for (const id of [
    "headline-salary-cta", "apply-confirm", "apply-confirm-text", "apply-confirm-btn",
    "apply-cancel-btn", "objectives-note", "tx-month-filter", "tx-section-filter", "tx-search",
    "load-more", "concept-list", "eq-pattern-list", "eq-category-list",
    "tx-category", "tx-category-filter", "concept",
    "equivalence-error", "equivalence-dup-warning", "add-error", "message-dismiss",
  ]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  for (const cmd of ["update_transaction", "delete_transaction", "restore_transaction"]) {
    assert.ok(html.includes(`"${cmd}"`), `missing invoke "${cmd}"`);
  }
  // Help expanders in all five panels; panels carry no tabindex stops.
  assert.equal((html.match(/<details class="help">/g) || []).length, 5);
  assert.ok(!html.includes('role="tabpanel" aria-labelledby="tab-presupuesto" tabindex'));
  assert.ok(!html.includes('role="tabpanel" aria-labelledby="tab-equivalencias" tabindex'));
  assert.ok(!html.includes('role="tabpanel" aria-labelledby="tab-movimientos" tabindex'));
  assert.ok(html.includes('<h1 class="sr-only">NeiFinance</h1>'), "document carries a single sr-only h1");
  // Headline mode toggle vocabulary (Real vs Según el plan), persisted in settings.
  assert.ok(html.includes('id="headline-mode-real"') && html.includes('id="headline-mode-plan"'),
    "headline mode toggle buttons missing");
  assert.ok(html.includes("Queda de los ingresos") && html.includes("Quedaría de los ingresos"),
    "headline captions for both modes missing");
  assert.ok(html.includes("sobre lo planeado"), "bucket header planned-vs-real wording missing");
  assert.ok(html.includes("headline_mode"), "toggle must persist headline_mode in ui settings");
  assert.ok(html.includes("sin asignar este mes"), "guidance unassigned note missing");
});

test("headline modes: plan compares objective vs planned, real compares planned vs real", () => {
  const block = html.slice(html.indexOf("function renderBudget"));
  assert.ok(block.includes("headlineMode()"), "renderBudget must branch on headlineMode()");
  assert.ok(block.includes('"Quedaría de los ingresos"'), "plan caption missing");
  assert.ok(block.includes('"Desviación del plan: "'), "real deviation line missing");
});

test("no contable: reserved category hooks (bar, section after buckets, hidden in movements)", () => {
  for (const id of ["nc-bar", "nc-message", "nc-goto", "non-countable-section", "non-countable", "tx-show-non-countable"]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  assert.ok(html.includes('isNonCountable'), "non-countable-by-section helper missing");
  assert.ok(html.includes('section === "non_countable"'), "non-countable must be decided by section, not by category text");
  assert.ok(html.includes("non_countable"), "budget view must read view.non_countable");
  assert.ok(html.includes("diferencia de ") && html.includes(" por cuadrar"), "monthly imbalance warning wording missing");
  // The section lives after the buckets container and before Sin asignar.
  const iBuckets = html.indexOf('id="buckets"');
  const iNc = html.indexOf('id="non-countable-section"');
  const iUn = html.indexOf('aria-label="Sin asignar"');
  assert.ok(iBuckets >= 0 && iNc > iBuckets && iUn > iNc, "No contable section must sit after Ahorro/buckets, before Sin asignar");
  // Movements list hides them unless the checkbox is on (unchecked by default).
  assert.ok(!html.includes('id="tx-show-non-countable" checked'), "non-countable toggle must default to hidden");
  assert.ok(html.includes("showNc || !isNonCountable"), "movements filter must hide non-countable by default");
  assert.ok(html.includes("oculto(s) entre los cargados"), "hidden count note missing");
});

test("fecha efectiva: toggle en filtros, campo en alta/edición y persistencia date_mode", () => {
  for (const id of ["tx-date-effective", "effective-date", "date-mode-tag"]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  assert.ok(!html.includes('id="tx-date-effective" checked'), "effective-date toggle must default to real date");
  assert.ok(html.includes("Por fecha efectiva"), "toggle label missing");
  assert.ok(html.includes("txImputedDate"), "movements must impute by the toggled date");
  assert.ok(html.includes("date_mode"), "date_mode must persist in ui settings");
  assert.ok(html.includes('invoke("list_transaction_months", { effective: dateEffEl.checked })'),
    "month options must follow the toggle");
  assert.ok(html.includes("eff \" + movementDate"), "eff marker in the movements list missing");
  assert.ok(html.includes("effective_date: effText ? effText : null"), "add form must send effective_date");
  assert.ok(html.includes("effective_date: tx.effective_date || null"), "edit undo must restore effective_date");
  assert.ok(html.includes("meses por fecha efectiva"), "budget tag wording missing");
});

test("row-edit update_transaction nests fields under input (Tauri (id, input) shape)", () => {
  // Tauri command is update_transaction(id, input: NewTx): JS must send
  // { id, input: { date, kind, amount, category, note } }, not flat fields.
  assert.match(
    html,
    /invoke\("update_transaction",\s*\{\s*id:\s*tx\.id,\s*input:\s*\{/,
    "update_transaction call must nest the tx fields under input:"
  );
  assert.doesNotMatch(
    html,
    /invoke\("update_transaction",\s*\{\s*id:\s*tx\.id,\s*date:/,
    "update_transaction call must not be flat"
  );
});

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
  const render = html.slice(html.indexOf("function renderPortfolio"));
  assert.ok(!render.includes(".innerHTML"), "portfolio render must use textContent only");
});

test("inversiones formats zero-total percentages as 0,0 %", () => {
  assert.match(html, /"0,0 %"/);
});

test("portfolio rows use camelCase amountCents (serde rename_all)", () => {
  // PortfolioItem serializes camelCase; transactions keep snake_case elsewhere.
  const block = html.slice(
    html.indexOf("// ---------- Inversiones"),
    html.indexOf("// ---------- Tabs")
  );
  assert.ok(block.includes("item.amountCents"), "portfolio block must read item.amountCents");
  assert.ok(!block.includes("item.amount_cents"), "portfolio block must not read item.amount_cents");
});

test("portfolio delete is instant with undo like the other tabs", () => {
  const block = html.slice(
    html.indexOf("// ---------- Inversiones"),
    html.indexOf("// ---------- Tabs")
  );
  assert.ok(!block.includes("confirmDeletePortfolioItem"), "portfolio delete must not block on a confirmation panel");
  assert.ok(block.includes("showDeleted"), "portfolio delete must offer undo");
  assert.ok(html.includes('"portfolio"'), "portfolio undo branch must exist");
});

test("inversiones critique hooks: labelled edit, datalists, empty guidance, no per-row bars", () => {
  const render = html.slice(html.indexOf("function renderPortfolio"), html.indexOf("async function refreshPortfolio"));
  assert.ok(!render.includes("progressbar"), "the donut replaces the per-row progress bars");
  assert.ok(html.includes('setAttribute("aria-label", "Editar '), "edit buttons need per-row aria-label");
  assert.ok(html.includes('id="pf-entities-list"'));
  assert.ok(html.includes('id="pf-concepts-list"'));
  assert.ok(html.includes("Nada apuntado en este bloque todavía — usa el formulario de este bloque."));
  assert.ok(!html.includes("portfolio-savings-subtotal") && !html.includes("portfolio-investments-subtotal"));
});

test("portfolio donut ids and slice builder exist, textContent only", () => {
  for (const id of ["donut-savings", "donut-investments", "donut-box-savings", "donut-box-investments", "donut-tip-savings", "donut-tip-investments"]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  assert.ok(html.includes("function buildDonut"), "buildDonut missing");
  assert.ok(html.includes('"Otros"'), "grouped slice label missing");
  const donut = html.slice(html.indexOf("function buildDonut"), html.indexOf("function renderPortfolio"));
  assert.ok(!donut.includes(".innerHTML"), "donut must paint via DOM/textContent only");
});

test("presupuesto dense rows: plan-figure edit button, ratio tooltip, movements detail without total row", () => {
  assert.ok(html.includes('"planwrap"'), "planwrap (plan button/hover input) missing");
  assert.ok(html.includes('setAttribute("data-tip"'), "ratio difference tooltip missing");
  assert.ok(html.includes('"Ver movimientos de "'), "movements expander missing");
  const block = html.slice(html.indexOf("function itemRow"), html.indexOf("function addConceptRow"));
  assert.ok(!block.includes("Total real"), "detail must not repeat the real total (the ratio already shows it)");
  assert.ok(!block.includes(".innerHTML"), "budget rows must use textContent only");
  assert.ok(html.includes('"Sin planificado todavía"'), "zero-plan tooltip text missing");
  assert.ok(html.includes('"plan-btn"'), "planned figure must be a real button, not a role on the wrapper");
  assert.ok(!html.includes("pencil-btn"), "the old pencil button must be gone");
  assert.ok(!html.includes('planwrap.setAttribute("role"'), "planwrap must carry no role (it only groups button + input)");
  assert.ok(!html.includes('span.setAttribute("role", "img")'), "ratio must not wrap controls in role=img");
  assert.ok(html.includes('"sr-only"'), "ratio needs a visually-hidden text alternative");
  assert.ok(html.includes("prefers-reduced-motion"), "reduced-motion block missing");
  assert.ok(html.includes("ensureDetail"), "lazy detail builder missing");
  assert.ok(!html.includes('id="salary-ratio"'), "the special salary row must be gone («Sueldo» is a normal Ingresos concept)");
  assert.ok(!html.includes('id="salary-input"'), "the special salary input must be gone");
  assert.ok(!html.includes('id="salary-pencil"'), "static salary pencil must be gone");
  assert.ok(html.includes("item.synthetic"), "synthetic «Otros» rows must skip plan editing");
  assert.ok(html.includes("!i.synthetic"), "knownConcepts must exclude synthetic «Otros» rows");
  assert.ok(html.includes(".assign-row") === false, "dead .assign-row styles must be gone");
  assert.ok(html.includes('id="income-ratio"'),
    "income section must reuse the ratio pattern (no separate progress track: the alloc bar carries it)");
  assert.ok(html.indexOf('id="monthnav"') === -1 && html.indexOf('class="monthnav"') < html.indexOf('id="income-ratio"'),
    "month controls must live in the headline sheet, before the income section");
  assert.ok(html.includes('"Sin repartir " + formatCents(rem)'),
    "plan-mode bar must label the unallocated remainder");
  assert.ok(html.includes('"Desviación del plan: "'),
    "real-mode bar area must carry the signed deviation line");
});

test("ajustes tab after movimientos with about, backup and auto-backup ids", () => {
  const iM = html.indexOf('data-tab="movimientos"');
  const iA = html.indexOf('data-tab="ajustes"');
  assert.ok(iM >= 0 && iA > iM, "Ajustes tab must follow Movimientos");
  assert.match(html, /id="panel-ajustes"[^>]*role="tabpanel"/);
  for (const id of [
    "about-version",
    "exportar",
    "importar",
    "import-preview",
    "import-preview-title",
    "import-preview-table",
    "import-file-name",
    "replace-confirm",
    "replace-confirm-text",
    "replace-confirm-btn",
    "replace-cancel-btn",
    "backup-live",
    "importar-fusionar",
    "importar-reemplazar",
    "importar-cancelar",
    "copia-auto-hint",
    "copia-auto-activada",
    "copia-auto-ruta",
    "copia-auto-elegir",
    "copia-auto-dias",
    "copia-auto-guardar",
    "copia-auto-ultima",
    "copia-auto-error",
    "backup-notice",
  ]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  assert.ok(html.includes('href="https://github.com/Neikon/neifinance"'));
  assert.ok(html.includes('href="https://github.com/Neikon/neifinance/releases"'));
  assert.ok(html.includes('target="_blank" rel="noopener"'));
  assert.ok(html.includes("Si un programa está escribiendo en tu base ahora mismo, páralo antes de reemplazar."));
  assert.ok(html.includes("copia de seguridad de ella (fichero «pre-import»)"));
});

test("ajustes invokes the seven backup commands and dialog/app APIs", () => {
  for (const cmd of [
    "export_backup", "import_preview", "merge_import", "replace_import",
    "get_backup_settings", "save_backup_settings", "maybe_run_due_backup",
  ]) {
    assert.ok(html.includes(`"${cmd}"`), `missing invoke "${cmd}"`);
  }
  assert.ok(html.includes("window.__TAURI__.dialog.save"));
  assert.ok(html.includes("window.__TAURI__.dialog.open"));
  assert.ok(html.includes("window.__TAURI__.app.getVersion"));
  // Settings/preview serde field names are snake_case verbatim.
  for (const field of ["enabled", "destination", "interval_days", "last_success"]) {
    assert.ok(html.includes(field), `missing settings field ${field}`);
  }
  for (const field of ["transactions", "tx_min_date", "tx_max_date", "budget_months", "budget_items", "equivalences", "portfolio_items"]) {
    assert.ok(html.includes(field), `missing BackupInfo field ${field}`);
  }
  const block = html.slice(html.indexOf("panel-ajustes"), html.indexOf("</main>"));
  assert.ok(!block.includes(".innerHTML"), "ajustes panel must not paint data as HTML");
});

test("ajustes disables export/import buttons while their invoke is in flight", () => {
  assert.ok(html.includes("exportBtn.disabled = true"), "export must disable its button");
  assert.ok(html.includes("function setImportBusy(busy"), "import actions share one busy guard");
  assert.ok(html.includes("setImportBusy(true"), "import must disable Fusionar/Reemplazar while invoking");
  assert.ok(html.includes("setImportBusy(false"), "import buttons re-enable after invoking");
  assert.ok((html.match(/finally \{/g) || []).length >= 3, "guards must re-enable in finally");
  assert.ok(html.includes("exportBtn.disabled = false"));
});

test("ajustes bucket targets: three pct fields, save, error and invokes", () => {
  for (const id of [
    "bucket-targets-needs", "bucket-targets-wants", "bucket-targets-savings",
    "bucket-targets-save", "bucket-targets-error", "bucket-targets-total",
  ]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  assert.match(html, /invoke\("get_bucket_targets"\)/);
  assert.match(html, /invoke\("set_bucket_targets", \{ targets: next \}\)/);
  // Bucket titles and the objectives note paint the pct from the view, not a fixed 50/30/20.
  assert.ok(html.includes("bucket.target_pct"), "bucket title must use target_pct");
  assert.ok(!html.includes("SECTION_PCT"), "fixed SECTION_PCT must be gone");
  assert.ok(!html.includes('id="objectives-note">Objetivos: 50%'), "objectives note must not hardcode 50/30/20");
});

test("datalist suggestion: Enter completes the match instead of saving the partial text", () => {
  const block = html.match(/function datalistMatches\(input\) \{[\s\S]*?\n  \}\n  function pickDatalistSuggestion\(input\) \{[\s\S]*?\n  \}/);
  assert.ok(block, "pickDatalistSuggestion helpers not found in ui/index.html");
  const pick = new Function(`${block[0]}; return pickDatalistSuggestion;`)();
  const stub = (values) => {
    globalThis.document = { getElementById: (id) => (id === "concept-list" ? { options: values.map((value) => ({ value })) } : null) };
  };
  const input = (value, extra = {}) => ({ value, getAttribute: (n) => (n === "list" ? "concept-list" : null), removeAttribute() {}, ...extra });
  stub(["Supermercado", "Ocio", "No contable"]);
  // Partial text completed with the (first) datalist match, no save yet.
  const oc = input("oc");
  assert.equal(pick(oc), true);
  assert.equal(oc.value, "Ocio");
  // Arrow navigation (_dlIndex) picks that suggestion, not the first.
  stub(["Ocio", "Comercio", "Sueldo"]);
  const o = input("o", { _dlIndex: 1 });
  assert.equal(pick(o), true);
  assert.equal(o.value, "Comercio");
  // Exact value, no match and no list: nothing to complete, Enter saves as before.
  const exact = input("Ocio");
  assert.equal(pick(exact), false);
  assert.equal(exact.value, "Ocio");
  assert.equal(pick(input("xyz")), false);
  assert.equal(pick({ value: "oc", getAttribute: () => null, removeAttribute() {} }), false);
  // Both inline-edit Enter handlers consult the suggestion before saving.
  assert.ok(html.includes("pickDatalistSuggestion(inp)"), "transaction edit Enter must complete first");
  assert.ok(html.includes("pickDatalistSuggestion(e.target)"), "portfolio edit Enter must complete first");
});

test("equivalencias: el preview deduplica categorías de la lista plana", () => {
  assert.ok(html.includes("new Set(currentBudgetView.unassigned"), "preview must dedupe categories with a Set");
});

test("sección en movimientos: columna, selector en alta/edición y payload con section", () => {
  assert.ok(html.includes('id="tx-section"'), "add-form section selector missing");
  assert.ok(html.includes('<th scope="col">Sección</th>'), "movements table needs a Sección column");
  assert.ok(html.includes('value="non_countable"'), "section options must include No contable");
  assert.ok(html.includes("section: sectionText ? sectionText : null"), "add form must send section");
  assert.ok(html.includes("section: secSel.value ? secSel.value : null"), "row edit must send section");
  assert.ok(html.includes("section: tx.section || null"), "edit undo must restore section");
  assert.ok(html.includes("SECTION_LABELS"), "section labels map missing");
  assert.ok(html.includes('ingresos: "Ingresos"'), "ingresos label missing");
  assert.ok(!html.includes('value="income_extra"'), "income_extra must be gone from the UI selects");
  assert.ok(!html.includes('value="salary"'), "salary pseudo-section must be gone from the UI selects");
});

test("categoría/concepto: columnas renombradas, payloads y validación por fecha efectiva", () => {
  const theadStart = html.indexOf('<th scope="col">Fecha</th>');
  const thead = html.slice(theadStart, html.indexOf("</thead>", theadStart));
  const cols = ["Sección", "Categoría", "Concepto", "Nota"].map((c) => thead.indexOf(`>${c}<`));
  assert.ok(cols.every((i) => i >= 0) && cols[0] < cols[1] && cols[1] < cols[2] && cols[2] < cols[3],
    "movements columns must read Sección · Categoría · Concepto · Nota");
  assert.ok(!html.includes("Categoría del extracto"), "old bank-column label must be gone");
  assert.ok(!html.includes('id="category-list"'), "old datalist id must be gone");
  assert.ok(html.includes("concept: conceptText"), "add form must send concept");
  assert.ok(html.includes("concept: conceptIn.value"), "row edit must send concept");
  assert.ok(html.includes("category: categoryVal"), "add/edit must send the budget category");
  assert.ok(html.includes("function fillCategorySelect"), "category select builder missing");
  assert.ok(html.includes("function categoryMonthOf"), "effective-month category resolution missing");
  assert.ok(html.includes("+ Nueva categoría…"), "new-category escape hatch missing");
  assert.ok(html.includes('"__new"'), "new-category sentinel missing");
  assert.ok(html.includes('"+ categoría"'), "Presupuesto add buttons must read + categoría");
  assert.ok(!html.includes('"+ concepto"'), "budget concepto buttons must be gone");
  assert.ok(html.includes("id=\"tx-category-filter\""), "category filter missing");
  assert.ok(html.includes("no existe en el plan de esa sección"), "plainError must explain unknown categories");
  // Cabeceras alineadas con sus valores: solo Importe (6ª columna) va a la
  // derecha, como td.amt; Concepto (4ª) y Nota (5ª) quedan a la izquierda.
  assert.ok(html.includes("#movements-table th:nth-child(6) { text-align: right; }"),
    "Importe header must right-align (6th column)");
  assert.ok(!html.includes("#movements-table th:nth-child(4)"),
    "Concepto header must not right-align (4th column)");
  // Presupuesto detail: with a single bank-concept group there is no group
  // header, so the row itself must carry the concepto (plus nota if any).
  const detail = html.slice(html.indexOf("function detailEl"), html.indexOf("function detailEl") + 2600);
  assert.ok(detail.includes('order.length === 1 ? " · " + mov.concept : ""'),
    "single-group detail rows must show the bank concepto");
});

test("text selection stands out: accent background with accent-ink text, no muted --selection token", () => {
  assert.match(html, /::selection \{ background: var\(--accent\); color: var\(--accent-ink\); \}/);
  assert.ok(!html.includes("--selection"), "unused --selection tokens must be gone");
});

const sortMatch = html.match(/function sortBudgetItems\(items, mode\) \{[\s\S]*?\n  \}/);
assert.ok(sortMatch, "sortBudgetItems not found in ui/index.html");
const sortBudgetItems = new Function(`${sortMatch[0]}; return sortBudgetItems;`)();

test("sortBudgetItems: modes ordenan una copia y «Otros» sintético va siempre último", () => {
  const items = [
    { name: "Comida", planned_cents: 30000, real_cents: 10000 },
    { name: "Otros", planned_cents: 0, real_cents: 500000, synthetic: true },
    { name: "Alquiler", planned_cents: 10000, real_cents: 90000 },
    { name: "IBI", planned_cents: 20000, real_cents: 20000 },
  ];
  const names = (mode) => sortBudgetItems(items, mode).map((i) => i.name);
  assert.deepEqual(names("manual"), ["Comida", "Alquiler", "IBI", "Otros"]);
  assert.deepEqual(names("planned-desc"), ["Comida", "IBI", "Alquiler", "Otros"]);
  assert.deepEqual(names("planned-asc"), ["Alquiler", "IBI", "Comida", "Otros"]);
  assert.deepEqual(names("real-desc"), ["Alquiler", "IBI", "Comida", "Otros"]);
  assert.deepEqual(names("real-asc"), ["Comida", "IBI", "Alquiler", "Otros"]);
  assert.deepEqual(names("name-asc"), ["Alquiler", "Comida", "IBI", "Otros"]);
  // No muta la lista de entrada.
  assert.deepEqual(items.map((i) => i.name), ["Comida", "Otros", "Alquiler", "IBI"]);
});

test("ordenar conceptos: invoke reorder_budget_items, persistencia budget_sort e icono drag-handle", () => {
  assert.ok(html.includes('"reorder_budget_items"'), "manual reorder must invoke reorder_budget_items");
  assert.ok(html.includes("budget_sort"), "sort mode must persist in ui settings (budget_sort)");
  assert.ok(html.includes("drag-handle"), "rows need the polyvalent drag handle");
  assert.ok(html.includes("Orden:"), "section footer needs the Orden selector label");
  assert.ok(html.includes('h("select", "ledger-select")'), "sort select must reuse the shared ledger-select style");
  assert.ok(!html.includes(".sortctl select"), "sort select must not carry a one-off style");
});

test("renombrar categoría: botón ✎ junto al nombre que invoca rename_budget_item", () => {
  assert.ok(html.includes('"rename_budget_item"'), "rename must invoke rename_budget_item");
  assert.ok(html.includes("rename-btn"), "category rows need the ✎ rename button");
  assert.ok(html.includes("Renombrar "), "rename button needs an accessible label");
  assert.ok(html.includes("oldName: item.name"), "rename must send the current name");
});

test("avisos sin fondo de caja: ni la barra ni el mensaje pintan fondo", () => {
  for (const sel of ["#message-bar", "#nc-bar", "#nc-message"]) {
    assert.ok(!new RegExp(sel + " \\{[^}]*background").test(html), sel + " must not paint a background");
  }
  for (const cls of ["is-error", "is-ok", "is-neutral"]) {
    assert.ok(!new RegExp("#message\\." + cls + " \\{[^}]*background").test(html), "#message." + cls + " must not paint a background");
  }
  // El tipo se sigue distinguiendo por el color del texto, no por la caja.
  assert.ok(html.includes("#message.is-error { color: var(--expense);"), "error notice text must be expense-coloured");
  assert.ok(html.includes("#nc-message {"), "nc notice rule must exist");
});

test("lápiz del detalle: icono SVG centrado y fila .mov con align-items center", () => {
  const start = html.indexOf("function movEditBtn");
  const block = html.slice(start, html.indexOf("gotoEditTransaction", start));
  assert.ok(block.includes("inlineSvg"), "movEditBtn must draw the pencil as SVG, not a text glyph");
  assert.ok(!block.includes("✎"), "movEditBtn must not use the ✎ text glyph (its ink sits low)");
  assert.ok(/\.mov \{[^}]*align-items: center/.test(html), ".mov rows must centre their items");
});

test("sección con un concepto no se estrecha: sin clase single ni cap de 560px", () => {
  assert.ok(!html.includes("concepts.single"), "the single-item 560px cap must be gone");
  assert.ok(!html.includes('" single"'), "renderBudget must not add the single class");
});

test("ventana sin decoración del sistema: frameless, controles propios y cabecera que no crece", () => {
  const conf = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  assert.equal(conf.app.windows[0].decorations, false, "window must opt out of system decorations");
  const caps = JSON.parse(readFileSync(new URL("../src-tauri/capabilities/default.json", import.meta.url), "utf8"));
  for (const perm of ["core:window:allow-close", "core:window:allow-minimize", "core:window:allow-toggle-maximize", "core:window:allow-start-resize-dragging", "core:window:allow-start-dragging", "core:window:allow-internal-toggle-maximize"]) {
    assert.ok(caps.permissions.includes(perm), `capability ${perm} missing`);
  }
  // Cabecera en una línea: nowrap, hueco arrastrable ≥28px y controles ─ ▢ ✕.
  assert.match(html, /\.bar \{[^}]*flex-wrap: nowrap/, ".bar must never wrap to a second line");
  assert.ok(html.includes('class="drag-spacer"'), "drag spacer missing");
  assert.ok(html.includes("data-tauri-drag-region"), "drag region missing");
  assert.match(html, /\.drag-spacer \{[^}]*min-width: 28px/, "drag spacer must keep a 28px minimum");
  for (const action of ["minimize", "toggleMaximize", "close"]) {
    assert.ok(html.includes(`data-window-action="${action}"`), `window button ${action} missing`);
  }
  assert.ok(html.includes("getCurrentWindow"), "window buttons must call the Tauri window API");
  assert.ok(html.includes("startResizeDragging"), "edge resize handles must call startResizeDragging");
  // Asas de 8px y esquinas diagonales en L de 16px a lo largo de cada borde (estilo Chromium).
  assert.ok(html.includes("left:16px;right:16px;height:8px"), "edge handles must be 8px thick");
  assert.ok(html.includes("width:16px;height:8px;cursor:nwse-resize"), "corner L horizontal segment missing");
  assert.ok(html.includes("width:8px;height:16px;cursor:nesw-resize"), "corner L vertical segment missing");
  // Cabecera fija al hacer scroll: la zona de arrastre y las pestañas quedan siempre a mano.
  assert.match(html, /header \{[^}]*position: sticky/, "header must stick to the top while scrolling");
  assert.match(html, /main \* \{ scroll-margin-top:/, "scrolled-to content must clear the sticky header");
  // Colapso: pastilla fuera antes que las pestañas; pestañas a desplegable en estrecho.
  assert.ok(html.includes('id="tabs-menu-btn"'), "tabs dropdown toggle missing");
  assert.ok(!html.includes('class="local"'), "trust pill must be gone: only two header modes (inline tabs or dropdown)");
  assert.ok(!html.includes(".local {"), "no .local styles left behind");
  assert.match(html, /@media \(max-width: 1100px\) \{[\s\S]*?nav\.tabs-open/, "tabs must fold into the dropdown at ≤1100px (inline header needs ~1070px)");
  assert.match(html, /nav\.tabs-open/, "narrow nav must open via a tabs-open class");
  assert.equal(conf.app.windows[0].minWidth, 640, "window min width must keep the dropdown header usable");
  assert.ok(html.includes("tabsMenuBtn"), "menu toggle wiring missing");
  assert.ok(html.includes("syncTabsMenuLabel"), "menu label must mirror the active tab");
});

test("formatCents formats cents as es-ES euros text", () => {
  assert.equal(formatCents(0), "0,00 €");
  assert.equal(formatCents(5), "0,05 €");
  assert.equal(formatCents(1250), "12,50 €");
  assert.equal(formatCents(150000), "1.500,00 €");
  assert.equal(formatCents(123456789), "1.234.567,89 €");
  assert.equal(formatCents(-375), "3,75 €");
});
