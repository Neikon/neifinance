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
  for (const cmd of ["get_budget", "apply_actuals_to_plan", "assign_unassigned"]) {
    assert.ok(html.includes(`"${cmd}"`), `missing invoke "${cmd}"`);
  }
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
    "bulk-bar", "bulk-picker", "bulk-apply", "bulk-new-name", "bulk-new-section",
    "headline-salary-cta", "apply-confirm", "apply-confirm-text", "apply-confirm-btn",
    "apply-cancel-btn", "objectives-note", "tx-month-filter", "tx-search",
    "load-more", "category-list", "eq-pattern-list", "eq-concept-list",
    "equivalence-error", "equivalence-dup-warning", "add-error", "message-dismiss",
  ]) {
    assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
  }
  for (const cmd of ["update_transaction", "delete_transaction", "restore_transaction"]) {
    assert.ok(html.includes(`"${cmd}"`), `missing invoke "${cmd}"`);
  }
  // Help expanders in all three panels; panels carry no tabindex stops.
  assert.equal((html.match(/<details class="help">/g) || []).length, 3);
  assert.ok(!html.includes('role="tabpanel" aria-labelledby="tab-presupuesto" tabindex'));
  assert.ok(!html.includes('role="tabpanel" aria-labelledby="tab-equivalencias" tabindex'));
  assert.ok(!html.includes('role="tabpanel" aria-labelledby="tab-movimientos" tabindex'));
  assert.ok(!html.includes("<h1>"));
  // Bridge headline vocabulary.
  assert.ok(html.includes("Ahorrado ") && html.includes("sin asignar este mes"));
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

test("formatCents formats cents as es-ES euros text", () => {
  assert.equal(formatCents(0), "0,00 €");
  assert.equal(formatCents(5), "0,05 €");
  assert.equal(formatCents(1250), "12,50 €");
  assert.equal(formatCents(150000), "1.500,00 €");
  assert.equal(formatCents(123456789), "1.234.567,89 €");
  assert.equal(formatCents(-375), "3,75 €");
});
