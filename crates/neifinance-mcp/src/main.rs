//! NeiFinance MCP server (stdio): agent-facing tools over neifinance-core.
//! Opens the DB per tool call (short-lived) and writes with source="agent".

use neifinance_core::{
    add_transaction as core_add, db_path, list_transactions as core_list, open_db, summary as core_summary,
    validate_new_tx, AddOutcome, NewTx,
};
use rmcp::{
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    schemars, tool, tool_router,
    transport::stdio,
    ErrorData as McpError, ServiceExt,
};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct AddParams {
    /// Date in YYYY-MM-DD format
    date: String,
    /// income or expense
    kind: String,
    /// Amount in euros as text, e.g. "12,50"
    amount: String,
    /// Category, e.g. "Comida"
    category: String,
    /// Optional note
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ListParams {
    /// Max transactions to return (default 20)
    #[serde(default)]
    limit: Option<i64>,
}

/// A core failure becomes a tool-level error (isError + legible text): the
/// tool ran, the request was well-formed, and nothing was written.
fn text_or_error(result: Result<String, String>) -> Result<CallToolResult, McpError> {
    Ok(match result {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]),
    })
}

#[derive(Clone)]
struct NeiFinance;

#[tool_router(server_handler)]
impl NeiFinance {
    #[tool(description = "Check the server is alive; replies pong")]
    fn ping(&self) -> String {
        "pong".to_string()
    }

    #[tool(description = "Add an income/expense transaction. Returns JSON {\"id\": ..., \"inserted\": bool}; a repeated transaction returns inserted:false with the existing id.")]
    fn add_transaction(&self, Parameters(p): Parameters<AddParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let tx = NewTx {
                date: p.date,
                kind: p.kind,
                amount: p.amount,
                category: p.category,
                note: p.note.unwrap_or_default(),
            };
            // Validate first: invalid input must not even create the DB file.
            validate_new_tx(&tx)?;
            let conn = open_db(&db_path())?;
            Ok(match core_add(&conn, &tx, "agent")? {
                AddOutcome::Inserted(id) => serde_json::json!({ "id": id, "inserted": true }).to_string(),
                AddOutcome::Duplicate(id) => serde_json::json!({ "id": id, "inserted": false }).to_string(),
            })
        })())
    }

    #[tool(description = "List recent transactions as a JSON array, ordered by transaction date (newest first)")]
    fn list_transactions(&self, Parameters(p): Parameters<ListParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            let txs = core_list(&conn, p.limit.unwrap_or(20))?;
            let arr: Vec<_> = txs
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "id": t.id,
                        "date": t.date,
                        "kind": t.kind,
                        "amount_cents": t.amount_cents,
                        "category": t.category,
                        "note": t.note,
                        "source": t.source,
                    })
                })
                .collect();
            Ok(serde_json::json!(arr).to_string())
        })())
    }

    #[tool(description = "Totals as JSON {\"incomeCents\": ..., \"expenseCents\": ..., \"count\": ...}")]
    fn get_summary(&self) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            let s = core_summary(&conn)?;
            Ok(serde_json::json!({
                "incomeCents": s.income_cents,
                "expenseCents": s.expense_cents,
                "count": s.count,
            })
            .to_string())
        })())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = NeiFinance.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
