#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use neifinance_core::{db_path, open_db, validate_new_tx, AddOutcome, NewTx, Summary, Tx};

#[tauri::command]
fn list_transactions(limit: i64) -> Result<Vec<Tx>, String> {
    let conn = open_db(&db_path())?;
    neifinance_core::list_transactions(&conn, limit)
}

#[tauri::command]
fn add_transaction(input: NewTx) -> Result<AddOutcome, String> {
    // Validate first: invalid input must not even create the DB file.
    validate_new_tx(&input)?;
    let conn = open_db(&db_path())?;
    neifinance_core::add_transaction(&conn, &input, "manual")
}

#[tauri::command]
fn get_summary() -> Result<Summary, String> {
    let conn = open_db(&db_path())?;
    neifinance_core::summary(&conn)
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
