//! NeiFinance core: SQLite storage, euro-text -> cents, fingerprint dedupe.

use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTx {
    pub date: String,
    pub kind: String, // income | expense
    pub amount: String, // euros as text, e.g. "12,50"
    pub category: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddOutcome {
    Inserted(String),
    Duplicate(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tx {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub amount_cents: i64,
    pub category: String,
    pub note: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
    if t.contains('.') && t.contains(',') {
        return Err(format!("invalid amount: {s}"));
    }
    let normalized = t.replace(',', ".");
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
/// -> `~/.local/share/neifinance/neifinance.db`.
pub fn db_path() -> PathBuf {
    if let Some(v) = std::env::var_os("NEIFINANCE_DB").filter(|v| !v.is_empty()) {
        return PathBuf::from(v);
    }
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join("neifinance").join("neifinance.db");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".local")
        .join("share")
        .join("neifinance")
        .join("neifinance.db")
}

pub fn open_db(path: &Path) -> Result<Connection, String> {
    if path != Path::new(":memory:") {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS transactions(\
             id TEXT PRIMARY KEY, \
             fingerprint TEXT UNIQUE NOT NULL, \
             date TEXT NOT NULL, \
             type TEXT NOT NULL, \
             amount_cents INTEGER NOT NULL CHECK(amount_cents>0), \
             category TEXT NOT NULL, \
             note TEXT NOT NULL DEFAULT '', \
             source TEXT NOT NULL, \
             created_at TEXT NOT NULL)",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn validate_date(s: &str) -> Result<(), String> {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(|c| c.is_ascii_digit()));
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !digits(0..4) || !digits(5..7) || !digits(8..10) {
        return Err(format!("invalid date (expected YYYY-MM-DD): {s}"));
    }
    let year: i64 = s[0..4].parse().map_err(|_| format!("invalid date: {s}"))?;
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

/// FNV-1a 64 over `date|kind|amount_cents|category_norm|note_norm`; id = hash in hex.
fn fingerprint(date: &str, kind: &str, amount_cents: i64, category: &str, note: &str) -> String {
    let payload = format!(
        "{date}|{kind}|{amount_cents}|{}|{}",
        normalize(category),
        normalize(note)
    );
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in payload.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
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

pub fn add_transaction(conn: &Connection, tx: &NewTx, source: &str) -> Result<AddOutcome, String> {
    validate_date(&tx.date)?;
    if tx.kind != "income" && tx.kind != "expense" {
        return Err(format!("invalid kind (expected income|expense): {}", tx.kind));
    }
    let amount_cents = parse_amount_to_cents(&tx.amount)?;
    let id = fingerprint(&tx.date, &tx.kind, amount_cents, &tx.category, &tx.note);
    if let Some(existing) = existing_id(conn, &id)? {
        return Ok(AddOutcome::Duplicate(existing));
    }
    match conn.execute(
        "INSERT INTO transactions (id, fingerprint, date, type, amount_cents, category, note, source, created_at) \
         VALUES (?1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![id, tx.date, tx.kind, amount_cents, tx.category, tx.note, source],
    ) {
        Ok(_) => Ok(AddOutcome::Inserted(id)),
        // Lost a race against the same fingerprint: report the stored row.
        Err(e) => match existing_id(conn, &id)? {
            Some(existing) => Ok(AddOutcome::Duplicate(existing)),
            None => Err(e.to_string()),
        },
    }
}

pub fn list_transactions(conn: &Connection, limit: i64) -> Result<Vec<Tx>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, date, type, amount_cents, category, note, source FROM transactions \
             ORDER BY created_at DESC, rowid DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit], |r| {
            Ok(Tx {
                id: r.get(0)?,
                date: r.get(1)?,
                kind: r.get(2)?,
                amount_cents: r.get(3)?,
                category: r.get(4)?,
                note: r.get(5)?,
                source: r.get(6)?,
            })
        })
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
         FROM transactions",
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn open_db_in_memory() -> Connection {
        open_db(Path::new(":memory:")).unwrap()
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
            category: "Comida".into(),
            note: "Super".into(),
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
            category: "X".into(),
            note: String::new(),
        };
        assert!(add_transaction(&c, &bad_date, "agent").is_err());
        let bad_kind = NewTx {
            date: "2026-12-09".into(),
            kind: "other".into(),
            amount: "1".into(),
            category: "X".into(),
            note: String::new(),
        };
        assert!(add_transaction(&c, &bad_kind, "agent").is_err());

        let first = NewTx {
            date: "2026-12-08".into(),
            kind: "income".into(),
            amount: "100".into(),
            category: "Nomina".into(),
            note: String::new(),
        };
        let second = NewTx {
            date: "2026-12-09".into(),
            kind: "expense".into(),
            amount: "3,25".into(),
            category: "Cafe".into(),
            note: String::new(),
        };
        add_transaction(&c, &first, "app").unwrap();
        add_transaction(&c, &second, "app").unwrap();
        let listed = list_transactions(&c, 10).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].category, "Cafe");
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
            category: "Comida".into(),
            note: "a b".into(),
        };
        assert!(matches!(
            add_transaction(&c, &base, "agent").unwrap(),
            AddOutcome::Inserted(_)
        ));
        // Trim/case variant dedupes.
        let variant = NewTx {
            category: "  COMIDA ".into(),
            note: "  A B ".into(),
            ..base.clone()
        };
        assert!(matches!(
            add_transaction(&c, &variant, "agent").unwrap(),
            AddOutcome::Duplicate(_)
        ));
        // Internal-spacing variant does not dedupe.
        let spaced = NewTx {
            note: "a  b".into(),
            ..base
        };
        assert!(matches!(
            add_transaction(&c, &spaced, "agent").unwrap(),
            AddOutcome::Inserted(_)
        ));
        assert_eq!(summary(&c).unwrap().count, 2);
    }
}
