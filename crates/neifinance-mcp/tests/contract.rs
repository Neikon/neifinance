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

#[test]
fn mcp_wire_contract() {
    let db = std::env::temp_dir().join(format!("neifinance-mcp-contract-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let mut child = Command::new(env!("CARGO_BIN_EXE_neifinance-mcp"))
        .env("NEIFINANCE_DB", &db)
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

    // Exactly the 4 contracted tools.
    mcp.send(serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let list = mcp.await_id(2);
    let mut names: Vec<&str> = list["result"]["tools"].as_array().unwrap()
        .iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["add_transaction", "get_summary", "list_transactions", "ping"]);

    assert_eq!(tool_text(&mcp.call(3, "ping", serde_json::json!({}))), "pong");

    let add = mcp.call(4, "add_transaction", serde_json::json!({
        "date": "2026-12-09", "kind": "expense", "amount": "12,50",
        "category": "Comida", "note": "Contract"}));
    let added: serde_json::Value = serde_json::from_str(&tool_text(&add)).unwrap();
    assert_eq!(added["inserted"], true);
    let id = added["id"].as_str().unwrap().to_string();

    // Same transaction again: dedupe, same id.
    let dup = mcp.call(5, "add_transaction", serde_json::json!({
        "date": "2026-12-09", "kind": "expense", "amount": "12,50",
        "category": "Comida", "note": "Contract"}));
    let dupv: serde_json::Value = serde_json::from_str(&tool_text(&dup)).unwrap();
    assert_eq!(dupv, serde_json::json!({"id": id, "inserted": false}));

    // Invalid amount: tool error, nothing written (summary stays 1 row).
    let bad = mcp.call(6, "add_transaction", serde_json::json!({
        "date": "2026-12-09", "kind": "expense", "amount": "abc", "category": "Comida"}));
    assert_eq!(bad["result"]["isError"], true);

    let listed: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(7, "list_transactions", serde_json::json!({})))).unwrap();
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["amount_cents"], 1250);
    assert_eq!(rows[0]["source"], "agent");

    let summary: serde_json::Value = serde_json::from_str(
        &tool_text(&mcp.call(8, "get_summary", serde_json::json!({})))).unwrap();
    assert_eq!(summary, serde_json::json!({"incomeCents": 0, "expenseCents": 1250, "count": 1}));

    mcp.child.kill().ok();
    let _ = std::fs::remove_file(&db);
}
