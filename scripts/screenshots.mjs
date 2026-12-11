// README screenshots: loads the real ui/index.html with a mocked Tauri
// bridge seeded with fictional demo data, then captures each tab.
// Run: ./scripts/in-dev.sh 'npm install --cache /tmp/npm-cache && HOME=/tmp node scripts/screenshots.mjs'
import http from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const html = await readFile(path.join(root, "ui", "index.html"), "utf8");
const server = http.createServer((req, res) => {
  if (req.url === "/" || req.url === "/index.html") {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
    res.end(html);
  } else { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${server.address().port}/`;

// Seeded demo data (fictional amounts). Shapes mirror the serde views in
// crates/neifinance-core/src/lib.rs, same as tests/e2e-ui.mjs mocks.
function mockBridge() {
  const txs = [
    { id: "t1", date: "2026-12-01", kind: "income", amount_cents: 200000, category: "Nómina", note: "Salary", source: "manual" },
    { id: "t2", date: "2026-12-01", kind: "expense", amount_cents: 90000, category: "Vivienda", note: "Monthly rent", source: "agent" },
    { id: "t3", date: "2026-12-03", kind: "expense", amount_cents: 8420, category: "Supermercado", note: "", source: "agent" },
    { id: "t4", date: "2026-12-05", kind: "expense", amount_cents: 22820, category: "Supermercado", note: "Weekly shop", source: "agent" },
    { id: "t5", date: "2026-12-06", kind: "expense", amount_cents: 2400, category: "Ocio", note: "Cinema", source: "manual" },
    { id: "t6", date: "2026-12-08", kind: "expense", amount_cents: 4820, category: "Restaurantes", note: "", source: "manual" },
    { id: "t7", date: "2026-12-10", kind: "income", amount_cents: 30000, category: "Ahorro mensual", note: "", source: "manual" },
    { id: "t8", date: "2026-12-11", kind: "expense", amount_cents: 2345, category: "Comercio desconocido", note: "", source: "agent" },
  ];
  const items = [
    { section: "needs", name: "Vivienda", planned_cents: 90000, real_cents: 90000, movements: [
      { date: "2026-12-01", category: "Vivienda", note: "Monthly rent", amount_cents: 90000 } ] },
    { section: "needs", name: "Supermercado", planned_cents: 40000, real_cents: 31240, movements: [
      { date: "2026-12-03", category: "Supermercado", note: "", amount_cents: 8420 },
      { date: "2026-12-05", category: "Supermercado", note: "Weekly shop", amount_cents: 22820 } ] },
    { section: "wants", name: "Ocio", planned_cents: 15000, real_cents: 2400, movements: [
      { date: "2026-12-06", category: "Ocio", note: "Cinema", amount_cents: 2400 } ] },
    { section: "wants", name: "Restaurantes", planned_cents: 12000, real_cents: 4820, movements: [
      { date: "2026-12-08", category: "Restaurantes", note: "", amount_cents: 4820 } ] },
    { section: "savings", name: "Ahorro mensual", planned_cents: 30000, real_cents: 30000, movements: [
      { date: "2026-12-10", category: "Ahorro mensual", note: "", amount_cents: 30000 } ] },
  ];
  const buckets = [
    { section: "needs", target_pct: 50, target_cents: 102500, planned_cents: 130000, real_cents: 121240, consumed_pct: 118, remaining_cents: -18740 },
    { section: "wants", target_pct: 30, target_cents: 61500, planned_cents: 27000, real_cents: 7220, consumed_pct: 12, remaining_cents: 54280 },
    { section: "savings", target_pct: 20, target_cents: 41000, planned_cents: 30000, real_cents: 30000, consumed_pct: 73, remaining_cents: 11000 },
  ];
  const equivalences = [
    { id: "e1", pattern: "MERCADONA", concept_name: "Supermercado", section: "needs" },
    { id: "e2", pattern: "CINE", concept_name: "Ocio", section: "wants" },
    { id: "e3", pattern: "MI BANCO", concept_name: "Ahorro mensual", section: "savings" },
  ];
  const portfolio = [
    { id: 1, section: "savings", entity: "Banco", concept: "Fondo emergencia", amountCents: 200000 },
    { id: 2, section: "investments", entity: "MyInvestor", concept: "MSCI World", amountCents: 30000 },
    { id: 3, section: "investments", entity: "Indexa", concept: "Renta fija", amountCents: 70000 },
  ];
  async function invoke(cmd, args = {}) {
    switch (cmd) {
      case "get_summary": return { income_cents: 230000, expense_cents: 134995, count: txs.length };
      case "list_transactions": return txs.slice(0, args.limit ?? txs.length);
      case "get_budget": return {
        month: args.month || "2026-12",
        salary_planned_cents: 200000, salary_real_cents: 200000, planned_income_cents: 205000,
        items, buckets,
        unassigned: [{ category: "Comercio desconocido", kind: "expense", total_cents: 2345, count: 1 }],
      };
      case "list_equivalences": return equivalences;
      case "list_transaction_months": return [...new Set(txs.map((tx) => tx.date.slice(0, 7)))].sort().reverse();
      case "maybe_run_due_backup": return "NotConfigured";
      case "get_backup_settings": return { enabled: false, destination: null, interval_days: 7, last_success: null };
      case "get_ui_settings": return { theme: "system", density: "comfortable", font_scale: 100, restore_tab: true, last_tab: "presupuesto" };
      case "save_ui_settings": return args.settings;
      case "get_bucket_targets": return { needs_pct: 50, wants_pct: 30, savings_pct: 20 };
      case "set_bucket_targets": return args.targets;
      case "list_portfolio": return {
        totalCents: 300000, savingsCents: 200000, investmentsCents: 100000,
        items: portfolio.map((i) => ({ ...i })),
      };
      default: throw "unexpected invoke in screenshots mock: " + cmd;
    }
  }
  window.__TAURI__ = { core: { invoke } };
}

const outDir = path.join(root, "docs", "screenshots");
await mkdir(outDir, { recursive: true });
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || "/usr/bin/chromium",
  args: ["--no-sandbox", "--disable-dev-shm-usage"],
});
try {
  const shots = [
    ["presupuesto", "Supermercado"],
    ["inversiones", "MSCI World"],
    ["equivalencias", "MERCADONA"],
    ["movimientos", "Vivienda"],
  ];
  // Light variants, then dark ones (same media emulation as tests/e2e-ui.mjs).
  for (const suffix of ["", "-dark"]) {
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
    page.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
    if (suffix === "-dark") await page.emulateMedia({ colorScheme: "dark" });
    await page.addInitScript(mockBridge);
    await page.goto(url);
    await page.waitForSelector('[data-tab="presupuesto"]');

    for (const [tab, marker] of shots) {
      await page.click(`[data-tab="${tab}"]`);
      await page.waitForFunction(
        ([t, m]) => {
          const panel = document.getElementById("panel-" + t);
          return panel && !panel.hidden && panel.textContent.includes(m);
        },
        [tab, marker],
      );
      await page.waitForTimeout(300); // let the poll repaint settle
      const file = path.join(outDir, `${tab}${suffix}.png`);
      await page.screenshot({ path: file });
      console.log("screenshot:", path.relative(root, file));
    }
    await page.close();
  }
} finally {
  await browser.close();
  server.close();
}
