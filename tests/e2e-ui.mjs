// Browser UI tests (Playwright + headless Chromium, devcontainer only).
// Loads the real ui/index.html and injects a mocked Tauri bridge
// (window.__TAURI__.core.invoke) BEFORE any page script runs. The mock
// returns the exact serde shapes core emits (camelCase portfolio fields,
// snake_case budget/transaction fields) — shapes themselves stay pinned
// by the Rust MCP contract tests; this script pins DOM behavior.
// Run: ./scripts/in-dev.sh 'npm install --cache /tmp/npm-cache && HOME=/tmp node tests/e2e-ui.mjs'
import http from "node:http";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const html = await readFile(path.join(root, "ui", "index.html"), "utf8");
const server = http.createServer((req, res) => {
  if (req.url === "/" || req.url === "/index.html") {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
    res.end(html);
  } else {
    res.writeHead(404);
    res.end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${server.address().port}/`;

let failures = 0;
function check(name, cond) {
  console.log(`${cond ? "ok" : "FAIL"} - ${name}`);
  if (!cond) failures++;
}

// Injected before any page script (Playwright addInitScript). Self-contained:
// it cannot reference this module's scope.
function mockBridge() {
  const items = [
    { id: 1, section: "savings", entity: "Banco", concept: "Fondo emergencia", amountCents: 200000 },
    { id: 2, section: "investments", entity: "MyInvestor", concept: "MSCI World", amountCents: 30000 },
    { id: 3, section: "investments", entity: "Indexa", concept: "Renta fija", amountCents: 70000 },
  ];
  let nextId = 4;
  function parseAmount(text) {
    let t = String(text).trim().replace(/\s/g, "");
    if (t.includes(",")) t = t.replace(/\./g, "").replace(",", ".");
    const n = Number(t);
    if (!t || !Number.isFinite(n) || n <= 0) throw "invalid amount: " + text;
    return Math.round(n * 100);
  }
  function validate(section, entity, concept, cents) {
    if (section !== "savings" && section !== "investments") throw "invalid portfolio section: " + section;
    if (!entity.trim()) throw "entity must not be empty";
    if (!concept.trim()) throw "concept must not be empty";
    if (!(cents > 0)) throw "amount must be > 0";
  }
  function view() {
    const savingsCents = items.filter((i) => i.section === "savings").reduce((s, i) => s + i.amountCents, 0);
    const investmentsCents = items.filter((i) => i.section === "investments").reduce((s, i) => s + i.amountCents, 0);
    return {
      totalCents: savingsCents + investmentsCents,
      savingsCents,
      investmentsCents,
      items: items.map((i) => ({ ...i })),
    };
  }
  let bucketTargets = { needs_pct: 50, wants_pct: 30, savings_pct: 20 };
  const bucket = (section) => ({
    section, target_pct: bucketTargets[section + "_pct"], target_cents: 0, planned_cents: 0, real_cents: 0, consumed_pct: 0, remaining_cents: 0,
  });
  let backupSettings = { enabled: false, destination: null, interval_days: 7, last_success: null };
  let uiSettings = { theme: "system", density: "comfortable", font_scale: 100, restore_tab: true, last_tab: "presupuesto", headline_mode: "real", date_mode: "real", budget_sort: {} };
  // Stateful budget items so upsert_budget_item edits show up on refresh.
  const budgetItems = [
    { section: "ingresos", name: "Sueldo", planned_cents: 180000, real_cents: 0, synthetic: false, movements: [] },
    { section: "needs", name: "Exceso", planned_cents: 1000, real_cents: 2500, synthetic: false, movements: [
      { id: "t7", date: "2026-12-02", kind: "expense", concept: "Exceso", category: "Exceso", note: "Extra", amount_cents: 2500, effective_date: null } ] },
    { section: "needs", name: "Comida", planned_cents: 5000, real_cents: 4120, synthetic: false, movements: [] },
    { section: "wants", name: "Ocio", planned_cents: 15000, real_cents: 6590, synthetic: false, movements: [
      { id: "t5", date: "2026-12-06", kind: "expense", concept: "CINE YORCA", category: "Ocio", note: "Cine", amount_cents: 2400, effective_date: null },
      { id: "t6", date: "2026-12-14", kind: "expense", concept: "BAR PLAZA", category: "Ocio", note: "Terraza", amount_cents: 4190, effective_date: null } ] }];
  const mockTxs = [
    { id: "t1", date: "2026-12-10", kind: "expense", amount_cents: 4120, concept: "Supermercado", category: null, note: "", effective_date: null, source: "manual", created_at: "2026-12-10T00:00:00.000Z" },
    { id: "t2", date: "2026-12-03", kind: "income", amount_cents: 10000, concept: "telefono", category: null, note: "móvil", effective_date: null, section: "non_countable", source: "manual", created_at: "2026-12-03T00:00:00.000Z" },
    { id: "t3", date: "2026-12-04", kind: "expense", amount_cents: 9700, concept: "telefono", category: null, note: "móvil", effective_date: null, section: "non_countable", source: "manual", created_at: "2026-12-04T00:00:00.000Z" },
    { id: "t0", date: "2026-11-29", kind: "income", amount_cents: 180000, concept: "NOMINA EMPRESA SL", category: "Sueldo", note: "Nómina diciembre", effective_date: "2026-12-01", section: "ingresos", source: "agent", created_at: "2026-11-29T00:00:00.000Z" },
    { id: "t5", date: "2026-12-06", kind: "expense", amount_cents: 2400, concept: "CINE YORCA", category: "Ocio", note: "Cine", effective_date: null, section: "wants", source: "agent", created_at: "2026-12-06T00:00:00.000Z" },
    { id: "t6", date: "2026-12-14", kind: "expense", amount_cents: 4190, concept: "BAR PLAZA", category: "Ocio", note: "Terraza", effective_date: null, section: "wants", source: "agent", created_at: "2026-12-14T00:00:00.000Z" },
    { id: "t7", date: "2026-12-02", kind: "expense", amount_cents: 2500, concept: "Exceso", category: "Exceso", note: "Extra", effective_date: null, section: "needs", source: "agent", created_at: "2026-12-02T00:00:00.000Z" },
    { id: "t8", date: "2026-12-05", kind: "expense", amount_cents: 1000, concept: "Comercio raro", category: null, note: "Compra A", effective_date: null, section: null, source: "agent", created_at: "2026-12-05T00:00:00.000Z" },
    { id: "t9", date: "2026-12-09", kind: "expense", amount_cents: 234, concept: "Comercio raro", category: null, note: "Compra B", effective_date: null, section: null, source: "agent", created_at: "2026-12-09T00:00:00.000Z" },
  ];
  window.__invokeCalls = [];
  async function invoke(cmd, args = {}) {
    window.__invokeCalls.push({ cmd, args });
    switch (cmd) {
      case "export_backup":
        return args.dest;
      case "import_preview":
        return {
          current: { transactions: 3, tx_min_date: "2026-01-01", tx_max_date: "2026-12-01", budget_months: 2, budget_items: 5, equivalences: 1, portfolio_items: 2 },
          incoming: { transactions: 10, tx_min_date: "2025-06-15", tx_max_date: "2026-11-20", budget_months: 4, budget_items: 9, equivalences: 3, portfolio_items: 7 },
        };
      case "merge_import":
        if (window.__holdMerge) {
          await new Promise((r) => { window.__releaseMerge = r; });
        }
        return { transactions_inserted: 10, transactions_skipped: 0, budget_months_inserted: 4, budget_months_skipped: 0, budget_items_inserted: 9, budget_items_skipped: 0, equivalences_inserted: 3, equivalences_skipped: 0, portfolio_items_inserted: 7, portfolio_items_skipped: 0 };
      case "replace_import":
        return null;
      case "get_backup_settings":
        return { ...backupSettings };
      case "save_backup_settings": {
        const s = args.settings;
        if (!(s.interval_days >= 1 && s.interval_days <= 365)) throw "interval_days must be between 1 and 365";
        backupSettings = { ...s };
        return { ...backupSettings };
      }
      case "maybe_run_due_backup":
        return "NotConfigured";
      case "get_ui_settings":
        return { ...uiSettings };
      case "save_ui_settings":
        uiSettings = { ...args.settings };
        return { ...uiSettings };
      case "get_bucket_targets":
        return { ...bucketTargets };
      case "set_bucket_targets": {
        const t = args.targets;
        const sum = t.needs_pct + t.wants_pct + t.savings_pct;
        if ([t.needs_pct, t.wants_pct, t.savings_pct].some((v) => !(v >= 0 && v <= 100))) throw "invalid pct: must be between 0 and 100";
        if (sum !== 100) throw "budget target percentages must sum to 100, got " + sum;
        bucketTargets = { ...t };
        return { ...bucketTargets };
      }
      case "list_portfolio":
        return view();
      case "add_portfolio_item": {
        const cents = parseAmount(args.amount);
        validate(args.section, args.entity, args.concept, cents);
        const item = {
          id: nextId++, section: args.section,
          entity: args.entity.trim(), concept: args.concept.trim(), amountCents: cents,
        };
        items.push(item);
        return item.id;
      }
      case "update_portfolio_item": {
        const item = items.find((i) => i.id === args.id);
        if (!item) throw "portfolio item not found: " + args.id;
        const cents = parseAmount(args.amount);
        validate(args.section, args.entity, args.concept, cents);
        item.section = args.section;
        item.entity = args.entity.trim();
        item.concept = args.concept.trim();
        item.amountCents = cents;
        return { ...item };
      }
      case "delete_portfolio_item": {
        const idx = items.findIndex((i) => i.id === args.id);
        if (idx < 0) throw "portfolio item not found: " + args.id;
        return items.splice(idx, 1)[0];
      }
      case "get_summary":
        return { income_cents: 0, expense_cents: 0, count: 0 };
      case "list_transactions":
        return mockTxs.map((t) => ({ ...t }));
      case "list_transaction_months": {
        const months = [...new Set(mockTxs.map((t) =>
          (args.effective && t.effective_date ? t.effective_date : t.date).slice(0, 7)))].sort().reverse();
        return months;
      }
      case "list_equivalences":
        return [];
      case "get_budget": {
        const sueldoReal = uiSettings.date_mode === "effective" ? 180000 : 0;
        const items = budgetItems.map((i) => i.name === "Sueldo"
          ? { ...i, real_cents: sueldoReal, movements: sueldoReal ? [
              { id: "t0", date: "2026-11-29", kind: "income", concept: "NOMINA EMPRESA SL", category: "Sueldo", note: "Nómina diciembre", amount_cents: 180000, effective_date: "2026-12-01" } ] : [] }
          : { ...i, synthetic: false });
        return {
          month: args.month || "2026-12",
          planned_income_cents: items.filter((i) => i.section === "ingresos").reduce((a, i) => a + i.planned_cents, 0),
          items,
          buckets: [bucket("needs"), bucket("wants"), bucket("savings")],
          unassigned: [
            { id: "t8", date: "2026-12-05", kind: "expense", concept: "Comercio raro", category: null, note: "Compra A", amount_cents: 1000, effective_date: null },
            { id: "t9", date: "2026-12-09", kind: "expense", concept: "Comercio raro", category: null, note: "Compra B", amount_cents: 234, effective_date: null } ],
          non_countable: {
            income_cents: 10000, expense_cents: 9700, difference_cents: 300,
            movements: [
              { id: "t2", date: "2026-12-03", kind: "income", concept: "telefono", category: null, note: "móvil", amount_cents: 10000, effective_date: null },
              { id: "t3", date: "2026-12-04", kind: "expense", concept: "telefono", category: null, note: "móvil", amount_cents: 9700, effective_date: null },
            ],
          },
        };
      }
      case "upsert_budget_item": {
        // Planned amounts accept exact zero (>= 0), unlike movements/portfolio.
        let t = String(args.amount).trim().replace(/\s/g, "");
        if (t.includes(",")) t = t.replace(/\./g, "").replace(",", ".");
        const n = Number(t);
        if (!t || !Number.isFinite(n) || n < 0) throw "invalid plan amount: " + args.amount;
        const cents = Math.round(n * 100);
        const found = budgetItems.find((i) => i.section === args.section &&
          i.name.trim().toLowerCase() === String(args.name).trim().toLowerCase());
        if (found) found.planned_cents = cents;
        else budgetItems.push({ section: args.section, name: args.name, planned_cents: cents, real_cents: 0, movements: [] });
        return {};
      }
      case "reorder_budget_items": {
        const inSection = budgetItems.filter((i) => i.section === args.section);
        const rest = budgetItems.filter((i) => i.section !== args.section);
        const ordered = args.names.map((n) => inSection.find((i) => i.name === n)).filter(Boolean);
        const leftover = inSection.filter((i) => !args.names.includes(i.name));
        budgetItems.length = 0;
        budgetItems.push(...rest, ...ordered, ...leftover);
        return {};
      }
      case "rename_budget_item": {
        const norm = (s) => String(s || "").trim().toLowerCase();
        if (!String(args.newName || "").trim()) throw "category name must not be empty";
        const clash = budgetItems.some((i) => norm(i.name) === norm(args.newName) &&
          !(i.section === args.section && norm(i.name) === norm(args.oldName)));
        if (clash) throw "category '" + args.newName + "' already exists";
        for (const i of budgetItems) {
          if (i.section === args.section && norm(i.name) === norm(args.oldName)) {
            i.name = args.newName;
            for (const m of i.movements || []) if (norm(m.category) === norm(args.oldName)) m.category = args.newName;
          }
        }
        for (const t of mockTxs) {
          if (t.section === args.section && norm(t.category) === norm(args.oldName)) t.category = args.newName;
        }
        return {};
      }
      default:
        return {};
    }
  }
  window.__TAURI__ = {
    core: { invoke },
    dialog: {
      save: async () => "/tmp/export.db",
      open: async () => "/tmp/copia.db",
    },
    app: { getVersion: async () => "0.0.0-test" },
  };
}

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || "/usr/bin/chromium",
  args: ["--no-sandbox", "--disable-dev-shm-usage"],
});
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
  await page.addInitScript(mockBridge);

  await page.goto(url);
  await page.waitForSelector('[data-tab="inversiones"]');
  check("sin mensaje no hay barra huérfana (#message-bar oculta)",
    !(await page.locator("#message-bar").isVisible()));

  // 0) Presupuesto denso: ratio Real/Planificado, tooltip de diferencia y
  // desplegable de movimientos exactos (sin fila de total redundante).
  const ocioRatio = page.locator(".concept-row", { hasText: "Ocio" }).locator(".ratio");
  check("ratio Real/Planificado de Ocio",
    ((await ocioRatio.textContent()).replace(/\s+/g, " ")).includes("65,90 € / 150,00 €"));
  const ocioRow = page.locator(".concept-row", { hasText: "Ocio" });
  const ocioAlt = (await ocioRow.locator(".sr-only").first().textContent()) || "";
  const ocioVisibleText = (await ocioRow.innerText()).split(ocioAlt).join("");
  check("el planificado no se duplica en la fila (fuera del texto alternativo sr-only)",
    (ocioVisibleText.match(/150,00 €/g) || []).length === 1);
  check("la cifra planificada es el botón de edición dentro del ratio",
    await page.locator(".concept-row", { hasText: "Ocio" }).locator(".ratio .planwrap .plan-btn").isVisible());
  check("tooltip de diferencia en el ratio",
    (await ocioRatio.getAttribute("data-tip")).includes("Diferencia +84,10 €"));
  const ocioDetail = page.locator(".concept-row", { hasText: "Ocio" }).locator(".detail");
  check("detalle de movimientos cerrado al inicio", !(await ocioDetail.isVisible()));
  await page.getByRole("button", { name: "Ver movimientos de Ocio" }).click();
  await ocioDetail.waitFor({ state: "visible" });
  const detailText = await ocioDetail.innerText();
  check("desplegable lista los movimientos exactos",
    detailText.includes("Cine") && detailText.includes("24,00 €") && detailText.includes("Terraza"));
  check("sin fila «Total real» redundante", !detailText.includes("Total real"));
  check("el lápiz del detalle es un SVG centrado con el importe de su fila",
    await page.evaluate(() => {
      const row = document.querySelector(".concept-row.open .mov");
      const btn = row && row.querySelector(".mov-edit");
      const svg = btn && btn.querySelector("svg");
      const amt = row && row.querySelector(".amt");
      if (!svg || !amt) return false;
      const c = (el) => { const r = el.getBoundingClientRect(); return r.top + r.height / 2; };
      return Math.abs(c(svg) - c(amt)) <= 2;
    }));
  // Lápiz en el detalle: salta a Movimientos con la edición de ese movimiento
  // ya abierta en su fila (destellada), sin pasar por el botón Editar de allí.
  await ocioDetail.getByRole("button", { name: /Editar movimiento CINE YORCA 24,00/ }).click();
  await page.waitForFunction(() => document.querySelector('[data-tx-id="t5"].mov-goto-flash'));
  check("sección con un solo concepto ocupa el ancho completo (sin cap)",
    await page.evaluate(() => {
      const sec = document.querySelector('[data-section="wants"]');
      const row = sec.querySelector(".concept-row");
      return Math.abs(row.getBoundingClientRect().width - sec.querySelector(".concepts").getBoundingClientRect().width) <= 2;
    }));
  check("el lápiz del detalle abre la edición en Movimientos",
    ((await page.locator('#list tr[data-tx-id="t5"]').getAttribute("class")) || "").includes("mov-goto-flash")
    && (await page.locator('[aria-label="Concepto (del extracto)"]').inputValue()) === "CINE YORCA"
    && (await page.locator('[aria-label="Categoría"]').inputValue()) === "Ocio"
    && (await page.locator('[aria-label="Sección"]').inputValue()) === "wants"
    && (await page.locator('[aria-label="Importe en euros"]').inputValue()) === "24,00");
  await page.locator('#list tr[data-tx-id="t5"]').getByRole("button", { name: "Cancelar" }).click();
  await page.click('[data-tab="presupuesto"]');
  await page.waitForFunction(() =>
    document.querySelector("#tab-presupuesto")?.getAttribute("aria-selected") === "true");
  // Over-plan spending turns the real red and says so in the tooltip.
  const excesoRatio = page.locator(".concept-row", { hasText: "Exceso" }).locator(".ratio");
  check("real por encima del plan va en rojo",
    ((await excesoRatio.locator(".real").getAttribute("class")) || "").includes("bad"));
  check("tooltip dice que te pasas del plan",
    (await excesoRatio.getAttribute("data-tip")).includes("Te pasas del plan por 15,00 €"));
  // Headline mode toggle: real (default) compares planned vs real in the
  // bucket header; switching to plan persists headline_mode and compares
  // objective vs planned; switching back restores real.
  const needsStats = page.locator('.bucket-section[data-section="needs"] .bucket-stats');
  check("modo real: la cabecera compara planeado vs real",
    ((await needsStats.textContent()) || "").includes("sobre lo planeado"));
  await page.click("#headline-mode-plan");
  await page.waitForFunction(() =>
    document.getElementById("headline-mode-plan").getAttribute("aria-pressed") === "true");
  check("el interruptor guarda headline_mode=plan",
    await page.evaluate(() => window.__invokeCalls.some(
      (c) => c.cmd === "save_ui_settings" && c.args.settings.headline_mode === "plan")));
  check("modo plan: la cabecera compara objetivo vs planeado",
    ((await needsStats.textContent()) || "").includes("Obj."));
  await page.click("#headline-mode-real");
  await page.waitForFunction(() =>
    document.getElementById("headline-mode-real").getAttribute("aria-pressed") === "true");
  check("vuelta a real: la cabecera vuelve a planeado vs real",
    ((await needsStats.textContent()) || "").includes("sobre lo planeado"));
  // Hovering the plan button swaps the planned figure for the input box.
  const ocioWrap = page.locator(".concept-row", { hasText: "Ocio" }).locator(".planwrap");
  await ocioWrap.scrollIntoViewIfNeeded();
  const wrapBox = await ocioWrap.boundingBox();
  await page.mouse.move(wrapBox.x + wrapBox.width / 2, wrapBox.y + wrapBox.height / 2, { steps: 3 });
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Ocio"));
    return row && row.querySelector(".planwrap").matches(":hover") &&
      getComputedStyle(row.querySelector(".plan-edit")).display !== "none";
  });
  check("al pasar el ratón sobre el planificado se revela el input",
    await page.locator(".concept-row", { hasText: "Ocio" }).locator(".plan-edit").isVisible());
  // Keyboard path: focus the real plan button, Enter enters editing and focuses the input.
  await page.mouse.move(0, 0);
  await page.locator(".concept-row", { hasText: "Ocio" }).locator(".plan-btn").focus();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Ocio"));
    return row && row.querySelector(".planwrap").classList.contains("editing") &&
      row.querySelector(".planwrap").contains(document.activeElement);
  });
  check("Enter en el botón del planificado enfoca el input",
    await page.locator(".concept-row", { hasText: "Ocio" }).locator(".plan-edit").isVisible());
  // While editing, the ratio tooltip must not cover the row above: focusing
  // the input inside the ratio also matches .ratio:focus-within.
  check("al editar, el tooltip del ratio no tapa la fila anterior",
    await page.evaluate(() => {
      const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Ocio"));
      return getComputedStyle(row.querySelector(".ratio"), "::after").opacity === "0";
    }));
  // Plan 0 € en un concepto: teclear 0 no marca error, Enter guarda, y el
  // ratio muestra la diferencia sobre el plan cero (nada de «sin planificado»).
  const ocioInput = page.locator(".concept-row", { hasText: "Ocio" }).locator(".plan-edit input");
  await ocioInput.fill("0");
  check("plan 0: la validación en vivo no marca error",
    await page.evaluate(() => {
      const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Ocio"));
      const input = row.querySelector(".plan-edit input");
      return !input.hasAttribute("aria-invalid") && row.querySelector(".field-error").hidden;
    }));
  await page.keyboard.press("Enter");
  await page.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "upsert_budget_item" && c.args.name === "Ocio" && c.args.amount === "0"));
  check("plan 0: Enter guarda el concepto con importe 0", true);
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Ocio"));
    return row && row.querySelector(".ratio").textContent.includes("65,90 € / 0,00 €");
  });
  const ocioRatioZero = page.locator(".concept-row", { hasText: "Ocio" }).locator(".ratio");
  check("plan 0: el tooltip muestra la diferencia sobre el plan cero",
    ((await ocioRatioZero.getAttribute("data-tip")) || "").includes("Te pasas del plan por 65,90 €"));
  check("plan 0: el ratio etiqueta el exceso",
    ((await ocioRatioZero.textContent()) || "").includes("exceso 65,90 €"));
  // Sueldo is an ordinary Ingresos concept row: same plan-button pattern.
  check("sueldo: la fila de Ingresos trae su botón de edición del plan",
    await page.locator(".concept-row", { hasText: "Sueldo" }).locator(".planwrap .plan-btn").isVisible());
  const sueldoWrap = page.locator(".concept-row", { hasText: "Sueldo" }).locator(".planwrap");
  await sueldoWrap.scrollIntoViewIfNeeded();
  const salaryBox = await sueldoWrap.boundingBox();
  await page.mouse.move(salaryBox.x + salaryBox.width / 2, salaryBox.y + salaryBox.height / 2, { steps: 3 });
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Sueldo"));
    return row && row.querySelector(".planwrap").matches(":hover") &&
      getComputedStyle(row.querySelector(".plan-edit")).display !== "none";
  });
  check("hover en el sueldo revela su input",
    await page.locator(".concept-row", { hasText: "Sueldo" }).locator(".plan-edit input").isVisible());
  // Wide viewport: the crow is one line, so revealing the input (hover)
  // widens the right block a lot; the concept name must yield (truncate)
  // instead of painting over the figures.
  await page.mouse.move(0, 0);
  await page.setViewportSize({ width: 1280, height: 900 });
  // Exact concept name: Ocio's ratio may also carry an "exceso" diff label.
  const excesoWrap = page.locator(".concept-row").filter({ has: page.getByText("Exceso", { exact: true }) }).locator(".planwrap");
  await excesoWrap.scrollIntoViewIfNeeded();
  const excesoBox = await excesoWrap.boundingBox();
  await page.mouse.move(excesoBox.x + excesoBox.width / 2, excesoBox.y + excesoBox.height / 2, { steps: 3 });
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Exceso"));
    return row && row.querySelector(".planwrap").matches(":hover") &&
      getComputedStyle(row.querySelector(".plan-edit")).display !== "none";
  });
  check("al revelar el input, el nombre del concepto no se solapa con las cifras",
    await page.evaluate(() => {
      const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Exceso"));
      const name = row.querySelector(".crow > .concept-namewrap").getBoundingClientRect();
      const right = row.querySelector(".crow > .right").getBoundingClientRect();
      const del = row.querySelector(".del").getBoundingClientRect();
      const rowBox = row.getBoundingClientRect();
      return name.right <= right.left + 0.5 && del.right <= rowBox.right + 0.5;
    }));
  await page.mouse.move(0, 0);
  await page.setViewportSize({ width: 1280, height: 900 });
  check("sección de ingresos con ratio total estilo bucket",
    ((await page.locator("#income-ratio").textContent()).replace(/\s+/g, " ")).includes("0,00 € / 1.800,00 €"));
  check("controles del mes en la hoja del titular",
    await page.evaluate(() => {
      const label = document.getElementById("month-label");
      return !!label && label.closest(".panel") === document.querySelector("#panel-presupuesto .panel");
    }));
  // Orden de conceptos: ↕ por teclado guarda el orden manual; el selector
  // por € es una vista temporal que no lo pisa (y atenúa el ↕).
  const needsNames = () => page.evaluate(() =>
    [...document.querySelectorAll('[data-section="needs"] .concept-row[data-drag-name]')].map((r) => r.dataset.dragName));
  check("orden manual: Necesidades arranca Exceso, Comida",
    (await needsNames()).join() === "Exceso,Comida");
  await page.locator('[data-section="needs"] .drag-handle[data-name="Comida"]').focus();
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "reorder_budget_items" && c.args.section === "needs" && c.args.names.join() === "Comida,Exceso"));
  await page.waitForFunction(() =>
    [...document.querySelectorAll('[data-section="needs"] .concept-row[data-drag-name]')].map((r) => r.dataset.dragName).join() === "Comida,Exceso");
  check("↑ en el ↕ reordena y guarda el nuevo orden manual",
    (await needsNames()).join() === "Comida,Exceso");
  await page.locator('[data-section="needs"] .sortctl select').selectOption("planned-asc");
  await page.waitForFunction(() =>
    [...document.querySelectorAll('[data-section="needs"] .concept-row[data-drag-name]')].map((r) => r.dataset.dragName).join() === "Exceso,Comida");
  check("modo € planeado ↑ ordena la vista sin tocar el orden guardado",
    (await needsNames()).join() === "Exceso,Comida"
    && await page.locator('[data-section="needs"] .drag-handle[data-name="Comida"]').getAttribute("aria-disabled") === "true");
  await page.locator('[data-section="needs"] .sortctl select').selectOption("manual");
  await page.waitForFunction(() =>
    [...document.querySelectorAll('[data-section="needs"] .concept-row[data-drag-name]')].map((r) => r.dataset.dragName).join() === "Comida,Exceso");
  check("volver a manual restaura el orden guardado",
    (await needsNames()).join() === "Comida,Exceso");
  // Renombrar categoría: ✎ junto al nombre, Enter guarda vía
  // rename_budget_item y la fila vuelve con el nombre nuevo; un nombre
  // ya ocupado en la sección errora sin tocar la fila.
  const comidaRow = page.locator('[data-section="needs"] .concept-row[data-drag-name="Comida"]');
  await comidaRow.scrollIntoViewIfNeeded();
  await comidaRow.locator(".rename-btn").click();
  await comidaRow.locator(".concept-name input").fill("Alimentación");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "rename_budget_item" && c.args.section === "needs" && c.args.oldName === "Comida" && c.args.newName === "Alimentación"));
  await page.waitForFunction(() =>
    document.querySelector('[data-section="needs"] .concept-row[data-drag-name="Alimentación"]'));
  check("✎ renombra la categoría conservando su fila y orden",
    (await needsNames()).join() === "Alimentación,Exceso");
  const alimRow = page.locator('[data-section="needs"] .concept-row[data-drag-name="Alimentación"]');
  await alimRow.locator(".rename-btn").click();
  await alimRow.locator(".concept-name input").fill("Exceso");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "rename_budget_item" && c.args.newName === "Exceso"));
  await page.waitForFunction(() => {
    const row = document.querySelector('[data-section="needs"] .concept-row[data-drag-name="Alimentación"]');
    return row && !row.querySelector(".concept-name input") && row.querySelector(".concept-name").textContent.includes("Alimentación");
  });
  check("renombrar a un nombre ocupado errora y deja el nombre intacto", true);
  check("botón Convertir a plan con tooltip explicativo",
    ((await page.locator("#apply-actuals").getAttribute("data-tip")) || "").includes("totales reales de este mes"));
  // No contable: aviso arriba solo si el mes no cuadra, apartado desplegable
  // tras Ahorro, y oculto por defecto en Movimientos.
  const ncBarText = await page.locator("#nc-bar").innerText();
  check("aviso superior de no contable descuadrado",
    await page.locator("#nc-bar").isVisible() && ncBarText.includes("descuadrado")
    && ncBarText.includes("100,00") && ncBarText.includes("97,00") && ncBarText.includes("3,00"));
  check("apartado No contable visible tras los bloques con Entró/Salió",
    await page.locator("#non-countable-section").isVisible()
    && (await page.locator("#non-countable-section").innerText()).includes("Entró 100,00"));
  const ncDetail = page.locator("#non-countable .detail");
  check("detalle no contable cerrado al inicio", !(await ncDetail.isVisible()));
  await page.getByRole("button", { name: "Ver movimientos no contables" }).click();
  await ncDetail.waitFor({ state: "visible" });
  check("detalle no contable lista los movimientos firmados",
    (await ncDetail.innerText()).includes("móvil") && (await ncDetail.innerText()).includes("100,00"));
  // Sin asignar: lista plana de movimientos del mes (una fila por movimiento,
  // con categoría, nota, importe firmado y lápiz ✎), sin desplegable por grupos.
  const unRows = page.locator(".unassigned-row", { hasText: "Comercio raro" });
  check("sin asignar: una fila por movimiento, visibles al inicio",
    (await unRows.count()) === 2 && await unRows.first().isVisible());
  const unText = await page.locator("#unassigned").innerText();
  check("sin asignar: lista sus movimientos exactos",
    unText.includes("Compra A") && unText.includes("10,00 €")
    && unText.includes("Compra B") && unText.includes("2,34 €"));
  check("sin asignar: cada fila trae su lápiz de edición",
    (await unRows.first().getByRole("button", { name: /Editar movimiento Comercio raro/ }).count()) === 1);
  // El lápiz de «No contable» activa «Ver no contables» al saltar (si no, la
  // fila quedaría oculta) y abre su edición; al cancelar se restaura.
  await ncDetail.getByRole("button", { name: /Editar movimiento telefono 100,00/ }).click();
  await page.waitForFunction(() => document.querySelector('[data-tx-id="t2"].mov-goto-flash'));
  check("el lápiz de No contable salta mostrándolos y editando el movimiento",
    await page.locator("#tx-show-non-countable").isChecked()
    && (await page.locator('[aria-label="Concepto (del extracto)"]').inputValue()) === "telefono");
  await page.locator('#list tr[data-tx-id="t2"]').getByRole("button", { name: "Cancelar" }).click();
  await page.click("#tx-show-non-countable");
  await page.click('[data-tab="presupuesto"]');
  await page.waitForFunction(() =>
    document.querySelector("#tab-presupuesto")?.getAttribute("aria-selected") === "true");
  await page.click('[data-tab="movimientos"]');
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("Supermercado"));
  check("en Movimientos lo no contable va oculto por defecto",
    !(await page.locator("#list").innerText()).includes("No contable")
    && !(await page.locator("#tx-show-non-countable").isChecked())
    && (await page.locator("#movements-note").innerText()).includes("oculto"));
  await page.click("#tx-show-non-countable");
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("No contable"));
  check("el interruptor muestra los no contables en la lista", true);
  check("la lista muestra la columna Sección por fila",
    (await page.locator('#list tr[data-tx-id="t5"]').innerText()).includes("Caprichos")
    && (await page.locator('#list tr[data-tx-id="t2"]').innerText()).includes("No contable")
    && (await page.locator('#list tr[data-tx-id="t1"]').innerText()).includes("Sin asignar"));
  // Filtro por sección: al estar puesta manda sobre el interruptor de no
  // contables; «No contable» se ve a través de él con el interruptor apagado.
  await page.selectOption("#tx-section-filter", "wants");
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("Ocio")
    && !document.querySelector("#list")?.textContent.includes("Supermercado"));
  check("filtro de sección Caprichos deja solo sus movimientos",
    (await page.locator("#list").innerText()).includes("Cine")
    && !(await page.locator("#list").innerText()).includes("Sueldo"));
  await page.selectOption("#tx-section-filter", "unassigned");
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("Comercio raro")
    && !document.querySelector("#list")?.textContent.includes("Ocio"));
  check("filtro de sección Sin asignar deja solo los sin sección", true);
  await page.click("#tx-show-non-countable");
  await page.selectOption("#tx-section-filter", "non_countable");
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("telefono"));
  check("sección No contable se ve aunque el interruptor esté apagado",
    !(await page.locator("#tx-show-non-countable").isChecked())
    && !(await page.locator("#movements-note").innerText()).includes("oculto"));
  await page.selectOption("#tx-section-filter", "needs");
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("Exceso"));
  await page.click("#clear-filters");
  await page.waitForFunction(() =>
    document.querySelector("#tx-section-filter")?.value === ""
    && document.querySelector("#list")?.textContent.includes("Supermercado"));
  check("Quitar filtros también limpia la sección", true);
  await page.click('[data-tab="presupuesto"]');
  await page.waitForFunction(() =>
    document.querySelector("#non-countable-section") && !document.querySelector("#non-countable-section").hidden);

  // Fecha efectiva: el sueldo entró el 29-11 con efectiva 01-12. Con el
  // toggle apagado no sale en diciembre; encendido sí, y Presupuesto lo suma.
  await page.click('[data-tab="movimientos"]');
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("Supermercado"));
  await page.selectOption("#tx-month-filter", "2026-12");
  await page.waitForFunction(() =>
    document.querySelector("#movements-note")?.textContent.includes("Mes 2026-12"));
  check("sin fecha efectiva, el sueldo del 29-11 queda fuera de diciembre",
    !(await page.locator("#list").innerText()).includes("Sueldo")
    && !(await page.locator("#tx-date-effective").isChecked()));
  await page.click("#tx-date-effective");
  await page.waitForFunction(() =>
    document.querySelector("#list")?.textContent.includes("Sueldo"));
  check("con fecha efectiva, el sueldo aparece en diciembre con marca eff",
    (await page.locator("#list").innerText()).includes("Sueldo")
    && (await page.locator("#list").innerText()).includes("eff 01 dic")
    && (await page.locator("#movements-note").innerText()).includes("por fecha efectiva"));
  check("el toggle guarda date_mode=effective",
    await page.evaluate(() => window.__invokeCalls.some(
      (c) => c.cmd === "save_ui_settings" && c.args.settings.date_mode === "effective")));
  await page.click('[data-tab="presupuesto"]');
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Sueldo"));
    return row && row.querySelector(".ratio")?.textContent.includes("1.800,00");
  });
  check("en modo efectiva el sueldo suma en diciembre en Presupuesto",
    await page.locator("#date-mode-tag").isVisible());
  await page.click('[data-tab="movimientos"]');
  await page.waitForFunction(() =>
    document.querySelector("#tx-date-effective")?.checked);
  await page.click("#tx-date-effective");
  await page.waitForFunction(() =>
    !document.querySelector("#list")?.textContent.includes("Sueldo"));
  check("al apagarlo vuelve a mandar la fecha real", true);

  // Enter en el concepto al editar completa la sugerencia del datalist
  // («nom» → «NOMINA EMPRESA SL») sin guardar; el segundo Enter sí guarda.
  const movRow = page.locator('#list tr[data-tx-id="t1"]');
  await movRow.getByRole("button", { name: "Editar" }).click();
  const catIn = page.locator('[aria-label="Concepto (del extracto)"]');
  await catIn.fill("nom");
  await catIn.press("Enter");
  check("Enter en concepto completa la sugerencia sin guardar",
    (await catIn.inputValue()) === "NOMINA EMPRESA SL"
    && await page.getByRole("button", { name: "Guardar" }).isVisible()
    && !(await page.evaluate(() => window.__invokeCalls)).some((c) => c.cmd === "update_transaction"));
  await catIn.press("Enter");
  await page.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "update_transaction" && c.args.input.concept === "NOMINA EMPRESA SL"));
  check("el segundo Enter guarda con el concepto completado", true);
  await page.waitForFunction(() => !document.querySelector('[aria-label="Concepto (del extracto)"]'));

  await page.click('[data-tab="presupuesto"]');
  await page.waitForFunction(() => {
    const row = [...document.querySelectorAll(".concept-row")].find((r) => r.textContent.includes("Sueldo"));
    return row && row.querySelector(".ratio")?.textContent.includes("0,00 € / 1.800,00 €");
  });

  // 1) Tab switch + populated rendering (amounts and percentages, no NaN).
  await page.click('[data-tab="inversiones"]');
  await page.waitForFunction(() =>
    document.getElementById("portfolio-total")?.textContent.includes("3.000,00"));
  const invList = page.locator("#portfolio-investments-list");
  const invText = await invList.innerText();
  check("total general 3.000,00 €", (await page.locator("#portfolio-total").innerText()).includes("3.000,00"));
  const splitText = await page.locator("#portfolio-split").innerText();
  check("split muestra importes por bloque sin % del total",
    splitText.includes("2.000,00 €") && splitText.includes("1.000,00 €") && !splitText.includes("%"));
  check("fila MyInvestor — MSCI World visible", invText.includes("MyInvestor — MSCI World"));
  check("importe 300,00 € sin NaN", invText.includes("300,00 €") && !invText.includes("NaN"));
  check("% del bloque 30,0 % y sin % del total", invText.includes("% del bloque 30,0 %") && !invText.includes("% del total"));
  check("Indexa % del bloque 70,0 %", invText.includes("% del bloque 70,0 %"));
  const editLabel = await page.locator('#portfolio-investments-list button[aria-label="Editar MyInvestor — MSCI World"]').getAttribute("aria-label");
  check("botón Editar con aria-label por fila", !!editLabel && editLabel.includes("MyInvestor"));
  check("help Cómo funciona en el panel", (await page.locator("#panel-inversiones details.help summary").innerText()).includes("Cómo funciona"));

  // 1b) Donut por bloque: trozos, tooltip al pasar el ratón y centro vivo.
  check("donut de Cartera con 2 trozos", await page.locator("#donut-box-investments .donut-seg").count() === 2);
  check("donut de Ahorros oculto con 1 solo trozo (sin información nueva)",
    await page.locator("#donut-savings").isHidden() &&
    await page.locator("#donut-box-savings .donut-seg").count() === 0);
  // Point on the largest slice's ring (svg 168: mid-angle 36°, r=66);
  // a bbox-center hover would land in the donut hole.
  // Hover coordinates are viewport-relative: bring the donut into view first.
  await page.locator("#donut-box-investments svg").scrollIntoViewIfNeeded();
  const svgBox = await page.locator("#donut-box-investments svg").boundingBox();
  await page.mouse.move(svgBox.x + (137 / 168) * svgBox.width, svgBox.y + (123 / 168) * svgBox.height);
  await page.waitForFunction(() => document.getElementById("donut-tip-investments").classList.contains("on"));
  const tipText = await page.locator("#donut-tip-investments").innerText();
  check("tooltip nombra concepto, importe y %", tipText.includes("Indexa — Renta fija") && tipText.includes("700,00 €") && tipText.includes("70,0 % del bloque"));
  check("centro del donut cambia al pasar el ratón",
    (await page.locator("#donut-box-investments .donut-center .v").innerText()).includes("70,0"));

  // 2) Add flow in Cartera updates the total.
  await page.fill("#pf-entity-investments", "Trade Republic");
  await page.fill("#pf-concept-investments", "Monetario");
  await page.fill("#pf-amount-investments", "500,00");
  await page.click('#portfolio-add-investments button[type="submit"]');
  await page.waitForFunction(() =>
    document.getElementById("portfolio-total")?.textContent.includes("3.500,00"));
  check("alta en Cartera suma al total (3.500,00 €)",
    (await invList.innerText()).includes("Trade Republic — Monetario"));
  check("eco de alta en #message",
    (await page.locator("#message").innerText()).includes("Añadido «Trade Republic"));
  check("con mensaje la barra vuelve a verse",
    await page.locator("#message-bar").isVisible());

  // 3) Inline edit moves the item to Ahorros with a new amount.
  const row = page.locator(".concept-row", { hasText: "Trade Republic — Monetario" });
  await row.getByRole("button", { name: "Editar Trade Republic — Monetario" }).click();
  await page.locator('[aria-label="Importe en euros"]').fill("250,00");
  await page.locator('select[aria-label="Bloque"]').selectOption("savings");
  // After Editar, the row's text is replaced by inputs, so re-locate by role.
  await page.getByRole("button", { name: "Guardar" }).click();
  await page.waitForFunction(() =>
    document.querySelector("#portfolio-savings-list")?.textContent.includes("Trade Republic"));
  check("edición mueve la fila a Ahorros",
    (await page.locator("#portfolio-savings-list").innerText()).includes("Trade Republic — Monetario"));
  check("split Ahorros 2.250,00 € tras mover",
    (await page.locator("#portfolio-split").innerText()).includes("2.250,00 €"));

  // 4) Delete is instant with undo, same policy as the other tabs.
  const savRow = page.locator("#portfolio-savings-list .concept-row", { hasText: "Trade Republic — Monetario" });
  await savRow.locator("button.del").click();
  await page.waitForFunction(() =>
    !document.querySelector("#portfolio-savings-list")?.textContent.includes("Trade Republic"));
  check("borrado instantáneo de la fila (sin confirmación)", true);
  check("Deshacer visible tras borrar la partida",
    await page.locator("#undo-btn").isVisible());
  await page.locator("#undo-btn").click();
  await page.waitForFunction(() =>
    document.querySelector("#portfolio-savings-list")?.textContent.includes("Trade Republic"));
  check("Deshacer restaura la fila", true);

  // 5) Screenshot evidence (element of the whole tab panel).
  await page.locator("#panel-inversiones").screenshot({ path: path.join(root, "e2e-inversiones.png") });
  console.log("screenshot: e2e-inversiones.png");
  await page.close();

  // 6) Ajustes: versión, exportar, importar (cancelar/fusionar/reemplazar)
  // y copia automática con validación de días.
  const adj = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  adj.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
  await adj.addInitScript(mockBridge);
  await adj.goto(url);
  await adj.waitForSelector('[data-tab="ajustes"]');
  await adj.click('[data-tab="ajustes"]');
  await adj.waitForFunction(() =>
    document.getElementById("about-version")?.textContent.includes("0.0.0-test"));
  check("Acerca de muestra la versión", true);
  const calls = () => adj.evaluate(() => window.__invokeCalls);
  // Objetivos: se pintan los guardados (50/30/20 por defecto). Sumar 90 no
  // invoca set_bucket_targets y muestra error; 60/25/15 guarda y el título
  // del bucket en Presupuesto refleja el 60%.
  await adj.waitForFunction(() =>
    document.getElementById("bucket-targets-needs")?.value === "50");
  check("objetivos pintan 50/30/20 por defecto",
    (await adj.locator("#bucket-targets-wants").inputValue()) === "30" &&
    (await adj.locator("#bucket-targets-savings").inputValue()) === "20");
  await adj.fill("#bucket-targets-needs", "60");
  await adj.click("#bucket-targets-save");
  await adj.waitForSelector("#bucket-targets-error:not([hidden])");
  check("suma distinta de 100 muestra error sin invocar set_bucket_targets",
    !(await calls()).some((c) => c.cmd === "set_bucket_targets"));
  await adj.fill("#bucket-targets-wants", "25");
  await adj.fill("#bucket-targets-savings", "15");
  check("total en vivo suma 100",
    (await adj.locator("#bucket-targets-total").innerText()).includes("100"));
  await adj.click("#bucket-targets-save");
  await adj.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "set_bucket_targets"));
  check("guardar envía targets snake_case 60/25/15",
    (await calls()).some((c) => c.cmd === "set_bucket_targets" &&
      c.args.targets.needs_pct === 60 && c.args.targets.wants_pct === 25 && c.args.targets.savings_pct === 15));
  await adj.click('[data-tab="presupuesto"]');
  // Bucket titles carry the target % only in plan mode (real mode compares
  // planned vs real and omits the objective from the title).
  await adj.click("#headline-mode-plan");
  await adj.waitForFunction(() =>
    [...document.querySelectorAll(".bucket-title")].some((el) => el.textContent.includes("60%")));
  check("Presupuesto refleja el objetivo 60% en modo plan tras guardar", true);
  await adj.click('[data-tab="ajustes"]');
  // Exportar: aviso con la ruta y export_backup llamado con ella.
  await adj.click("#exportar");
  await adj.waitForFunction(() =>
    document.getElementById("message")?.textContent.includes("/tmp/export.db"));
  check("exportar avisa con la ruta destino",
    (await calls()).some((c) => c.cmd === "export_backup" && c.args.dest === "/tmp/export.db"));
  // Importar ⇒ vista previa con conteos actual/copia y rango de fechas.
  await adj.click("#importar");
  await adj.waitForSelector("#import-preview:not([hidden])");
  const previewText = await adj.locator("#import-preview").innerText();
  check("vista previa muestra conteos de la copia y rango de fechas",
    previewText.includes("15 jun 2025") && previewText.includes("20 nov 2026") && /\b10\b/.test(previewText));
  check("vista previa nombra la copia elegida y compara actual/copia",
    previewText.includes("copia.db") &&
    (await adj.locator("#import-preview-table").innerText()).includes("Actual"));
  // Cancelar: cero invokes de escritura.
  await adj.click("#importar-cancelar");
  await adj.waitForFunction(() => document.getElementById("import-preview")?.hidden);
  let list = await calls();
  check("importar-cancelar no llama merge ni replace",
    !list.some((c) => c.cmd === "merge_import" || c.cmd === "replace_import"));
  // Fusionar llama merge_import una vez con la ruta elegida.
  await adj.click("#importar");
  await adj.waitForSelector("#import-preview:not([hidden])");
  await adj.click("#importar-fusionar");
  await adj.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "merge_import"));
  list = await calls();
  check("fusionar llama merge_import una vez con /tmp/copia.db",
    list.filter((c) => c.cmd === "merge_import").length === 1 &&
    list.find((c) => c.cmd === "merge_import").args.path === "/tmp/copia.db");
  // Reemplazar: el aviso «Para el agente/MCP» se ve antes de llamar.
  await adj.click("#importar");
  await adj.waitForSelector("#import-preview:not([hidden])");
  const warnText = await adj.locator("#import-preview").innerText();
  check("reemplazar avisa parar programas que escriben y la copia pre-import",
    warnText.includes("páralo antes de reemplazar") &&
    warnText.includes("pre-import"));
  await adj.click("#importar-reemplazar");
  await adj.waitForSelector("#replace-confirm:not([hidden])");
  const confirmText = await adj.locator("#replace-confirm").innerText();
  check("reemplazar pide confirmación con los totales antes de llamar",
    confirmText.includes("reemplazar tu base actual"));
  await adj.click("#replace-confirm-btn");
  await adj.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "replace_import"));
  list = await calls();
  check("reemplazar llama replace_import con /tmp/copia.db",
    list.filter((c) => c.cmd === "replace_import").length === 1 &&
    list.find((c) => c.cmd === "replace_import").args.path === "/tmp/copia.db");
  // Copia automática: 0 días muestra error y no invoca save con ese valor.
  await adj.check("#copia-auto-activada");
  await adj.fill("#copia-auto-dias", "0");
  await adj.click("#copia-auto-guardar");
  await adj.waitForFunction(() => {
    const e = document.getElementById("copia-auto-error");
    return e && !e.hidden && e.textContent.length > 0;
  });
  list = await calls();
  check("0 días muestra error y no invoca save_backup_settings",
    !list.some((c) => c.cmd === "save_backup_settings"));
  // Camino feliz: elegir ruta, activar y guardar 7 días.
  await adj.click("#copia-auto-elegir");
  await adj.waitForFunction(() =>
    document.getElementById("copia-auto-ruta")?.textContent.includes("/tmp/export.db"));
  check("elegir ruta pinta la ruta elegida", true);
  await adj.check("#copia-auto-activada");
  await adj.fill("#copia-auto-dias", "7");
  await adj.click("#copia-auto-guardar");
  await adj.waitForFunction(() =>
    window.__invokeCalls.some((c) => c.cmd === "save_backup_settings"));
  list = await calls();
  const saved = list.find((c) => c.cmd === "save_backup_settings");
  check("guardar envía settings snake_case",
    saved.args.settings.enabled === true &&
    saved.args.settings.destination === "/tmp/export.db" &&
    saved.args.settings.interval_days === 7 &&
    saved.args.settings.last_success === null);
  check("última copia sin fecha muestra «nunca»",
    (await adj.locator("#copia-auto-ultima").innerText()).includes("nunca"));
  await adj.close();

  // 6b) Double-click guard: merge_import held pending, second clicks must
  // not issue another invoke and both import buttons stay disabled.
  const dbl = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  dbl.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
  await dbl.addInitScript(mockBridge);
  await dbl.goto(url);
  await dbl.waitForSelector('[data-tab="ajustes"]');
  await dbl.click('[data-tab="ajustes"]');
  await dbl.click("#importar");
  await dbl.waitForSelector("#import-preview:not([hidden])");
  await dbl.evaluate(() => { window.__holdMerge = true; });
  await dbl.click("#importar-fusionar");
  await dbl.waitForFunction(() =>
    document.getElementById("importar-fusionar").disabled &&
    document.getElementById("importar-reemplazar").disabled);
  check("doble-click: Fusionar y Reemplazar deshabilitados mientras merge_import está en curso", true);
  await dbl.evaluate(() => {
    document.getElementById("importar-fusionar").click();
    document.getElementById("importar-reemplazar").click();
  });
  await dbl.waitForTimeout(300);
  let dblCalls = await dbl.evaluate(() => window.__invokeCalls);
  check("doble-click emite exactamente un merge_import",
    dblCalls.filter((c) => c.cmd === "merge_import").length === 1 &&
    dblCalls.filter((c) => c.cmd === "replace_import").length === 0);
  await dbl.evaluate(() => window.__releaseMerge && window.__releaseMerge());
  await dbl.waitForFunction(() =>
    !document.getElementById("importar-fusionar").disabled &&
    !document.getElementById("importar-reemplazar").disabled);
  dblCalls = await dbl.evaluate(() => window.__invokeCalls);
  check("tras resolverse, los botones se rehabilitan y sigue habiendo un solo merge_import",
    dblCalls.filter((c) => c.cmd === "merge_import").length === 1);
  await dbl.close();

  // 7) Dark mode: same seeded data, prefers-color-scheme: dark emulated.
  //    The app must repaint with dark surfaces (media query, no JS toggle)
  //    and render the same amounts/percentages legibly.
  const dark = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  dark.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
  await dark.emulateMedia({ colorScheme: "dark" });
  await dark.addInitScript(mockBridge);
  await dark.goto(url);
  await dark.waitForSelector('[data-tab="inversiones"]');
  await dark.click('[data-tab="inversiones"]');
  await dark.waitForFunction(() =>
    document.getElementById("portfolio-total")?.textContent.includes("3.000,00"));
  const darkBg = await dark.evaluate(() => {
    const panel = document.querySelector("#panel-inversiones .panel");
    return getComputedStyle(panel).backgroundColor;
  });
  const m = darkBg.match(/\d+/g).map(Number);
  const luminance = 0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2];
  check(`modo oscuro: fondo del panel oscuro (${darkBg})`, luminance < 60);
  const darkText = await dark.locator("#portfolio-investments-list").innerText();
  check("modo oscuro: mismas filas y % (sin NaN)",
    darkText.includes("MyInvestor — MSCI World") && darkText.includes("% del bloque 30,0 %") && !darkText.includes("NaN"));
  await dark.locator("#panel-inversiones").screenshot({ path: path.join(root, "e2e-inversiones-dark.png") });
  console.log("screenshot: e2e-inversiones-dark.png");

  // 8) Ventana sin decoración: la cabecera nunca crece en alto. En estrecho
  //    no hay píldora «sin cuenta» (dos modos), las pestañas van a un desplegable con la
  //    activa como rótulo y siempre queda hueco arrastrable ≥28px.
  const narrow = await browser.newPage({ viewport: { width: 700, height: 900 } });
  narrow.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
  await narrow.addInitScript(mockBridge);
  await narrow.goto(url);
  await narrow.waitForSelector("#tabs-menu-btn");
  const narrowState = await narrow.evaluate(() => ({
    barH: document.querySelector(".bar").offsetHeight,
    localPresent: !!document.querySelector(".local"),
    spacerW: document.querySelector(".drag-spacer").offsetWidth,
    menuVisible: getComputedStyle(document.getElementById("tabs-menu-btn")).display !== "none",
    navVisible: getComputedStyle(document.getElementById("tablist")).display !== "none",
    winBtns: document.querySelectorAll("[data-window-action]").length,
  }));
  check(`cabecera estrecha en una línea (alto ${narrowState.barH}px)`, narrowState.barH <= 64);
  check("sin píldora «sin cuenta» en la cabecera (eliminada, dos modos)", narrowState.localPresent === false);
  check(`hueco arrastrable siempre ≥28px (${narrowState.spacerW}px)`, narrowState.spacerW >= 28);
  check("botón de desplegable visible y pestañas plegadas en estrecho",
    narrowState.menuVisible && !narrowState.navVisible);
  check("controles de ventana propios presentes (− ▢ ✕)", narrowState.winBtns === 3);
  await narrow.click("#tabs-menu-btn");
  await narrow.waitForFunction(() =>
    getComputedStyle(document.getElementById("tablist")).display !== "none");
  await narrow.click('[data-tab="inversiones"]');
  await narrow.waitForFunction(() =>
    !document.getElementById("panel-inversiones").hidden
    && document.getElementById("tabs-menu-btn").textContent.includes("Inversiones")
    && getComputedStyle(document.getElementById("tablist")).display === "none");
  check("desplegable: elegir pestaña cambia de vista, actualiza el rótulo y se cierra", true);
  await narrow.setViewportSize({ width: 1280, height: 900 });
  const wideState = await narrow.evaluate(() => ({
    menuVisible: getComputedStyle(document.getElementById("tabs-menu-btn")).display !== "none",
    navVisible: getComputedStyle(document.getElementById("tablist")).display !== "none",
  }));
  check("en ancho vuelven las pestañas en línea y se oculta el desplegable",
    !wideState.menuVisible && wideState.navVisible);
  // Cabecera fija: tras hacer scroll sigue pegada arriba, con su hueco arrastrable.
  await narrow.evaluate(() => window.scrollTo(0, 600));
  const stuckTop = await narrow.evaluate(() =>
    document.querySelector("header").getBoundingClientRect().top);
  check(`cabecera fija al hacer scroll (top ${stuckTop}px)`, stuckTop === 0);
} finally {
  await browser.close();
  server.close();
}

console.log(failures === 0 ? "E2E OK" : `E2E FAILURES: ${failures}`);
process.exit(failures === 0 ? 0 : 1);
