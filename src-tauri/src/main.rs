#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use neifinance_core::{db_path, open_db, NewTx};
use serde::{Deserialize, Serialize};

// Core types do not derive Serialize/Deserialize, so the Tauri boundary
// uses these 1:1 mirrors (not modifying core for the PoC).
#[derive(Debug, Deserialize)]
pub struct NewTxLike {
    pub date: String,
    pub kind: String,
    pub amount: String,
    pub category: String,
    pub note: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "outcome", content = "id")]
pub enum AddOutcome {
    Inserted(String),
    Duplicate(String),
}

#[derive(Debug, Serialize)]
pub struct TxView {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub amount_cents: i64,
    pub category: String,
    pub note: String,
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct SummaryView {
    pub income_cents: i64,
    pub expense_cents: i64,
    pub count: i64,
}

#[tauri::command]
fn list_transactions(limit: i64) -> Result<Vec<TxView>, String> {
    let conn = open_db(&db_path())?;
    neifinance_core::list_transactions(&conn, limit).map(|txs| {
        txs.into_iter()
            .map(|tx| TxView {
                id: tx.id,
                date: tx.date,
                kind: tx.kind,
                amount_cents: tx.amount_cents,
                category: tx.category,
                note: tx.note,
                source: tx.source,
            })
            .collect()
    })
}

#[tauri::command]
fn add_transaction(input: NewTxLike) -> Result<AddOutcome, String> {
    let conn = open_db(&db_path())?;
    let tx = NewTx {
        date: input.date,
        kind: input.kind,
        amount: input.amount,
        category: input.category,
        note: input.note,
    };
    match neifinance_core::add_transaction(&conn, &tx, "manual")? {
        neifinance_core::AddOutcome::Inserted(id) => Ok(AddOutcome::Inserted(id)),
        neifinance_core::AddOutcome::Duplicate(id) => Ok(AddOutcome::Duplicate(id)),
    }
}

#[tauri::command]
fn get_summary() -> Result<SummaryView, String> {
    let conn = open_db(&db_path())?;
    let s = neifinance_core::summary(&conn)?;
    Ok(SummaryView {
        income_cents: s.income_cents,
        expense_cents: s.expense_cents,
        count: s.count,
    })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_transactions,
            add_transaction,
            get_summary
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
