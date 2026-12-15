//! NeiFinance MCP server (stdio): agent-facing tools over neifinance-core.
//! Opens the DB per tool call (short-lived) and writes with source="agent".

use neifinance_core::{
    add_portfolio_item as core_add_portfolio_item, add_transaction as core_add,
    apply_actuals_to_plan as core_apply,
    budget_view as core_budget_view, current_month as core_current_month, db_path,
    delete_budget_item as core_delete_item, delete_equivalence as core_delete_eq,
    delete_portfolio_item as core_delete_portfolio_item, list_equivalences as core_list_eq,
    list_transactions as core_list, open_db,
    parse_amount_to_cents as core_parse_amount, portfolio_view as core_portfolio_view,
    summary as core_summary,
    update_portfolio_item as core_update_portfolio_item, upsert_budget_item as core_upsert_item,
    upsert_equivalence as core_upsert_eq, validate_budget_amount, validate_budget_month,
    validate_budget_section, validate_concept_name,
    validate_equivalence_section, validate_new_tx, validate_non_empty,
    validate_portfolio_item, AddOutcome, DeletedTx, NewTx, Tx,
};
use rmcp::{
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    schemars, tool, tool_router,
    transport::stdio,
    ErrorData as McpError, ServiceExt,
};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ListParams {
    /// Max transactions to return (default 20)
    #[serde(default)]
    limit: Option<i64>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct MonthParams {
    /// Month as YYYY-MM (default: current month)
    #[serde(default)]
    month: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct UpsertBudgetItemParams {
    month: String,
    section: String,
    name: String,
    amount: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DeleteBudgetItemParams {
    month: String,
    section: String,
    name: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct AddPortfolioItemParams {
    /// Portfolio section: savings|investments
    section: String,
    /// Entity holding the item (e.g. a bank or broker)
    entity: String,
    /// Concept name of the item
    concept: String,
    /// Amount in euros as text (e.g. "2.000,00"), must be positive
    amount: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct UpdatePortfolioItemParams {
    /// Id of the portfolio item to update
    id: i64,
    /// Portfolio section: savings|investments
    section: String,
    /// Entity holding the item (e.g. a bank or broker)
    entity: String,
    /// Concept name of the item
    concept: String,
    /// Amount in euros as text (e.g. "2.000,00"), must be positive
    amount: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DeletePortfolioItemParams {
    /// Id of the portfolio item to delete
    id: i64,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct MonthRequiredParams {
    month: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct UpsertEquivalenceParams {
    pattern: String,
    category: String,
    section: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DeleteEquivalenceParams {
    pattern: String,
    section: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct UpdateTransactionParams {
    id: String,
    date: String,
    kind: String,
    amount: String,
    /// Bank-statement concept text
    concept: String,
    /// Budget category (must exist in the section's plan for the
    /// effective-date month); omit/null = no category
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    note: String,
    /// Optional effective date (YYYY-MM-DD): month this transaction counts
    /// in when the app imputes by effective date. Omit/empty = `date`.
    #[serde(default)]
    effective_date: Option<String>,
    /// Optional section: ingresos|needs|wants|savings|non_countable.
    /// Omit/null = unassigned. Changing only the section keeps the id.
    #[serde(default)]
    section: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DeleteTransactionParams {
    id: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct RestoreTransactionParams {
    /// Fields of a transaction previously returned by delete_transaction
    /// (including its created_at), so it can be restored exactly.
    id: String,
    date: String,
    kind: String,
    amount_cents: i64,
    concept: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    effective_date: Option<String>,
    #[serde(default)]
    section: Option<String>,
    source: String,
    created_at: String,
}

const OK: &str = "{\"ok\":true}";

fn json_or_error<T: serde::Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string(v).map_err(|e| e.to_string())
}

/// `{"ok":true}` plus the core summary struct's fields.
fn ok_with<T: serde::Serialize>(v: &T) -> Result<String, String> {
    let mut obj = serde_json::to_value(v).map_err(|e| e.to_string());
    if let Ok(serde_json::Value::Object(map)) = obj.as_mut() {
        map.insert("ok".to_string(), serde_json::Value::Bool(true));
    }
    obj.map(|v| v.to_string())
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

    #[tool(description = "Add an income/expense transaction. `concept` is the bank-statement text (required, part of dedupe). Optional `category` is a Presupuesto category of `section`: it must already exist in that section's plan for the effective-date month (effective_date, else date), create it first with upsert_budget_item; omit = no category («Otros»). Optional effective_date (YYYY-MM-DD) sets the month it counts in when the app imputes by effective date; dedupe always keys on date. Optional section (ingresos|needs|wants|savings|non_countable; omit = unassigned) must be coherent with kind, and a category requires one of the four budget sections. Returns JSON {\"id\": ..., \"inserted\": bool}; a repeated transaction returns inserted:false with the existing id.")]
    fn add_transaction(&self, Parameters(p): Parameters<NewTx>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let tx = p;
            // Validate first: invalid input must not even create the DB file.
            validate_new_tx(&tx)?;
            let conn = open_db(&db_path())?;
            Ok(match core_add(&conn, &tx, "agent")? {
                AddOutcome::Inserted(id) => serde_json::json!({ "id": id, "inserted": true }).to_string(),
                AddOutcome::Duplicate(id) => serde_json::json!({ "id": id, "inserted": false }).to_string(),
            })
        })())
    }

    #[tool(description = "Update an existing transaction by id, replacing date/kind/amount/concept/category/note/effective_date/section (omit effective_date, section or category to clear it; a category must exist in the section's effective-month plan). Returns the updated transaction as JSON (its id is the fingerprint and changes with the content, except when only the section or category changes). Fails without writing if the result would duplicate another transaction.")]
    fn update_transaction(&self, Parameters(p): Parameters<UpdateTransactionParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_non_empty(&p.id, "transaction id must not be empty")?;
            let tx = NewTx {
                date: p.date.clone(),
                kind: p.kind.clone(),
                amount: p.amount.clone(),
                concept: p.concept.clone(),
                category: p.category.clone(),
                note: p.note.clone(),
                effective_date: p.effective_date.clone(),
                section: p.section.clone(),
            };
            // Validate first: invalid input must not even create the DB file.
            validate_new_tx(&tx)?;
            let conn = open_db(&db_path())?;
            json_or_error(&neifinance_core::update_transaction(&conn, &p.id, &tx)?)
        })())
    }

    #[tool(description = "Delete a transaction by id. Returns the deleted transaction as JSON including created_at, so it can be passed back to restore_transaction for an exact undo.")]
    fn delete_transaction(&self, Parameters(p): Parameters<DeleteTransactionParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_non_empty(&p.id, "transaction id must not be empty")?;
            let conn = open_db(&db_path())?;
            let deleted = neifinance_core::delete_transaction(&conn, &p.id)?;
            let t = &deleted.tx;
            Ok(serde_json::json!({
                "id": t.id,
                "date": t.date,
                "kind": t.kind,
                "amount_cents": t.amount_cents,
                "concept": t.concept,
                "category": t.category,
                "note": t.note,
                "effective_date": t.effective_date,
                "section": t.section,
                "source": t.source,
                "created_at": deleted.created_at,
            })
            .to_string())
        })())
    }

    #[tool(description = "Restore a transaction previously returned by delete_transaction, with its original id and created_at. Fails if it already exists.")]
    fn restore_transaction(&self, Parameters(p): Parameters<RestoreTransactionParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let deleted = DeletedTx {
                tx: Tx {
                    id: p.id.clone(),
                    date: p.date.clone(),
                    kind: p.kind.clone(),
                    amount_cents: p.amount_cents,
                    concept: p.concept.clone(),
                    category: p.category.clone(),
                    note: p.note.clone(),
                    source: p.source.clone(),
                    effective_date: p.effective_date.clone(),
                    section: p.section.clone(),
                },
                created_at: p.created_at.clone(),
            };
            // Validate before opening the DB, like the other writes.
            neifinance_core::validate_deleted_tx(&deleted)?;
            let conn = open_db(&db_path())?;
            neifinance_core::restore_transaction(&conn, &deleted)?;
            Ok(OK.to_string())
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
                        "concept": t.concept,
                        "category": t.category,
                        "note": t.note,
                        "effective_date": t.effective_date,
                        "section": t.section,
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

    #[tool(description = "Budget view for a month as JSON (default: current month): planned income, items by section (ingresos|needs|wants|savings; each item is a category with its contributing movements carrying concept/category/note, including a synthetic zero-plan 'Otros' item per section for sectioned movements without a category), percentage buckets (target_pct, default 50/30/20, editable in the app's Settings), flat unassigned movements (no section) and the non_countable section apart")]
    fn get_budget(&self, Parameters(p): Parameters<MonthParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            let month = match p.month {
                Some(m) => m,
                None => core_current_month(&conn)?,
            };
            json_or_error(&core_budget_view(&conn, &month)?)
        })())
    }

    #[tool(description = "Create or update a budget item (section: ingresos|needs|wants|savings). Returns {\"ok\":true}.")]
    fn upsert_budget_item(&self, Parameters(p): Parameters<UpsertBudgetItemParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_month(&p.month)?;
            validate_budget_section(&p.section)?;
            validate_concept_name(&p.name)?;
            validate_budget_amount(&p.amount, true)?;
            let conn = open_db(&db_path())?;
            core_upsert_item(&conn, &p.month, &p.section, &p.name, &p.amount)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Delete a budget item of a month. Returns {\"ok\":true}.")]
    fn delete_budget_item(&self, Parameters(p): Parameters<DeleteBudgetItemParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_month(&p.month)?;
            validate_budget_section(&p.section)?;
            validate_non_empty(&p.name, "category name must not be empty")?;
            let conn = open_db(&db_path())?;
            core_delete_item(&conn, &p.month, &p.section, &p.name)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Fix planned amounts to real amounts for a month. Returns {\"ok\":true} plus the apply summary.")]
    fn apply_actuals_to_plan(&self, Parameters(p): Parameters<MonthRequiredParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_month(&p.month)?;
            let conn = open_db(&db_path())?;
            ok_with(&core_apply(&conn, &p.month)?)
        })())
    }

    #[tool(description = "List concept->category equivalences as a JSON array (pattern matched against the bank concept; category is the destination Presupuesto category)")]
    fn list_equivalences(&self) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            json_or_error(&core_list_eq(&conn)?)
        })())
    }

    #[tool(description = "Save a concept->category equivalence: when a bank concept matches `pattern`, it should receive `category` (agent memory only; the app does not consume equivalences). Section is one of ingresos|needs|wants|savings. Returns {\"ok\":true}.")]
    fn upsert_equivalence(&self, Parameters(p): Parameters<UpsertEquivalenceParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_equivalence_section(&p.section)?;
            validate_non_empty(&p.pattern, "equivalence pattern must not be empty")?;
            validate_concept_name(&p.category)?;
            let conn = open_db(&db_path())?;
            core_upsert_eq(&conn, &p.pattern, &p.category, &p.section)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Delete equivalences for a pattern+section. Returns {\"ok\":true}.")]
    fn delete_equivalence(&self, Parameters(p): Parameters<DeleteEquivalenceParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_equivalence_section(&p.section)?;
            validate_non_empty(&p.pattern, "equivalence pattern must not be empty")?;
            let conn = open_db(&db_path())?;
            core_delete_eq(&conn, &p.pattern, &p.section)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Unassigned (sectionless) movements of a month as a flat JSON array (default: current month)")]
    fn list_unassigned(&self, Parameters(p): Parameters<MonthParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            let month = match p.month {
                Some(m) => m,
                None => core_current_month(&conn)?,
            };
            json_or_error(&core_budget_view(&conn, &month)?.unassigned)
        })())
    }

    #[tool(description = "Portfolio view as JSON: total/savings/investments cents plus items")]
    fn list_portfolio(&self) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            json_or_error(&core_portfolio_view(&conn)?)
        })())
    }

    #[tool(description = "Add a portfolio item (section: savings|investments). Returns JSON {\"id\": ...}.")]
    fn add_portfolio_item(&self, Parameters(p): Parameters<AddPortfolioItemParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            // Validate first: invalid input must not even create the DB file.
            let cents = core_parse_amount(&p.amount)?;
            validate_portfolio_item(&p.section, &p.entity, &p.concept, cents)?;
            let conn = open_db(&db_path())?;
            let item = core_add_portfolio_item(&conn, &p.section, &p.entity, &p.concept, cents)?;
            Ok(serde_json::json!({ "id": item.id }).to_string())
        })())
    }

    #[tool(description = "Update a portfolio item by id, replacing section/entity/concept/amount. Returns the updated item as JSON.")]
    fn update_portfolio_item(&self, Parameters(p): Parameters<UpdatePortfolioItemParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            // Validate first: invalid input must not even create the DB file.
            let cents = core_parse_amount(&p.amount)?;
            validate_portfolio_item(&p.section, &p.entity, &p.concept, cents)?;
            let conn = open_db(&db_path())?;
            let item = core_update_portfolio_item(&conn, p.id, &p.section, &p.entity, &p.concept, cents)?;
            json_or_error(&item)
        })())
    }

    #[tool(description = "Delete a portfolio item by id. Returns the deleted item as JSON.")]
    fn delete_portfolio_item(&self, Parameters(p): Parameters<DeletePortfolioItemParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            let item = core_delete_portfolio_item(&conn, p.id)?;
            json_or_error(&item)
        })())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = NeiFinance.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
