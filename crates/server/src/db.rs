//! Penyimpanan SQLite. Satu koneksi di balik Mutex; semua operasi singkat.

use crate::error::ApiError;
use jajanku_domain::{seed_menus, Menu, Order};
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::{Mutex, MutexGuard};

pub struct Store {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS menus (id TEXT PRIMARY KEY, pos INTEGER NOT NULL, body TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS orders (seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, buyer_token TEXT NOT NULL, body TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS orders_token ON orders(buyer_token);
CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions (hash TEXT PRIMARY KEY, expires INTEGER NOT NULL);
";

impl Store {
    pub fn open(path: &str) -> Result<Self, ApiError> {
        Self::init(Connection::open(path)?)
    }

    pub fn memory() -> Result<Self, ApiError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, ApiError> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(SCHEMA)?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.with(|c| {
            if kv_get(c, "seeded")?.is_none() {
                replace_menus(c, &seed_menus())?;
                kv_set(c, "seeded", "1")?;
            }
            Ok(())
        })?;
        Ok(store)
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        // Mutex hanya teracuni bila handler panik; data SQLite tetap konsisten.
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn with<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        f(&self.lock())
    }

    /// Jalankan `f` dalam transaksi; dibatalkan bila `f` mengembalikan error.
    pub fn tx<T>(&self, f: impl FnOnce(&Connection) -> Result<T, ApiError>) -> Result<T, ApiError> {
        let mut guard = self.lock();
        let tx = guard.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}

pub fn kv_get(c: &Connection, key: &str) -> Result<Option<String>, ApiError> {
    Ok(
        c.query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0))
            .optional()?,
    )
}

pub fn kv_set(c: &Connection, key: &str, value: &str) -> Result<(), ApiError> {
    c.execute("INSERT INTO kv(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value])?;
    Ok(())
}

pub fn kv_del(c: &Connection, key: &str) -> Result<(), ApiError> {
    c.execute("DELETE FROM kv WHERE key = ?1", [key])?;
    Ok(())
}

pub fn load_menus(c: &Connection) -> Result<Vec<Menu>, ApiError> {
    let mut stmt = c.prepare("SELECT body FROM menus ORDER BY pos, id")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    rows.map(|body| Ok(serde_json::from_str(&body?)?)).collect()
}

pub fn load_menu(c: &Connection, id: &str) -> Result<Option<Menu>, ApiError> {
    let body: Option<String> = c
        .query_row("SELECT body FROM menus WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    Ok(body.map(|b| serde_json::from_str(&b)).transpose()?)
}

/// Menu baru masuk paling depan, seperti `unshift` di JS.
pub fn save_menu(c: &Connection, menu: &Menu) -> Result<(), ApiError> {
    c.execute(
        "INSERT INTO menus(id, pos, body) VALUES(?1, COALESCE((SELECT MIN(pos) FROM menus), 0) - 1, ?2)
         ON CONFLICT(id) DO UPDATE SET body = excluded.body",
        params![menu.id, serde_json::to_string(menu)?],
    )?;
    Ok(())
}

pub fn delete_menu(c: &Connection, id: &str) -> Result<bool, ApiError> {
    Ok(c.execute("DELETE FROM menus WHERE id = ?1", [id])? > 0)
}

pub fn replace_menus(c: &Connection, menus: &[Menu]) -> Result<(), ApiError> {
    c.execute("DELETE FROM menus", [])?;
    for (pos, menu) in menus.iter().enumerate() {
        c.execute(
            "INSERT INTO menus(id, pos, body) VALUES(?1, ?2, ?3)",
            params![menu.id, pos as i64, serde_json::to_string(menu)?],
        )?;
    }
    Ok(())
}

pub fn next_seq(c: &Connection) -> Result<u64, ApiError> {
    Ok(kv_get(c, "seq")?.and_then(|s| s.parse().ok()).unwrap_or(1))
}

pub fn insert_order(c: &Connection, seq: u64, order: &Order, token: &str) -> Result<(), ApiError> {
    c.execute(
        "INSERT INTO orders(seq, id, buyer_token, body) VALUES(?1, ?2, ?3, ?4)",
        params![seq as i64, order.id, token, serde_json::to_string(order)?],
    )?;
    kv_set(c, "seq", &(seq + 1).to_string())
}

/// Pesanan beserta token pembelinya.
pub fn load_order(c: &Connection, id: &str) -> Result<Option<(Order, String)>, ApiError> {
    let row: Option<(String, String)> = c
        .query_row(
            "SELECT body, buyer_token FROM orders WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(body, token)| Ok((serde_json::from_str(&body)?, token)))
        .transpose()
}

pub fn update_order(c: &Connection, order: &Order) -> Result<(), ApiError> {
    c.execute(
        "UPDATE orders SET body = ?2 WHERE id = ?1",
        params![order.id, serde_json::to_string(order)?],
    )?;
    Ok(())
}

/// Terbaru dulu. `token = None` berarti semua pesanan (penjual).
pub fn list_orders(c: &Connection, token: Option<&str>) -> Result<Vec<Order>, ApiError> {
    let mut out = vec![];
    match token {
        Some(t) => {
            let mut stmt =
                c.prepare("SELECT body FROM orders WHERE buyer_token = ?1 ORDER BY seq DESC")?;
            for body in stmt.query_map([t], |r| r.get::<_, String>(0))? {
                out.push(serde_json::from_str(&body?)?);
            }
        }
        None => {
            let mut stmt = c.prepare("SELECT body FROM orders ORDER BY seq DESC")?;
            for body in stmt.query_map([], |r| r.get::<_, String>(0))? {
                out.push(serde_json::from_str(&body?)?);
            }
        }
    }
    Ok(out)
}

pub fn clear_orders(c: &Connection) -> Result<(), ApiError> {
    c.execute("DELETE FROM orders", [])?;
    kv_del(c, "seq")
}
