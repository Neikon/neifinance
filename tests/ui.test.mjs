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

test("formatCents formats cents as es-ES euros text", () => {
  assert.equal(formatCents(0), "0,00 €");
  assert.equal(formatCents(5), "0,05 €");
  assert.equal(formatCents(1250), "12,50 €");
  assert.equal(formatCents(150000), "1.500,00 €");
  assert.equal(formatCents(123456789), "1.234.567,89 €");
  assert.equal(formatCents(-375), "3,75 €");
});
