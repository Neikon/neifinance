//! NeiFinance core: SQLite storage, euro-text -> cents, fingerprint dedupe.

use rusqlite::{
    params, Connection, DatabaseName, OpenFlags, OptionalExtension, Transaction, TransactionBehavior,
};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct NewTx {
    /// Date in YYYY-MM-DD format
    pub date: String,
    /// income or expense
    pub kind: String,
    /// Amount in euros as text, e.g. "12,50"
    pub amount: String,
    /// Concept: the bank-statement text, e.g. "MERCADONA 8123".
    /// Free text and part of the fingerprint.
    pub concept: String,
    /// Optional budget category: a category (row) of the Presupuesto plan
    /// in `section`, e.g. "Supermercado". Must exist in the effective-date
    /// month's plan. Absent = no category («Otros»). Never in the fingerprint.
    #[serde(default)]
    pub category: Option<String>,
    /// Optional personal note
    #[serde(default)]
    pub note: String,
    /// Optional effective date (YYYY-MM-DD): the budget month this
    /// transaction counts in when the caller imputes by effective date.
    /// Absent/empty = the transaction `date` itself. Never part of the
    /// fingerprint (dedupe stays on the real `date`).
    #[serde(default)]
    pub effective_date: Option<String>,
    /// Optional budget section: `ingresos|needs|wants|savings|non_countable`.
    /// Absent = unassigned. Never part of the fingerprint.
    #[serde(default)]
    pub section: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "outcome", content = "id")]
pub enum AddOutcome {
    Inserted(String),
    Duplicate(String),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tx {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub amount_cents: i64,
    pub concept: String,
    #[serde(default)]
    pub category: Option<String>,
    pub note: String,
    pub source: String,
    /// Effective date if one was set (see `NewTx::effective_date`).
    #[serde(default)]
    pub effective_date: Option<String>,
    /// Budget section if one was set (see `NewTx::section`).
    #[serde(default)]
    pub section: Option<String>,
}

/// A deleted transaction plus its original `created_at`, so undo can
/// re-insert the exact row (id, source and creation time preserved).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeletedTx {
    pub tx: Tx,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Summary {
    pub income_cents: i64,
    pub expense_cents: i64,
    pub count: i64,
}

/// Accepts "12,50", "12.5", "12"; rejects 0, negatives, non-numeric,
/// more than 2 decimal places, and empty input.
pub fn parse_amount_to_cents(s: &str) -> Result<i64, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("empty amount".into());
    }
    // Both separators present ("1.234,56" es-ES or "1,234.56" en-US): the
    // LAST one is the decimal separator; the other is thousands grouping.
    let normalized = if t.contains('.') && t.contains(',') {
        let decimal = if t.rfind('.') > t.rfind(',') { '.' } else { ',' };
        let other = if decimal == '.' { ',' } else { '.' };
        // Thousands grouping must be well-formed: first group 1-3 digits,
        // every following group exactly 3 ("1.234,56", not "1,2.3").
        let int_str = &t[..t.rfind(decimal).unwrap()];
        let mut groups = int_str.split(other);
        let first_ok = groups.next().is_some_and(|g| {
            !g.is_empty() && g.len() <= 3 && g.bytes().all(|b| b.is_ascii_digit())
        });
        let rest_ok = groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
        if !first_ok || !rest_ok {
            return Err(format!("invalid amount: {s}"));
        }
        t.replace(other, "").replace(decimal, ".")
    } else {
        t.replace(',', ".")
    };
    let (int_part, frac_part, has_dot) = match normalized.split_once('.') {
        Some((i, f)) => (i, f, true),
        None => (normalized.as_str(), "", false),
    };
    if int_part.is_empty()
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || (has_dot && (frac_part.is_empty() || frac_part.len() > 2))
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(format!("invalid amount: {s}"));
    }
    let euros: i64 = int_part
        .parse()
        .map_err(|_| format!("invalid amount: {s}"))?;
    let frac: i64 = match frac_part.len() {
        0 => 0,
        1 => frac_part.parse::<i64>().map_err(|_| format!("invalid amount: {s}"))? * 10,
        _ => frac_part.parse::<i64>().map_err(|_| format!("invalid amount: {s}"))?,
    };
    let cents = euros
        .checked_mul(100)
        .and_then(|e| e.checked_add(frac))
        .ok_or_else(|| format!("amount out of range: {s}"))?;
    if cents <= 0 {
        return Err(format!("amount must be positive: {s}"));
    }
    Ok(cents)
}

/// `NEIFINANCE_DB` -> `$XDG_DATA_HOME/neifinance/neifinance.db`
/// -> `%LOCALAPPDATA%/neifinance/neifinance.db` (Windows only)
/// -> `~/.local/share/neifinance/neifinance.db`.
pub fn db_path() -> PathBuf {
    let env_dir = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    // LOCALAPPDATA only exists on Windows; elsewhere it stays unset so the
    // home fallback below keeps owning the path.
    #[cfg(windows)]
    let local_appdata = env_dir("LOCALAPPDATA");
    #[cfg(not(windows))]
    let local_appdata = None;
    db_path_from(
        env_dir("NEIFINANCE_DB"),
        env_dir("XDG_DATA_HOME"),
        local_appdata,
        env_dir("HOME"),
    )
}

fn db_path_from(
    override_db: Option<PathBuf>,
    xdg_data_home: Option<PathBuf>,
    local_appdata: Option<PathBuf>,
    home: Option<PathBuf>,
) -> PathBuf {
    if let Some(v) = override_db {
        return v;
    }
    if let Some(x) = xdg_data_home {
        return x.join("neifinance").join("neifinance.db");
    }
    if let Some(x) = local_appdata {
        return x.join("neifinance").join("neifinance.db");
    }
    home.unwrap_or_else(std::env::temp_dir)
        .join(".local")
        .join("share")
        .join("neifinance")
        .join("neifinance.db")
}

/// Old section vocabulary mapped to the current one (`null` sections of
/// transactions are unaffected).
fn translate_section(section: &str) -> &str {
    match section {
        "income_extra" | "salary" => "ingresos",
        other => other,
    }
}

/// Fills `section` on still-unsectioned transactions (migration and
/// old-backup merge share it). Rules, in order: reserved «No contable»
/// concept → `non_countable`; income «sueldo» → `ingresos`; concept
/// matching a category of the real-date month's effective plan with a
/// coherent kind → that section (and that category).
/// Never touches rows that already carry a
/// section. The caller owns any transaction: this helper never begins one;
/// `only_ids` restricts the fill to freshly merged rows.
fn backfill_sections(conn: &Connection, only_ids: Option<&[String]>) -> Result<usize, String> {
    let rows: Vec<(String, String, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, date, type, concept FROM transactions \
                 WHERE section IS NULL ORDER BY rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        out
    };
    let mut filled = 0usize;
    for (id, date, kind, concept) in &rows {
        if let Some(ids) = only_ids {
            if !ids.iter().any(|i| i == id) {
                continue;
            }
        }
        let norm = normalize(concept);
        let mut category: Option<String> = None;
        let section: Option<String> = if norm == "no contable" {
            Some("non_countable".into())
        } else if kind == "income" && norm == "sueldo" {
            Some("ingresos".into())
        } else if date.len() >= 7 {
            let month = &date[..7];
            match plan_source_month(conn, month)? {
                Some(src) => {
                    let mut stmt = conn
                        .prepare(
                            "SELECT section, name FROM budget_items \
                             WHERE month = ?1 ORDER BY rowid ASC",
                        )
                        .map_err(|e| e.to_string())?;
                    let items = stmt
                        .query_map(params![src], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                        .map_err(|e| e.to_string())?;
                    let mut found = None;
                    for item in items {
                        let (item_section, item_name) = item.map_err(|e| e.to_string())?;
                        let translated = translate_section(&item_section);
                        if normalize(&item_name) == norm
                            && section_kind(translated) == Some(kind.as_str())
                        {
                            found = Some(translated.to_string());
                            category = Some(item_name);
                            break;
                        }
                    }
                    found
                }
                None => None,
            }
        } else {
            None
        };
        if let Some(section) = section {
            conn.execute(
                "UPDATE transactions SET section = ?1, category = ?2 \
                 WHERE id = ?3 AND section IS NULL",
                params![section, category, id],
            )
            .map_err(|e| e.to_string())?;
            filled += 1;
        }
    }
    Ok(filled)
}

/// Derives `category` on sectioned rows that have none yet (concept/category
/// migration and old-backup merge): when the row's `concept` matched a
/// category of its section in the effective plan of its effective-date
/// month (fallback: real-date month), store that category's canonical name.
/// Only fills NULLs; the caller gates WHEN it runs so a category a user
/// deliberately cleared is never resurrected on every open.
fn backfill_budget_categories(conn: &Connection, only_ids: Option<&[String]>) -> Result<usize, String> {
    let rows: Vec<(String, String, String, Option<String>, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, concept, date, effective_date, section FROM transactions \
                 WHERE category IS NULL AND section IN ('ingresos', 'needs', 'wants', 'savings') \
                 ORDER BY rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        out
    };
    let mut filled = 0usize;
    for (id, concept, date, effective_date, section) in &rows {
        if let Some(ids) = only_ids {
            if !ids.iter().any(|i| i == id) {
                continue;
            }
        }
        let eff = effective_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(date.as_str());
        if eff.len() < 7 {
            continue;
        }
        let Some(src) = plan_source_month(conn, &eff[..7])? else {
            continue;
        };
        let names: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT name FROM budget_items WHERE month = ?1 AND section = ?2")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![src, translate_section(section)], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
            out
        };
        if let Some(name) = names.iter().find(|n| normalize(n) == normalize(concept)) {
            conn.execute(
                "UPDATE transactions SET category = ?1 WHERE id = ?2 AND category IS NULL",
                params![name, id],
            )
            .map_err(|e| e.to_string())?;
            filled += 1;
        }
    }
    Ok(filled)
}

pub fn open_db(path: &Path) -> Result<Connection, String> {
    if path != Path::new(":memory:") {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    // App polls reads while the agent writes: wait briefly instead of
    // failing the write with SQLITE_BUSY.
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS transactions(\
             id TEXT PRIMARY KEY, \
             fingerprint TEXT UNIQUE NOT NULL, \
             date TEXT NOT NULL, \
             type TEXT NOT NULL, \
             amount_cents INTEGER NOT NULL CHECK(amount_cents>0), \
             concept TEXT NOT NULL, \
             category TEXT, \
             note TEXT NOT NULL DEFAULT '', \
             source TEXT NOT NULL, \
             created_at TEXT NOT NULL, \
             effective_date TEXT, \
             section TEXT)",
    )
    .map_err(|e| e.to_string())?;
    // Existing DBs predate effective_date: add it empty (= use `date`).
    let has_effective: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('transactions') WHERE name = 'effective_date'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if has_effective == 0 {
        conn.execute("ALTER TABLE transactions ADD COLUMN effective_date TEXT", [])
            .map_err(|e| e.to_string())?;
    }
    // Same for `section` (added later; NULL = unassigned).
    let has_section: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('transactions') WHERE name = 'section'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if has_section == 0 {
        conn.execute("ALTER TABLE transactions ADD COLUMN section TEXT", [])
            .map_err(|e| e.to_string())?;
    }
    // Concept/category split: the old `category` column held the bank
    // concept; rename it to `concept` and add `category` (nullable) for
    // the Presupuesto category. Gated on the rename/add actually having
    // happened so the derivation below never resurrects a cleared category.
    let mut migrated_concept = false;
    {
        let cols = table_columns(&conn, "transactions")?;
        if !cols.iter().any(|c| c == "concept") && cols.iter().any(|c| c == "category") {
            conn.execute("ALTER TABLE transactions RENAME COLUMN category TO concept", [])
                .map_err(|e| e.to_string())?;
            migrated_concept = true;
        }
        let cols = table_columns(&conn, "transactions")?;
        if !cols.iter().any(|c| c == "category") {
            conn.execute("ALTER TABLE transactions ADD COLUMN category TEXT", [])
                .map_err(|e| e.to_string())?;
            migrated_concept = true;
        }
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS budget_months(\
             month TEXT PRIMARY KEY, \
             salary_cents INTEGER NOT NULL DEFAULT 0); \
         CREATE TABLE IF NOT EXISTS budget_items(\
             id TEXT PRIMARY KEY, \
             month TEXT NOT NULL, \
             section TEXT NOT NULL, \
             name TEXT NOT NULL, \
             sort_order INTEGER NOT NULL DEFAULT 0, \
             planned_cents INTEGER NOT NULL CHECK(planned_cents>=0)); \
         CREATE TABLE IF NOT EXISTS equivalences(\
             id TEXT PRIMARY KEY, \
             pattern TEXT NOT NULL, \
             concept_name TEXT NOT NULL, \
             section TEXT NOT NULL); \
         CREATE TABLE IF NOT EXISTS portfolio_items(\
             id INTEGER PRIMARY KEY AUTOINCREMENT, \
             section TEXT NOT NULL CHECK(section IN ('savings','investments')), \
             entity TEXT NOT NULL, \
             concept TEXT NOT NULL, \
             amount_cents INTEGER NOT NULL CHECK(amount_cents>0)); \
         CREATE TABLE IF NOT EXISTS budget_targets(\
             id INTEGER PRIMARY KEY CHECK(id=1), \
             needs_pct INTEGER NOT NULL, \
             wants_pct INTEGER NOT NULL, \
             savings_pct INTEGER NOT NULL)",
    )
    .map_err(|e| e.to_string())?;
    // DBs created before zero plans were allowed carry CHECK(planned_cents>0):
    // rebuild budget_items once with CHECK(planned_cents>=0), rows preserved.
    let budget_items_sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'budget_items'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if budget_items_sql
        .map(|s| s.replace(' ', "").contains("planned_cents>0"))
        .unwrap_or(false)
    {
        let tx = begin_write_tx(&conn)?;
        tx.execute_batch(
            "CREATE TABLE budget_items_new(\
                 id TEXT PRIMARY KEY, \
                 month TEXT NOT NULL, \
                 section TEXT NOT NULL, \
                 name TEXT NOT NULL, \
                 planned_cents INTEGER NOT NULL CHECK(planned_cents>=0)); \
             INSERT INTO budget_items_new (id, month, section, name, planned_cents) \
                 SELECT id, month, section, name, planned_cents FROM budget_items; \
             DROP TABLE budget_items; \
             ALTER TABLE budget_items_new RENAME TO budget_items;",
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    // Section-model migration: gated on pre-migration markers so reopening
    // a migrated DB never resurrects sections a user later cleared.
    let salary_preexisting: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('budget_months') WHERE name = 'salary_cents'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let needs_migration = salary_preexisting > 0 || has_section == 0;
    let has_old_vocab: i64 = conn
        .query_row(
            "SELECT
                 (SELECT COUNT(*) FROM budget_items WHERE section IN ('income_extra', 'salary'))
               + (SELECT COUNT(*) FROM equivalences WHERE section IN ('income_extra', 'salary'))",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if needs_migration || has_old_vocab > 0 {
        let tx = begin_write_tx(&conn)?;
        // Vocabulary rename, recalculating ids derived from the section.
        let items: Vec<(String, String, String, String)> = {
            let mut stmt = tx
                .prepare("SELECT id, month, section, name FROM budget_items ORDER BY rowid ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
            out
        };
        for (id, month, section, name) in &items {
            let translated = translate_section(section);
            if translated != section {
                tx.execute(
                    "UPDATE budget_items SET id = ?1, section = ?2 WHERE id = ?3",
                    params![budget_item_id(month, translated, name), translated, id],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        let eqs: Vec<(String, String, String, String)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id, pattern, concept_name, section FROM equivalences ORDER BY rowid ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
            out
        };
        for (id, pattern, concept_name, section) in &eqs {
            let translated = translate_section(section);
            if translated != section {
                tx.execute(
                    "UPDATE equivalences SET id = ?1, section = ?2 WHERE id = ?3",
                    params![equivalence_id(pattern, translated, concept_name), translated, id],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        // Salary scalar becomes an ordinary «Sueldo» concept in Ingresos.
        if salary_preexisting > 0 {
            let months: Vec<(String, i64)> = {
                let mut stmt = tx
                    .prepare(
                        "SELECT month, salary_cents FROM budget_months \
                         WHERE salary_cents > 0 ORDER BY rowid ASC",
                    )
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| e.to_string())?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row.map_err(|e| e.to_string())?);
                }
                out
            };
            for (month, salary) in &months {
                let exists: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM budget_items WHERE month = ?1 AND section = 'ingresos' \
                         AND lower(trim(name)) = 'sueldo' LIMIT 1",
                        params![month],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|e| e.to_string())?;
                if exists.is_none() {
                    tx.execute(
                        "INSERT INTO budget_items (id, month, section, name, planned_cents) \
                         VALUES (?1, ?2, 'ingresos', 'Sueldo', ?3)",
                        params![budget_item_id(month, "ingresos", "Sueldo"), month, salary],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            tx.execute_batch(
                "CREATE TABLE budget_months_new(month TEXT PRIMARY KEY); \
                 INSERT INTO budget_months_new (month) SELECT month FROM budget_months; \
                 DROP TABLE budget_months; \
                 ALTER TABLE budget_months_new RENAME TO budget_months;",
            )
            .map_err(|e| e.to_string())?;
        }
        backfill_sections(&tx, None)?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    // Concept/category derivation (see above): only on the migrating open.
    if migrated_concept {
        let tx = begin_write_tx(&conn)?;
        backfill_budget_categories(&tx, None)?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    // Manual concept order: DBs predating `sort_order` get the column and a
    // backfill from insertion order (rowid), so the visible order is unchanged.
    let has_sort_order: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('budget_items') WHERE name = 'sort_order'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if has_sort_order == 0 {
        conn.execute(
            "ALTER TABLE budget_items ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| e.to_string())?;
        let tx = begin_write_tx(&conn)?;
        let rows: Vec<(String, String, String)> = {
            let mut stmt = tx
                .prepare("SELECT id, month, section FROM budget_items ORDER BY rowid ASC")
                .map_err(|e| e.to_string())?;
            let mapped = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(row.map_err(|e| e.to_string())?);
            }
            out
        };
        let mut counters: std::collections::HashMap<(String, String), i64> = std::collections::HashMap::new();
        for (id, month, section) in &rows {
            let next = counters.entry((month.clone(), section.clone())).or_insert(0);
            tx.execute(
                "UPDATE budget_items SET sort_order = ?1 WHERE id = ?2",
                params![*next, id],
            )
            .map_err(|e| e.to_string())?;
            *next += 1;
        }
        tx.commit().map_err(|e| e.to_string())?;
    }
    Ok(conn)
}

fn validate_date(s: &str) -> Result<(), String> {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(|c| c.is_ascii_digit()));
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !digits(0..4) || !digits(5..7) || !digits(8..10) {
        return Err(format!("invalid date (expected YYYY-MM-DD): {s}"));
    }
    let year: i64 = s[0..4].parse().map_err(|_| format!("invalid date: {s}"))?;
    if year == 0 {
        return Err(format!("invalid date: {s}"));
    }
    let month: u32 = s[5..7].parse().map_err(|_| format!("invalid date: {s}"))?;
    let day: u32 = s[8..10].parse().map_err(|_| format!("invalid date: {s}"))?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let dim = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(format!("invalid date: {s}")),
    };
    if day == 0 || day > dim {
        return Err(format!("invalid date: {s}"));
    }
    Ok(())
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase()
}

fn escape_field(s: &str) -> String {
    s.replace('\\', "\\\\").replace('|', "\\|")
}

/// FNV-1a 64 over `date|kind|amount_cents|category_norm|note_norm` (free-text
/// fields escaped so a literal `|` cannot forge a boundary); id = hash in hex.
fn fingerprint(date: &str, kind: &str, amount_cents: i64, category: &str, note: &str) -> String {
    fnv1a_hex(&format!(
        "{date}|{kind}|{amount_cents}|{}|{}",
        escape_field(&normalize(category)),
        escape_field(&normalize(note))
    ))
}

/// Pre-escape fingerprint (rows written before the escape fix). Probed on
/// insert so a re-added transaction with `\` or `|` in free text still
/// dedupes against its stored legacy row instead of duplicating.
fn legacy_fingerprint(date: &str, kind: &str, amount_cents: i64, category: &str, note: &str) -> String {
    fnv1a_hex(&format!(
        "{date}|{kind}|{amount_cents}|{}|{}",
        normalize(category),
        normalize(note)
    ))
}

fn existing_id(conn: &Connection, fingerprint: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT id FROM transactions WHERE fingerprint = ?1",
        params![fingerprint],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// Pre-open validation shared by the Tauri and MCP wrappers (see
/// `validate_new_tx`): non-empty after trim, with the caller's message.
pub fn validate_non_empty(v: &str, msg: &str) -> Result<(), String> {
    if v.trim().is_empty() {
        Err(msg.to_string())
    } else {
        Ok(())
    }
}

/// Category-name rules shared by wrappers and writes: just non-empty.
/// "Sueldo" is an ordinary category name now (no reserved categories).
pub fn validate_concept_name(name: &str) -> Result<(), String> {
    validate_non_empty(name, "category name must not be empty")
}

/// Validates a candidate transaction and returns its amount in cents.
/// Callers run this BEFORE opening the DB so invalid input never even
/// creates the database file.
/// The set effective date of a candidate transaction, if any (blank = none).
pub fn effective_date_of(tx: &NewTx) -> Option<String> {
    tx.effective_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Validates an optional transaction section against its kind and returns
/// it normalized (trimmed, lowercase). `None` stays `None` (unassigned);
/// an unknown section or a kind mismatch is an error with no write.
pub fn validate_tx_section(section: Option<&str>, kind: &str) -> Result<Option<String>, String> {
    let Some(raw) = section else {
        return Ok(None);
    };
    let section = normalize(raw);
    let coherent = match section.as_str() {
        "ingresos" => kind == "income",
        "needs" | "wants" | "savings" => kind == "expense",
        "non_countable" => kind == "income" || kind == "expense",
        _ => return Err(format!("invalid section: {raw}")),
    };
    if !coherent {
        return Err(format!("section '{section}' does not accept kind '{kind}'"));
    }
    Ok(Some(section))
}

/// The candidate's budget category, trimmed; blank/absent stays `None`
/// (no category, i.e. «Otros» within its section).
pub fn category_of(tx: &NewTx) -> Option<String> {
    tx.category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Category/section coherence, checkable before opening the DB: a budget
/// category only makes sense inside a countable budget section.
fn validate_tx_category(category: Option<&str>, section: Option<&str>) -> Result<(), String> {
    if category.is_some() {
        match section {
            Some("ingresos" | "needs" | "wants" | "savings") => {}
            _ => {
                return Err(
                    "category requires a section (ingresos|needs|wants|savings)".into(),
                )
            }
        }
    }
    Ok(())
}

/// Resolves a candidate's category against the plan: the category must
/// exist in `section` in the plan applying to the effective-date month
/// (fallback: real-date month; nearest prior stored month counts, like
/// `budget_view`). Returns the canonical stored name. Runs on an open DB;
/// errors write nothing.
fn resolve_budget_category(
    conn: &Connection,
    category: Option<String>,
    section: Option<&str>,
    effective_date: Option<&str>,
    date: &str,
) -> Result<Option<String>, String> {
    let Some(category) = category else {
        return Ok(None);
    };
    let section = section.ok_or("category requires a section (ingresos|needs|wants|savings)")?;
    validate_tx_category(Some(&category), Some(section))?;
    let eff = effective_date
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(date);
    let month = &eff[..7.min(eff.len())];
    let Some(src) = plan_source_month(conn, month)? else {
        return Err(format!(
            "category '{category}' does not exist in section '{section}' for {month}"
        ));
    };
    let names: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT name FROM budget_items WHERE month = ?1 AND section = ?2")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![src, section], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        out
    };
    match names.iter().find(|n| normalize(n) == normalize(&category)) {
        Some(name) => Ok(Some(name.clone())),
        None => Err(format!(
            "category '{category}' does not exist in section '{section}' for {month}: create it in Presupuesto first"
        )),
    }
}

pub fn validate_new_tx(tx: &NewTx) -> Result<i64, String> {
    validate_date(&tx.date)?;
    if let Some(eff) = effective_date_of(tx) {
        validate_date(&eff).map_err(|_| format!("invalid effective_date (expected YYYY-MM-DD): {eff}"))?;
    }
    if tx.kind != "income" && tx.kind != "expense" {
        return Err(format!("invalid kind (expected income|expense): {}", tx.kind));
    }
    let section = validate_tx_section(tx.section.as_deref(), &tx.kind)?;
    validate_tx_category(category_of(tx).as_deref(), section.as_deref())?;
    if tx.concept.trim().is_empty() {
        return Err("concept must not be empty".into());
    }
    parse_amount_to_cents(&tx.amount)
}

pub fn add_transaction(conn: &Connection, tx: &NewTx, source: &str) -> Result<AddOutcome, String> {
    let amount_cents = validate_new_tx(tx)?;
    let section = validate_tx_section(tx.section.as_deref(), &tx.kind)?;
    let category = resolve_budget_category(
        conn,
        category_of(tx),
        section.as_deref(),
        effective_date_of(tx).as_deref(),
        &tx.date,
    )?;
    let id = fingerprint(&tx.date, &tx.kind, amount_cents, &tx.concept, &tx.note);
    if let Some(existing) = existing_id(conn, &id)? {
        return Ok(AddOutcome::Duplicate(existing));
    }
    let legacy = legacy_fingerprint(&tx.date, &tx.kind, amount_cents, &tx.concept, &tx.note);
    if legacy != id {
        if let Some(existing) = existing_id(conn, &legacy)? {
            return Ok(AddOutcome::Duplicate(existing));
        }
    }
    match conn.execute(
        "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, concept, category, note, source, created_at, effective_date, section) \
         VALUES (?1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%fZ','now'), ?9, ?10)",
        params![id, tx.date, tx.kind, amount_cents, tx.concept, category, tx.note, source, effective_date_of(tx), section],
    ) {
        Ok(_) => Ok(AddOutcome::Inserted(id)),
        // Lost a race against the same fingerprint: report the stored row.
        Err(e) => match existing_id(conn, &id)? {
            Some(existing) => Ok(AddOutcome::Duplicate(existing)),
            None => Err(e.to_string()),
        },
    }
}

/// Replaces the transaction `id` with `tx` (validated first). The id is the
/// fingerprint, so it changes with the content; `created_at` and `source`
/// are preserved. Fails with no write when the new fingerprint collides
/// with a different existing row (current or legacy fingerprint).
pub fn update_transaction(conn: &Connection, id: &str, tx: &NewTx) -> Result<Tx, String> {
    let amount_cents = validate_new_tx(tx)?;
    let section = validate_tx_section(tx.section.as_deref(), &tx.kind)?;
    if id.trim().is_empty() {
        return Err("transaction id must not be empty".into());
    }
    let category = resolve_budget_category(
        conn,
        category_of(tx),
        section.as_deref(),
        effective_date_of(tx).as_deref(),
        &tx.date,
    )?;
    let new_id = fingerprint(&tx.date, &tx.kind, amount_cents, &tx.concept, &tx.note);
    let write = begin_write_tx(conn)?;
    let source: String = write
        .query_row("SELECT source FROM transactions WHERE id = ?1", params![id], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("transaction not found: {id}"))?;
    if new_id != id {
        if let Some(existing) = existing_id(&write, &new_id)? {
            if existing != id {
                return Err("the updated transaction would duplicate an existing one".into());
            }
        }
        let legacy = legacy_fingerprint(&tx.date, &tx.kind, amount_cents, &tx.concept, &tx.note);
        if legacy != new_id {
            if let Some(existing) = existing_id(&write, &legacy)? {
                if existing != id {
                    return Err("the updated transaction would duplicate an existing one".into());
                }
            }
        }
    }
    write
        .execute(
            "UPDATE transactions SET id = ?1, fingerprint = ?1, date = ?2, type = ?3, \
             amount_cents = ?4, concept = ?5, category = ?6, note = ?7, effective_date = ?8, section = ?9 WHERE id = ?10",
            params![new_id, tx.date, tx.kind, amount_cents, tx.concept, category, tx.note, effective_date_of(tx), section.clone(), id],
        )
        .map_err(|e| e.to_string())?;
    write.commit().map_err(|e| e.to_string())?;
    Ok(Tx {
        id: new_id,
        date: tx.date.clone(),
        kind: tx.kind.clone(),
        amount_cents,
        concept: tx.concept.clone(),
        category,
        note: tx.note.clone(),
        source,
        effective_date: effective_date_of(tx),
        section,
    })
}

/// Deletes the transaction `id` and returns it (with `created_at`) so the
/// caller can restore it exactly via `restore_transaction`.
pub fn delete_transaction(conn: &Connection, id: &str) -> Result<DeletedTx, String> {
    if id.trim().is_empty() {
        return Err("transaction id must not be empty".into());
    }
    let write = begin_write_tx(conn)?;
    let row: Option<(String, String, String, i64, String, Option<String>, String, String, String, Option<String>, Option<String>)> = write
        .query_row(
            "SELECT id, date, type, amount_cents, concept, category, note, source, created_at, effective_date, section \
             FROM transactions WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (tid, date, kind, amount_cents, concept, category, note, source, created_at, effective_date, section) =
        row.ok_or_else(|| format!("transaction not found: {id}"))?;
    write
        .execute("DELETE FROM transactions WHERE id = ?1", params![tid])
        .map_err(|e| e.to_string())?;
    write.commit().map_err(|e| e.to_string())?;
    Ok(DeletedTx {
        tx: Tx { id: tid, date, kind, amount_cents, concept, category, note, source, effective_date, section },
        created_at,
    })
}

/// Every check `restore_transaction` applies, runnable BEFORE opening the
/// DB (wrappers) and by the write itself. The id IS the fingerprint: a
/// forged payload whose id does not match its recomputed fingerprint is
/// rejected before anything is written.
pub fn validate_deleted_tx(deleted: &DeletedTx) -> Result<(), String> {
    let tx = &deleted.tx;
    validate_non_empty(&tx.id, "transaction id must not be empty")?;
    validate_non_empty(&deleted.created_at, "created_at must not be empty")?;
    validate_date(&tx.date)?;
    if let Some(eff) = tx.effective_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        validate_date(eff)?;
    }
    if tx.kind != "income" && tx.kind != "expense" {
        return Err(format!("invalid kind (expected income|expense): {}", tx.kind));
    }
    let section = validate_tx_section(tx.section.as_deref(), &tx.kind)?;
    validate_non_empty(&tx.concept, "concept must not be empty")?;
    // No plan-existence check on restore: it must reproduce the deleted row
    // exactly, even if its category has since left the plan.
    validate_tx_category(
        tx.category.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        section.as_deref(),
    )?;
    if tx.amount_cents <= 0 {
        return Err("amount_cents must be positive".into());
    }
    validate_non_empty(&tx.source, "source must not be empty")?;
    if fingerprint(&tx.date, &tx.kind, tx.amount_cents, &tx.concept, &tx.note) != tx.id {
        return Err("transaction id does not match its fingerprint".into());
    }
    Ok(())
}

/// Re-inserts a previously deleted transaction with its original id,
/// fingerprint, `created_at` and `source`. Fails when that transaction
/// already exists (already restored, or a colliding row is present).
pub fn restore_transaction(conn: &Connection, deleted: &DeletedTx) -> Result<(), String> {
    validate_deleted_tx(deleted)?;
    let tx = &deleted.tx;
    let section = validate_tx_section(tx.section.as_deref(), &tx.kind)?;
    let recomputed = tx.id.clone();
    let write = begin_write_tx(conn)?;
    if existing_id(&write, &recomputed)?.is_some() {
        return Err("transaction already exists (already restored?)".into());
    }
    write
        .execute(
            "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, concept, category, note, source, created_at, effective_date, section) \
             VALUES (?1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![tx.id, tx.date, tx.kind, tx.amount_cents, tx.concept,
                tx.category.as_deref().map(str::trim).filter(|s| !s.is_empty()), tx.note, tx.source, deleted.created_at,
                tx.effective_date.as_deref().map(str::trim).filter(|s| !s.is_empty()), section],
        )
        .map_err(|e| e.to_string())?;
    write.commit().map_err(|e| e.to_string())
}

pub fn list_transactions(conn: &Connection, limit: i64) -> Result<Vec<Tx>, String> {
    let limit = limit.clamp(0, 1000);
    let mut stmt = conn
        .prepare(
            "SELECT id, date, type, amount_cents, concept, category, note, source, effective_date, section FROM transactions \
             ORDER BY date DESC, created_at DESC, rowid DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit], |r| {
            Ok(Tx {
                id: r.get(0)?,
                date: r.get(1)?,
                kind: r.get(2)?,
                amount_cents: r.get(3)?,
                concept: r.get(4)?,
                category: r.get(5)?,
                note: r.get(6)?,
                source: r.get(7)?,
                effective_date: r.get(8)?,
                section: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Distinct `YYYY-MM` months present in transactions, newest first
/// (independent of any list page size; feeds the Movimientos month filter).
/// With `use_effective`, the month of `effective_date` (fallback `date`).
pub fn list_transaction_months(conn: &Connection, use_effective: bool) -> Result<Vec<String>, String> {
    let month_expr = if use_effective {
        "substr(COALESCE(effective_date, date), 1, 7)"
    } else {
        "substr(date, 1, 7)"
    };
    let mut stmt = conn
        .prepare(&format!(
            "SELECT DISTINCT {month_expr} FROM transactions ORDER BY {month_expr} DESC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn summary(conn: &Connection) -> Result<Summary, String> {
    conn.query_row(
        "SELECT \
             COALESCE(SUM(CASE WHEN type='income' THEN amount_cents ELSE 0 END), 0), \
             COALESCE(SUM(CASE WHEN type='expense' THEN amount_cents ELSE 0 END), 0), \
             COUNT(*) \
         FROM transactions \
         WHERE COALESCE(section, '') <> 'non_countable'",
        [],
        |r| {
            Ok(Summary {
                income_cents: r.get(0)?,
                expense_cents: r.get(1)?,
                count: r.get(2)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

/// One transaction contributing to an item's `real_cents` (matching rule:
/// stored budget category == item name, section-coherent kind).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BudgetMovementView {
    pub id: String,
    pub date: String,
    pub kind: String,
    /// Bank-statement text.
    pub concept: String,
    /// Budget category if set (None inside the synthetic «Otros» row).
    pub category: Option<String>,
    pub note: String,
    pub amount_cents: i64,
    pub effective_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BudgetItemView {
    pub section: String,
    pub name: String,
    pub planned_cents: i64,
    pub real_cents: i64,
    pub movements: Vec<BudgetMovementView>,
    /// True only for the synthetic «Otros» row (no plan row behind it):
    /// the UI must not offer plan editing or deletion for it.
    #[serde(default)]
    pub synthetic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BucketView {
    pub section: String,
    pub target_pct: i64,
    pub target_cents: i64,
    pub planned_cents: i64,
    pub real_cents: i64,
    pub consumed_pct: i64,
    pub remaining_cents: i64,
}

/// One pass-through movement of the month (reserved category), with its
/// kind so the UI can sign it: it carries no budget weight.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NonCountableMovementView {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub concept: String,
    pub category: Option<String>,
    pub note: String,
    pub amount_cents: i64,
    pub effective_date: Option<String>,
}

/// Monthly balance of the reserved category: `difference_cents` is
/// income − expense for that month only (0 = balanced, no warning).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Default)]
pub struct NonCountableView {
    pub income_cents: i64,
    pub expense_cents: i64,
    pub difference_cents: i64,
    pub movements: Vec<NonCountableMovementView>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BudgetView {
    pub month: String,
    pub planned_income_cents: i64,
    pub items: Vec<BudgetItemView>,
    pub buckets: Vec<BucketView>,
    /// Movements of the month with no section (flat list, coherent or not
    /// they carry their own `kind` for signing in the UI).
    pub unassigned: Vec<BudgetMovementView>,
    pub non_countable: NonCountableView,
}

/// Reusable pre-validation (e.g. before opening the DB): YYYY-MM, month 01-12.
pub fn validate_budget_month(month: &str) -> Result<(), String> {
    let b = month.as_bytes();
    let digits = |r: std::ops::Range<usize>| {
        b.get(r).is_some_and(|d| d.iter().all(|c| c.is_ascii_digit()))
    };
    if b.len() != 7 || b[4] != b'-' || !digits(0..4) || !digits(5..7) {
        return Err(format!("invalid month (expected YYYY-MM): {month}"));
    }
    let year: i64 = month[0..4].parse().map_err(|_| format!("invalid month: {month}"))?;
    let mon: u32 = month[5..7].parse().map_err(|_| format!("invalid month: {month}"))?;
    if year == 0 || !(1..=12).contains(&mon) {
        return Err(format!("invalid month: {month}"));
    }
    Ok(())
}

pub fn current_month(conn: &Connection) -> Result<String, String> {
    conn.query_row("SELECT strftime('%Y-%m','now')", [], |r| r.get(0))
        .map_err(|e| e.to_string())
}

/// Global 50/30/20-style targets (percent of planned income per section).
/// Stored as a single row; no row yet means the defaults.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BucketTargets {
    pub needs_pct: i64,
    pub wants_pct: i64,
    pub savings_pct: i64,
}

impl Default for BucketTargets {
    fn default() -> Self {
        BucketTargets { needs_pct: 50, wants_pct: 30, savings_pct: 20 }
    }
}

/// Each pct 0..=100 and the three must sum to exactly 100.
pub fn validate_bucket_targets(t: &BucketTargets) -> Result<(), String> {
    for (name, v) in [
        ("needs_pct", t.needs_pct),
        ("wants_pct", t.wants_pct),
        ("savings_pct", t.savings_pct),
    ] {
        if !(0..=100).contains(&v) {
            return Err(format!("invalid {name}: {v} (must be between 0 and 100)"));
        }
    }
    let sum = t.needs_pct + t.wants_pct + t.savings_pct;
    if sum != 100 {
        return Err(format!("budget target percentages must sum to 100, got {sum}"));
    }
    Ok(())
}

pub fn bucket_targets(conn: &Connection) -> Result<BucketTargets, String> {
    let row = conn
        .query_row(
            "SELECT needs_pct, wants_pct, savings_pct FROM budget_targets WHERE id = 1",
            [],
            |r| {
                Ok(BucketTargets {
                    needs_pct: r.get(0)?,
                    wants_pct: r.get(1)?,
                    savings_pct: r.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match row {
        Some(t) => {
            validate_bucket_targets(&t)?;
            Ok(t)
        }
        None => Ok(BucketTargets::default()),
    }
}

pub fn set_bucket_targets(conn: &Connection, t: &BucketTargets) -> Result<(), String> {
    validate_bucket_targets(t)?;
    conn.execute(
        "INSERT INTO budget_targets(id, needs_pct, wants_pct, savings_pct) VALUES(1, ?1, ?2, ?3) \
         ON CONFLICT(id) DO UPDATE SET needs_pct = excluded.needs_pct, \
         wants_pct = excluded.wants_pct, savings_pct = excluded.savings_pct",
        params![t.needs_pct, t.wants_pct, t.savings_pct],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Pure read: resolves the effective plan for `month` in memory (copying the
/// nearest stored month < `month` when the month itself has no row) and never
/// writes. Real totals match by normalized category + section-coherent kind.
pub fn budget_view(conn: &Connection, month: &str) -> Result<BudgetView, String> {
    budget_view_dated(conn, month, false)
}

/// Same view, but the month a transaction counts in comes from its
/// effective date (fallback: real date) when `use_effective` is set —
/// the desktop app's «Por fecha efectiva» toggle. MCP always uses the
/// real-date `budget_view`.
pub fn budget_view_dated(
    conn: &Connection,
    month: &str,
    use_effective: bool,
) -> Result<BudgetView, String> {
    validate_budget_month(month)?;

    // Effective plan month: the month itself, else nearest stored month before it.
    let plan_month: Option<String> = conn
        .query_row(
            "SELECT month FROM budget_months WHERE month <= ?1 ORDER BY month DESC LIMIT 1",
            params![month],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let mut items: Vec<BudgetItemView> = Vec::new();
    if let Some(plan_month) = &plan_month {
        let mut stmt = conn
            .prepare(
                "SELECT section, name, planned_cents FROM budget_items \
                 WHERE month = ?1 ORDER BY sort_order ASC, rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![plan_month], |r| {
                Ok(BudgetItemView {
                    section: r.get(0)?,
                    name: r.get(1)?,
                    planned_cents: r.get(2)?,
                    real_cents: 0,
                    movements: Vec::new(),
                    synthetic: false,
                })
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            items.push(row.map_err(|e| e.to_string())?);
        }
    }

    let planned_income_cents: i64 = items
        .iter()
        .filter(|i| i.section == "ingresos")
        .fold(0i64, |acc, i| acc.saturating_add(i.planned_cents));

    let mut unassigned: Vec<BudgetMovementView> = Vec::new();
    let mut non_countable = NonCountableView::default();
    let month_expr = if use_effective {
        "substr(COALESCE(effective_date, date), 1, 7)"
    } else {
        "substr(date, 1, 7)"
    };
    let mut stmt = conn
        .prepare(&format!(
            "SELECT id, type, amount_cents, concept, category, date, note, effective_date, section FROM transactions \
             WHERE {month_expr} = ?1 ORDER BY date ASC, created_at ASC, rowid ASC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![month], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?.unwrap_or_default(),
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, kind, amount_cents, concept, category, date, note, effective_date, section) =
            row.map_err(|e| e.to_string())?;
        let norm = category.as_deref().map(normalize);
        if section.as_deref() == Some("non_countable") {
            if kind == "income" {
                non_countable.income_cents = non_countable.income_cents.saturating_add(amount_cents);
            } else {
                non_countable.expense_cents = non_countable.expense_cents.saturating_add(amount_cents);
            }
            non_countable.movements.push(NonCountableMovementView {
                id,
                date,
                kind,
                concept,
                category,
                note,
                amount_cents,
                effective_date,
            });
            continue;
        }
        // No section, or a section incoherent with the kind (only legacy
        // rows can carry the latter): flat unassigned list.
        let target_section = section.filter(|s| section_kind(s) == Some(kind.as_str()));
        let Some(section) = target_section else {
            unassigned.push(BudgetMovementView {
                id,
                date,
                kind,
                concept,
                category,
                note,
                amount_cents,
                effective_date,
            });
            continue;
        };
        let movement = BudgetMovementView {
            id,
            date,
            kind,
            concept,
            category,
            note,
            amount_cents,
            effective_date,
        };
        // Own category first; otherwise this section's «Otros» (a real
        // category literally named «Otros», or a synthetic zero-plan item).
        let idx = items
            .iter()
            .position(|i| {
                i.section == section
                    && norm.as_deref() == Some(normalize(&i.name).as_str())
            })
            .or_else(|| {
                items
                    .iter()
                    .position(|i| i.section == section && normalize(&i.name) == "otros")
            })
            .unwrap_or_else(|| {
                items.push(BudgetItemView {
                    section: section.clone(),
                    name: "Otros".into(),
                    planned_cents: 0,
                    real_cents: 0,
                    movements: Vec::new(),
                    synthetic: true,
                });
                items.len() - 1
            });
        let item = &mut items[idx];
        item.real_cents = item.real_cents.saturating_add(amount_cents);
        item.movements.push(movement);
    }

    let targets = bucket_targets(conn)?;
    let buckets = [
        ("needs", targets.needs_pct),
        ("wants", targets.wants_pct),
        ("savings", targets.savings_pct),
    ]
    .iter()
    .map(|(section, pct)| {
            let target_cents = (planned_income_cents as i128 * *pct as i128 / 100) as i64;
            let planned_cents: i64 = items
                .iter()
                .filter(|i| i.section == *section)
                .fold(0i64, |acc, i| acc.saturating_add(i.planned_cents));
            let real_cents: i64 = items
                .iter()
                .filter(|i| i.section == *section)
                .fold(0i64, |acc, i| acc.saturating_add(i.real_cents));
            let consumed_pct: i64 = if target_cents == 0 {
                0
            } else {
                i64::try_from(real_cents as i128 * 100 / target_cents as i128)
                    .unwrap_or(i64::MAX)
            };
            BucketView {
                section: section.to_string(),
                target_pct: *pct,
                target_cents,
                planned_cents,
                real_cents,
                consumed_pct,
                remaining_cents: target_cents.saturating_sub(real_cents),
            }
        })
        .collect();

    non_countable.difference_cents = non_countable
        .income_cents
        .saturating_sub(non_countable.expense_cents);
    Ok(BudgetView {
        month: month.to_string(),
        planned_income_cents,
        items,
        buckets,
        unassigned,
        non_countable,
    })
}

fn fnv1a_hex(payload: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in payload.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn budget_item_id(month: &str, section: &str, name: &str) -> String {
    fnv1a_hex(&format!("{month}|{section}|{}", normalize(name)))
}

fn equivalence_id(pattern: &str, section: &str, concept_name: &str) -> String {
    fnv1a_hex(&format!(
        "{}|{section}|{}",
        normalize(pattern),
        normalize(concept_name)
    ))
}

/// Reusable pre-validation (e.g. before opening the DB): the 4 budget sections.
pub fn validate_budget_section(section: &str) -> Result<(), String> {
    match section {
        "ingresos" | "needs" | "wants" | "savings" => Ok(()),
        _ => Err(format!("invalid section: {section}")),
    }
}

/// Equivalence sections are exactly the 4 budget sections.
pub fn validate_equivalence_section(section: &str) -> Result<(), String> {
    validate_budget_section(section)
}

fn section_kind(section: &str) -> Option<&'static str> {
    match section {
        "ingresos" => Some("income"),
        "needs" | "wants" | "savings" => Some("expense"),
        _ => None,
    }
}

/// Month whose plan applies to `month`: itself when stored, else nearest prior.
fn plan_source_month(conn: &Connection, month: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT month FROM budget_months WHERE month <= ?1 ORDER BY month DESC LIMIT 1",
        params![month],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn effective_plan_items(conn: &Connection, month: &str) -> Result<Vec<(String, String)>, String> {
    let Some(source) = plan_source_month(conn, month)? else {
        return Ok(Vec::new());
    };
    let mut stmt = conn
        .prepare("SELECT section, name FROM budget_items WHERE month = ?1 ORDER BY sort_order ASC, rowid ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![source], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Rejects a concept name already owned by another section in the effective
/// plan of `month` (checked before any write, so a failure persists nothing).
fn check_concept_free(
    conn: &Connection,
    month: &str,
    section: &str,
    name: &str,
) -> Result<(), String> {
    let norm = normalize(name);
    for (other_section, other_name) in effective_plan_items(conn, month)? {
        if other_section != section && normalize(&other_name) == norm {
            return Err(format!(
                "concept '{name}' already exists in section '{other_section}' for {month}"
            ));
        }
    }
    Ok(())
}

/// Persists `month` if absent, copying items from the nearest
/// stored prior month (or an empty plan). Mutations call this before writing;
/// reads never do. The caller must already hold the write transaction: this
/// helper never begins one itself (rusqlite cannot nest transactions).
fn ensure_month_conn(conn: &Connection, month: &str) -> Result<(), String> {
    validate_budget_month(month)?;
    if plan_source_month(conn, month)?.as_deref() == Some(month) {
        return Ok(());
    }
    let prior: Option<String> = conn
        .query_row(
            "SELECT month FROM budget_months WHERE month < ?1 \
             ORDER BY month DESC LIMIT 1",
            params![month],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let prior_items: Vec<(String, String, i64, i64)> = match &prior {
        Some(src) => {
            let mut stmt = conn
                .prepare(
                    "SELECT section, name, planned_cents, sort_order FROM budget_items \
                     WHERE month = ?1 ORDER BY sort_order ASC, rowid ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![src], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| e.to_string())?;
            let mut items = Vec::new();
            for row in rows {
                items.push(row.map_err(|e| e.to_string())?);
            }
            items
        }
        None => Vec::new(),
    };
    conn.execute(
        "INSERT INTO budget_months (month) VALUES (?1)",
        params![month],
    )
    .map_err(|e| e.to_string())?;
    for (section, name, planned, sort_order) in prior_items {
        conn.execute(
            "INSERT INTO budget_items (id, month, section, name, sort_order, planned_cents) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![budget_item_id(month, &section, &name), month, section, name, sort_order, planned],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Reusable pre-validation (e.g. before opening the DB): same amount rules as
/// the writes themselves; `allow_zero` also accepts exact zero ("0", "0,00").
pub fn validate_budget_amount(amount: &str, allow_zero: bool) -> Result<(), String> {
    if allow_zero {
        parse_planned_cents(amount).map(|_| ())
    } else {
        parse_amount_to_cents(amount).map(|_| ())
    }
}

fn parse_planned_cents(s: &str) -> Result<i64, String> {
    match parse_amount_to_cents(s) {
        Ok(v) => Ok(v),
        Err(e) => {
            // Exact zero text ("0", "0,00") is a valid planned amount;
            // every other parse rule is unchanged.
            let t = s.trim().replace(',', ".");
            let mut parts = t.split('.');
            let int_part = parts.next().unwrap_or("");
            let frac_part = parts.next();
            let zero_frac = match frac_part {
                None => true,
                Some(f) => !f.is_empty() && f.len() <= 2 && f.bytes().all(|b| b == b'0'),
            };
            if parts.next().is_none()
                && !int_part.is_empty()
                && int_part.bytes().all(|b| b == b'0')
                && zero_frac
            {
                Ok(0)
            } else {
                Err(e)
            }
        }
    }
}

/// BEGIN IMMEDIATE on a `&Connection`: serializes probe+write against other
/// writers up front. Dropping the transaction without commit rolls back, so
/// every `?` failure below leaves the DB untouched.
fn begin_write_tx(conn: &Connection) -> Result<Transaction<'_>, String> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate).map_err(|e| e.to_string())
}

pub fn upsert_budget_item(
    conn: &Connection,
    month: &str,
    section: &str,
    name: &str,
    amount_text: &str,
) -> Result<(), String> {
    validate_budget_month(month)?;
    validate_budget_section(section)?;
    validate_concept_name(name)?;
    // Planned amounts accept exact zero ("I don't know it yet"); every
    // other parse rule matches movements.
    let cents = parse_planned_cents(amount_text)?;
    let tx = begin_write_tx(conn)?;
    check_concept_free(&tx, month, section, name)?;
    ensure_month_conn(&tx, month)?;
    // New concepts append at the end of their (month, section); updating an
    // existing one keeps its manual position (ON CONFLICT never touches it).
    let next = next_sort_order(&tx, month, section)?;
    tx.execute(
        "INSERT INTO budget_items (id, month, section, name, sort_order, planned_cents) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, planned_cents = excluded.planned_cents",
        params![budget_item_id(month, section, name), month, section, name, next, cents],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

/// Next free manual-order slot for a (month, section) group: merged/legacy
/// rows may share values, so this is always MAX+1 (ties fall back to rowid).
fn next_sort_order(conn: &Connection, month: &str, section: &str) -> Result<i64, String> {
    conn.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM budget_items \
         WHERE month = ?1 AND section = ?2",
        params![month, section],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

/// Persists the manual order of one section's concepts for a month. `names`
/// must be exactly the stored concepts (compared normalized); any mismatch
/// errors before writing anything.
pub fn reorder_budget_items(
    conn: &Connection,
    month: &str,
    section: &str,
    names: &[String],
) -> Result<(), String> {
    validate_budget_month(month)?;
    validate_budget_section(section)?;
    let tx = begin_write_tx(conn)?;
    ensure_month_conn(&tx, month)?;
    let stored: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, name FROM budget_items WHERE month = ?1 AND section = ?2")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![month, section], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        out
    };
    // Key by stored id: legacy rows may carry ids not derived from the name.
    let stored_by_norm: std::collections::HashMap<String, String> = stored
        .iter()
        .map(|(id, n)| (normalize(n), id.clone()))
        .collect();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut ordered_ids: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let norm = normalize(name);
        let Some(stored_id) = stored_by_norm.get(&norm) else {
            return Err(format!("unknown budget concept for {month}/{section}: {name}"));
        };
        if !seen.insert(norm) {
            return Err(format!("duplicate budget concept in order: {name}"));
        }
        ordered_ids.push(stored_id.clone());
    }
    if ordered_ids.len() != stored.len() {
        return Err(format!(
            "order for {month}/{section} must list all {} concepts (got {})",
            stored.len(),
            names.len()
        ));
    }
    for (idx, id) in ordered_ids.iter().enumerate() {
        tx.execute(
            "UPDATE budget_items SET sort_order = ?1 WHERE id = ?2",
            params![idx as i64, id],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

pub fn delete_budget_item(
    conn: &Connection,
    month: &str,
    section: &str,
    name: &str,
) -> Result<(), String> {
    validate_budget_month(month)?;
    validate_budget_section(section)?;
    if name.trim().is_empty() {
        return Err("concept name must not be empty".into());
    }
    let tx = begin_write_tx(conn)?;
    ensure_month_conn(&tx, month)?;
    let mut stmt = tx
        .prepare("SELECT id, name FROM budget_items WHERE month = ?1 AND section = ?2")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![month, section], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut victim = None;
    for row in rows {
        let (id, item_name) = row.map_err(|e| e.to_string())?;
        if normalize(&item_name) == normalize(name) {
            victim = Some(id);
            break;
        }
    }
    drop(stmt);
    if let Some(id) = victim {
        tx.execute("DELETE FROM budget_items WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Renames a category in one section everywhere it lives: every month's
/// `budget_items` row (keeping planned amount and manual order), every
/// transaction carrying it, and every equivalence pointing at it. Matching
/// is normalized; a new name already taken anywhere errors before writing.
pub fn rename_budget_item(
    conn: &Connection,
    section: &str,
    old_name: &str,
    new_name: &str,
) -> Result<(), String> {
    validate_budget_section(section)?;
    validate_concept_name(old_name)?;
    validate_concept_name(new_name)?;
    let new_name = new_name.trim();
    let old_norm = normalize(old_name);
    let new_norm = normalize(new_name);
    let tx = begin_write_tx(conn)?;

    let items: Vec<(String, String, String, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, month, section, name FROM budget_items")
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        out
    };
    let targets: Vec<&(String, String, String, String)> = items
        .iter()
        .filter(|(_, _, s, n)| s == section && normalize(n) == old_norm)
        .collect();
    if targets.is_empty() {
        return Err(format!(
            "category '{old_name}' does not exist in section '{section}'"
        ));
    }
    if items
        .iter()
        .any(|(_, _, s, n)| normalize(n) == new_norm && !(*s == section && normalize(n) == old_norm))
    {
        return Err(format!("category '{new_name}' already exists"));
    }

    let equivalences = list_equivalences(&tx)?;
    let eq_targets: Vec<&Equivalence> = equivalences
        .iter()
        .filter(|eq| eq.section == section && normalize(&eq.category) == old_norm)
        .collect();
    for eq in &eq_targets {
        let new_id = equivalence_id(&eq.pattern, section, new_name);
        if equivalences.iter().any(|other| other.id == new_id && other.id != eq.id) {
            return Err(format!(
                "an equivalence for '{}' already points to '{new_name}' in section '{section}'",
                eq.pattern
            ));
        }
    }

    for (id, month, _, _) in &targets {
        tx.execute(
            "UPDATE budget_items SET id = ?1, name = ?2 WHERE id = ?3",
            params![budget_item_id(month, section, new_name), new_name, id],
        )
        .map_err(|e| e.to_string())?;
    }
    let tx_ids: Vec<String> = {
        let mut stmt = tx
            .prepare(
                "SELECT id, category FROM transactions \
                 WHERE section = ?1 AND category IS NOT NULL",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![section], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let (id, category) = row.map_err(|e| e.to_string())?;
            if normalize(&category) == old_norm {
                out.push(id);
            }
        }
        out
    };
    for id in &tx_ids {
        tx.execute(
            "UPDATE transactions SET category = ?1 WHERE id = ?2",
            params![new_name, id],
        )
        .map_err(|e| e.to_string())?;
    }
    for eq in &eq_targets {
        tx.execute(
            "UPDATE equivalences SET id = ?1, concept_name = ?2 WHERE id = ?3",
            params![equivalence_id(&eq.pattern, section, new_name), new_name, eq.id],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Result of `apply_actuals_to_plan`: `updated_items` counts only items
/// whose planned amount actually changed (planned != real).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ApplySummary {
    pub updated_items: usize,
    pub unassigned_count: usize,
}

pub fn apply_actuals_to_plan(conn: &Connection, month: &str) -> Result<ApplySummary, String> {
    apply_actuals_to_plan_dated(conn, month, false)
}

/// `apply_actuals_to_plan` over the dated budget view (see
/// `budget_view_dated`): the desktop app passes its effective-date toggle.
pub fn apply_actuals_to_plan_dated(
    conn: &Connection,
    month: &str,
    use_effective: bool,
) -> Result<ApplySummary, String> {
    validate_budget_month(month)?;
    let tx = begin_write_tx(conn)?;
    ensure_month_conn(&tx, month)?;
    let view = budget_view_dated(&tx, month, use_effective)?;
    let mut updated_items = 0usize;
    for item in &view.items {
        if item.real_cents > 0 && item.real_cents != item.planned_cents {
            // Synthetic «Otros» rows have no budget_items row: the UPDATE
            // affects 0 rows and simply does not count.
            let changed = tx
                .execute(
                    "UPDATE budget_items SET planned_cents = ?1 \
                     WHERE month = ?2 AND section = ?3 AND name = ?4",
                    params![item.real_cents, month, item.section, item.name],
                )
                .map_err(|e| e.to_string())?;
            if changed > 0 {
                updated_items += 1;
            }
        }
    }
    let summary = ApplySummary {
        updated_items,
        unassigned_count: view.unassigned.len(),
    };
    tx.commit().map_err(|e| e.to_string())?;
    Ok(summary)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Equivalence {
    pub id: String,
    pub pattern: String,
    /// Destination budget category name (DB column still `concept_name`).
    pub category: String,
    pub section: String,
}

pub fn list_equivalences(conn: &Connection) -> Result<Vec<Equivalence>, String> {
    let mut stmt = conn
        .prepare("SELECT id, pattern, concept_name, section FROM equivalences ORDER BY rowid ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Equivalence {
                id: r.get(0)?,
                pattern: r.get(1)?,
                category: r.get(2)?,
                section: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

fn save_equivalence(
    conn: &Connection,
    pattern: &str,
    category: &str,
    section: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO equivalences (id, pattern, concept_name, section) \
         VALUES (?1, ?2, ?3, ?4) ON CONFLICT(id) DO NOTHING",
        params![equivalence_id(pattern, section, category), pattern, category, section],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn upsert_equivalence(
    conn: &Connection,
    pattern: &str,
    category: &str,
    section: &str,
) -> Result<(), String> {
    validate_equivalence_section(section)?;
    if pattern.trim().is_empty() {
        return Err("equivalence pattern must not be empty".into());
    }
    validate_concept_name(category)?;
    save_equivalence(conn, pattern, category, section)
}

pub fn delete_equivalence(conn: &Connection, pattern: &str, section: &str) -> Result<(), String> {
    validate_equivalence_section(section)?;
    if pattern.trim().is_empty() {
        return Err("equivalence pattern must not be empty".into());
    }
    let tx = begin_write_tx(conn)?;
    for eq in list_equivalences(&tx)? {
        if eq.section == section && normalize(&eq.pattern) == normalize(pattern) {
            tx.execute("DELETE FROM equivalences WHERE id = ?1", params![eq.id])
                .map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioItem {
    pub id: i64,
    pub section: String,
    pub entity: String,
    pub concept: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioView {
    pub total_cents: i64,
    pub savings_cents: i64,
    pub investments_cents: i64,
    pub items: Vec<PortfolioItem>,
}

/// Reusable pre-validation (e.g. before opening the DB): the 2 portfolio
/// sections, non-empty entity/concept after trim, positive amount.
pub fn validate_portfolio_item(
    section: &str,
    entity: &str,
    concept: &str,
    amount_cents: i64,
) -> Result<(), String> {
    match section {
        "savings" | "investments" => {}
        _ => {
            return Err(format!(
                "invalid portfolio section (expected savings|investments): {section}"
            ))
        }
    }
    if entity.trim().is_empty() {
        return Err("entity must not be empty".into());
    }
    if concept.trim().is_empty() {
        return Err("concept must not be empty".into());
    }
    if amount_cents <= 0 {
        return Err("amount_cents must be positive".into());
    }
    Ok(())
}

pub fn add_portfolio_item(
    conn: &Connection,
    section: &str,
    entity: &str,
    concept: &str,
    amount_cents: i64,
) -> Result<PortfolioItem, String> {
    validate_portfolio_item(section, entity, concept, amount_cents)?;
    let tx = begin_write_tx(conn)?;
    tx.execute(
        "INSERT INTO portfolio_items (section, entity, concept, amount_cents) \
         VALUES (?1, ?2, ?3, ?4)",
        params![section, entity.trim(), concept.trim(), amount_cents],
    )
    .map_err(|e| e.to_string())?;
    let item = PortfolioItem {
        id: tx.last_insert_rowid(),
        section: section.to_string(),
        entity: entity.trim().to_string(),
        concept: concept.trim().to_string(),
        amount_cents,
    };
    tx.commit().map_err(|e| e.to_string())?;
    Ok(item)
}

pub fn update_portfolio_item(
    conn: &Connection,
    id: i64,
    section: &str,
    entity: &str,
    concept: &str,
    amount_cents: i64,
) -> Result<PortfolioItem, String> {
    validate_portfolio_item(section, entity, concept, amount_cents)?;
    let tx = begin_write_tx(conn)?;
    let rows = tx
        .execute(
            "UPDATE portfolio_items SET section = ?1, entity = ?2, concept = ?3, \
             amount_cents = ?4 WHERE id = ?5",
            params![section, entity.trim(), concept.trim(), amount_cents, id],
        )
        .map_err(|e| e.to_string())?;
    if rows == 0 {
        return Err(format!("portfolio item not found: {id}"));
    }
    let item = tx
        .query_row(
            "SELECT id, section, entity, concept, amount_cents \
             FROM portfolio_items WHERE id = ?1",
            params![id],
            |r| {
                Ok(PortfolioItem {
                    id: r.get(0)?,
                    section: r.get(1)?,
                    entity: r.get(2)?,
                    concept: r.get(3)?,
                    amount_cents: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("portfolio item not found: {id}"))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(item)
}

pub fn delete_portfolio_item(conn: &Connection, id: i64) -> Result<PortfolioItem, String> {
    let tx = begin_write_tx(conn)?;
    let item = tx
        .query_row(
            "SELECT id, section, entity, concept, amount_cents \
             FROM portfolio_items WHERE id = ?1",
            params![id],
            |r| {
                Ok(PortfolioItem {
                    id: r.get(0)?,
                    section: r.get(1)?,
                    entity: r.get(2)?,
                    concept: r.get(3)?,
                    amount_cents: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("portfolio item not found: {id}"))?;
    tx.execute("DELETE FROM portfolio_items WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(item)
}

pub fn portfolio_view(conn: &Connection) -> Result<PortfolioView, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, section, entity, concept, amount_cents \
             FROM portfolio_items ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PortfolioItem {
                id: r.get(0)?,
                section: r.get(1)?,
                entity: r.get(2)?,
                concept: r.get(3)?,
                amount_cents: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut savings_cents: i64 = 0;
    let mut investments_cents: i64 = 0;
    for row in rows {
        let item = row.map_err(|e| e.to_string())?;
        match item.section.as_str() {
            "savings" => savings_cents = savings_cents.saturating_add(item.amount_cents),
            "investments" => {
                investments_cents = investments_cents.saturating_add(item.amount_cents)
            }
            _ => {}
        }
        items.push(item);
    }
    Ok(PortfolioView {
        total_cents: savings_cents.saturating_add(investments_cents),
        savings_cents,
        investments_cents,
        items,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BackupInfo {
    pub transactions: i64,
    pub tx_min_date: Option<String>,
    pub tx_max_date: Option<String>,
    pub budget_months: i64,
    pub budget_items: i64,
    pub equivalences: i64,
    pub portfolio_items: i64,
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

// Process-wide sequence so no two calls in one process ever share a temp
// sibling (pid alone collides across interleaved exports/imports).
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn unique_suffix() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("cannot inspect table {table}: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Count of `table`; a missing table counts 0. A present table must carry
/// every column the core reads/writes today.
fn count_table(conn: &Connection, table: &str, want: &[&str]) -> Result<i64, String> {
    let have = table_columns(conn, table)?;
    if have.is_empty() {
        return Ok(0);
    }
    let missing: Vec<&str> = want.iter().filter(|c| !have.iter().any(|h| h == *c)).copied().collect();
    if !missing.is_empty() {
        return Err(format!(
            "table {table} is missing expected column(s): {}",
            missing.join(", ")
        ));
    }
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .map_err(|e| e.to_string())
}

const TX_COLUMNS: &[&str] = &[
    "id", "fingerprint", "date", "type", "amount_cents", "note", "source", "created_at",
];

pub fn db_counts(conn: &Connection) -> Result<BackupInfo, String> {
    let have = table_columns(conn, "transactions")?;
    if have.is_empty() {
        return Err("missing required table: transactions".into());
    }
    let mut missing: Vec<&str> = TX_COLUMNS
        .iter()
        .filter(|c| !have.iter().any(|h| h == **c))
        .copied()
        .collect();
    // New backups carry `concept`; pre-split ones carry the bank text in
    // `category` (and no budget category). Either satisfies the concept.
    if !have.iter().any(|h| h == "concept" || h == "category") {
        missing.push("concept");
    }
    if !missing.is_empty() {
        return Err(format!(
            "table transactions is missing expected column(s): {}",
            missing.join(", ")
        ));
    }
    let (transactions, tx_min_date, tx_max_date): (i64, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT COUNT(*), MIN(date), MAX(date) FROM transactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| e.to_string())?;
    Ok(BackupInfo {
        transactions,
        tx_min_date,
        tx_max_date,
        budget_months: count_table(conn, "budget_months", &["month"])?,
        budget_items: count_table(
            conn,
            "budget_items",
            &["id", "month", "section", "name", "planned_cents"],
        )?,
        equivalences: count_table(
            conn,
            "equivalences",
            &["id", "pattern", "concept_name", "section"],
        )?,
        portfolio_items: count_table(
            conn,
            "portfolio_items",
            &["id", "section", "entity", "concept", "amount_cents"],
        )?,
    })
}

/// Consistent snapshot via the SQLite backup API (never a copy of the live
/// file). Written to a sibling temp `<dest>.tmp-<pid>-<seq>` and renamed over the
/// destination only on completion, so a failure never leaves a partial file
/// at `dest` nor disturbs a previous destination.
pub fn export_db(conn: &Connection, dest: &Path) -> Result<(), String> {
    let tmp = with_suffix(dest, &format!(".tmp-{}", unique_suffix()));
    let result = (|| -> Result<(), String> {
        let _ = std::fs::remove_file(&tmp);
        conn.backup(DatabaseName::Main, &tmp, None)
            .map_err(|e| format!("backup failed: {e}"))?;
        rename_into_place(&tmp, dest)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        for suffix in ["-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(with_suffix(&tmp, suffix));
        }
    }
    result
}

#[cfg(not(windows))]
fn rename_into_place(tmp: &Path, dest: &Path) -> Result<(), String> {
    std::fs::rename(tmp, dest)
        .map_err(|e| format!("cannot move {} to {}: {e}", tmp.display(), dest.display()))
}

#[cfg(windows)]
fn rename_into_place(tmp: &Path, dest: &Path) -> Result<(), String> {
    // Windows rename will not replace an existing destination: park the old
    // file, move the new one in, and roll back if the second rename fails.
    if !dest.exists() {
        return std::fs::rename(tmp, dest)
            .map_err(|e| format!("cannot move {} to {}: {e}", tmp.display(), dest.display()));
    }
    let old = with_suffix(dest, &format!(".old-{}", unique_suffix()));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(dest, &old)
        .map_err(|e| format!("cannot set aside {}: {e}", dest.display()))?;
    if let Err(e) = std::fs::rename(tmp, dest) {
        let _ = std::fs::rename(&old, dest);
        return Err(format!("cannot move {} to {}: {e}", tmp.display(), dest.display()));
    }
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// Read-only inspection of a candidate backup: never creates a file or
/// tables in it. `integrity_check` must be `ok`; `transactions` is required
/// with all its columns, the other four tables are optional (0 when absent)
/// but must carry all their columns when present.
pub fn inspect_backup(path: &Path) -> Result<BackupInfo, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("cannot open backup {}: {e}", path.display()))?;
    let mut stmt = conn
        .prepare("PRAGMA integrity_check")
        .map_err(|e| format!("backup integrity check failed: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("backup integrity check failed: {e}"))?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row.map_err(|e| format!("backup integrity check failed: {e}"))?);
    }
    if results.len() != 1 || results[0] != "ok" {
        return Err(format!(
            "backup integrity check failed: {}",
            results.join("; ")
        ));
    }
    drop(stmt);
    db_counts(&conn)
}

/// Outcome of `merge_backup`: per-table inserted/skipped counts. Existing
/// destination rows always win, so a repeated merge skips everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct MergeReport {
    pub transactions_inserted: i64,
    pub transactions_skipped: i64,
    pub budget_months_inserted: i64,
    pub budget_months_skipped: i64,
    pub budget_items_inserted: i64,
    pub budget_items_skipped: i64,
    pub equivalences_inserted: i64,
    pub equivalences_skipped: i64,
    pub portfolio_items_inserted: i64,
    pub portfolio_items_skipped: i64,
}

/// Current UTC instant as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn now_iso8601() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_iso8601(secs)
}

/// `<YYYYMMDD-HHMMSS>` UTC, for the `pre-import` snapshot name; derived
/// from `now_iso8601()` so the format stays exactly as before.
fn now_stamp() -> String {
    let iso = now_iso8601();
    format!(
        "{}{}{}-{}{}{}",
        &iso[0..4], &iso[5..7], &iso[8..10], &iso[11..13], &iso[14..16], &iso[17..19]
    )
}

/// Formats epoch seconds as UTC `YYYY-MM-DDTHH:MM:SSZ` (Howard Hinnant's
/// civil-from-days algorithm; no date dependency).
fn format_iso8601(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    if m <= 2 {
        y += 1;
    }
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Parses a strict `YYYY-MM-DDTHH:MM:SSZ` timestamp to epoch seconds (the
/// inverse of `format_iso8601`); anything else is `None`.
fn parse_iso8601(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return None;
    }
    let num = |lo: usize, hi: usize| -> Option<i64> {
        let t = &s[lo..hi];
        if t.bytes().all(|c| c.is_ascii_digit()) {
            t.parse().ok()
        } else {
            None
        }
    };
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || h > 23 || mi > 59 || sec > 59 {
        return None;
    }
    let dim = match mo {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(y) => 29,
        _ => 28,
    };
    if d < 1 || d > dim {
        return None;
    }
    // Days-from-civil (Hinnant), the inverse of `format_iso8601`.
    let y_adj = if mo <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj - era * 400; // [0, 399]
    let mp = if mo > 2 { mo - 3 } else { mo + 9 }; // [0, 11]
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3_600 + mi * 60 + sec)
}

/// Rows read from a backup file before the destination transaction opens.
struct SourceRows {
    // id, fingerprint, date, type, amount_cents, concept, note, source, created_at, effective_date, section, category
    transactions: Vec<(String, String, String, String, i64, String, String, String, String, Option<String>, Option<String>, Option<String>)>,
    transactions_have_section: bool,
    transactions_have_category: bool,
    budget_months: Vec<(String, i64)>,
    budget_items: Vec<(String, String, String, i64)>, // month, section, name, planned_cents
    equivalences: Vec<(String, String, String)>,     // pattern, concept_name, section
    portfolio_items: Vec<(String, String, String, i64)>, // section, entity, concept, amount_cents
}

fn read_source_rows(path: &Path) -> Result<SourceRows, String> {
    let src = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("cannot open backup {}: {e}", path.display()))?;
    let mut out = SourceRows {
        transactions: Vec::new(),
        transactions_have_section: false,
        transactions_have_category: false,
        budget_months: Vec::new(),
        budget_items: Vec::new(),
        equivalences: Vec::new(),
        portfolio_items: Vec::new(),
    };
    // transactions is required (inspect_backup already enforced it).
    {
        // Backups predating effective_date have no such column: read NULL.
        let eff_expr = if table_columns(&src, "transactions")?
            .iter()
            .any(|c| c == "effective_date")
        {
            "effective_date"
        } else {
            "NULL"
        };
        // Same for `section`: backups predating it read NULL and are
        // backfilled after merging (see merge_backup).
        let tx_columns = table_columns(&src, "transactions")?;
        let section_expr = if tx_columns.iter().any(|c| c == "section") {
            out.transactions_have_section = true;
            "section"
        } else {
            "NULL"
        };
        // Pre-split backups: the bank text lives in `category` and there is
        // no budget category yet (derived after merging, see merge_backup).
        let has_concept = tx_columns.iter().any(|c| c == "concept");
        let concept_expr = if has_concept { "concept" } else { "category" };
        let category_expr = if has_concept && tx_columns.iter().any(|c| c == "category") {
            out.transactions_have_category = true;
            "category"
        } else {
            "NULL"
        };
        let mut stmt = src
            .prepare(&format!(
                "SELECT id, fingerprint, date, type, amount_cents, {concept_expr}, note, source, created_at, {eff_expr}, {section_expr}, {category_expr} \
                 FROM transactions ORDER BY rowid ASC"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?,
                    r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            out.transactions.push(row.map_err(|e| e.to_string())?);
        }
    }
    if !table_columns(&src, "budget_months")?.is_empty() {
        // New-format backups have no salary_cents column: read 0.
        let salary_expr = if table_columns(&src, "budget_months")?
            .iter()
            .any(|c| c == "salary_cents")
        {
            "salary_cents"
        } else {
            "0"
        };
        let mut stmt = src
            .prepare(&format!("SELECT month, {salary_expr} FROM budget_months ORDER BY rowid ASC"))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            out.budget_months.push(row.map_err(|e| e.to_string())?);
        }
    }
    if !table_columns(&src, "budget_items")?.is_empty() {
        // Read in the source's manual order when it has `sort_order`
        // (older backups fall back to insertion order).
        let item_order = if table_columns(&src, "budget_items")?
            .iter()
            .any(|c| c == "sort_order")
        {
            "sort_order ASC, rowid ASC"
        } else {
            "rowid ASC"
        };
        let mut stmt = src
            .prepare(&format!(
                "SELECT month, section, name, planned_cents FROM budget_items ORDER BY {item_order}"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            out.budget_items.push(row.map_err(|e| e.to_string())?);
        }
    }
    if !table_columns(&src, "equivalences")?.is_empty() {
        let mut stmt = src
            .prepare(
                "SELECT pattern, concept_name, section FROM equivalences ORDER BY rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            out.equivalences.push(row.map_err(|e| e.to_string())?);
        }
    }
    if !table_columns(&src, "portfolio_items")?.is_empty() {
        let mut stmt = src
            .prepare(
                "SELECT section, entity, concept, amount_cents FROM portfolio_items \
                 ORDER BY rowid ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            out.portfolio_items.push(row.map_err(|e| e.to_string())?);
        }
    }
    Ok(out)
}

/// Merges a validated backup into the destination DB in ONE transaction:
/// only absent rows are inserted (transactions by fingerprint/id,
/// budget_months by month, budget_items by month/section/name,
/// equivalences by pattern/section, portfolio_items by whole row).
/// Existing destination rows are never overwritten and any error rolls
/// back with zero net writes. Merged transactions keep their original
/// `source` and `created_at`.
pub fn merge_backup(conn: &Connection, path: &Path) -> Result<MergeReport, String> {
    inspect_backup(path)?;
    let rows = read_source_rows(path)?;
    let tx = begin_write_tx(conn)?;
    let mut report = MergeReport::default();

    let mut inserted_tx_ids: Vec<String> = Vec::new();
    for (id, fp, date, kind, amount_cents, concept, note, source, created_at, effective_date, section, category) in &rows.transactions {
        let recomputed = fingerprint(date, kind, *amount_cents, concept, note);
        let legacy = legacy_fingerprint(date, kind, *amount_cents, concept, note);
        let mut exists = false;
        for candidate in [id.as_str(), fp.as_str(), recomputed.as_str(), legacy.as_str()] {
            let hit: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM transactions WHERE id = ?1 OR fingerprint = ?1 LIMIT 1",
                    params![candidate],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            if hit.is_some() {
                exists = true;
                break;
            }
        }
        if exists {
            report.transactions_skipped += 1;
        } else {
            tx.execute(
                "INSERT INTO transactions \
                 (id, fingerprint, date, type, amount_cents, concept, category, note, source, created_at, effective_date, section) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![id, fp, date, kind, amount_cents, concept, category, note, source, created_at, effective_date, section],
            )
            .map_err(|e| e.to_string())?;
            report.transactions_inserted += 1;
            inserted_tx_ids.push(id.clone());
        }
    }

    for (month, _salary_cents) in &rows.budget_months {
        let hit: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM budget_months WHERE month = ?1 LIMIT 1",
                params![month],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if hit.is_some() {
            report.budget_months_skipped += 1;
        } else {
            tx.execute(
                "INSERT INTO budget_months (month) VALUES (?1)",
                params![month],
            )
            .map_err(|e| e.to_string())?;
            report.budget_months_inserted += 1;
        }
    }

    for (month, section, name, planned_cents) in &rows.budget_items {
        let section = translate_section(section);
        let names: Vec<String> = {
            let mut stmt = tx
                .prepare(
                    "SELECT name FROM budget_items WHERE month = ?1 AND section = ?2",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![month, section], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut names = Vec::new();
            for row in rows {
                names.push(row.map_err(|e| e.to_string())?);
            }
            names
        };
        if names.iter().any(|n| normalize(n) == normalize(name)) {
            report.budget_items_skipped += 1;
        } else {
            // Merged concepts append after the destination's manual order,
            // keeping their relative order from the source.
            let next = next_sort_order(&tx, month, section)?;
            tx.execute(
                "INSERT INTO budget_items (id, month, section, name, sort_order, planned_cents) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![budget_item_id(month, section, name), month, section, name, next, planned_cents],
            )
            .map_err(|e| e.to_string())?;
            report.budget_items_inserted += 1;
        }
    }

    // Old-format salary scalar becomes an ordinary «Sueldo» concept.
    for (month, salary_cents) in &rows.budget_months {
        if *salary_cents <= 0 {
            continue;
        }
        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM budget_items WHERE month = ?1 AND section = 'ingresos' \
                 AND lower(trim(name)) = 'sueldo' LIMIT 1",
                params![month],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_none() {
            let next = next_sort_order(&tx, month, "ingresos")?;
            tx.execute(
                "INSERT INTO budget_items (id, month, section, name, sort_order, planned_cents) \
                 VALUES (?1, ?2, 'ingresos', 'Sueldo', ?3, ?4)",
                params![budget_item_id(month, "ingresos", "Sueldo"), month, next, salary_cents],
            )
            .map_err(|e| e.to_string())?;
            report.budget_items_inserted += 1;
        }
    }

    for (pattern, concept_name, section) in &rows.equivalences {
        let section = translate_section(section);
        let patterns: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT pattern FROM equivalences WHERE section = ?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![section], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut patterns = Vec::new();
            for row in rows {
                patterns.push(row.map_err(|e| e.to_string())?);
            }
            patterns
        };
        if patterns.iter().any(|p| normalize(p) == normalize(pattern)) {
            report.equivalences_skipped += 1;
        } else {
            tx.execute(
                "INSERT INTO equivalences (id, pattern, concept_name, section) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![equivalence_id(pattern, section, concept_name), pattern, concept_name, section],
            )
            .map_err(|e| e.to_string())?;
            report.equivalences_inserted += 1;
        }
    }

    for (section, entity, concept, amount_cents) in &rows.portfolio_items {
        let hit: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM portfolio_items \
                 WHERE section = ?1 AND entity = ?2 AND concept = ?3 AND amount_cents = ?4 LIMIT 1",
                params![section, entity, concept, amount_cents],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if hit.is_some() {
            report.portfolio_items_skipped += 1;
        } else {
            tx.execute(
                "INSERT INTO portfolio_items (section, entity, concept, amount_cents) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![section, entity, concept, amount_cents],
            )
            .map_err(|e| e.to_string())?;
            report.portfolio_items_inserted += 1;
        }
    }

    // Old-format backups carry no section: fill the just-inserted rows
    // from the merged plan (new-format rows keep their stored section,
    // including an intentional NULL).
    if !rows.transactions_have_section {
        backfill_sections(&tx, Some(&inserted_tx_ids))?;
    }
    // Pre-split backups carry no budget category: derive it for the just
    // inserted rows from the merged plan, like the open_db migration.
    if !rows.transactions_have_category {
        backfill_budget_categories(&tx, Some(&inserted_tx_ids))?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(report)
}

fn file_fingerprint(path: &Path) -> Option<(u64, Option<std::time::SystemTime>)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}

/// Replaces the DB at `db_path()` with a validated backup file. Refuses the
/// current DB file itself; when a current DB exists, a consistent
/// `pre-import` snapshot is kept beside it and the replacement aborts if
/// the current DB changed while the import was prepared. Returns the
/// `pre-import` snapshot path (empty when there was no current DB), so the
/// caller can tell the user exactly where their previous data lives.
pub fn replace_backup(path: &Path) -> Result<PathBuf, String> {
    Ok(replace_backup_inner(&db_path(), path, || {})?.unwrap_or_default())
}

fn replace_backup_inner(
    target: &Path,
    source: &Path,
    between: impl FnOnce(),
) -> Result<Option<PathBuf>, String> {
    inspect_backup(source)?;
    if let (Ok(src), Ok(dst)) = (source.canonicalize(), target.canonicalize()) {
        if src == dst {
            return Err("backup file is the current database".into());
        }
    }
    if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let fingerprint_before = file_fingerprint(target);
    let mut pre_import_saved: Option<PathBuf> = None;
    if fingerprint_before.is_some() {
        let conn = Connection::open_with_flags(target, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| format!("cannot open current database {}: {e}", target.display()))?;
        let pre_import = with_suffix(
            target,
            &format!(".pre-import-{}-{}", now_stamp(), unique_suffix()),
        );
        export_db(&conn, &pre_import)?;
        drop(conn);
        pre_import_saved = Some(pre_import);
    }
    let tmp = with_suffix(target, &format!(".replace-tmp-{}", unique_suffix()));
    let _ = std::fs::remove_file(&tmp);
    if let Err(e) = std::fs::copy(source, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot copy {} to {}: {e}", source.display(), tmp.display()));
    }
    between();
    if file_fingerprint(target) != fingerprint_before {
        let _ = std::fs::remove_file(&tmp);
        return Err("current database changed during import; replacement aborted".into());
    }
    rename_into_place(&tmp, target).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(pre_import_saved)
}

/// Automatic-backup configuration, persisted as `backup-settings.json`
/// beside the DB file.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    pub enabled: bool,
    pub destination: Option<String>,
    pub interval_days: u32,
    pub last_success: Option<String>,
}

impl Default for BackupSettings {
    fn default() -> Self {
        BackupSettings {
            enabled: false,
            destination: None,
            interval_days: 7,
            last_success: None,
        }
    }
}

/// Outcome of `backup_if_due`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum BackupOutcome {
    Done,
    NotDue,
    NotConfigured,
    Failed(String),
}

pub fn backup_settings_path() -> PathBuf {
    backup_settings_path_from(&db_path())
}

fn backup_settings_path_from(db: &Path) -> PathBuf {
    match db.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => parent.join("backup-settings.json"),
        None => PathBuf::from("backup-settings.json"),
    }
}

pub fn load_backup_settings() -> Result<BackupSettings, String> {
    load_backup_settings_from(&backup_settings_path())
}

/// Missing file ⇒ defaults; a corrupt file is a legible `Err` and is never
/// silently reset or overwritten.
pub fn load_backup_settings_from(path: &Path) -> Result<BackupSettings, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("invalid backup settings in {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BackupSettings::default()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn save_backup_settings(settings: &BackupSettings) -> Result<(), String> {
    save_backup_settings_to(&backup_settings_path(), settings)
}

/// Validates `interval_days ∈ 1..=365` (outside ⇒ `Err`, nothing written),
/// normalizes an empty/whitespace destination to `None`, and writes via a
/// sibling temp file renamed into place.
pub fn save_backup_settings_to(path: &Path, settings: &BackupSettings) -> Result<(), String> {
    if !(1..=365).contains(&settings.interval_days) {
        return Err(format!(
            "interval_days must be between 1 and 365, got {}",
            settings.interval_days
        ));
    }
    let normalized = BackupSettings {
        destination: settings
            .destination
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        ..settings.clone()
    };
    let text = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("cannot serialize backup settings: {e}"))?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let tmp = with_suffix(path, &format!(".tmp-{}", unique_suffix()));
    let result = (|| -> Result<(), String> {
        std::fs::write(&tmp, format!("{text}\n"))
            .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        rename_into_place(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Records a successful backup at `now_iso` and persists the settings
/// (used by the manual export).
pub fn mark_backup_success(settings: &mut BackupSettings, now_iso: &str) -> Result<(), String> {
    mark_backup_success_inner(settings, now_iso, &backup_settings_path())
}

fn mark_backup_success_inner(
    settings: &mut BackupSettings,
    now_iso: &str,
    path: &Path,
) -> Result<(), String> {
    settings.last_success = Some(now_iso.to_string());
    save_backup_settings_to(path, settings)
}

pub fn backup_if_due(
    conn: &Connection,
    settings: &mut BackupSettings,
    now_iso: &str,
) -> Result<BackupOutcome, String> {
    backup_if_due_inner(conn, settings, now_iso, &backup_settings_path())
}

/// `!enabled` or no destination ⇒ `NotConfigured`; a parseable
/// `last_success` less than `interval_days` ago ⇒ `NotDue` (no
/// `last_success` ⇒ due); otherwise exports, updating `last_success` only
/// on full success and reporting `Failed(msg)` without touching it.
fn backup_if_due_inner(
    conn: &Connection,
    settings: &mut BackupSettings,
    now_iso: &str,
    settings_path: &Path,
) -> Result<BackupOutcome, String> {
    if !settings.enabled {
        return Ok(BackupOutcome::NotConfigured);
    }
    let dest = match settings
        .destination
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        Some(d) => d.to_string(),
        None => return Ok(BackupOutcome::NotConfigured),
    };
    if let Some(last) = settings.last_success.as_deref() {
        if let (Some(now), Some(last_secs)) = (parse_iso8601(now_iso), parse_iso8601(last)) {
            let interval =
                (settings.interval_days as i64).checked_mul(86_400).unwrap_or(i64::MAX);
            if now - last_secs < interval {
                return Ok(BackupOutcome::NotDue);
            }
        }
    }
    match export_db(conn, Path::new(&dest)) {
        Ok(()) => {
            mark_backup_success_inner(settings, now_iso, settings_path)?;
            Ok(BackupOutcome::Done)
        }
        Err(e) => Ok(BackupOutcome::Failed(e)),
    }
}

/// Desktop UI preferences, persisted beside the DB (`ui-settings.json`)
/// so the webview itself stores nothing. The MCP server never reads or
/// writes these: they are the desktop app's appearance/session choices.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// "system" | "light" | "dark"
    pub theme: String,
    /// "comfortable" | "compact"
    pub density: String,
    /// UI text scale percent: 100 | 112 | 125
    pub font_scale: u32,
    pub restore_tab: bool,
    /// Last active tab: presupuesto|inversiones|equivalencias|movimientos|ajustes
    pub last_tab: String,
    /// Budget headline basis: "real" (movements) | "plan" (planned amounts)
    pub headline_mode: String,
    /// Which date imputes a transaction to a month in the desktop app:
    /// "real" (bank date) | "effective" (effective_date, fallback real)
    pub date_mode: String,
    /// Per-section concept sort in Presupuesto: section -> "manual" |
    /// "planned-desc" | "planned-asc" | "real-desc" | "real-asc" | "name-asc".
    /// Missing section = "manual". Sorting is a view; only "manual" persists
    /// an order (see `reorder_budget_items`).
    pub budget_sort: std::collections::HashMap<String, String>,
}

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings {
            theme: "system".to_string(),
            density: "comfortable".to_string(),
            font_scale: 100,
            restore_tab: true,
            last_tab: "presupuesto".to_string(),
            headline_mode: "real".to_string(),
            date_mode: "real".to_string(),
            budget_sort: std::collections::HashMap::new(),
        }
    }
}

/// Rejects any field outside its allowed set; `save_ui_settings` runs this
/// before writing anything.
pub fn validate_ui_settings(settings: &UiSettings) -> Result<(), String> {
    if !matches!(settings.theme.as_str(), "system" | "light" | "dark") {
        return Err(format!("invalid theme: {}", settings.theme));
    }
    if !matches!(settings.density.as_str(), "comfortable" | "compact") {
        return Err(format!("invalid density: {}", settings.density));
    }
    if !matches!(settings.font_scale, 100 | 112 | 125) {
        return Err(format!("invalid font_scale: {}", settings.font_scale));
    }
    if !matches!(
        settings.last_tab.as_str(),
        "presupuesto" | "inversiones" | "equivalencias" | "movimientos" | "ajustes"
    ) {
        return Err(format!("invalid last_tab: {}", settings.last_tab));
    }
    if !matches!(settings.headline_mode.as_str(), "real" | "plan") {
        return Err(format!("invalid headline_mode: {}", settings.headline_mode));
    }
    if !matches!(settings.date_mode.as_str(), "real" | "effective") {
        return Err(format!("invalid date_mode: {}", settings.date_mode));
    }
    for (section, mode) in &settings.budget_sort {
        if !matches!(section.as_str(), "ingresos" | "needs" | "wants" | "savings") {
            return Err(format!("invalid budget_sort section: {section}"));
        }
        if !matches!(
            mode.as_str(),
            "manual" | "planned-desc" | "planned-asc" | "real-desc" | "real-asc" | "name-asc"
        ) {
            return Err(format!("invalid budget_sort mode for {section}: {mode}"));
        }
    }
    Ok(())
}

pub fn ui_settings_path() -> PathBuf {
    backup_settings_path().with_file_name("ui-settings.json")
}

pub fn load_ui_settings() -> Result<UiSettings, String> {
    load_ui_settings_from(&ui_settings_path())
}

/// Missing file ⇒ defaults; a corrupt file is a legible `Err` (same policy
/// as the backup settings file).
pub fn load_ui_settings_from(path: &Path) -> Result<UiSettings, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("invalid UI settings in {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(UiSettings::default()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn save_ui_settings(settings: &UiSettings) -> Result<(), String> {
    save_ui_settings_to(&ui_settings_path(), settings)
}

/// Validates first (invalid ⇒ `Err`, nothing written), then writes via a
/// sibling temp file renamed into place.
pub fn save_ui_settings_to(path: &Path, settings: &UiSettings) -> Result<(), String> {
    validate_ui_settings(settings)?;
    let text = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("cannot serialize UI settings: {e}"))?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let tmp = with_suffix(path, &format!(".tmp-{}", unique_suffix()));
    let result = (|| -> Result<(), String> {
        std::fs::write(&tmp, format!("{text}\n"))
            .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        rename_into_place(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn open_db_in_memory() -> Connection {
        open_db(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn ui_settings_default_missing_roundtrip_and_reject_invalid() {
        let dir = std::env::temp_dir().join(format!("neifinance-ui-test-{}", std::process::id()));
        let path = dir.join("ui-settings.json");
        let _ = std::fs::remove_dir_all(&dir);
        // Missing file -> defaults.
        assert_eq!(load_ui_settings_from(&path).unwrap(), UiSettings::default());
        // Roundtrip.
        let custom = UiSettings {
            theme: "dark".to_string(),
            density: "compact".to_string(),
            font_scale: 112,
            restore_tab: false,
            last_tab: "movimientos".to_string(),
            headline_mode: "plan".to_string(),
            date_mode: "effective".to_string(),
            budget_sort: Default::default(),
        };
        assert_eq!(UiSettings::default().headline_mode, "real");
        assert_eq!(UiSettings::default().date_mode, "real");
        // Legacy file without headline_mode loads with the "real" default.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            r#"{"theme":"dark","density":"compact","font_scale":112,"restore_tab":false,"last_tab":"movimientos"}"#,
        )
        .unwrap();
        let legacy = load_ui_settings_from(&path).unwrap();
        assert_eq!(legacy.headline_mode, "real");
        assert_eq!(legacy.date_mode, "real");
        assert_eq!(legacy.theme, "dark");
        save_ui_settings_to(&path, &custom).unwrap();
        assert_eq!(load_ui_settings_from(&path).unwrap(), custom);
        // Invalid values are rejected and the file on disk is untouched.
        for bad in [
            UiSettings { theme: "blue".into(), ..custom.clone() },
            UiSettings { density: "cozy".into(), ..custom.clone() },
            UiSettings { font_scale: 150, ..custom.clone() },
            UiSettings { last_tab: "nope".into(), ..custom.clone() },
            UiSettings { headline_mode: "weekly".into(), ..custom.clone() },
            UiSettings { date_mode: "bank".into(), ..custom.clone() },
        ] {
            assert!(save_ui_settings_to(&path, &bad).is_err());
            assert_eq!(load_ui_settings_from(&path).unwrap(), custom);
        }
        // Corrupt file -> Err, never silently reset.
        std::fs::write(&path, "{not json").unwrap();
        assert!(load_ui_settings_from(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn db_path_precedence_override_xdg_localappdata_home() {
        let ov = Some(PathBuf::from("/tmp/custom.db"));
        let xdg = Some(PathBuf::from("/xdg"));
        let local = Some(PathBuf::from(r"C:\Users\a\AppData\Local"));
        let home = Some(PathBuf::from("/home/a"));
        assert_eq!(
            db_path_from(ov.clone(), xdg.clone(), local.clone(), home.clone()),
            PathBuf::from("/tmp/custom.db")
        );
        assert_eq!(
            db_path_from(None, xdg.clone(), local.clone(), home.clone()),
            PathBuf::from("/xdg").join("neifinance").join("neifinance.db")
        );
        assert_eq!(
            db_path_from(None, None, local, home.clone()),
            PathBuf::from(r"C:\Users\a\AppData\Local").join("neifinance").join("neifinance.db")
        );
        assert_eq!(
            db_path_from(None, None, None, home),
            PathBuf::from("/home/a").join(".local").join("share").join("neifinance").join("neifinance.db")
        );
    }

    #[test]
    fn cents_from_euro_text() {
        assert_eq!(parse_amount_to_cents("12,50").unwrap(), 1250);
        assert_eq!(parse_amount_to_cents("12.5").unwrap(), 1250);
        for bad in ["0", "-5", "abc", "12.999", ""] {
            assert!(parse_amount_to_cents(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn duplicate_fingerprint_inserts_once() {
        let c = open_db_in_memory();
        let tx = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "12,50".into(),
            concept: "Comida".into(),
            category: None,
            note: "Super".into(),
            effective_date: None,
            section: None,
        };
        assert!(matches!(
            add_transaction(&c, &tx, "agent").unwrap(),
            AddOutcome::Inserted(_)
        ));
        assert!(matches!(
            add_transaction(&c, &tx, "agent").unwrap(),
            AddOutcome::Duplicate(_)
        ));
        assert_eq!(summary(&c).unwrap().expense_cents, 1250);
    }

    #[test]
    fn rejects_bad_date_and_kind_and_lists_newest_first() {
        let c = open_db_in_memory();
        let bad_date = NewTx {
            date: "2026-02-30".into(),
            kind: "expense".into(),
            amount: "1".into(),
            concept: "X".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        assert!(add_transaction(&c, &bad_date, "agent").is_err());
        let bad_kind = NewTx {
            date: "2026-12-09".into(),
            kind: "other".into(),
            amount: "1".into(),
            concept: "X".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        assert!(add_transaction(&c, &bad_kind, "agent").is_err());

        let first = NewTx {
            date: "2026-12-08".into(),
            kind: "income".into(),
            amount: "100".into(),
            concept: "Nomina".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        let second = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "3,25".into(),
            concept: "Cafe".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        add_transaction(&c, &first, "app").unwrap();
        add_transaction(&c, &second, "app").unwrap();
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].concept, "Cafe");
        assert_eq!(listed[0].amount_cents, 325);
        let s = summary(&c).unwrap();
        assert_eq!((s.income_cents, s.expense_cents, s.count), (10000, 325, 2));
    }

    #[test]
    fn fingerprint_normalizes_trim_and_case_but_not_internal_spacing() {
        let c = open_db_in_memory();
        let base = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "12,50".into(),
            concept: "Comida".into(),
            category: None,
            note: "a b".into(),
            effective_date: None,
            section: None,
        };
        assert!(matches!(
            add_transaction(&c, &base, "agent").unwrap(),
            AddOutcome::Inserted(_)
        ));
        // Trim/case variant dedupes.
        let variant = NewTx {
            concept: "  COMIDA ".into(),
            category: None,
            note: "  A B ".into(),
            effective_date: None,
            section: None,
            ..base.clone()
        };
        assert!(matches!(
            add_transaction(&c, &variant, "agent").unwrap(),
            AddOutcome::Duplicate(_)
        ));
        // Internal-spacing variant does not dedupe.
        let spaced = NewTx {
            note: "a  b".into(),
            effective_date: None,
            section: None,
            ..base
        };
        assert!(matches!(
            add_transaction(&c, &spaced, "agent").unwrap(),
            AddOutcome::Inserted(_)
        ));
        assert_eq!(summary(&c).unwrap().count, 2);
    }

    #[test]
    fn thousands_separator_amounts() {
        assert_eq!(parse_amount_to_cents("1.234,56").unwrap(), 123456);
        assert_eq!(parse_amount_to_cents("1,234.56").unwrap(), 123456);
        assert_eq!(parse_amount_to_cents("1.234.567,89").unwrap(), 123456789);
        // Ambiguous single-separator thousands stay rejected (>2 decimals).
        assert!(parse_amount_to_cents("1.234").is_err());
        // Malformed grouping (groups after the first must be 3 digits).
        assert!(parse_amount_to_cents("1,2.3").is_err());
        assert!(parse_amount_to_cents("12,34.56").is_err());
        assert!(parse_amount_to_cents("1.23,45").is_err());
    }

    #[test]
    fn legacy_fingerprint_rows_still_dedupe() {
        let c = open_db_in_memory();
        // Row as written before the escape fix: unescaped payload, note has a backslash.
        let legacy_id = legacy_fingerprint("2026-12-09", "expense", 100, "Viajes", r"ruta\aqui");
        c.execute(
            "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, concept, note, source, created_at) \
             VALUES (?1, ?1, '2026-12-09', 'expense', 100, 'Viajes', ?2, 'agent', '2026-12-09T00:00:00.000Z')",
            params![legacy_id, r"ruta\aqui"],
        )
        .unwrap();
        let tx = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "1".into(),
            concept: "Viajes".into(),
            category: None,
            note: r"ruta\aqui".into(),
            effective_date: None,
            section: None,
        };
        match add_transaction(&c, &tx, "agent").unwrap() {
            AddOutcome::Duplicate(existing) => assert_eq!(existing, legacy_id),
            other => panic!("expected Duplicate(legacy), got {other:?}"),
        }
        assert_eq!(summary(&c).unwrap().count, 1);
    }

    #[test]
    fn ui_serde_contract_shapes() {
        // Exactly the JSON the Tauri UI sends on submit.
        let tx: NewTx = serde_json::from_value(serde_json::json!({
            "date": "2026-12-09", "kind": "expense", "amount": "12,50",
            "concept": "Comida", "note": "Super"
        }))
        .unwrap();
        assert_eq!(tx.amount, "12,50");
        // Missing note defaults to "" (MCP callers may omit it).
        let no_note: NewTx = serde_json::from_value(serde_json::json!({
            "date": "2026-12-09", "kind": "income", "amount": "5", "concept": "Otros"
        }))
        .unwrap();
        assert_eq!(no_note.note, "");
        // AddOutcome wire shape the UI reads (result.outcome).
        assert_eq!(
            serde_json::to_value(AddOutcome::Inserted("abc".into())).unwrap(),
            serde_json::json!({"outcome": "Inserted", "id": "abc"})
        );
        assert_eq!(
            serde_json::to_value(AddOutcome::Duplicate("abc".into())).unwrap(),
            serde_json::json!({"outcome": "Duplicate", "id": "abc"})
        );
        // Tx/Summary field names the UI reads.
        let c = open_db_in_memory();
        add_transaction(&c, &tx, "manual").unwrap();
        let listed = list_transactions(&c, 10).unwrap();
        let v = serde_json::to_value(&listed[0]).unwrap();
        for key in ["id", "date", "kind", "amount_cents", "concept", "category", "note", "source"] {
            assert!(v.get(key).is_some(), "Tx missing field {key}");
        }
        let s = serde_json::to_value(summary(&c).unwrap()).unwrap();
        assert_eq!(s, serde_json::json!({"income_cents": 0, "expense_cents": 1250, "count": 1}));
    }

    #[test]
    fn pipe_in_free_text_cannot_forge_fingerprint_boundary() {
        let c = open_db_in_memory();
        let a = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "1".into(),
            concept: "x".into(),
            category: None,
            note: "y|z".into(),
            effective_date: None,
            section: None,
        };
        let b = NewTx {
            concept: "x|y".into(),
            category: None,
            note: "z".into(),
            effective_date: None,
            section: None,
            ..a.clone()
        };
        assert!(matches!(add_transaction(&c, &a, "agent").unwrap(), AddOutcome::Inserted(_)));
        assert!(matches!(add_transaction(&c, &b, "agent").unwrap(), AddOutcome::Inserted(_)));
        assert_eq!(summary(&c).unwrap().count, 2);
    }

    #[test]
    fn rejects_empty_category_year_zero_and_clamps_limit() {
        let c = open_db_in_memory();
        let blank_cat = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "1".into(),
            concept: "  ".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        assert!(add_transaction(&c, &blank_cat, "agent").is_err());
        let year_zero = NewTx {
            date: "0000-01-01".into(),
            kind: "expense".into(),
            amount: "1".into(),
            concept: "X".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        assert!(add_transaction(&c, &year_zero, "agent").is_err());

        let ok = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "1".into(),
            concept: "X".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        add_transaction(&c, &ok, "agent").unwrap();
        // Negative/zero limits clamp to 0 rows — never SQLite's LIMIT -1 (unlimited).
        assert_eq!(list_transactions(&c, -1).unwrap().len(), 0);
        assert_eq!(list_transactions(&c, 0).unwrap().len(), 0);
    }

    #[test]
    fn lists_by_transaction_date_not_insertion() {
        let c = open_db_in_memory();
        let newer_date_first_inserted = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "2".into(),
            concept: "InsertedFirstDatedLater".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        let older_date_second = NewTx {
            date: "2026-12-08".into(),
            kind: "income".into(),
            amount: "100".into(),
            concept: "InsertedSecondDatedEarlier".into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        };
        add_transaction(&c, &newer_date_first_inserted, "manual").unwrap();
        add_transaction(&c, &older_date_second, "manual").unwrap();
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed[0].concept, "InsertedFirstDatedLater");
        assert_eq!(listed[1].concept, "InsertedSecondDatedEarlier");
    }

    fn tx(date: &str, kind: &str, amount: &str, concept: &str) -> NewTx {
        NewTx {
            date: date.into(),
            kind: kind.into(),
            amount: amount.into(),
            concept: concept.into(),
            category: None,
            note: String::new(),
            effective_date: None,
            section: None,
        }
    }

    #[test]
    fn section_must_be_coherent_with_kind_and_keeps_id_when_only_section_changes() {
        let c = open_db_in_memory();
        let mut t = tx("2026-12-01", "expense", "10", "Ryuu");
        t.section = Some("income".into()); // valor inexistente
        assert!(add_transaction(&c, &t, "manual").is_err());
        t.section = Some("ingresos".into()); // sección de ingreso con gasto
        assert!(add_transaction(&c, &t, "manual").is_err());
        t.section = Some("needs".into());
        let id = match add_transaction(&c, &t, "manual").unwrap() {
            AddOutcome::Inserted(id) => id,
            _ => panic!("expected inserted"),
        };
        let mut moved = t.clone();
        moved.section = Some("wants".into());
        let updated = update_transaction(&c, &id, &moved).unwrap();
        assert_eq!(updated.id, id); // la sección no entra en la huella
        assert_eq!(updated.section.as_deref(), Some("wants"));
    }

    /// Sectioned tx whose budget category is the 4th argument (the plan
    /// category current call sites intend); `non_countable` gets none.
    /// Call sites testing «sin categoría»/«Otros» clear it afterwards.
    fn tx_sectioned(date: &str, kind: &str, amount: &str, category: &str, section: &str) -> NewTx {
        let mut t = tx(date, kind, amount, category);
        t.section = Some(section.into());
        if section != "non_countable" {
            t.category = Some(category.into());
        }
        t
    }

    #[test]
    fn category_must_exist_in_effective_month_and_section() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Supermercado", 30000);
        let mut t = tx("2026-11-29", "expense", "12,50", "MERCADONA 8123");
        t.section = Some("needs".into());
        t.effective_date = Some("2026-12-02".into());
        t.category = Some("supermercado".into());
        let id = match add_transaction(&c, &t, "agent").unwrap() {
            AddOutcome::Inserted(id) => id,
            _ => panic!("expected inserted"),
        };
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed[0].concept, "MERCADONA 8123");
        assert_eq!(listed[0].category.as_deref(), Some("Supermercado")); // canonical name
        // Imputed by effective date, the movement sums under the category.
        let v = budget_view_dated(&c, "2026-12", true).unwrap();
        let item = v.items.iter().find(|i| i.name == "Supermercado").unwrap();
        assert_eq!(item.real_cents, 1250);
        assert_eq!(item.movements[0].concept, "MERCADONA 8123");
        assert_eq!(item.movements[0].category.as_deref(), Some("Supermercado"));
        // Unknown category: error, nothing written.
        let mut bad = t.clone();
        bad.category = Some("Inexistente".into());
        bad.amount = "1".into();
        assert!(add_transaction(&c, &bad, "agent").is_err());
        assert_eq!(summary(&c).unwrap().count, 1);
        // Category without a budget section (or on non_countable) is invalid.
        let mut no_section = tx("2026-12-03", "expense", "2", "X");
        no_section.category = Some("Supermercado".into());
        assert!(add_transaction(&c, &no_section, "agent").is_err());
        let mut nc = t.clone();
        nc.section = Some("non_countable".into());
        nc.amount = "3".into();
        assert!(add_transaction(&c, &nc, "agent").is_err());
        assert_eq!(summary(&c).unwrap().count, 1);
        let _ = id;
    }

    #[test]
    fn sectioned_without_category_lands_in_otros() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Supermercado", 30000);
        let mut t = tx("2026-12-05", "expense", "7,30", "KIOSCO PLAZA");
        t.section = Some("needs".into());
        add_transaction(&c, &t, "agent").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        let item = v.items.iter().find(|i| i.name == "Supermercado").unwrap();
        assert_eq!(item.real_cents, 0);
        let otros = v.items.iter().find(|i| i.synthetic && i.section == "needs").unwrap();
        assert_eq!(otros.real_cents, 730);
        assert_eq!(otros.movements[0].concept, "KIOSCO PLAZA");
        assert_eq!(otros.movements[0].category, None);
    }

    #[test]
    fn changing_only_category_keeps_id_and_validates() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Supermercado", 30000);
        seed_item(&c, "i2", "2026-12", "needs", "Transporte", 10000);
        let mut t = tx("2026-12-05", "expense", "7,30", "KIOSCO PLAZA");
        t.section = Some("needs".into());
        t.category = Some("Supermercado".into());
        let id = match add_transaction(&c, &t, "agent").unwrap() {
            AddOutcome::Inserted(id) => id,
            _ => panic!("expected inserted"),
        };
        let mut moved = t.clone();
        moved.category = Some("Transporte".into());
        let updated = update_transaction(&c, &id, &moved).unwrap();
        assert_eq!(updated.id, id); // la categoría no entra en la huella
        assert_eq!(updated.category.as_deref(), Some("Transporte"));
        let mut bad = t.clone();
        bad.category = Some("Inexistente".into());
        assert!(update_transaction(&c, &id, &bad).is_err());
        assert_eq!(list_transactions(&c, 1).unwrap()[0].category.as_deref(), Some("Transporte"));
    }

    #[test]
    fn migration_backfills_sections_and_turns_salary_into_item() {
        let path = std::env::temp_dir().join(format!(
            "neifinance-core-test-section-migration-{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE transactions(\
                     id TEXT PRIMARY KEY, fingerprint TEXT UNIQUE NOT NULL, date TEXT NOT NULL, \
                     type TEXT NOT NULL, amount_cents INTEGER NOT NULL, category TEXT NOT NULL, \
                     note TEXT NOT NULL DEFAULT '', source TEXT NOT NULL, created_at TEXT NOT NULL, \
                     effective_date TEXT); \
                 CREATE TABLE budget_months(month TEXT PRIMARY KEY, salary_cents INTEGER NOT NULL DEFAULT 0); \
                 CREATE TABLE budget_items(\
                     id TEXT PRIMARY KEY, month TEXT NOT NULL, section TEXT NOT NULL, \
                     name TEXT NOT NULL, planned_cents INTEGER NOT NULL CHECK(planned_cents>=0)); \
                 CREATE TABLE equivalences(\
                     id TEXT PRIMARY KEY, pattern TEXT NOT NULL, concept_name TEXT NOT NULL, section TEXT NOT NULL);",
            )
            .unwrap();
            c.execute("INSERT INTO budget_months VALUES ('2026-12', 180000)", []).unwrap();
            c.execute("INSERT INTO budget_months VALUES ('2027-01', 0)", []).unwrap();
            for (id, section, name, planned) in [
                ("old1", "income_extra", "Dietas", 10000_i64),
                ("old2", "needs", "Ryuu", 5000),
            ] {
                c.execute(
                    "INSERT INTO budget_items VALUES (?1, '2026-12', ?2, ?3, ?4)",
                    params![id, section, name, planned],
                )
                .unwrap();
            }
            c.execute(
                "INSERT INTO equivalences VALUES ('eq1', 'NOMINA', 'Sueldo', 'salary')",
                [],
            )
            .unwrap();
            c.execute(
                "INSERT INTO equivalences VALUES ('eq2', 'PLUS', 'Dietas', 'income_extra')",
                [],
            )
            .unwrap();
            for (date, kind, cents, category) in [
                ("2026-12-01", "income", 175000_i64, "Sueldo"),
                ("2026-12-02", "expense", 4000, "Ryuu"),
                ("2026-12-03", "expense", 900, "No contable"),
                ("2026-12-04", "expense", 500, "Cafe"),
                ("2026-12-05", "expense", 700, "Dietas"),
            ] {
                let fp = fingerprint(date, kind, cents, category, "");
                c.execute(
                    "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, category, note, source, created_at, effective_date) \
                     VALUES (?1, ?1, ?2, ?3, ?4, ?5, '', 'agent', '2026-12-01T00:00:00.000Z', NULL)",
                    params![fp, date, kind, cents, category],
                )
                .unwrap();
            }
            // Enero con Ryuu en wants + un Ryuu pagado el 31-12 con efectiva en enero:
            // el relleno usa la fecha real (needs, diciembre).
            c.execute(
                "INSERT INTO budget_items VALUES ('old3', '2027-01', 'wants', 'Ryuu', 5000)",
                [],
            )
            .unwrap();
            let fp = fingerprint("2026-12-31", "expense", 1234, "Ryuu", "eff");
            c.execute(
                "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, category, note, source, created_at, effective_date) \
                 VALUES (?1, ?1, '2026-12-31', 'expense', 1234, 'Ryuu', 'eff', 'agent', '2026-12-01T00:00:00.000Z', '2027-01-05')",
                params![fp],
            )
            .unwrap();
        }
        let c = open_db(&path).unwrap();
        let cols: Vec<String> = {
            let mut stmt = c.prepare("PRAGMA table_info('budget_months')").unwrap();
            let rows = stmt.query_map([], |r| r.get::<_, String>(1)).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert!(!cols.iter().any(|c| c == "salary_cents"), "salary_cents debe desaparecer: {cols:?}");
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.planned_income_cents, 190000);
        let section_of = |name: &str| v.items.iter().find(|i| i.name == name).map(|i| (i.section.clone(), i.planned_cents));
        assert_eq!(section_of("Sueldo"), Some(("ingresos".into(), 180000)));
        assert_eq!(section_of("Dietas"), Some(("ingresos".into(), 10000)));
        // Vista real (diciembre): ambos Ryuu suman al concepto needs, como antes de migrar.
        assert_eq!(v.items.iter().find(|i| i.name == "Ryuu").unwrap().real_cents, 5234);
        let listed = list_transactions(&c, 20).unwrap();
        let sec = |category: &str| {
            listed.iter().find(|t| t.concept == category).unwrap().section.clone()
        };
        assert_eq!(sec("Sueldo").as_deref(), Some("ingresos"));
        assert_eq!(sec("Ryuu").as_deref(), Some("needs"));
        assert_eq!(sec("No contable").as_deref(), Some("non_countable"));
        assert_eq!(sec("Cafe"), None);
        assert_eq!(sec("Dietas"), None); // gasto contra concepto de ingresos: sin coherencia no rellena
        let eqs = list_equivalences(&c).unwrap();
        assert!(eqs.iter().all(|e| e.section == "ingresos"), "{eqs:?}");
        // Vista efectiva (enero): el Ryuu con efectiva en enero quedó con la
        // sección needs del relleno por fecha real ⇒ «Otros» de needs en enero
        // (excepción documentada); Ryuu (wants) sigue a cero en esa vista.
        let dated_ene = budget_view_dated(&c, "2027-01", true).unwrap();
        assert_eq!(dated_ene.items.iter().find(|i| i.name == "Ryuu").unwrap().real_cents, 0);
        let otros_ene = dated_ene
            .items
            .iter()
            .find(|i| i.section == "needs" && i.name == "Otros")
            .unwrap();
        assert_eq!(otros_ene.real_cents, 1234);
        // Y la vista real de enero no lo contiene (su fecha real es diciembre).
        let real_ene = budget_view(&c, "2027-01").unwrap();
        assert_eq!(real_ene.planned_income_cents, 0); // enero no tiene salario en la fixture
        assert!(!real_ene.items.iter().any(|i| i.name == "Otros"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn budget_view_otros_counts_in_section_and_unassigned_is_flat() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "700").unwrap();
        upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "1800").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-01", "expense", "750", "Alquiler", "needs"), "agent").unwrap();
        let mut cafe = tx_sectioned("2026-12-02", "expense", "5", "Cafe", "needs");
        cafe.category = None; // sin categoría ⇒ «Otros» de needs
        add_transaction(&c, &cafe, "agent").unwrap();
        let mut bonus = tx_sectioned("2026-12-03", "income", "50", "Bonus", "ingresos");
        bonus.category = None; // sin categoría ⇒ «Otros» de ingresos
        add_transaction(&c, &bonus, "agent").unwrap();
        add_transaction(&c, &tx("2026-12-04", "expense", "3", "Libre"), "agent").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        let otros = |section: &str| v.items.iter().find(|i| i.section == section && i.name == "Otros");
        assert_eq!(otros("needs").unwrap().planned_cents, 0);
        assert_eq!(otros("needs").unwrap().real_cents, 500);
        assert!(otros("needs").unwrap().synthetic);
        assert!(!v.items.iter().find(|i| i.name == "Sueldo").unwrap().synthetic);
        assert_eq!(otros("ingresos").unwrap().real_cents, 5000);
        let bucket_needs = v.buckets.iter().find(|b| b.section == "needs").unwrap();
        assert_eq!(bucket_needs.real_cents, 75500); // Alquiler + Otros
        assert_eq!(v.unassigned.len(), 1);
        assert_eq!(v.unassigned[0].concept, "Libre");
        assert_eq!(v.unassigned[0].kind, "expense");
    }

    #[test]
    fn real_otros_concept_merges_synthetic_movements() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "needs", "Otros", "100").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-01", "expense", "10", "Otros", "needs"), "agent").unwrap();
        let mut cafe = tx_sectioned("2026-12-02", "expense", "5", "Cafe", "needs");
        cafe.category = None; // sin categoría ⇒ se funde en la fila real «Otros»
        add_transaction(&c, &cafe, "agent").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        let otros: Vec<_> = v
            .items
            .iter()
            .filter(|i| i.section == "needs" && normalize(&i.name) == "otros")
            .collect();
        assert_eq!(otros.len(), 1); // sin cabecera duplicada
        assert!(!otros[0].synthetic);
        assert_eq!(otros[0].planned_cents, 10000);
        assert_eq!(otros[0].real_cents, 1500); // propio + sin concepto, fusionados
        assert_eq!(otros[0].movements.len(), 2);
    }

    fn section_names(c: &Connection, month: &str, section: &str) -> Vec<String> {
        budget_view(c, month)
            .unwrap()
            .items
            .iter()
            .filter(|i| i.section == section)
            .map(|i| i.name.clone())
            .collect()
    }

    #[test]
    fn reorder_budget_items_changes_view_order_and_new_items_append() {
        let c = open_db_in_memory();
        for name in ["Alquiler", "Comida", "IBI"] {
            upsert_budget_item(&c, "2026-12", "needs", name, "10").unwrap();
        }
        reorder_budget_items(&c, "2026-12", "needs", &["IBI".into(), "Alquiler".into(), "Comida".into()]).unwrap();
        assert_eq!(section_names(&c, "2026-12", "needs"), ["IBI", "Alquiler", "Comida"]);
        // Editing an amount does not move the item; a new one appends last.
        upsert_budget_item(&c, "2026-12", "needs", "Comida", "20").unwrap();
        upsert_budget_item(&c, "2026-12", "needs", "Seguros", "10").unwrap();
        assert_eq!(
            section_names(&c, "2026-12", "needs"),
            ["IBI", "Alquiler", "Comida", "Seguros"]
        );
        // Copying the plan to a new month keeps the manual order.
        upsert_budget_item(&c, "2027-01", "wants", "Extra", "1").unwrap();
        assert_eq!(
            section_names(&c, "2027-01", "needs"),
            ["IBI", "Alquiler", "Comida", "Seguros"]
        );
    }

    #[test]
    fn reorder_budget_items_rejects_mismatch_without_writing() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "10").unwrap();
        upsert_budget_item(&c, "2026-12", "needs", "Comida", "10").unwrap();
        for bad in [
            vec!["Alquiler".to_string()],
            vec!["Alquiler".to_string(), "Comida".to_string(), "IBI".to_string()],
            vec!["Alquiler".to_string(), "Alquiler".to_string()],
            vec!["Comida".to_string(), "Nope".to_string()],
        ] {
            assert!(reorder_budget_items(&c, "2026-12", "needs", &bad).is_err());
        }
        assert!(reorder_budget_items(&c, "2026-12", "nope", &["Alquiler".into(), "Comida".into()]).is_err());
        assert!(reorder_budget_items(&c, "2026-13", "needs", &["Alquiler".into(), "Comida".into()]).is_err());
        assert_eq!(section_names(&c, "2026-12", "needs"), ["Alquiler", "Comida"]);
    }

    #[test]
    fn sort_order_migration_backfills_from_rowid_without_changing_order() {
        let path = std::env::temp_dir().join(format!(
            "neifinance-core-test-sort-order-{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE transactions(\
                     id TEXT PRIMARY KEY, fingerprint TEXT UNIQUE NOT NULL, date TEXT NOT NULL, \
                     type TEXT NOT NULL, amount_cents INTEGER NOT NULL, category TEXT NOT NULL, \
                     note TEXT NOT NULL DEFAULT '', source TEXT NOT NULL, created_at TEXT NOT NULL, \
                     effective_date TEXT, section TEXT); \
                 CREATE TABLE budget_months(month TEXT PRIMARY KEY); \
                 CREATE TABLE budget_items(\
                     id TEXT PRIMARY KEY, month TEXT NOT NULL, section TEXT NOT NULL, \
                     name TEXT NOT NULL, planned_cents INTEGER NOT NULL CHECK(planned_cents>=0));",
            )
            .unwrap();
            c.execute("INSERT INTO budget_months VALUES ('2026-12')", []).unwrap();
            for (id, name) in [("a", "IBI"), ("b", "Alquiler"), ("c", "Comida")] {
                c.execute(
                    "INSERT INTO budget_items VALUES (?1, '2026-12', 'needs', ?2, 1000)",
                    params![id, name],
                )
                .unwrap();
            }
        }
        let c = open_db(&path).unwrap();
        assert_eq!(section_names(&c, "2026-12", "needs"), ["IBI", "Alquiler", "Comida"]);
        reorder_budget_items(&c, "2026-12", "needs", &["Comida".into(), "IBI".into(), "Alquiler".into()]).unwrap();
        assert_eq!(section_names(&c, "2026-12", "needs"), ["Comida", "IBI", "Alquiler"]);
        drop(c);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn merge_appends_items_after_existing_in_source_order() {
        let dir = backup_temp_dir("merge-order");
        let dest_path = dir.join("dest.db");
        let src_path = dir.join("src.db");
        {
            let c = open_db(&dest_path).unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "750").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Comida", "300").unwrap();
            reorder_budget_items(&c, "2026-12", "needs", &["Comida".into(), "Alquiler".into()]).unwrap();
        }
        {
            let c = open_db(&src_path).unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "999").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Hipoteca", "100").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "IBI", "40").unwrap();
            reorder_budget_items(&c, "2026-12", "needs", &["IBI".into(), "Hipoteca".into(), "Alquiler".into()]).unwrap();
        }
        let dest = open_db(&dest_path).unwrap();
        merge_backup(&dest, &src_path).unwrap();
        assert_eq!(
            section_names(&dest, "2026-12", "needs"),
            ["Comida", "Alquiler", "IBI", "Hipoteca"]
        );
        drop(dest);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_settings_budget_sort_defaults_legacy_and_rejects_invalid() {
        let dir = std::env::temp_dir().join(format!("neifinance-ui-sort-test-{}", std::process::id()));
        let path = dir.join("ui-settings.json");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Legacy file without budget_sort loads empty (every section manual).
        std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();
        let legacy = load_ui_settings_from(&path).unwrap();
        assert!(legacy.budget_sort.is_empty());
        let mut custom = UiSettings::default();
        custom.budget_sort.insert("needs".to_string(), "real-desc".to_string());
        save_ui_settings_to(&path, &custom).unwrap();
        assert_eq!(load_ui_settings_from(&path).unwrap(), custom);
        for bad in [
            { let mut s = custom.clone(); s.budget_sort.insert("needs".into(), "random".into()); s },
            { let mut s = custom.clone(); s.budget_sort.insert("nope".into(), "manual".into()); s },
        ] {
            assert!(save_ui_settings_to(&path, &bad).is_err());
            assert_eq!(load_ui_settings_from(&path).unwrap(), custom);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_countable_is_section_not_category() {
        let c = open_db_in_memory();
        add_transaction(&c, &tx_sectioned("2026-12-01", "expense", "97", "telefono", "non_countable"), "agent").unwrap();
        add_transaction(&c, &tx("2026-12-02", "expense", "5", "No contable"), "agent").unwrap();
        let s = summary(&c).unwrap();
        assert_eq!((s.expense_cents, s.count), (500, 1)); // la categoría mágica ya no excluye
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.non_countable.expense_cents, 9700);
        assert_eq!(v.non_countable.movements[0].concept, "telefono");
        assert_eq!(v.unassigned.len(), 1);
        assert_eq!(v.unassigned[0].concept, "No contable");
    }

    #[test]
    fn incoherent_legacy_row_falls_to_unassigned_not_otros() {
        let c = open_db_in_memory();
        let mut cafe = tx_sectioned("2026-12-01", "expense", "5", "Cafe", "needs");
        cafe.category = None;
        add_transaction(&c, &cafe, "agent").unwrap();
        c.execute("UPDATE transactions SET section = 'ingresos'", []).unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.unassigned.len(), 1);
        assert!(!v.items.iter().any(|i| i.name == "Otros"));
    }

    #[test]
    fn dated_view_edge_tx_reclassified_but_real_view_totals_hold() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "needs", "Ryuu", "50").unwrap();
        // Enero tiene su propio plan almacenado, con Ryuu como wants.
        upsert_budget_item(&c, "2027-01", "needs", "Ryuu", "50").unwrap();
        delete_budget_item(&c, "2027-01", "needs", "Ryuu").unwrap();
        upsert_budget_item(&c, "2027-01", "wants", "Ryuu", "50").unwrap();
        let mut t = tx_sectioned("2026-12-31", "expense", "40", "Ryuu", "needs");
        t.effective_date = Some("2027-01-05".into());
        // La categoría «Ryuu» de needs no existe en el mes efectivo (enero):
        // con el modelo nuevo el movimiento entra sin categoría («Otros»)
        // en ambas vistas, y el total de needs no se mueve.
        t.category = None;
        add_transaction(&c, &t, "agent").unwrap();
        let real = budget_view(&c, "2026-12").unwrap();
        assert_eq!(real.items.iter().find(|i| i.name == "Ryuu").unwrap().real_cents, 0);
        assert_eq!(
            real.items.iter().find(|i| i.section == "needs" && i.name == "Otros").unwrap().real_cents,
            4000
        );
        let dated = budget_view_dated(&c, "2027-01", true).unwrap();
        let otros = dated.items.iter().find(|i| i.section == "needs" && i.name == "Otros").unwrap();
        assert_eq!(otros.real_cents, 4000);
        assert_eq!(dated.items.iter().find(|i| i.section == "wants").unwrap().real_cents, 0);
    }

    fn seed_month(c: &Connection, month: &str, salary_cents: i64) {
        c.execute("INSERT INTO budget_months (month) VALUES (?1)", params![month])
            .unwrap();
        if salary_cents > 0 {
            seed_item(
                c,
                &budget_item_id(month, "ingresos", "Sueldo"),
                month,
                "ingresos",
                "Sueldo",
                salary_cents,
            );
        }
    }

    fn seed_item(
        c: &Connection,
        id: &str,
        month: &str,
        section: &str,
        name: &str,
        planned_cents: i64,
    ) {
        c.execute(
            "INSERT INTO budget_items (id, month, section, name, planned_cents) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, month, section, name, planned_cents],
        )
        .unwrap();
    }

    fn budget_count(c: &Connection, table: &str, month: Option<&str>) -> i64 {
        match month {
            Some(m) => c
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE month = ?1"),
                    params![m],
                    |r| r.get(0),
                )
                .unwrap(),
            None => c
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap(),
        }
    }

    #[test]
    fn budget_view_empty_is_zero_and_reads_do_not_write() {
        let c = open_db_in_memory();
        let v = budget_view(&c, "2027-01").unwrap();
        assert_eq!(v.month, "2027-01");
        assert_eq!(v.planned_income_cents, 0);
        assert!(v.items.is_empty());
        assert!(v.unassigned.is_empty());
        assert_eq!(v.buckets.len(), 3);
        for b in &v.buckets {
            assert_eq!(
                (b.target_cents, b.planned_cents, b.real_cents, b.consumed_pct, b.remaining_cents),
                (0, 0, 0, 0, 0),
                "{}",
                b.section
            );
        }
        // Reading never persists a month/item.
        assert_eq!(budget_count(&c, "budget_months", None), 0);
        assert_eq!(budget_count(&c, "budget_items", None), 0);
        // Bad month formats are rejected.
        for bad in ["2027-13", "2027-00", "2027-1", "0000-01", "27-01"] {
            assert!(budget_view(&c, bad).is_err(), "{bad}");
        }
        let now = current_month(&c).unwrap();
        assert_eq!(now.len(), 7);
        let expected: String = c
            .query_row("SELECT strftime('%Y-%m','now')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(now, expected);
    }

    #[test]
    fn budget_view_copies_previous_month_without_persisting() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        let v = budget_view(&c, "2027-01").unwrap();
        assert_eq!(v.planned_income_cents, 180000);
        assert_eq!(v.items.len(), 2); // Sueldo (seed) + Alquiler
        let alquiler = v.items.iter().find(|i| i.name == "Alquiler").unwrap();
        assert_eq!(alquiler.section, "needs");
        assert_eq!(alquiler.planned_cents, 75000);
        // The copy is in-memory only: no 2027-01 row was created.
        assert_eq!(budget_count(&c, "budget_months", Some("2027-01")), 0);
        assert_eq!(budget_count(&c, "budget_months", None), 1);
        assert_eq!(budget_count(&c, "budget_items", Some("2027-01")), 0);
    }

    #[test]
    fn budget_view_matches_real_by_normalized_category() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        add_transaction(&c, &tx_sectioned("2026-12-01", "income", "1800", "Sueldo", "ingresos"), "agent").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-02", "expense", "750", "  ALQUILER ", "needs"), "agent").unwrap();
        add_transaction(&c, &tx("2026-12-03", "expense", "10", "Comida"), "agent").unwrap();
        // A transaction from another month must not leak into the view.
        add_transaction(&c, &tx("2026-11-30", "expense", "99", "Comida"), "agent").unwrap();

        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.items.iter().find(|i| i.name == "Sueldo").unwrap().real_cents, 180000);
        let alquiler = v.items.iter().find(|i| i.name == "Alquiler").unwrap();
        assert_eq!(alquiler.real_cents, 75000);
        assert_eq!(v.unassigned.len(), 1);
        assert_eq!(v.unassigned[0].concept, "Comida");
        assert_eq!(v.unassigned[0].kind, "expense");
        assert_eq!(v.unassigned[0].date, "2026-12-03");
        assert_eq!(v.unassigned[0].amount_cents, 1000);
        // Detail movements carry the transaction id so the UI can jump to
        // the exact row in Movimientos (same-day rows may share the rest).
        let listed = list_transactions(&c, 10).unwrap();
        let by_date = |d: &str| listed.iter().find(|t| t.date == d).unwrap().id.clone();
        assert_eq!(alquiler.movements[0].id, by_date("2026-12-02"));
        assert_eq!(v.unassigned[0].id, by_date("2026-12-03"));
    }

    #[test]
    fn non_countable_section_never_counts_and_warns_only_when_unbalanced() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        add_transaction(&c, &tx_sectioned("2026-12-01", "income", "1800", "Sueldo", "ingresos"), "agent").unwrap();
        // Pass-through pair (free categories, section non_countable) plus a
        // November leg that must not leak into December's balance.
        add_transaction(&c, &tx_sectioned("2026-12-03", "income", "100", "telefono", "non_countable"), "agent").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-04", "expense", "97", "telefono", "non_countable"), "agent").unwrap();
        add_transaction(&c, &tx_sectioned("2026-11-30", "income", "50", "telefono", "non_countable"), "agent").unwrap();

        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.items.iter().find(|i| i.name == "Sueldo").unwrap().real_cents, 180000);
        assert!(v.unassigned.is_empty(), "non-countable must not land in Sin asignar");
        assert_eq!(v.items.iter().find(|i| i.name == "Alquiler").unwrap().real_cents, 0);
        assert_eq!(v.non_countable.income_cents, 10000);
        assert_eq!(v.non_countable.expense_cents, 9700);
        assert_eq!(v.non_countable.difference_cents, 300);
        assert_eq!(v.non_countable.movements.len(), 2);
        assert_eq!(v.non_countable.movements[0].kind, "income");
        assert_eq!(v.non_countable.movements[1].kind, "expense");
        let listed = list_transactions(&c, 10).unwrap();
        let by_date = |d: &str| listed.iter().find(|t| t.date == d).unwrap().id.clone();
        assert_eq!(v.non_countable.movements[0].id, by_date("2026-12-03"));
        assert_eq!(v.non_countable.movements[1].id, by_date("2026-12-04"));

        // Global summary excludes them entirely, count included.
        let s = summary(&c).unwrap();
        assert_eq!((s.income_cents, s.expense_cents, s.count), (180000, 0, 1));

        // Balancing the December legs silences the warning (difference 0).
        add_transaction(&c, &tx_sectioned("2026-12-05", "expense", "3", "telefono", "non_countable"), "agent").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.non_countable.difference_cents, 0);
    }

    #[test]
    fn effective_date_moves_the_counted_month_only_in_effective_mode() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-11", 180000);
        seed_month(&c, "2026-12", 180000);
        // December salary paid 29 Nov, effective 1 Dec.
        let mut sueldo = tx_sectioned("2026-11-29", "income", "1800", "Sueldo", "ingresos");
        sueldo.effective_date = Some("2026-12-01".into());
        add_transaction(&c, &sueldo, "agent").unwrap();
        // Dedupe still keys on the real date: same row again = Duplicate.
        assert!(matches!(
            add_transaction(&c, &sueldo, "agent").unwrap(),
            AddOutcome::Duplicate(_)
        ));
        // Invalid effective date is rejected before anything is written.
        let mut bad = tx("2026-11-30", "income", "1", "Sueldo");
        bad.effective_date = Some("2026-13-01".into());
        assert!(add_transaction(&c, &bad, "agent").is_err());

        // Real mode (MCP default): counts in November.
        let sueldo_real = |v: &BudgetView| v.items.iter().find(|i| i.name == "Sueldo").unwrap().real_cents;
        assert_eq!(sueldo_real(&budget_view(&c, "2026-11").unwrap()), 180000);
        assert_eq!(sueldo_real(&budget_view(&c, "2026-12").unwrap()), 0);
        // Effective mode: counts in December; the movement carries both dates.
        let dec = budget_view_dated(&c, "2026-12", true).unwrap();
        assert_eq!(sueldo_real(&dec), 180000);
        assert_eq!(sueldo_real(&budget_view_dated(&c, "2026-11", true).unwrap()), 0);
        assert_eq!(
            list_transaction_months(&c, true).unwrap(),
            vec!["2026-12".to_string()]
        );
        assert_eq!(
            list_transaction_months(&c, false).unwrap(),
            vec!["2026-11".to_string()]
        );
        // Listed transaction exposes the effective date; delete/restore round-trips it.
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed[0].effective_date.as_deref(), Some("2026-12-01"));
        let deleted = delete_transaction(&c, &listed[0].id).unwrap();
        assert_eq!(deleted.tx.effective_date.as_deref(), Some("2026-12-01"));
        restore_transaction(&c, &deleted).unwrap();
        assert_eq!(list_transactions(&c, 10).unwrap()[0].effective_date.as_deref(), Some("2026-12-01"));
        // Update can clear it back to the real date.
        let mut cleared = tx_sectioned("2026-11-29", "income", "1800", "Sueldo", "ingresos");
        cleared.effective_date = None;
        let updated = update_transaction(&c, &listed[0].id, &cleared).unwrap();
        assert_eq!(updated.effective_date, None);
    }

    #[test]
    fn budget_view_item_movements_are_the_contributing_transactions() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Supermercado", 30000);
        let mut t1 = tx_sectioned("2026-12-03", "expense", "41,20", "Supermercado", "needs");
        t1.note = "Mercadona".into();
        let mut t2 = tx_sectioned("2026-12-17", "expense", "26,00", "Supermercado", "needs");
        t2.note = "Mercadona".into();
        let mut t3 = tx_sectioned("2026-12-10", "expense", "53,20", "Supermercado", "needs");
        t3.note = "Supeco".into();
        add_transaction(&c, &t1, "agent").unwrap();
        add_transaction(&c, &t2, "agent").unwrap();
        add_transaction(&c, &t3, "agent").unwrap();
        // Incoherent kind and other month must not leak into the breakdown.
        add_transaction(&c, &tx("2026-12-05", "income", "9", "Supermercado"), "agent").unwrap();
        add_transaction(&c, &tx("2026-11-03", "expense", "41,20", "Supermercado"), "agent").unwrap();

        let v = budget_view(&c, "2026-12").unwrap();
        let item = v.items.iter().find(|i| i.name == "Supermercado").unwrap();
        assert_eq!(item.real_cents, 12040);
        let got: Vec<(&str, &str, i64)> = item
            .movements
            .iter()
            .map(|m| (m.date.as_str(), m.note.as_str(), m.amount_cents))
            .collect();
        assert_eq!(
            got,
            [
                ("2026-12-03", "Mercadona", 4120),
                ("2026-12-10", "Supeco", 5320),
                ("2026-12-17", "Mercadona", 2600),
            ]
        );
        assert!(item.movements.iter().all(|m| m.category.as_deref() == Some("Supermercado")));
        assert_eq!(
            item.movements.iter().map(|m| m.amount_cents).sum::<i64>(),
            item.real_cents
        );
    }

    #[test]
    fn budget_view_bucket_targets_pct_and_remaining() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 200000);
        seed_item(&c, "e1", "2026-12", "ingresos", "Extras", 25000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        add_transaction(&c, &tx_sectioned("2026-12-02", "expense", "562,50", "Alquiler", "needs"), "agent").unwrap();

        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.planned_income_cents, 225000); // Sueldo (seed) + Extras
        let bucket = |s: &str| v.buckets.iter().find(|b| b.section == s).unwrap();
        let needs = bucket("needs");
        assert_eq!(needs.target_cents, 112500);
        assert_eq!(needs.planned_cents, 75000);
        assert_eq!(needs.real_cents, 56250);
        assert_eq!(needs.consumed_pct, 50);
        assert_eq!(needs.remaining_cents, 56250);
        let wants = bucket("wants");
        assert_eq!(wants.target_cents, 67500);
        assert_eq!(wants.consumed_pct, 0);
        assert_eq!(wants.remaining_cents, 67500);
        let savings = bucket("savings");
        assert_eq!(savings.target_cents, 45000);
        assert_eq!(savings.remaining_cents, 45000);
    }

    #[test]
    fn bucket_targets_editable_global_must_sum_100_and_default_50_30_20() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 200000);
        // Default before any edit.
        assert_eq!(
            bucket_targets(&c).unwrap(),
            BucketTargets { needs_pct: 50, wants_pct: 30, savings_pct: 20 }
        );
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.buckets[0].target_pct, 50);

        set_bucket_targets(&c, &BucketTargets { needs_pct: 60, wants_pct: 25, savings_pct: 15 }).unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        let bucket = |s: &str| v.buckets.iter().find(|b| b.section == s).unwrap();
        assert_eq!((bucket("needs").target_pct, bucket("needs").target_cents), (60, 120000));
        assert_eq!((bucket("wants").target_pct, bucket("wants").target_cents), (25, 50000));
        assert_eq!((bucket("savings").target_pct, bucket("savings").target_cents), (15, 30000));

        // Sum != 100 and out-of-range are rejected without writing.
        for bad in [
            BucketTargets { needs_pct: 60, wants_pct: 25, savings_pct: 14 },
            BucketTargets { needs_pct: 101, wants_pct: 0, savings_pct: -1 },
        ] {
            assert!(validate_bucket_targets(&bad).is_err(), "{bad:?}");
            assert!(set_bucket_targets(&c, &bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            bucket_targets(&c).unwrap(),
            BucketTargets { needs_pct: 60, wants_pct: 25, savings_pct: 15 }
        );
    }

    #[test]
    fn budget_view_incoherent_kind_falls_to_unassigned() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        // Income named like an expense concept: not the concept, not salary.
        add_transaction(&c, &tx("2026-12-02", "income", "750", "Alquiler"), "agent").unwrap();
        // Expense named "Sueldo": salary real requires income kind.
        add_transaction(&c, &tx("2026-12-03", "expense", "1800", "Sueldo"), "agent").unwrap();

        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.items.iter().find(|i| i.name == "Sueldo").unwrap().real_cents, 0);
        assert_eq!(v.items.iter().find(|i| i.name == "Alquiler").unwrap().real_cents, 0);
        assert_eq!(v.unassigned.len(), 2);
        let income_mv = v
            .unassigned
            .iter()
            .find(|g| g.kind == "income" && g.concept == "Alquiler")
            .unwrap();
        assert_eq!(income_mv.amount_cents, 75000);
        let sueldo_mv = v
            .unassigned
            .iter()
            .find(|g| g.kind == "expense" && g.concept == "Sueldo")
            .unwrap();
        assert_eq!(sueldo_mv.amount_cents, 180000);
    }

    #[test]
    fn unassigned_is_flat_and_keeps_every_movement() {
        let c = open_db_in_memory();
        add_transaction(&c, &tx("2026-12-01", "expense", "10", "Comida"), "agent").unwrap();
        add_transaction(&c, &tx("2026-12-02", "expense", "5", "  COMIDA "), "agent").unwrap();
        add_transaction(&c, &tx("2026-12-03", "income", "7", "comida"), "agent").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.unassigned.len(), 3);
        let total = |kind: &str| {
            v.unassigned.iter().filter(|g| g.kind == kind).map(|g| g.amount_cents).sum::<i64>()
        };
        assert_eq!((total("expense"), total("income")), (1500, 700));
    }

    #[test]
    fn ingresos_real_matches_by_normalized_name() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "e1", "2026-12", "ingresos", "Bonus", 20000);
        add_transaction(&c, &tx_sectioned("2026-12-05", "income", "150", "  BONUS ", "ingresos"), "agent").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.items.iter().find(|i| i.name == "Bonus").unwrap().real_cents, 15000);
        assert!(v.unassigned.is_empty());
    }

    #[test]
    fn ensure_copies_nearest_of_several_prior_months() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-10", 100000);
        seed_item(&c, "a", "2026-10", "needs", "Alquiler", 60000);
        seed_month(&c, "2026-12", 200000);
        seed_item(&c, "b", "2026-12", "needs", "Alquiler", 80000);
        seed_item(&c, "c", "2026-12", "wants", "Ocio", 10000);
        let v = budget_view(&c, "2027-01").unwrap();
        assert_eq!(v.planned_income_cents, 200000);
        assert_eq!(v.items.len(), 3); // Sueldo + Alquiler + Ocio, from 2026-12
        // Writing materializes the copy from 2026-12 (nearest), not 2026-10.
        upsert_budget_item(&c, "2027-01", "ingresos", "Sueldo", "2100").unwrap();
        let v = budget_view(&c, "2027-01").unwrap();
        assert_eq!(v.planned_income_cents, 210000);
        let alquiler = v.items.iter().find(|i| i.name == "Alquiler").unwrap();
        assert_eq!(alquiler.planned_cents, 80000);
        assert_eq!(budget_count(&c, "budget_items", Some("2027-01")), 3);
        assert_eq!(budget_count(&c, "budget_months", Some("2026-11")), 0);
    }

    #[test]
    fn upsert_delete_persist_and_copy_only_on_write() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        // Merely viewing January persists nothing.
        let _ = budget_view(&c, "2027-01").unwrap();
        assert_eq!(budget_count(&c, "budget_months", Some("2027-01")), 0);
        // A planned amount accepts exact zero (unlike expense amounts).
        upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "0,00").unwrap();
        assert_eq!(budget_view(&c, "2026-12").unwrap().planned_income_cents, 0);
        upsert_budget_item(&c, "2027-01", "ingresos", "Sueldo", "1900").unwrap();
        assert_eq!(budget_count(&c, "budget_months", Some("2027-01")), 1);
        let v = budget_view(&c, "2027-01").unwrap();
        assert_eq!(v.planned_income_cents, 190000);
        assert_eq!(v.items.len(), 2); // Sueldo + Alquiler
        assert!(v.items.iter().any(|i| i.name == "Alquiler"));
        // Upsert: new item, then same normalized name updates in place.
        upsert_budget_item(&c, "2027-01", "needs", "Comida", "300").unwrap();
        upsert_budget_item(&c, "2027-01", "needs", "  COMIDA ", "350,50").unwrap();
        let v = budget_view(&c, "2027-01").unwrap();
        let comida: Vec<_> = v.items.iter().filter(|i| normalize(&i.name) == "comida").collect();
        assert_eq!(comida.len(), 1);
        assert_eq!(comida[0].planned_cents, 35050);
        // Delete affects only that month.
        delete_budget_item(&c, "2027-01", "needs", "comida").unwrap();
        assert_eq!(budget_view(&c, "2027-01").unwrap().items.len(), 2);
        assert_eq!(budget_view(&c, "2026-12").unwrap().items.len(), 2);
        delete_budget_item(&c, "2027-01", "needs", "comida").unwrap();
    }

    #[test]
    fn upsert_rejects_bad_input_without_writing() {
        let c = open_db_in_memory();
        seed_month(&c, "2026-12", 180000);
        seed_item(&c, "i1", "2026-12", "needs", "Alquiler", 75000);
        // Cross-section duplicate in the stored month.
        assert!(upsert_budget_item(&c, "2026-12", "wants", " ALQUILER ", "10").is_err());
        // Cross-section duplicate against the copied plan: nothing persisted.
        assert!(upsert_budget_item(&c, "2027-01", "wants", "alquiler", "10").is_err());
        assert_eq!(budget_count(&c, "budget_months", Some("2027-01")), 0);
        // "Sueldo" is an ordinary concept name now: only bad section,
        // empty name or bad amount are rejected.
        for (section, name, amount) in [
            ("fun", "X", "10"),
            ("needs", "   ", "10"),
            ("needs", "X", "abc"),
        ] {
            assert!(
                upsert_budget_item(&c, "2026-12", section, name, amount).is_err(),
                "{section} {name} {amount}"
            );
        }
        assert_eq!(budget_count(&c, "budget_items", Some("2026-12")), 2); // Sueldo (seed) + Alquiler
        for bad in ["-5", "1.234", "", "abc"] {
            assert!(upsert_budget_item(&c, "2027-02", "ingresos", "Sueldo", bad).is_err(), "{bad}");
        }
        assert_eq!(budget_count(&c, "budget_months", Some("2027-02")), 0);
        assert!(upsert_budget_item(&c, "2027-13", "ingresos", "Sueldo", "10").is_err());
    }

    #[test]
    fn budget_item_plan_accepts_exact_zero_in_every_section() {
        let c = open_db_in_memory();
        // Exact zero parses as a plan amount ("I don't know it yet"), like salary.
        for (section, name) in [
            ("ingresos", "Dietas"),
            ("needs", "Imprevistos"),
            ("wants", "Ocio"),
            ("savings", "Colchon"),
        ] {
            upsert_budget_item(&c, "2026-12", section, name, "0").unwrap();
            upsert_budget_item(&c, "2026-12", section, name, "0,00").unwrap();
        }
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.items.len(), 4);
        assert!(v.items.iter().all(|i| i.planned_cents == 0), "{:?}", v.items);
        // Anything that is not exact zero in valid format is still rejected,
        // and rejected writes leave no row behind.
        for bad in ["0,001", "-0", "abc", ""] {
            assert!(upsert_budget_item(&c, "2026-12", "needs", "X", bad).is_err(), "{bad}");
        }
        assert_eq!(budget_count(&c, "budget_items", Some("2026-12")), 4);
    }

    #[test]
    fn rename_budget_item_renames_everywhere_and_rejects_collisions() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "1350").unwrap();
        upsert_budget_item(&c, "2026-12", "ingresos", "Dietas", "100").unwrap();
        upsert_budget_item(&c, "2026-12", "needs", "Renta", "800").unwrap();
        // January copies December's plan; give its Sueldo its own amount.
        upsert_budget_item(&c, "2027-01", "ingresos", "Sueldo", "1400").unwrap();
        let dec_tx = match add_transaction(
            &c,
            &tx_sectioned("2026-12-10", "income", "1350", "Sueldo", "ingresos"),
            "agent",
        )
        .unwrap()
        {
            AddOutcome::Inserted(id) => id,
            _ => panic!("expected inserted"),
        };
        add_transaction(
            &c,
            &tx_sectioned("2027-01-10", "income", "1400", "Sueldo", "ingresos"),
            "agent",
        )
        .unwrap();
        upsert_equivalence(&c, "EMPRESA SA", "Sueldo", "ingresos").unwrap();

        rename_budget_item(&c, "ingresos", "sueldo", "Nómina").unwrap();

        let dec = budget_view(&c, "2026-12").unwrap();
        let nomina = dec.items.iter().find(|i| i.name == "Nómina").unwrap();
        assert_eq!((nomina.planned_cents, nomina.real_cents), (135000, 135000));
        let jan = budget_view(&c, "2027-01").unwrap();
        assert_eq!(
            jan.items.iter().find(|i| i.name == "Nómina").unwrap().planned_cents,
            140000
        );
        let listed = list_transactions(&c, 10).unwrap();
        assert!(listed.iter().all(|t| t.category.as_deref() == Some("Nómina")), "{listed:?}");
        assert!(listed.iter().any(|t| t.id == dec_tx)); // ids do not move
        let eqs = list_equivalences(&c).unwrap();
        assert_eq!(eqs.len(), 1);
        assert_eq!(eqs[0].category, "Nómina");

        // Taken names (same section or another) and unknown categories
        // error without writing anything.
        assert!(rename_budget_item(&c, "ingresos", "Nómina", "Dietas").is_err());
        assert!(rename_budget_item(&c, "ingresos", "Nómina", "renta").is_err());
        assert!(rename_budget_item(&c, "ingresos", "Inexistente", "X").is_err());
        assert!(rename_budget_item(&c, "ingresos", "Nómina", " ").is_err());
        let dec = budget_view(&c, "2026-12").unwrap();
        assert!(dec.items.iter().any(|i| i.name == "Nómina" && i.planned_cents == 135000));

        // A casing-only rename is the same category, not a collision.
        rename_budget_item(&c, "ingresos", "Nómina", "NÓMINA").unwrap();
        let dec = budget_view(&c, "2026-12").unwrap();
        assert!(dec.items.iter().any(|i| i.name == "NÓMINA"));
    }

    #[test]
    fn zero_plan_copies_to_next_month_applies_and_merges_from_backup() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "ingresos", "Dietas", "0").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-10", "income", "276,42", "Dietas", "ingresos"), "agent").unwrap();
        // Copy-on-write: writing January copies the zero plan verbatim.
        upsert_budget_item(&c, "2027-01", "wants", "Ocio", "1").unwrap();
        let jan = budget_view(&c, "2027-01").unwrap();
        assert_eq!(jan.items.iter().find(|i| i.name == "Dietas").unwrap().planned_cents, 0);

        // Backup taken now (planned 0) merges into a fresh DB as planned 0.
        let dir = backup_temp_dir("zero-plan");
        let backup = dir.join("backup.db");
        export_db(&c, &backup).unwrap();
        let dest = open_db(&dir.join("dest.db")).unwrap();
        let report = merge_backup(&dest, &backup).unwrap();
        assert_eq!(report.budget_items_inserted, 3); // Dietas Dec + Jan copy + Ocio Jan
        let merged = budget_view(&dest, "2026-12").unwrap();
        let dietas = merged.items.iter().find(|i| i.name == "Dietas").unwrap();
        assert_eq!((dietas.planned_cents, dietas.real_cents), (0, 27642));

        // apply_actuals is explicit (the UI confirm lists the change), so it
        // does fix a zero plan to the real amount when the user asks for it.
        let s = apply_actuals_to_plan(&c, "2026-12").unwrap();
        assert_eq!(s.updated_items, 1);
        let dec = budget_view(&c, "2026-12").unwrap();
        assert_eq!(dec.items.iter().find(|i| i.name == "Dietas").unwrap().planned_cents, 27642);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_db_migrates_budget_items_to_allow_zero_plan() {
        let path = std::env::temp_dir().join(format!(
            "neifinance-core-test-zero-plan-{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        // Pre-migration schema: planned_cents had CHECK(planned_cents>0).
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE budget_items(\
                     id TEXT PRIMARY KEY, \
                     month TEXT NOT NULL, \
                     section TEXT NOT NULL, \
                     name TEXT NOT NULL, \
                     planned_cents INTEGER NOT NULL CHECK(planned_cents>0)); \
                 INSERT INTO budget_items VALUES ('i1', '2026-12', 'needs', 'Alquiler', 75000);",
            )
            .unwrap();
        }
        let c = open_db(&path).unwrap();
        upsert_budget_item(&c, "2026-12", "ingresos", "Dietas", "0").unwrap();
        let v = budget_view(&c, "2026-12").unwrap();
        assert_eq!(v.items.len(), 2);
        let planned = |n: &str| v.items.iter().find(|i| i.name == n).unwrap().planned_cents;
        assert_eq!(planned("Alquiler"), 75000);
        assert_eq!(planned("Dietas"), 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn apply_actuals_fixes_plan_including_sueldo_and_invents_nothing_on_empty() {
        let c = open_db_in_memory();
        upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "1800").unwrap();
        upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "700").unwrap();
        upsert_budget_item(&c, "2026-12", "wants", "Ocio", "100").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-01", "income", "1750", "Sueldo", "ingresos"), "agent").unwrap();
        add_transaction(&c, &tx_sectioned("2026-12-02", "expense", "750", "Alquiler", "needs"), "agent").unwrap();
        add_transaction(&c, &tx("2026-12-03", "expense", "5", "Cafe"), "agent").unwrap();
        let s = apply_actuals_to_plan(&c, "2026-12").unwrap();
        // Sueldo (1800 → 1750) and Alquiler (700 → 750) change.
        assert_eq!(s.updated_items, 2);
        assert_eq!(s.unassigned_count, 1);
        let v = budget_view(&c, "2026-12").unwrap();
        let planned = |n: &str| v.items.iter().find(|i| i.name == n).unwrap().planned_cents;
        assert_eq!(planned("Sueldo"), 175000);
        assert_eq!(planned("Alquiler"), 75000);
        assert_eq!(planned("Ocio"), 10000);
        assert_eq!(v.items.len(), 3);
        // Second apply: planned already equals real, so nothing counts.
        let s2 = apply_actuals_to_plan(&c, "2026-12").unwrap();
        assert_eq!(s2.updated_items, 0);

        // Empty plan: no items invented, unassigned untouched.
        let c = open_db_in_memory();
        add_transaction(&c, &tx("2026-12-03", "expense", "5", "Cafe"), "agent").unwrap();
        let s = apply_actuals_to_plan(&c, "2026-12").unwrap();
        assert_eq!((s.updated_items, s.unassigned_count), (0, 1));
        assert!(budget_view(&c, "2026-12").unwrap().items.is_empty());
    }

    #[test]
    fn transaction_months_are_distinct_and_newest_first() {
        let c = open_db_in_memory();
        add_transaction(&c, &tx("2026-12-01", "expense", "10", "A"), "agent").unwrap();
        add_transaction(&c, &tx("2026-12-20", "expense", "11", "B"), "agent").unwrap();
        add_transaction(&c, &tx("2026-10-01", "expense", "12", "C"), "agent").unwrap();
        assert_eq!(
            list_transaction_months(&c, false).unwrap(),
            vec!["2026-12".to_string(), "2026-10".to_string()]
        );
    }

    #[test]
    fn equivalences_upsert_delete_idempotent_and_reject_empty_pattern() {
        let c = open_db_in_memory();
        upsert_equivalence(&c, "SEGCAIXA", "Seguro casa", "needs").unwrap();
        upsert_equivalence(&c, " segcaixa ", "Seguro casa", "needs").unwrap();
        let list = list_equivalences(&c).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].pattern, "SEGCAIXA");
        assert_eq!(list[0].category, "Seguro casa");
        assert_eq!(list[0].section, "needs");
        assert_eq!(
            list[0].id,
            equivalence_id_for_test("SEGCAIXA", "needs", "Seguro casa")
        );
        upsert_equivalence(&c, "SEGCAIXA", "Seguro casa", "wants").unwrap();
        assert_eq!(list_equivalences(&c).unwrap().len(), 2);
        assert!(upsert_equivalence(&c, "   ", "X", "needs").is_err());
        assert!(upsert_equivalence(&c, "X", "Y", "fun").is_err());
        delete_equivalence(&c, "segcaixa", "needs").unwrap();
        let list = list_equivalences(&c).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].section, "wants");
        delete_equivalence(&c, "segcaixa", "needs").unwrap();
        assert_eq!(list_equivalences(&c).unwrap().len(), 1);
    }

    #[test]
    fn equivalences_use_ingresos_and_sueldo_is_an_ordinary_concept() {
        let c = open_db_in_memory();
        upsert_equivalence(&c, "nomina", "Sueldo", "ingresos").unwrap();
        upsert_equivalence(&c, " salario ", "sueldo", "ingresos").unwrap();
        let list = list_equivalences(&c).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|e| e.section == "ingresos"));
        // The old pseudo-section is gone; any concept name is allowed.
        assert!(upsert_equivalence(&c, "x", "Nomina", "salary").is_err());
        assert!(validate_budget_section("salary").is_err());
        assert!(validate_budget_section("ingresos").is_ok());
        upsert_equivalence(&c, "z", "Sueldo", "needs").unwrap();
        delete_equivalence(&c, "nomina", "ingresos").unwrap();
        assert_eq!(list_equivalences(&c).unwrap().len(), 2);
    }

    fn equivalence_id_for_test(pattern: &str, section: &str, concept: &str) -> String {
        // fnv1a64 of normalize(pattern)|section|normalize(concept)
        let payload = format!("{}|{section}|{}", normalize(pattern), normalize(concept));
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in payload.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    #[test]
    fn budget_mutations_two_connections_interleaved_no_partial_state() {
        let path = std::env::temp_dir().join(format!(
            "neifinance-core-test-two-conn-{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let c1 = open_db(&path).unwrap();
        upsert_budget_item(&c1, "2026-12", "ingresos", "Sueldo", "1800").unwrap();
        upsert_budget_item(&c1, "2026-12", "needs", "Alquiler", "700").unwrap();
        add_transaction(&c1, &tx_sectioned("2026-12-01", "income", "1750", "Sueldo", "ingresos"), "agent").unwrap();
        add_transaction(&c1, &tx_sectioned("2026-12-02", "expense", "750", "Alquiler", "needs"), "agent").unwrap();
        let mut seg1 = tx_sectioned("2026-12-05", "expense", "100", "SEGCAIXA", "needs");
        seg1.category = None; // sin categoría ⇒ «Otros» de needs
        add_transaction(&c1, &seg1, "agent").unwrap();
        let mut seg2 = tx_sectioned("2026-12-06", "expense", "50", "SEGCAIXA", "needs");
        seg2.category = None;
        add_transaction(&c1, &seg2, "agent").unwrap();

        let c2 = open_db(&path).unwrap();
        // Interleave writers on both connections (BEGIN IMMEDIATE + busy_timeout
        // serialize them): whichever order wins, the final state is the same
        // and no write is ever half-applied.
        let worker = std::thread::spawn(move || {
            apply_actuals_to_plan(&c2, "2026-12").unwrap();
            upsert_budget_item(&c2, "2026-12", "needs", "Comida", "300").unwrap();
            c2
        });
        upsert_budget_item(&c1, "2026-12", "needs", "Seguro casa", "150").unwrap();
        let c2 = worker.join().unwrap();
        // A later apply on the other connection converges the plan either way.
        apply_actuals_to_plan(&c2, "2026-12").unwrap();

        let v = budget_view(&c1, "2026-12").unwrap();
        let planned = |n: &str| v.items.iter().find(|i| i.name == n).unwrap().planned_cents;
        let real = |n: &str| v.items.iter().find(|i| i.name == n).unwrap().real_cents;
        assert_eq!((planned("Sueldo"), real("Sueldo")), (175000, 175000));
        assert_eq!((planned("Alquiler"), real("Alquiler")), (75000, 75000));
        assert_eq!((planned("Seguro casa"), real("Seguro casa")), (15000, 0));
        assert_eq!(v.items.iter().find(|i| i.section == "needs" && i.name == "Otros").unwrap().real_cents, 15000);
        assert_eq!(planned("Comida"), 30000);
        assert!(v.unassigned.is_empty());
        let listed = list_transactions(&c1, 10).unwrap();
        assert_eq!(listed.len(), 4);
        assert!(list_equivalences(&c1).unwrap().is_empty());
        drop(c1);
        drop(c2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn update_transaction_recomputes_fingerprint_and_rejects_collision() {
        let c = open_db_in_memory();
        let a = tx("2026-12-09", "expense", "12,50", "Comida");
        let AddOutcome::Inserted(id_a) = add_transaction(&c, &a, "manual").unwrap() else {
            panic!("insert a");
        };
        let b = tx("2026-12-09", "expense", "3", "Cafe");
        let AddOutcome::Inserted(id_b) = add_transaction(&c, &b, "agent").unwrap() else {
            panic!("insert b");
        };
        // Update a -> different content: new id, source/created_at preserved.
        let upd = NewTx { amount: "20".into(), note: "Super".into(), ..a.clone() };
        let updated = update_transaction(&c, &id_a, &upd).unwrap();
        assert_ne!(updated.id, id_a);
        assert_eq!(updated.amount_cents, 2000);
        assert_eq!(updated.source, "manual");
        // Re-adding the updated content dedupes against the new fingerprint.
        assert!(matches!(
            add_transaction(&c, &upd, "agent").unwrap(),
            AddOutcome::Duplicate(id) if id == updated.id
        ));
        assert_eq!(summary(&c).unwrap().count, 2);
        // Updating b onto a's new content collides with a different row: no write.
        assert!(update_transaction(&c, &id_b, &upd).is_err());
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().any(|t| t.id == id_b && t.amount_cents == 300));
        // Unknown id and invalid content fail too.
        assert!(update_transaction(&c, "nope", &upd).is_err());
        let bad = NewTx { amount: "abc".into(), ..a.clone() };
        assert!(update_transaction(&c, &updated.id, &bad).is_err());
    }

    #[test]
    fn delete_then_restore_transaction_roundtrip() {
        let c = open_db_in_memory();
        let a = tx("2026-12-09", "expense", "12,50", "Comida");
        let AddOutcome::Inserted(id) = add_transaction(&c, &a, "agent").unwrap() else {
            panic!("insert");
        };
        let deleted = delete_transaction(&c, &id).unwrap();
        assert_eq!(deleted.tx.id, id);
        assert_eq!(deleted.tx.amount_cents, 1250);
        assert_eq!(deleted.tx.source, "agent");
        assert!(!deleted.created_at.is_empty());
        assert_eq!(summary(&c).unwrap().count, 0);
        assert!(delete_transaction(&c, &id).is_err());

        // Forged restore: id is not the payload's fingerprint -> Err, no write.
        let mut forged = deleted.clone();
        forged.tx.id = "ffffffffffffffff".into();
        assert!(restore_transaction(&c, &forged).is_err());
        assert_eq!(summary(&c).unwrap().count, 0);

        restore_transaction(&c, &deleted).unwrap();
        assert_eq!(summary(&c).unwrap().count, 1);
        let created: String = c
            .query_row("SELECT created_at FROM transactions WHERE id = ?1", params![id], |r| r.get(0))
            .unwrap();
        assert_eq!(created, deleted.created_at);
        // Second restore errors; the updated content dedupes against it.
        assert!(restore_transaction(&c, &deleted).is_err());
        assert!(matches!(
            add_transaction(&c, &a, "manual").unwrap(),
            AddOutcome::Duplicate(existing) if existing == id
        ));
        assert_eq!(summary(&c).unwrap().count, 1);
    }

    #[test]
    fn portfolio_add_list_totals_by_section() {
        let conn = open_db(&Path::new(":memory:")).unwrap();
        assert_eq!(portfolio_view(&conn).unwrap().total_cents, 0); // tabla vacía: ceros, sin NaN
        let a = add_portfolio_item(&conn, "savings", "Banco", "Fondo emergencia", 200_000).unwrap();
        let b = add_portfolio_item(&conn, "investments", "MyInvestor", "MSCI World", 30_000).unwrap();
        let c = add_portfolio_item(&conn, "investments", "Indexa", "Renta fija", 70_000).unwrap();
        let v = portfolio_view(&conn).unwrap();
        assert_eq!(v.total_cents, 300_000);
        assert_eq!(v.savings_cents, 200_000);
        assert_eq!(v.investments_cents, 100_000);
        assert_eq!(v.items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![a.id, b.id, c.id]); // orden de inserción
        assert_eq!(v.items[1].entity, "MyInvestor");
    }

    #[test]
    fn portfolio_update_moves_section_and_delete_returns_item() {
        let conn = open_db(&Path::new(":memory:")).unwrap();
        let b = add_portfolio_item(&conn, "investments", "MyInvestor", "MSCI World", 30_000).unwrap();
        // Mover de bloque editando la sección recalcula totales de ambos bloques.
        let moved = update_portfolio_item(&conn, b.id, "savings", "MyInvestor", "MSCI World", 50_000).unwrap();
        assert_eq!(moved.section, "savings");
        assert_eq!(moved.amount_cents, 50_000);
        let v = portfolio_view(&conn).unwrap();
        assert_eq!((v.savings_cents, v.investments_cents, v.total_cents), (50_000, 0, 50_000));
        // Update/delete de id inexistente: error legible, nunca ok silencioso.
        assert!(update_portfolio_item(&conn, 999, "savings", "X", "Y", 1).is_err());
        assert!(delete_portfolio_item(&conn, 999).is_err());
        // Delete devuelve la partida borrada.
        let gone = delete_portfolio_item(&conn, b.id).unwrap();
        assert_eq!(gone, moved);
        assert_eq!(portfolio_view(&conn).unwrap().items.len(), 0);
    }

    #[test]
    fn portfolio_validation_rejects_without_writing() {
        let conn = open_db(&Path::new(":memory:")).unwrap();
        for (section, entity, concept, cents) in [
            ("crypto", "E", "C", 100),
            ("savings", "   ", "C", 100),
            ("savings", "E", "", 100),
            ("investments", "E", "C", 0),
            ("investments", "E", "C", -5),
        ] {
            assert!(add_portfolio_item(&conn, section, entity, concept, cents).is_err(),
                "must reject {section:?} {entity:?} {concept:?} {cents}");
        }
        assert_eq!(portfolio_view(&conn).unwrap().items.len(), 0);
        // Recorte (trim) al guardar y texto literal con HTML/comillas.
        let it = add_portfolio_item(&conn, "savings", "  Banco X  ", "<b>Colchón</b>", 100).unwrap();
        assert_eq!(it.entity, "Banco X");
        assert_eq!(it.concept, "<b>Colchón</b>");
    }

    fn backup_temp_path(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "neifinance-backup-{tag}-{}-{tag}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn export_then_inspect_roundtrip_keeps_everything() {
        let src = backup_temp_path("roundtrip-src");
        let dest = backup_temp_path("roundtrip-dest");
        let before = {
            let c = open_db(&src).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "manual").unwrap();
            add_portfolio_item(&c, "savings", "Banco", "Fondo", 200_000).unwrap();
            let counts = db_counts(&c).unwrap();
            export_db(&c, &dest).unwrap();
            counts
        };
        assert_eq!(before.transactions, 1);
        assert_eq!(before.tx_min_date.as_deref(), Some("2026-12-09"));
        assert_eq!(before.tx_max_date.as_deref(), Some("2026-12-09"));
        assert_eq!(before.portfolio_items, 1);
        assert_eq!(inspect_backup(&dest).unwrap(), before);
        // The exported file is a usable DB with the rows intact, not just counts.
        let opened = open_db(&dest).unwrap();
        let listed = list_transactions(&opened, 10).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].amount_cents, 1250);
        assert_eq!(portfolio_view(&opened).unwrap().total_cents, 200_000);
        drop(opened);
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_file(&dest);
    }

    #[test]
    fn export_failure_leaves_previous_destination_intact() {
        let c = open_db_in_memory();
        add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "manual").unwrap();
        // Destination directory does not exist: Err and no file left behind.
        let missing = std::env::temp_dir()
            .join(format!("neifinance-backup-no-dir-{}", std::process::id()))
            .join("export.db");
        let _ = std::fs::remove_dir_all(missing.parent().unwrap());
        assert!(export_db(&c, &missing).is_err());
        assert!(!missing.exists());
        // Pre-existing destination: a failure (rename onto an existing
        // directory) leaves the sentinel byte-for-byte intact. (Unique temp
        // names are no longer predictable, so the rename target blocks.)
        let dest = backup_temp_path("failure-dest");
        std::fs::create_dir_all(&dest).unwrap();
        let sentinel = dest.join("sentinel.txt");
        std::fs::write(&sentinel, b"SENTINEL").unwrap();
        assert!(export_db(&c, &dest).is_err());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"SENTINEL");
        std::fs::remove_dir_all(&dest).unwrap();
        // Unblocked, the same export creates the destination atomically.
        export_db(&c, &dest).unwrap();
        assert_eq!(inspect_backup(&dest).unwrap().transactions, 1);
        let _ = std::fs::remove_file(&dest);
    }

    #[test]
    fn inspect_rejects_corrupt_and_missing_transactions() {
        // Random text is not a database.
        let bad = backup_temp_path("bad-text");
        std::fs::write(&bad, b"definitely not sqlite, just some random text bytes").unwrap();
        assert!(inspect_backup(&bad).is_err());
        let _ = std::fs::remove_file(&bad);

        // Valid SQLite without the transactions table.
        let no_tx = backup_temp_path("no-tx");
        {
            let c = Connection::open(&no_tx).unwrap();
            c.execute_batch("CREATE TABLE dummy (x TEXT)").unwrap();
        }
        assert!(inspect_backup(&no_tx).is_err());
        // Read-only inspection created no tables in the foreign file.
        {
            let c = Connection::open(&no_tx).unwrap();
            let n: i64 = c
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1);
        }
        let _ = std::fs::remove_file(&no_tx);

        // Minimal hand-made schema: transactions only, the other four tables
        // absent count as 0.
        let minimal = backup_temp_path("minimal");
        {
            let c = Connection::open(&minimal).unwrap();
            c.execute_batch(
                "CREATE TABLE transactions(\
                     id TEXT PRIMARY KEY, fingerprint TEXT UNIQUE NOT NULL, \
                     date TEXT NOT NULL, type TEXT NOT NULL, \
                     amount_cents INTEGER NOT NULL CHECK(amount_cents>0), \
                     category TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', \
                     source TEXT NOT NULL, created_at TEXT NOT NULL); \
                 INSERT INTO transactions VALUES \
                     ('fp1','fp1','2026-01-02','expense',500,'X','','agent',\
                      '2026-01-02T00:00:00.000Z')",
            )
            .unwrap();
        }
        let info = inspect_backup(&minimal).unwrap();
        assert_eq!(info.transactions, 1);
        assert_eq!(info.tx_min_date.as_deref(), Some("2026-01-02"));
        assert_eq!(info.tx_max_date.as_deref(), Some("2026-01-02"));
        assert_eq!(
            (info.budget_months, info.budget_items, info.equivalences, info.portfolio_items),
            (0, 0, 0, 0)
        );
        let _ = std::fs::remove_file(&minimal);

        // An optional table that exists but lacks expected columns is rejected.
        let bad_cols = backup_temp_path("bad-cols");
        {
            let c = Connection::open(&bad_cols).unwrap();
            c.execute_batch(
                "CREATE TABLE transactions(\
                     id TEXT PRIMARY KEY, fingerprint TEXT UNIQUE NOT NULL, \
                     date TEXT NOT NULL, type TEXT NOT NULL, \
                     amount_cents INTEGER NOT NULL CHECK(amount_cents>0), \
                     category TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', \
                     source TEXT NOT NULL, created_at TEXT NOT NULL); \
                 CREATE TABLE budget_items (id TEXT PRIMARY KEY)",
            )
            .unwrap();
        }
        assert!(inspect_backup(&bad_cols).is_err());
        let _ = std::fs::remove_file(&bad_cols);
    }

    fn backup_temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("neifinance-backup-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn merge_dedupes_and_never_overwrites_existing() {
        let dir = backup_temp_dir("merge-dedupe");
        let dest_path = dir.join("dest.db");
        let src_path = dir.join("src.db");
        // Destination: Sueldo concept 2026-12, Alquiler item, SEGCAIXA
        // equivalence, one transaction, one portfolio row.
        {
            let c = open_db(&dest_path).unwrap();
            upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "1800").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "750").unwrap();
            upsert_equivalence(&c, "SEGCAIXA", "Seguro casa", "needs").unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "manual").unwrap();
            add_portfolio_item(&c, "savings", "Banco", "Fondo", 100_000).unwrap();
        }
        // Source: repeated + new transaction, existing month with a different
        // salary + a new month, repeated + new budget item, repeated
        // equivalence (different concept), repeated + new portfolio row.
        {
            let c = open_db(&src_path).unwrap();
            upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "9999").unwrap();
            upsert_budget_item(&c, "2027-01", "ingresos", "Sueldo", "2000").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "ALQUILER", "999").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Comida", "300").unwrap();
            upsert_equivalence(&c, "SEGCAIXA", "Otro concepto", "needs").unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "agent").unwrap();
            add_transaction(&c, &tx("2026-12-10", "expense", "5", "Cafe"), "agent").unwrap();
            add_portfolio_item(&c, "savings", "Banco", "Fondo", 100_000).unwrap();
            add_portfolio_item(&c, "investments", "Broker", "MSCI", 50_000).unwrap();
        }
        let dest = open_db(&dest_path).unwrap();
        let report = merge_backup(&dest, &src_path).unwrap();
        assert_eq!(
            report,
            MergeReport {
                transactions_inserted: 1,
                transactions_skipped: 1,
                budget_months_inserted: 1,
                budget_months_skipped: 1,
                budget_items_inserted: 2, // Comida (Dec) + Sueldo (Jan)
                budget_items_skipped: 2,  // ALQUILER + Sueldo (Dec), already in dest
                equivalences_inserted: 0,
                equivalences_skipped: 1,
                portfolio_items_inserted: 1,
                portfolio_items_skipped: 1,
            }
        );
        // Existing destination rows always win.
        let v = budget_view(&dest, "2026-12").unwrap();
        assert_eq!(v.planned_income_cents, 180000);
        let alquiler = v.items.iter().find(|i| normalize(&i.name) == "alquiler").unwrap();
        assert_eq!(alquiler.planned_cents, 75000);
        assert!(v.items.iter().any(|i| i.name == "Comida" && i.planned_cents == 30000));
        assert_eq!(budget_view(&dest, "2027-01").unwrap().planned_income_cents, 200000);
        let eqs = list_equivalences(&dest).unwrap();
        assert_eq!(eqs.len(), 1);
        assert_eq!(eqs[0].category, "Seguro casa");
        let listed = list_transactions(&dest, 10).unwrap();
        assert_eq!(listed.len(), 2);
        let comida = listed.iter().find(|t| t.concept == "Comida").unwrap();
        assert_eq!(comida.source, "manual");
        assert_eq!(portfolio_view(&dest).unwrap().total_cents, 150_000);
        drop(dest);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_twice_inserts_nothing_the_second_time() {
        let dir = backup_temp_dir("merge-twice");
        let dest_path = dir.join("dest.db");
        let src_path = dir.join("src.db");
        {
            let c = open_db(&src_path).unwrap();
            upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "1800").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "750").unwrap();
            upsert_equivalence(&c, "SEGCAIXA", "Seguro casa", "needs").unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "agent").unwrap();
            add_portfolio_item(&c, "savings", "Banco", "Fondo", 100_000).unwrap();
        }
        let dest = open_db(&dest_path).unwrap();
        let first = merge_backup(&dest, &src_path).unwrap();
        assert_eq!(
            (first.transactions_inserted, first.budget_months_inserted, first.budget_items_inserted,
             first.equivalences_inserted, first.portfolio_items_inserted),
            (1, 1, 2, 1, 1) // Sueldo + Alquiler
        );
        let counts_after_first = db_counts(&dest).unwrap();
        let second = merge_backup(&dest, &src_path).unwrap();
        assert_eq!(
            second,
            MergeReport {
                transactions_inserted: 0,
                transactions_skipped: 1,
                budget_months_inserted: 0,
                budget_months_skipped: 1,
                budget_items_inserted: 0,
                budget_items_skipped: 2,
                equivalences_inserted: 0,
                equivalences_skipped: 1,
                portfolio_items_inserted: 0,
                portfolio_items_skipped: 1,
            }
        );
        assert_eq!(db_counts(&dest).unwrap(), counts_after_first);
        drop(dest);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_of_older_backup_without_portfolio_table_works() {
        let dir = backup_temp_dir("merge-older");
        let dest_path = dir.join("dest.db");
        let src_path = dir.join("src.db");
        {
            let c = open_db(&src_path).unwrap();
            upsert_budget_item(&c, "2026-12", "ingresos", "Sueldo", "1800").unwrap();
            upsert_budget_item(&c, "2026-12", "needs", "Alquiler", "750").unwrap();
            upsert_equivalence(&c, "SEGCAIXA", "Seguro casa", "needs").unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "agent").unwrap();
            c.execute_batch("DROP TABLE portfolio_items").unwrap();
        }
        let dest = open_db(&dest_path).unwrap();
        let report = merge_backup(&dest, &src_path).unwrap();
        assert_eq!(
            (report.transactions_inserted, report.budget_months_inserted, report.budget_items_inserted,
             report.equivalences_inserted, report.portfolio_items_inserted,
             report.portfolio_items_skipped),
            (1, 1, 2, 1, 0, 0)
        );
        assert_eq!(db_counts(&dest).unwrap().transactions, 1);
        drop(dest);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_old_format_backup_translates_salary_sections_and_backfills() {
        let dir = backup_temp_dir("merge-old-format");
        let src_path = dir.join("src.db");
        {
            let c = Connection::open(&src_path).unwrap();
            c.execute_batch(
                "CREATE TABLE transactions(\
                     id TEXT PRIMARY KEY, fingerprint TEXT UNIQUE NOT NULL, date TEXT NOT NULL, \
                     type TEXT NOT NULL, amount_cents INTEGER NOT NULL, category TEXT NOT NULL, \
                     note TEXT NOT NULL DEFAULT '', source TEXT NOT NULL, created_at TEXT NOT NULL); \
                 CREATE TABLE budget_months(month TEXT PRIMARY KEY, salary_cents INTEGER NOT NULL DEFAULT 0); \
                 CREATE TABLE budget_items(\
                     id TEXT PRIMARY KEY, month TEXT NOT NULL, section TEXT NOT NULL, \
                     name TEXT NOT NULL, planned_cents INTEGER NOT NULL CHECK(planned_cents>=0)); \
                 CREATE TABLE equivalences(\
                     id TEXT PRIMARY KEY, pattern TEXT NOT NULL, concept_name TEXT NOT NULL, section TEXT NOT NULL);",
            )
            .unwrap();
            c.execute("INSERT INTO budget_months VALUES ('2026-12', 180000)", []).unwrap();
            c.execute(
                "INSERT INTO budget_items VALUES ('o1', '2026-12', 'income_extra', 'Dietas', 10000)",
                [],
            )
            .unwrap();
            c.execute(
                "INSERT INTO budget_items VALUES ('o2', '2026-12', 'needs', 'Ryuu', 5000)",
                [],
            )
            .unwrap();
            c.execute(
                "INSERT INTO equivalences VALUES ('oe1', 'NOMINA', 'Sueldo', 'salary')",
                [],
            )
            .unwrap();
            for (date, kind, cents, category) in [
                ("2026-12-01", "income", 175000_i64, "Sueldo"),
                ("2026-12-02", "expense", 4000, "Ryuu"),
                ("2026-12-03", "expense", 900, "No contable"),
                ("2026-12-04", "expense", 500, "Cafe"),
            ] {
                let fp = fingerprint(date, kind, cents, category, "");
                c.execute(
                    "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, category, note, source, created_at) \
                     VALUES (?1, ?1, ?2, ?3, ?4, ?5, '', 'agent', '2026-12-01T00:00:00.000Z')",
                    params![fp, date, kind, cents, category],
                )
                .unwrap();
            }
        }
        let dest = open_db(&dir.join("dest.db")).unwrap();
        let report = merge_backup(&dest, &src_path).unwrap();
        assert_eq!(report.transactions_inserted, 4);
        let v = budget_view(&dest, "2026-12").unwrap();
        assert_eq!(v.planned_income_cents, 190000); // Sueldo traducido + Dietas
        assert_eq!(v.items.iter().find(|i| i.name == "Sueldo").unwrap().real_cents, 175000);
        assert_eq!(v.items.iter().find(|i| i.name == "Ryuu").unwrap().real_cents, 4000);
        assert_eq!(v.non_countable.expense_cents, 900); // relleno non_countable
        assert_eq!(v.unassigned.len(), 1); // Cafe sin concepto
        let eqs = list_equivalences(&dest).unwrap();
        assert_eq!(eqs.len(), 1);
        assert_eq!(eqs[0].section, "ingresos");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_swaps_db_and_keeps_pre_import_copy() {
        let dir = backup_temp_dir("replace-swaps");
        let target = dir.join("neifinance.db");
        let src_path = dir.join("src.db");
        {
            let c = open_db(&target).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "1", "DatosA"), "manual").unwrap();
        }
        {
            let c = open_db(&src_path).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "2", "DatosB"), "agent").unwrap();
        }
        replace_backup_inner(&target, &src_path, || {}).unwrap();
        let c = open_db(&target).unwrap();
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].concept, "DatosB");
        drop(c);
        // Exactly one *.pre-import-* sibling, holding the previous data A.
        let pre: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains(".pre-import-")))
            .collect();
        assert_eq!(pre.len(), 1, "{pre:?}");
        let name = pre[0].file_name().unwrap().to_string_lossy().into_owned();
        let stamp = name.rsplit(".pre-import-").next().unwrap();
        // <YYYYMMDD-HHMMSS>-<pid>-<seq>
        assert!(stamp.len() > 16 && stamp.as_bytes()[15] == b'-', "stamp {stamp}");
        assert!(stamp[..15]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'-'));
        let c = open_db(&pre[0]).unwrap();
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].concept, "DatosA");
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_replaces_leave_two_distinct_pre_import_files() {
        let dir = backup_temp_dir("replace-twice-preimport");
        let target = dir.join("neifinance.db");
        let src_path = dir.join("src.db");
        {
            let c = open_db(&target).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "1", "DatosA"), "manual").unwrap();
        }
        {
            let c = open_db(&src_path).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "2", "DatosB"), "agent").unwrap();
        }
        replace_backup_inner(&target, &src_path, || {}).unwrap();
        replace_backup_inner(&target, &src_path, || {}).unwrap();
        let pre: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains(".pre-import-")))
            .collect();
        assert_eq!(pre.len(), 2, "{pre:?}");
        let mut names: Vec<String> = pre
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 2, "{names:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_aborts_when_db_changes_midway() {
        let dir = backup_temp_dir("replace-aborts");
        let target = dir.join("neifinance.db");
        let src_path = dir.join("src.db");
        {
            let c = open_db(&target).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "1", "DatosA"), "manual").unwrap();
        }
        {
            let c = open_db(&src_path).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "2", "DatosB"), "agent").unwrap();
        }
        let injected_target = target.clone();
        let result = replace_backup_inner(&target, &src_path, move || {
            let c = open_db(&injected_target).unwrap();
            add_transaction(&c, &tx("2026-12-10", "expense", "3", "Injected"), "agent").unwrap();
        });
        assert!(result.is_err(), "replacement must abort when the DB changed midway");
        let c = open_db(&target).unwrap();
        let cats: Vec<String> = list_transactions(&c, 10)
            .unwrap()
            .iter()
            .map(|t| t.concept.clone())
            .collect();
        assert!(cats.contains(&"DatosA".to_string()), "{cats:?}");
        assert!(cats.contains(&"Injected".to_string()), "{cats:?}");
        assert!(!cats.contains(&"DatosB".to_string()), "{cats:?}");
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_rejects_corrupt_file_without_touching_current_db() {
        let dir = backup_temp_dir("import-corrupt");
        let target = dir.join("neifinance.db");
        let bad = dir.join("bad.db");
        std::fs::write(&bad, b"definitely not sqlite, just some random text bytes").unwrap();
        let before = {
            let c = open_db(&target).unwrap();
            add_transaction(&c, &tx("2026-12-09", "expense", "1", "DatosA"), "manual").unwrap();
            let counts = db_counts(&c).unwrap();
            assert!(merge_backup(&c, &bad).is_err());
            assert_eq!(db_counts(&c).unwrap(), counts);
            counts
        };
        assert!(replace_backup_inner(&target, &bad, || {}).is_err());
        assert!(replace_backup(&bad).is_err());
        let c = open_db(&target).unwrap();
        assert_eq!(db_counts(&c).unwrap(), before);
        drop(c);
        // No pre-import snapshot was created for a rejected import.
        let stray: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains(".pre-import-")))
            .collect();
        assert!(stray.is_empty(), "{stray:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_roundtrip_and_missing_file_defaults() {
        let dir = backup_temp_dir("settings-roundtrip");
        let path = dir.join("backup-settings.json");
        // Settings file is a sibling of the DB file.
        assert_eq!(
            backup_settings_path_from(Path::new("/x/y/neifinance.db")),
            PathBuf::from("/x/y/backup-settings.json")
        );
        // Missing file ⇒ defaults, no error.
        let missing = load_backup_settings_from(&path).unwrap();
        assert_eq!(
            missing,
            BackupSettings {
                enabled: false,
                destination: None,
                interval_days: 7,
                last_success: None,
            }
        );
        // Save + load roundtrips.
        let settings = BackupSettings {
            enabled: true,
            destination: Some(dir.join("copy.db").to_string_lossy().into_owned()),
            interval_days: 7,
            last_success: Some("2026-12-10T00:00:00Z".into()),
        };
        save_backup_settings_to(&path, &settings).unwrap();
        assert_eq!(load_backup_settings_from(&path).unwrap(), settings);
        // mark_backup_success updates and persists last_success.
        let mut loaded = load_backup_settings_from(&path).unwrap();
        mark_backup_success_inner(&mut loaded, "2026-12-11T00:00:00Z", &path).unwrap();
        assert_eq!(loaded.last_success.as_deref(), Some("2026-12-11T00:00:00Z"));
        assert_eq!(load_backup_settings_from(&path).unwrap(), loaded);
        // Whitespace-only destination normalizes to None on save.
        let blank = BackupSettings {
            destination: Some("   ".into()),
            ..loaded.clone()
        };
        save_backup_settings_to(&path, &blank).unwrap();
        assert_eq!(load_backup_settings_from(&path).unwrap().destination, None);
        // Intervals 0 and 366 are rejected and the file is not written.
        let before = std::fs::read(&path).unwrap();
        for bad in [0, 366] {
            let s = BackupSettings {
                interval_days: bad,
                ..loaded.clone()
            };
            assert!(save_backup_settings_to(&path, &s).is_err(), "interval {bad}");
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_settings_file_is_an_error_not_a_reset() {
        let dir = backup_temp_dir("settings-corrupt");
        let path = dir.join("backup-settings.json");
        std::fs::write(&path, b"{ not json").unwrap();
        assert!(load_backup_settings_from(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn iso8601_format_parse_roundtrip() {
        assert_eq!(format_iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(parse_iso8601("1970-01-01T00:00:00Z"), Some(0));
        for secs in [1_i64, 86_399, 86_400, -1, -86_400, 1_700_000_000, 1_767_225_600] {
            assert_eq!(parse_iso8601(&format_iso8601(secs)), Some(secs), "{secs}");
        }
        // Leap day and a pre-epoch instant format back to the same text.
        let leap = parse_iso8601("2024-02-29T12:34:56Z").unwrap();
        assert_eq!(format_iso8601(leap), "2024-02-29T12:34:56Z");
        assert_eq!(format_iso8601(-1), "1969-12-31T23:59:59Z");
        for garbage in [
            "",
            "garbage",
            "2024-13-01T00:00:00Z",
            "2024-02-30T00:00:00Z",
            "2023-02-29T00:00:00Z",
            "2024-01-01T24:00:00Z",
            "2024-01-01 00:00:00",
            "2024-01-01T00:00:00Zjunk",
        ] {
            assert_eq!(parse_iso8601(garbage), None, "{garbage}");
        }
    }

    #[test]
    fn backup_if_due_decides_by_injected_now() {
        let dir = backup_temp_dir("backup-if-due");
        let dest = dir.join("copy.db");
        let settings_path = dir.join("backup-settings.json");
        let c = open_db_in_memory();
        add_transaction(&c, &tx("2026-12-09", "expense", "12,50", "Comida"), "manual").unwrap();
        let now0 = "2026-12-10T00:00:00Z";
        // Never configured (disabled / no destination) ⇒ NotConfigured.
        let mut s = BackupSettings::default();
        assert_eq!(
            backup_if_due_inner(&c, &mut s, now0, &settings_path).unwrap(),
            BackupOutcome::NotConfigured
        );
        s.enabled = true;
        assert_eq!(
            backup_if_due_inner(&c, &mut s, now0, &settings_path).unwrap(),
            BackupOutcome::NotConfigured
        );
        // Configured, no last success ⇒ due: Done, counts match, persisted.
        s.destination = Some(dest.to_string_lossy().into_owned());
        assert_eq!(
            backup_if_due_inner(&c, &mut s, now0, &settings_path).unwrap(),
            BackupOutcome::Done
        );
        assert_eq!(inspect_backup(&dest).unwrap(), db_counts(&c).unwrap());
        assert_eq!(s.last_success.as_deref(), Some(now0));
        assert_eq!(load_backup_settings_from(&settings_path).unwrap(), s);
        // now+1d with a 7-day interval ⇒ NotDue, last_success untouched.
        assert_eq!(
            backup_if_due_inner(&c, &mut s, "2026-12-11T00:00:00Z", &settings_path).unwrap(),
            BackupOutcome::NotDue
        );
        assert_eq!(s.last_success.as_deref(), Some(now0));
        // Exactly now+7d ⇒ due again.
        assert_eq!(
            backup_if_due_inner(&c, &mut s, "2026-12-17T00:00:00Z", &settings_path).unwrap(),
            BackupOutcome::Done
        );
        assert_eq!(s.last_success.as_deref(), Some("2026-12-17T00:00:00Z"));
        // Unparseable last_success is never "not due": it is due.
        s.last_success = Some("garbage".into());
        assert_eq!(
            backup_if_due_inner(&c, &mut s, "2026-12-17T01:00:00Z", &settings_path).unwrap(),
            BackupOutcome::Done
        );
        // Destination in a missing directory ⇒ Failed, last_success intact.
        let missing = dir.join("no-such-dir").join("copy.db");
        s.destination = Some(missing.to_string_lossy().into_owned());
        s.last_success = Some("2026-12-10T00:00:00Z".into());
        match backup_if_due_inner(&c, &mut s, "2026-12-24T00:00:00Z", &settings_path).unwrap() {
            BackupOutcome::Failed(msg) => assert!(!msg.is_empty()),
            other => panic!("expected Failed, got {other:?}"),
        }
        assert_eq!(s.last_success.as_deref(), Some("2026-12-10T00:00:00Z"));
        assert!(!missing.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
