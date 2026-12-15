//! Wire-contract test: spawn the real binary over stdio and assert the
//! exact tool list and JSON shapes the UI/agents depend on.
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command};

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    lines: std::sync::mpsc::Receiver<String>,
}

impl Mcp {
    fn send(&mut self, v: serde_json::Value) {
        writeln!(self.stdin, "{v}").unwrap();
        self.stdin.flush().unwrap();
    }
    fn await_id(&mut self, id: u64) -> serde_json::Value {
        let needle = format!("\"id\":{id}");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            assert!(!remaining.is_zero(), "timed out waiting for response id {id}");
            let line = self.lines.recv_timeout(remaining)
                .unwrap_or_else(|_| panic!("timed out waiting for response id {id}"));
            if line.contains(&needle) {
                return serde_json::from_str(&line).unwrap();
            }
        }
    }
    fn call(&mut self, id: u64, name: &str, args: serde_json::Value) -> serde_json::Value {
        self.send(serde_json::json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": args}
        }));
        self.await_id(id)
    }
}

fn tool_text(resp: &serde_json::Value) -> String {
    resp["result"]["content"][0]["text"].as_str().expect("tool text").to_string()
}

fn spawn_mcp(db: &std::path::Path) -> Mcp {
    let mut child = Command::new(env!("CARGO_BIN_EXE_neifinance-mcp"))
        .env("NEIFINANCE_DB", db)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = child.stdin.take().unwrap();
    let raw_stdout = child.stdout.take().unwrap();
    let (tx, lines) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(raw_stdout).lines() {
            match line {
                Ok(l) => { if tx.send(l).is_err() { break; } }
                Err(_) => break,
            }
        }
    });
    let mut mcp = Mcp { child, stdin, lines };

    mcp.send(serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                   "clientInfo": {"name": "contract-test", "version": "0"}}
    }));
    mcp.await_id(1);
    mcp.send(serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    mcp
}

#[test]
fn mcp_wire_contract() {
    let db = std::env::temp_dir().join(format!("neifinance-mcp-contract-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let mut mcp = spawn_mcp(&db);

    // Exactly the 19 contracted tools (as a set).
    mcp.send(serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let list = mcp.await_id(2);
    let mut names: Vec<&str> = list["result"]["tools"].as_array().unwrap()
        .iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, [
        "add_portfolio_item", "add_transaction", "apply_actuals_to_plan",
        "delete_budget_item", "delete_equivalence", "delete_portfolio_item", "delete_transaction",
        "get_budget", "get_summary", "list_equivalences", "list_portfolio", "list_transactions",
        "list_unassigned", "ping", "restore_transaction",
        "update_portfolio_item", "update_transaction", "upsert_budget_item", "upsert_equivalence",
    ]);

    assert_eq!(tool_text(&mcp.call(3, "ping", serde_json::json!({}))), "pong");

    // Removed tools are gone for real: calling them is an error, never a write.
    for (id, name, args) in [
        (31_u64, "set_salary", serde_json::json!({"month": "2026-12", "amount": "1800"})),
        (32_u64, "assign_unassigned", serde_json::json!({
            "month": "2026-12", "from_category": "Comida",
            "concept_name": "Seguro casa", "section": "needs"})),
    ] {
        let resp = mcp.call(id, name, args);
        let is_err = resp["result"]["isError"] == true || !resp["error"].is_null();
        assert!(is_err, "removed tool {name} must error: {resp}");
    }
    let s0: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(33, "get_summary", serde_json::json!({})))).unwrap();
    assert_eq!(s0["count"], 0); // nada se escribió con las herramientas eliminadas

    let add = mcp.call(4, "add_transaction", serde_json::json!({
        "date": "2026-12-09", "kind": "expense", "amount": "12,50",
        "concept": "Comida", "note": "Contract"}));
    let added: serde_json::Value = serde_json::from_str(&tool_text(&add)).unwrap();
    assert_eq!(added["inserted"], true);
    let id = added["id"].as_str().unwrap().to_string();

    // Same transaction again: dedupe, same id.
    let dup = mcp.call(5, "add_transaction", serde_json::json!({
        "date": "2026-12-09", "kind": "expense", "amount": "12,50",
        "concept": "Comida", "note": "Contract"}));
    let dupv: serde_json::Value = serde_json::from_str(&tool_text(&dup)).unwrap();
    assert_eq!(dupv, serde_json::json!({"id": id, "inserted": false}));

    // Invalid amount: tool error, nothing written (summary stays 1 row).
    let bad = mcp.call(6, "add_transaction", serde_json::json!({
        "date": "2026-12-09", "kind": "expense", "amount": "abc", "concept": "Comida"}));
    assert_eq!(bad["result"]["isError"], true);

    let listed: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(7, "list_transactions", serde_json::json!({})))).unwrap();
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["amount_cents"], 1250);
    assert_eq!(rows[0]["source"], "agent");
    assert!(rows[0]["section"].is_null()); // added without a section

    let summary: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(8, "get_summary", serde_json::json!({})))).unwrap();
    assert_eq!(summary, serde_json::json!({"incomeCents": 0, "expenseCents": 1250, "count": 1}));

    // --- Budget scenario (month 2026-12) ---
    let ok = |v: &serde_json::Value| serde_json::from_str::<serde_json::Value>(&tool_text(v)).unwrap();
    let item = |v: &serde_json::Value, name: &str| {
        v["items"].as_array().unwrap().iter().find(|i| i["name"] == name)
            .unwrap_or_else(|| panic!("item {name} missing in {v}")).clone()
    };
    let bucket = |v: &serde_json::Value, section: &str| {
        v["buckets"].as_array().unwrap().iter().find(|b| b["section"] == section)
            .unwrap_or_else(|| panic!("bucket {section} missing in {v}")).clone()
    };

    // Invalid planned amount: tool error, nothing written.
    let bad_salary = mcp.call(9, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "ingresos", "name": "Sueldo", "amount": "abc"}));
    assert_eq!(bad_salary["result"]["isError"], true);

    // The planned salary is an ordinary «Sueldo» concept in Ingresos.
    assert_eq!(ok(&mcp.call(10, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "ingresos", "name": "Sueldo", "amount": "1800"}))),
        serde_json::json!({"ok": true}));
    assert_eq!(ok(&mcp.call(11, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "needs", "name": "Alquiler", "amount": "750"}))),
        serde_json::json!({"ok": true}));

    let add = mcp.call(12, "add_transaction", serde_json::json!({
        "date": "2026-12-01", "kind": "expense", "amount": "700",
        "concept": "TRANSFERENCIA PISO", "category": "Alquiler", "note": "Budget", "section": "needs"}));
    assert_eq!(ok(&add)["inserted"], true);

    // A category that does not exist in the section's plan for the
    // effective month is a tool error and writes nothing.
    let bad_cat = mcp.call(39, "add_transaction", serde_json::json!({
        "date": "2026-12-02", "kind": "expense", "amount": "10",
        "concept": "X", "category": "Inexistente", "section": "needs"}));
    assert_eq!(bad_cat["result"]["isError"], true);
    let s2: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(40, "get_summary", serde_json::json!({})))).unwrap();
    assert_eq!(s2["count"], 2);

    // get_budget reflects plan/real and the 50/30/20 targets over planned income.
    let v: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(13, "get_budget", serde_json::json!({"month": "2026-12"})))).unwrap();
    assert_eq!(v["month"], "2026-12");
    assert!(v["salary_planned_cents"].is_null()); // el campo salarial especial ya no existe
    assert!(v["salary_real_cents"].is_null());
    assert_eq!(v["planned_income_cents"], 180000); // concepto Sueldo de Ingresos
    let alquiler = item(&v, "Alquiler");
    assert_eq!((alquiler["section"].as_str(), alquiler["planned_cents"].as_i64(), alquiler["real_cents"].as_i64()),
               (Some("needs"), Some(75000), Some(70000)));
    let needs = bucket(&v, "needs");
    assert_eq!((needs["target_cents"].as_i64(), needs["planned_cents"].as_i64(),
                needs["real_cents"].as_i64(), needs["consumed_pct"].as_i64(), needs["remaining_cents"].as_i64()),
               (Some(90000), Some(75000), Some(70000), Some(77), Some(20000)));
    assert_eq!(bucket(&v, "wants")["target_cents"], 54000);
    assert_eq!(bucket(&v, "savings")["target_cents"], 36000);

    // A sectionless movement shows up flat in list_unassigned; assigning it
    // is an update_transaction that only sets the section (id unchanged).
    // Without a matching concept it lands in «Otros» of its section, and no
    // equivalence is saved as a side effect.
    let add = ok(&mcp.call(14, "add_transaction", serde_json::json!({
        "date": "2026-12-05", "kind": "expense", "amount": "100", "concept": "SEGCAIXA"})));
    assert_eq!(add["inserted"], true);
    let seg_id = add["id"].as_str().unwrap().to_string();

    let unassigned: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(15, "list_unassigned", serde_json::json!({"month": "2026-12"})))).unwrap();
    let seg = unassigned.as_array().unwrap().iter()
        .find(|g| g["concept"] == "SEGCAIXA").expect("SEGCAIXA unassigned movement");
    assert_eq!((seg["kind"].as_str(), seg["amount_cents"].as_i64()),
               (Some("expense"), Some(10000)));

    let moved: serde_json::Value = serde_json::from_str(&tool_text(&mcp.call(16, "update_transaction", serde_json::json!({
        "id": seg_id, "date": "2026-12-05", "kind": "expense", "amount": "100",
        "concept": "SEGCAIXA", "section": "needs"})))).unwrap();
    assert_eq!(moved["id"], seg_id); // la sección no entra en la huella
    assert_eq!(moved["section"], "needs");

    assert_eq!(ok(&mcp.call(17, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "needs", "name": "Seguro casa", "amount": "100"}))),
        serde_json::json!({"ok": true}));
    let eqs: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(38, "list_equivalences", serde_json::json!({})))).unwrap();
    assert_eq!(eqs.as_array().unwrap().len(), 0); // asignar ya no guarda equivalencias

    // The sectioned movement now counts in the needs bucket (via «Otros»,
    // since its category is not the Seguro casa concept).
    let v: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(18, "get_budget", serde_json::json!({"month": "2026-12"})))).unwrap();
    let seguro = item(&v, "Seguro casa");
    assert_eq!((seguro["planned_cents"].as_i64(), seguro["real_cents"].as_i64()), (Some(10000), Some(0)));
    let otros = item(&v, "Otros");
    assert_eq!((otros["planned_cents"].as_i64(), otros["real_cents"].as_i64()), (Some(0), Some(10000)));
    assert_eq!(bucket(&v, "needs")["real_cents"], 80000);
    assert!(v["unassigned"].as_array().unwrap().iter().all(|g| g["concept"] != "SEGCAIXA"));

    // apply_actuals_to_plan fixes planned to real (Alquiler 750 -> 700);
    // Sueldo/Seguro casa have zero real, so they are not counted.
    let applied = ok(&mcp.call(19, "apply_actuals_to_plan", serde_json::json!({"month": "2026-12"})));
    assert_eq!(applied, serde_json::json!({
        "ok": true, "updated_items": 1, "unassigned_count": 1}));
    let v: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(20, "get_budget", serde_json::json!({"month": "2026-12"})))).unwrap();
    assert_eq!(item(&v, "Alquiler")["planned_cents"], 70000);

    // Remaining tools: budget-item delete and equivalence upsert/delete.
    assert_eq!(ok(&mcp.call(21, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "wants", "name": "Ocio", "amount": "100"}))),
        serde_json::json!({"ok": true}));
    assert_eq!(ok(&mcp.call(22, "delete_budget_item", serde_json::json!({
        "month": "2026-12", "section": "wants", "name": "Ocio"}))),
        serde_json::json!({"ok": true}));
    let v: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(23, "get_budget", serde_json::json!({"month": "2026-12"})))).unwrap();
    assert!(v["items"].as_array().unwrap().iter().all(|i| i["name"] != "Ocio"));

    // A planned amount of exact zero is valid for budget items (unlike
    // movements or portfolio amounts): plan 0 on Dietas, real comes later.
    assert_eq!(ok(&mcp.call(36, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "ingresos", "name": "Dietas", "amount": "0,00"}))),
        serde_json::json!({"ok": true}));
    let v: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(37, "get_budget", serde_json::json!({"month": "2026-12"})))).unwrap();
    let dietas = item(&v, "Dietas");
    assert_eq!(dietas["planned_cents"], 0);
    assert_eq!(v["planned_income_cents"], 180000);

    assert_eq!(ok(&mcp.call(24, "upsert_equivalence", serde_json::json!({
        "pattern": "CAFEJOHN", "category": "Cafe", "section": "wants"}))),
        serde_json::json!({"ok": true}));
    assert_eq!(ok(&mcp.call(25, "delete_equivalence", serde_json::json!({
        "pattern": "CAFEJOHN", "section": "wants"}))), serde_json::json!({"ok": true}));
    let eqs: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(26, "list_equivalences", serde_json::json!({})))).unwrap();
    assert_eq!(eqs.as_array().unwrap().len(), 0);

    // Omitted month defaults to the current month (well-formed YYYY-MM).
    let v: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(27, "get_budget", serde_json::json!({})))).unwrap();
    let month = v["month"].as_str().unwrap();
    assert_eq!(month.len(), 7);
    assert_eq!(&month[4..5], "-");

    // --- Transaction update/delete/restore on the first Comida row (id) ---
    let upd: serde_json::Value = serde_json::from_str(&tool_text(&mcp.call(28, "update_transaction", serde_json::json!({
        "id": id, "date": "2026-12-09", "kind": "expense", "amount": "13,50",
        "concept": "Comida", "note": "Contract2", "section": "needs"})))).unwrap();
    assert_eq!(upd["amount_cents"], 1350);
    assert_eq!(upd["concept"], "Comida");
    assert_eq!(upd["source"], "agent");
    assert_eq!(upd["section"], "needs");
    let id2 = upd["id"].as_str().unwrap().to_string();
    assert_ne!(id2, id);

    // Invalid update: tool error, nothing written.
    let bad_upd = mcp.call(29, "update_transaction", serde_json::json!({
        "id": id2, "date": "2026-12-09", "kind": "expense", "amount": "abc",
        "concept": "Comida"}));
    assert_eq!(bad_upd["result"]["isError"], true);

    let deleted: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(30, "delete_transaction", serde_json::json!({"id": id2})))).unwrap();
    assert_eq!(deleted["id"], id2);
    assert_eq!(deleted["amount_cents"], 1350);
    assert_eq!(deleted["section"], "needs"); // restore payload carries the section
    assert!(!deleted["created_at"].as_str().unwrap().is_empty());

    let restored = ok(&mcp.call(31, "restore_transaction", deleted.clone()));
    assert_eq!(restored, serde_json::json!({"ok": true}));
    // Second restore of the same payload errors (already exists).
    let again = mcp.call(32, "restore_transaction", deleted);
    assert_eq!(again["result"]["isError"], true);

    let listed: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(33, "list_transactions", serde_json::json!({"limit": 50})))).unwrap();
    assert!(listed.as_array().unwrap().iter().any(|t| t["id"] == id2 && t["amount_cents"] == 1350));

    // Optional effective_date round-trips through list_transactions (the
    // MCP budget view still imputes by real date; only the app toggles).
    let eff = ok(&mcp.call(34, "add_transaction", serde_json::json!({
        "date": "2026-11-29", "kind": "income", "amount": "5",
        "concept": "NominaEff", "effective_date": "2026-12-01"})));
    assert_eq!(eff["inserted"], true);
    let listed: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(35, "list_transactions", serde_json::json!({"limit": 50})))).unwrap();
    assert!(listed.as_array().unwrap().iter().any(|t| t["id"] == eff["id"] && t["effective_date"] == "2026-12-01"));

    mcp.child.kill().ok();
    let _ = std::fs::remove_file(&db);

    // Invalid budget writes must not even create the DB file (fresh install):
    // pre-validation happens before open_db, like add_transaction.
    let fresh = std::env::temp_dir()
        .join(format!("neifinance-mcp-contract-fresh-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&fresh);
    let mut mcp = spawn_mcp(&fresh);
    assert!(!fresh.exists());

    let bad = mcp.call(2, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "ingresos", "name": "Sueldo", "amount": "abc"}));
    assert_eq!(bad["result"]["isError"], true);
    assert!(!fresh.exists(), "invalid upsert_budget_item created the DB file");

    let bad = mcp.call(3, "upsert_budget_item", serde_json::json!({
        "month": "2026-12", "section": "fun", "name": "X", "amount": "10"}));
    assert_eq!(bad["result"]["isError"], true);
    assert!(!fresh.exists(), "invalid upsert_budget_item created the DB file");

    // Incoherent or unknown sections are rejected before opening the DB.
    let bad = mcp.call(4, "add_transaction", serde_json::json!({
        "date": "2026-12-01", "kind": "expense", "amount": "10",
        "concept": "X", "section": "ingresos"}));
    assert_eq!(bad["result"]["isError"], true);
    assert!(!fresh.exists(), "incoherent section created the DB file");

    let bad = mcp.call(5, "add_transaction", serde_json::json!({
        "date": "2026-12-01", "kind": "income", "amount": "10",
        "concept": "X", "section": "fun"}));
    assert_eq!(bad["result"]["isError"], true);
    assert!(!fresh.exists(), "unknown section created the DB file");

    let bad = mcp.call(6, "update_transaction", serde_json::json!({
        "id": "whatever", "date": "2026-12-01", "kind": "expense", "amount": "10",
        "concept": "X", "section": "ingresos"}));
    assert_eq!(bad["result"]["isError"], true);
    assert!(!fresh.exists(), "incoherent update created the DB file");

    let bad = mcp.call(7, "add_transaction", serde_json::json!({
        "date": "2026-11-29", "kind": "income", "amount": "10",
        "concept": "Sueldo", "effective_date": "2026-13-01"}));
    assert_eq!(bad["result"]["isError"], true);
    assert!(!fresh.exists(), "invalid effective_date created the DB file");

    mcp.child.kill().ok();
    let _ = std::fs::remove_file(&fresh);
}

#[test]
fn portfolio_tools_roundtrip_and_invalid_no_write() {
    let db = std::env::temp_dir()
        .join(format!("neifinance-mcp-portfolio-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let mut mcp = spawn_mcp(&db);
    let ok = |v: &serde_json::Value| serde_json::from_str::<serde_json::Value>(&tool_text(v)).unwrap();
    let list = |mcp: &mut Mcp, id: u64| {
        ok(&mcp.call(id, "list_portfolio", serde_json::json!({})))
    };

    // 1) tools/list contains the 4 new names.
    mcp.send(serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let list_resp = mcp.await_id(2);
    let names: Vec<&str> = list_resp["result"]["tools"].as_array().unwrap()
        .iter().map(|t| t["name"].as_str().unwrap()).collect();
    for name in ["add_portfolio_item", "update_portfolio_item", "delete_portfolio_item", "list_portfolio"] {
        assert!(names.contains(&name), "tools/list missing {name}: {names:?}");
    }

    // 2) Add one savings and one investments item.
    let added_a = ok(&mcp.call(3, "add_portfolio_item", serde_json::json!({
        "section": "savings", "entity": "Banco", "concept": "Fondo emergencia", "amount": "2.000,00"})));
    let id_a = added_a["id"].as_i64().expect("savings item id");
    let added_b = ok(&mcp.call(4, "add_portfolio_item", serde_json::json!({
        "section": "investments", "entity": "MyInvestor", "concept": "MSCI World", "amount": "300,00"})));
    let id_b = added_b["id"].as_i64().expect("investments item id");
    assert_ne!(id_a, id_b);

    // 3) list_portfolio totals (camelCase) and the investments item amount.
    let v = list(&mut mcp, 5);
    assert_eq!(v["totalCents"], 230000);
    assert_eq!(v["savingsCents"], 200000);
    assert_eq!(v["investmentsCents"], 30000);
    let item_b = v["items"].as_array().unwrap().iter()
        .find(|i| i["id"] == id_b).expect("investments item in list");
    assert_eq!(item_b["amountCents"], 30000);

    // 4) Update the investments item amount.
    let upd = ok(&mcp.call(6, "update_portfolio_item", serde_json::json!({
        "id": id_b, "section": "investments", "entity": "MyInvestor",
        "concept": "MSCI World", "amount": "350,00"})));
    assert_eq!(upd["id"], id_b);
    assert_eq!(upd["amountCents"], 35000);
    let v = list(&mut mcp, 7);
    assert_eq!(v["totalCents"], 235000);

    // 5) Delete returns the deleted item; only the savings item remains.
    let deleted = ok(&mcp.call(8, "delete_portfolio_item", serde_json::json!({"id": id_b})));
    assert_eq!(deleted["id"], id_b);
    let v = list(&mut mcp, 9);
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    assert_eq!(v["items"][0]["id"], id_a);

    // 6) Invalid calls are tool errors and write nothing (list unchanged).
    let invalid: Vec<(&str, serde_json::Value)> = vec![
        ("add_portfolio_item", serde_json::json!({
            "section": "savings", "entity": "Banco", "concept": "X", "amount": "abc"})),
        ("add_portfolio_item", serde_json::json!({
            "section": "savings", "entity": "Banco", "concept": "X", "amount": "0,00"})),
        ("add_portfolio_item", serde_json::json!({
            "section": "crypto", "entity": "Banco", "concept": "X", "amount": "10,00"})),
        ("add_portfolio_item", serde_json::json!({
            "section": "savings", "entity": "  ", "concept": "X", "amount": "10,00"})),
        ("update_portfolio_item", serde_json::json!({
            "id": 999, "section": "investments", "entity": "MyInvestor",
            "concept": "MSCI World", "amount": "10,00"})),
    ];
    for (i, (name, args)) in invalid.into_iter().enumerate() {
        let bad = mcp.call(10 + i as u64, name, args);
        assert_eq!(bad["result"]["isError"], true, "{name} invalid call should be a tool error: {bad}");
    }
    let v = list(&mut mcp, 20);
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    assert_eq!(v["totalCents"], 200000);

    mcp.child.kill().ok();
    let _ = std::fs::remove_file(&db);
}
