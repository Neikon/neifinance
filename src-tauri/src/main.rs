#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use neifinance_core::{
    add_portfolio_item as core_add_portfolio_item, apply_actuals_to_plan as core_apply,
    assign_unassigned as core_assign, budget_view as core_budget_view, db_path,
    delete_budget_item as core_delete_item, delete_equivalence as core_delete_eq,
    delete_portfolio_item as core_delete_portfolio_item, list_equivalences as core_list_eq,
    list_transactions as core_list, open_db, parse_amount_to_cents,
    portfolio_view as core_portfolio_view, set_salary as core_set_salary, summary as core_summary,
    update_portfolio_item as core_update_portfolio_item, upsert_budget_item as core_upsert_item,
    upsert_equivalence as core_upsert_eq, validate_budget_amount, validate_budget_month,
    validate_budget_section, validate_new_tx, validate_portfolio_item, AddOutcome, ApplySummary,
    AssignSummary, BackupInfo, BackupOutcome, BackupSettings, BudgetView, DeletedTx, Equivalence,
    MergeReport, NewTx, PortfolioItem, PortfolioView, Summary, Tx, UnassignedGroup,
};

use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[tauri::command]
fn list_transactions(limit: i64) -> Result<Vec<Tx>, String> {
    let conn = open_db(&db_path())?;
    core_list(&conn, limit)
}

#[tauri::command]
fn add_transaction(input: NewTx) -> Result<AddOutcome, String> {
    // Validate first: invalid input must not even create the DB file.
    validate_new_tx(&input)?;
    let conn = open_db(&db_path())?;
    neifinance_core::add_transaction(&conn, &input, "manual")
}

#[tauri::command]
fn update_transaction(id: String, input: NewTx) -> Result<Tx, String> {
    require_non_empty(&id, "transaction id must not be empty")?;
    validate_new_tx(&input)?;
    let conn = open_db(&db_path())?;
    neifinance_core::update_transaction(&conn, &id, &input)
}

#[tauri::command]
fn delete_transaction(id: String) -> Result<DeletedTx, String> {
    require_non_empty(&id, "transaction id must not be empty")?;
    let conn = open_db(&db_path())?;
    neifinance_core::delete_transaction(&conn, &id)
}

#[tauri::command]
fn restore_transaction(deleted: DeletedTx) -> Result<(), String> {
    require_non_empty(&deleted.tx.id, "transaction id must not be empty")?;
    require_non_empty(&deleted.created_at, "created_at must not be empty")?;
    require_non_empty(&deleted.tx.source, "source must not be empty")?;
    if deleted.tx.amount_cents <= 0 {
        return Err("amount_cents must be positive".into());
    }
    let amount = format!(
        "{}.{:02}",
        deleted.tx.amount_cents / 100,
        deleted.tx.amount_cents.rem_euclid(100)
    );
    validate_new_tx(&NewTx {
        date: deleted.tx.date.clone(),
        kind: deleted.tx.kind.clone(),
        amount,
        category: deleted.tx.category.clone(),
        note: deleted.tx.note.clone(),
    })?;
    let conn = open_db(&db_path())?;
    neifinance_core::restore_transaction(&conn, &deleted)
}

#[tauri::command]
fn get_summary() -> Result<Summary, String> {
    let conn = open_db(&db_path())?;
    core_summary(&conn)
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

#[tauri::command]
fn get_budget(month: String) -> Result<BudgetView, String> {
    validate_budget_month(&month)?;
    let conn = open_db(&db_path())?;
    core_budget_view(&conn, &month)
}

#[tauri::command]
fn set_salary(month: String, amount: String) -> Result<(), String> {
    validate_budget_month(&month)?;
    validate_budget_amount(&amount, true)?;
    let conn = open_db(&db_path())?;
    core_set_salary(&conn, &month, &amount)
}

#[tauri::command]
fn upsert_budget_item(
    month: String,
    section: String,
    name: String,
    amount: String,
) -> Result<(), String> {
    validate_budget_month(&month)?;
    validate_budget_section(&section)?;
    require_concept_name(&name)?;
    validate_budget_amount(&amount, false)?;
    let conn = open_db(&db_path())?;
    core_upsert_item(&conn, &month, &section, &name, &amount)
}

#[tauri::command]
fn delete_budget_item(month: String, section: String, name: String) -> Result<(), String> {
    validate_budget_month(&month)?;
    validate_budget_section(&section)?;
    require_non_empty(&name, "concept name must not be empty")?;
    let conn = open_db(&db_path())?;
    core_delete_item(&conn, &month, &section, &name)
}

#[tauri::command]
fn list_portfolio() -> Result<PortfolioView, String> {
    let conn = open_db(&db_path())?;
    core_portfolio_view(&conn)
}

#[tauri::command]
fn add_portfolio_item(
    section: String,
    entity: String,
    concept: String,
    amount: String,
) -> Result<i64, String> {
    let cents = parse_amount_to_cents(&amount)?;
    validate_portfolio_item(&section, &entity, &concept, cents)?;
    let conn = open_db(&db_path())?;
    Ok(core_add_portfolio_item(&conn, &section, &entity, &concept, cents)?.id)
}

#[tauri::command]
fn update_portfolio_item(
    id: i64,
    section: String,
    entity: String,
    concept: String,
    amount: String,
) -> Result<PortfolioItem, String> {
    let cents = parse_amount_to_cents(&amount)?;
    validate_portfolio_item(&section, &entity, &concept, cents)?;
    let conn = open_db(&db_path())?;
    core_update_portfolio_item(&conn, id, &section, &entity, &concept, cents)
}

#[tauri::command]
fn delete_portfolio_item(id: i64) -> Result<PortfolioItem, String> {
    let conn = open_db(&db_path())?;
    core_delete_portfolio_item(&conn, id)
}

#[tauri::command]
fn apply_actuals_to_plan(month: String) -> Result<ApplySummary, String> {
    validate_budget_month(&month)?;
    let conn = open_db(&db_path())?;
    core_apply(&conn, &month)
}

#[tauri::command]
fn list_equivalences() -> Result<Vec<Equivalence>, String> {
    let conn = open_db(&db_path())?;
    core_list_eq(&conn)
}

#[tauri::command]
fn upsert_equivalence(pattern: String, concept_name: String, section: String) -> Result<(), String> {
    validate_budget_section(&section)?;
    require_non_empty(&pattern, "equivalence pattern must not be empty")?;
    require_concept_name(&concept_name)?;
    let conn = open_db(&db_path())?;
    core_upsert_eq(&conn, &pattern, &concept_name, &section)
}

#[tauri::command]
fn delete_equivalence(pattern: String, section: String) -> Result<(), String> {
    validate_budget_section(&section)?;
    require_non_empty(&pattern, "equivalence pattern must not be empty")?;
    let conn = open_db(&db_path())?;
    core_delete_eq(&conn, &pattern, &section)
}

#[tauri::command]
fn list_unassigned(month: String) -> Result<Vec<UnassignedGroup>, String> {
    validate_budget_month(&month)?;
    let conn = open_db(&db_path())?;
    Ok(core_budget_view(&conn, &month)?.unassigned)
}

#[tauri::command]
fn assign_unassigned(
    month: String,
    from_category: String,
    concept_name: String,
    section: String,
) -> Result<AssignSummary, String> {
    validate_budget_month(&month)?;
    validate_budget_section(&section)?;
    require_non_empty(&from_category, "from_category must not be empty")?;
    require_concept_name(&concept_name)?;
    require_not_salary_income(&section, &from_category)?;
    let conn = open_db(&db_path())?;
    core_assign(&conn, &month, &from_category, &concept_name, &section)
}

#[derive(serde::Serialize)]
struct ImportPreview {
    current: BackupInfo,
    incoming: BackupInfo,
}

fn run_due_backup() -> Result<BackupOutcome, String> {
    let mut settings = neifinance_core::load_backup_settings()?;
    let conn = open_db(&db_path())?;
    neifinance_core::backup_if_due(&conn, &mut settings, &neifinance_core::now_iso8601())
}

#[tauri::command]
fn export_backup(dest: String) -> Result<String, String> {
    require_non_empty(&dest, "destination must not be empty")?;
    let conn = open_db(&db_path())?;
    neifinance_core::export_db(&conn, Path::new(&dest))?;
    let mut settings = neifinance_core::load_backup_settings()?;
    neifinance_core::mark_backup_success(&mut settings, &neifinance_core::now_iso8601())?;
    Ok(dest)
}

#[tauri::command]
fn import_preview(path: String) -> Result<ImportPreview, String> {
    require_non_empty(&path, "backup path must not be empty")?;
    let conn = open_db(&db_path())?;
    Ok(ImportPreview {
        current: neifinance_core::db_counts(&conn)?,
        incoming: neifinance_core::inspect_backup(Path::new(&path))?,
    })
}

#[tauri::command]
fn merge_import(path: String) -> Result<MergeReport, String> {
    require_non_empty(&path, "backup path must not be empty")?;
    let conn = open_db(&db_path())?;
    neifinance_core::merge_backup(&conn, Path::new(&path))
}

#[tauri::command]
fn replace_import(path: String) -> Result<String, String> {
    require_non_empty(&path, "backup path must not be empty")?;
    let saved = neifinance_core::replace_backup(Path::new(&path))?;
    Ok(saved.display().to_string())
}

#[tauri::command]
fn get_backup_settings() -> Result<BackupSettings, String> {
    neifinance_core::load_backup_settings()
}

#[tauri::command]
fn save_backup_settings(settings: BackupSettings) -> Result<BackupSettings, String> {
    neifinance_core::save_backup_settings(&settings)?;
    neifinance_core::load_backup_settings()
}

#[tauri::command]
fn maybe_run_due_backup() -> Result<BackupOutcome, String> {
    run_due_backup()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            list_transactions,
            add_transaction,
            update_transaction,
            delete_transaction,
            restore_transaction,
            get_summary,
            get_budget,
            set_salary,
            upsert_budget_item,
            delete_budget_item,
            apply_actuals_to_plan,
            list_equivalences,
            upsert_equivalence,
            delete_equivalence,
            list_unassigned,
            assign_unassigned,
            list_portfolio,
            add_portfolio_item,
            update_portfolio_item,
            delete_portfolio_item,
            export_backup,
            import_preview,
            merge_import,
            replace_import,
            get_backup_settings,
            save_backup_settings,
            maybe_run_due_backup
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_handle, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let _ = tx.send(run_due_backup());
                });
                // Timeout: keep closing; the detached thread only publishes
                // its destination by rename inside export_db.
                let _ = rx.recv_timeout(Duration::from_secs(3));
            }
        });
}
