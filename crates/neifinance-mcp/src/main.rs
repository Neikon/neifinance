//! NeiFinance MCP server (stdio): agent-facing tools over neifinance-core.
//! Opens the DB per tool call (short-lived) and writes with source="agent".

use neifinance_core::{
    add_portfolio_item as core_add_portfolio_item, add_transaction as core_add,
    apply_actuals_to_plan as core_apply, assign_unassigned as core_assign,
    budget_view as core_budget_view, current_month as core_current_month, db_path,
    delete_budget_item as core_delete_item, delete_equivalence as core_delete_eq,
    delete_portfolio_item as core_delete_portfolio_item, list_equivalences as core_list_eq,
    list_transactions as core_list, open_db,
    parse_amount_to_cents as core_parse_amount, portfolio_view as core_portfolio_view,
    set_salary as core_set_salary, summary as core_summary,
    update_portfolio_item as core_update_portfolio_item, upsert_budget_item as core_upsert_item,
    upsert_equivalence as core_upsert_eq, validate_budget_amount, validate_budget_month,
    validate_budget_section, validate_new_tx, validate_portfolio_item, AddOutcome, DeletedTx,
    NewTx, Tx,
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
struct SetSalaryParams {
    month: String,
    amount: String,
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
    concept_name: String,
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
    category: String,
    #[serde(default)]
    note: String,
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
    category: String,
    #[serde(default)]
    note: String,
    source: String,
    created_at: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct AssignUnassignedParams {
    month: String,
    from_category: String,
    concept_name: String,
    section: String,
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

fn require_non_empty(v: &str, msg: &str) -> Result<(), String> {
    if v.trim().is_empty() {
        Err(msg.to_string())
    } else {
        Ok(())
    }
}

fn require_concept_name(name: &str) -> Result<(), String> {
    require_non_empty(name, "concept name must not be empty")?;
    if name.trim().eq_ignore_ascii_case("sueldo") {
        return Err("concept name must not be 'sueldo'".to_string());
    }
    Ok(())
}

fn require_not_salary_income(section: &str, from_category: &str) -> Result<(), String> {
    // Mirror core assign_unassigned: income sections are income_extra.
    if section == "income_extra" && from_category.trim().eq_ignore_ascii_case("sueldo") {
        return Err("cannot assign salary income ('sueldo') to a concept".to_string());
    }
    Ok(())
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

    #[tool(description = "Update an existing transaction by id, replacing date/kind/amount/category/note. Returns the updated transaction as JSON (its id is the fingerprint and changes with the content). Fails without writing if the result would duplicate another transaction.")]
    fn update_transaction(&self, Parameters(p): Parameters<UpdateTransactionParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            require_non_empty(&p.id, "transaction id must not be empty")?;
            let tx = NewTx {
                date: p.date.clone(),
                kind: p.kind.clone(),
                amount: p.amount.clone(),
                category: p.category.clone(),
                note: p.note.clone(),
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
            require_non_empty(&p.id, "transaction id must not be empty")?;
            let conn = open_db(&db_path())?;
            let deleted = neifinance_core::delete_transaction(&conn, &p.id)?;
            let t = &deleted.tx;
            Ok(serde_json::json!({
                "id": t.id,
                "date": t.date,
                "kind": t.kind,
                "amount_cents": t.amount_cents,
                "category": t.category,
                "note": t.note,
                "source": t.source,
                "created_at": deleted.created_at,
            })
            .to_string())
        })())
    }

    #[tool(description = "Restore a transaction previously returned by delete_transaction, with its original id and created_at. Fails if it already exists.")]
    fn restore_transaction(&self, Parameters(p): Parameters<RestoreTransactionParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            require_non_empty(&p.id, "transaction id must not be empty")?;
            require_non_empty(&p.created_at, "created_at must not be empty")?;
            require_non_empty(&p.source, "source must not be empty")?;
            if p.amount_cents <= 0 {
                return Err("amount_cents must be positive".to_string());
            }
            // Validate before opening the DB, like the other writes.
            let amount = format!("{}.{:02}", p.amount_cents / 100, p.amount_cents.rem_euclid(100));
            validate_new_tx(&NewTx {
                date: p.date.clone(),
                kind: p.kind.clone(),
                amount,
                category: p.category.clone(),
                note: p.note.clone(),
            })?;
            let conn = open_db(&db_path())?;
            neifinance_core::restore_transaction(
                &conn,
                &DeletedTx {
                    tx: Tx {
                        id: p.id.clone(),
                        date: p.date.clone(),
                        kind: p.kind.clone(),
                        amount_cents: p.amount_cents,
                        category: p.category.clone(),
                        note: p.note.clone(),
                        source: p.source.clone(),
                    },
                    created_at: p.created_at.clone(),
                },
            )?;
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

    #[tool(description = "Budget view for a month as JSON (default: current month): planned/real salary, items, 50/30/20 buckets and unassigned groups")]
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

    #[tool(description = "Set the planned salary of a month. Returns {\"ok\":true}.")]
    fn set_salary(&self, Parameters(p): Parameters<SetSalaryParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            // Validate first: invalid input must not even create the DB file.
            validate_budget_month(&p.month)?;
            validate_budget_amount(&p.amount, true)?;
            let conn = open_db(&db_path())?;
            core_set_salary(&conn, &p.month, &p.amount)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Create or update a budget item (section: income_extra|needs|wants|savings). Returns {\"ok\":true}.")]
    fn upsert_budget_item(&self, Parameters(p): Parameters<UpsertBudgetItemParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_month(&p.month)?;
            validate_budget_section(&p.section)?;
            require_concept_name(&p.name)?;
            validate_budget_amount(&p.amount, false)?;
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
            require_non_empty(&p.name, "concept name must not be empty")?;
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

    #[tool(description = "List category->concept equivalences as a JSON array")]
    fn list_equivalences(&self) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            let conn = open_db(&db_path())?;
            json_or_error(&core_list_eq(&conn)?)
        })())
    }

    #[tool(description = "Save a category->concept equivalence. Returns {\"ok\":true}.")]
    fn upsert_equivalence(&self, Parameters(p): Parameters<UpsertEquivalenceParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_section(&p.section)?;
            require_non_empty(&p.pattern, "equivalence pattern must not be empty")?;
            require_concept_name(&p.concept_name)?;
            let conn = open_db(&db_path())?;
            core_upsert_eq(&conn, &p.pattern, &p.concept_name, &p.section)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Delete equivalences for a pattern+section. Returns {\"ok\":true}.")]
    fn delete_equivalence(&self, Parameters(p): Parameters<DeleteEquivalenceParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_section(&p.section)?;
            require_non_empty(&p.pattern, "equivalence pattern must not be empty")?;
            let conn = open_db(&db_path())?;
            core_delete_eq(&conn, &p.pattern, &p.section)?;
            Ok(OK.to_string())
        })())
    }

    #[tool(description = "Unassigned transaction groups of a month as a JSON array (default: current month)")]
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

    #[tool(description = "Assign an unassigned category of a month to a concept: retags its transactions in that month, creates the plan item if missing and saves an equivalence. Returns {\"ok\":true} plus the assign summary.")]
    fn assign_unassigned(&self, Parameters(p): Parameters<AssignUnassignedParams>) -> Result<CallToolResult, McpError> {
        text_or_error((|| {
            validate_budget_month(&p.month)?;
            validate_budget_section(&p.section)?;
            require_non_empty(&p.from_category, "from_category must not be empty")?;
            require_concept_name(&p.concept_name)?;
            require_not_salary_income(&p.section, &p.from_category)?;
            let conn = open_db(&db_path())?;
            ok_with(&core_assign(&conn, &p.month, &p.from_category, &p.concept_name, &p.section)?)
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
