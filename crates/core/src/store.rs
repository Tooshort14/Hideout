//! What Hideout keeps on the PC: finished sessions, builds and small things to remember, in one SQLite file.

use crate::track::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub struct Store {
    db: Connection,
}

/// A finished session as it was worth when it ended, so old nights don't change with today's prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PastSession {
    pub id: i64,
    pub start: i64,
    pub end: i64,
    pub elapsed_ms: i64,
    pub maps: usize,
    pub profit: f64,
    pub loot: f64,
    pub cost: f64,
    pub per_hour: Option<f64>,
    pub per_hour_plain: Option<f64>,
    /// FE a minute inside maps. Nights from before 0.4 don't have it.
    #[serde(default)]
    pub per_minute: Option<f64>,
    /// The best lucky drop of the night: item, how many, FE.
    #[serde(default)]
    pub lucky: Option<(i64, i64, f64)>,
}

type Result<T> = std::result::Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(text)?;
        }
        Store::with(Connection::open(path).map_err(text)?)
    }

    pub fn in_memory() -> Result<Store> {
        Store::with(Connection::open_in_memory().map_err(text)?)
    }

    fn with(db: Connection) -> Result<Store> {
        db.busy_timeout(std::time::Duration::from_secs(5)).map_err(text)?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS kept (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions (id INTEGER PRIMARY KEY, start INTEGER NOT NULL, summary TEXT NOT NULL, session TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS builds (id TEXT PRIMARY KEY, changed INTEGER NOT NULL, build TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS pictures (id TEXT PRIMARY KEY, png BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS history (season INTEGER, item INTEGER, date INTEGER, price REAL NOT NULL, sure INTEGER NOT NULL, PRIMARY KEY (season, item, date)) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS asked (season INTEGER, item INTEGER, at INTEGER NOT NULL, PRIMARY KEY (season, item)) WITHOUT ROWID;",
        )
        .map_err(text)?;
        Ok(Store { db })
    }

    pub fn keep<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let json = serde_json::to_string(value).map_err(text)?;
        self.db.execute("INSERT INTO kept VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2", params![key, json]).map_err(text)?;
        Ok(())
    }

    /// Something kept earlier. Unreadable (from another version) counts as nothing kept.
    pub fn kept<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let json: String = self.db.query_row("SELECT value FROM kept WHERE key = ?1", [key], |r| r.get(0)).optional().ok()??;
        serde_json::from_str(&json).ok()
    }

    /// Notes what things cost on a day: item, date, price. `sure`: out of the site's own history, which counts over what
    /// was noted off its list.
    pub fn add_history(&self, season: u16, days: &[(i64, i64, f64)], sure: bool) -> Result<()> {
        let all = self.db.unchecked_transaction().map_err(text)?;
        {
            let mut add = all
                .prepare("INSERT INTO history VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO UPDATE SET price = excluded.price, sure = excluded.sure WHERE excluded.sure >= sure")
                .map_err(text)?;
            for (item, date, price) in days {
                add.execute(params![season, item, date, price, sure]).map_err(text)?;
            }
        }
        all.commit().map_err(text)
    }

    /// Everything noted: season, item, date, price, and whether that's out of the site's own history.
    pub fn history(&self) -> Result<Vec<(u16, i64, i64, f64, bool)>> {
        let mut q = self.db.prepare("SELECT season, item, date, price, sure FROM history ORDER BY season, item, date").map_err(text)?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).map_err(text)?;
        rows.collect::<std::result::Result<_, _>>().map_err(text)
    }

    /// The site was asked for the history of this item.
    pub fn asked(&self, season: u16, item: i64, at: i64) -> Result<()> {
        self.db.execute("INSERT INTO asked VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET at = excluded.at", params![season, item, at]).map_err(text).map(|_| ())
    }

    pub fn all_asked(&self) -> Result<std::collections::HashMap<(u16, i64), i64>> {
        let mut q = self.db.prepare("SELECT season, item, at FROM asked").map_err(text)?;
        let rows = q.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?))).map_err(text)?;
        rows.collect::<std::result::Result<_, _>>().map_err(text)
    }

    pub fn forget(&self, key: &str) -> Result<()> {
        self.db.execute("DELETE FROM kept WHERE key = ?1", [key]).map_err(text).map(|_| ())
    }

    pub fn save_session(&self, summary: &PastSession, session: &Session) -> Result<()> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO sessions VALUES (?1, ?2, ?3, ?4)",
                params![summary.id, summary.start, serde_json::to_string(summary).map_err(text)?, serde_json::to_string(session).map_err(text)?],
            )
            .map_err(text)?;
        Ok(())
    }

    /// Past sessions, newest first.
    pub fn sessions(&self, limit: usize) -> Result<Vec<PastSession>> {
        let mut q = self.db.prepare("SELECT summary FROM sessions ORDER BY start DESC LIMIT ?1").map_err(text)?;
        let rows = q.query_map([limit as i64], |r| r.get::<_, String>(0)).map_err(text)?;
        Ok(rows.flatten().filter_map(|j| serde_json::from_str(&j).ok()).collect())
    }

    /// Everything that was played since then, whole.
    pub fn sessions_since(&self, start: i64) -> Result<Vec<Session>> {
        let mut q = self.db.prepare("SELECT session FROM sessions WHERE start >= ?1").map_err(text)?;
        let rows = q.query_map([start], |r| r.get::<_, String>(0)).map_err(text)?;
        Ok(rows.flatten().filter_map(|j| serde_json::from_str(&j).ok()).collect())
    }

    pub fn session(&self, id: i64) -> Result<Option<(PastSession, Session)>> {
        let row: Option<(String, String)> =
            self.db.query_row("SELECT summary, session FROM sessions WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(text)?;
        Ok(row.and_then(|(a, b)| Some((serde_json::from_str(&a).ok()?, serde_json::from_str(&b).ok()?))))
    }

    pub fn delete_session(&self, id: i64) -> Result<bool> {
        Ok(self.db.execute("DELETE FROM sessions WHERE id = ?1", [id]).map_err(text)? > 0)
    }

    pub fn save_build<T: Serialize>(&self, id: &str, changed: i64, build: &T) -> Result<()> {
        let json = serde_json::to_string(build).map_err(text)?;
        self.db.execute("INSERT OR REPLACE INTO builds VALUES (?1, ?2, ?3)", params![id, changed, json]).map_err(text)?;
        Ok(())
    }

    /// Builds, the last changed first.
    pub fn builds<T: DeserializeOwned>(&self) -> Result<Vec<T>> {
        let mut q = self.db.prepare("SELECT build FROM builds ORDER BY changed DESC").map_err(text)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(text)?;
        Ok(rows.flatten().filter_map(|j| serde_json::from_str(&j).ok()).collect())
    }

    pub fn delete_build(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM builds WHERE id = ?1", [id]).map_err(text).map(|_| ())
    }

    pub fn save_picture(&self, id: &str, png: &[u8]) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO pictures VALUES (?1, ?2)", params![id, png]).map_err(text).map(|_| ())
    }

    pub fn picture(&self, id: &str) -> Option<Vec<u8>> {
        self.db.query_row("SELECT png FROM pictures WHERE id = ?1", [id], |r| r.get(0)).optional().ok()?
    }

    pub fn delete_picture(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM pictures WHERE id = ?1", [id]).map_err(text).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_by_day_are_kept_by_season() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hideout.db");
        {
            let s = Store::open(&path).unwrap();
            // Off the list, twice that day: the last one counts.
            s.add_history(15, &[(5, 20834, 1.0), (6, 20834, 9.0)], false).unwrap();
            s.add_history(15, &[(5, 20834, 1.2)], false).unwrap();
            // The site's own history is surer than what was noted off its list, whichever came first.
            s.add_history(15, &[(6, 20833, 8.0), (6, 20834, 8.5)], true).unwrap();
            s.add_history(15, &[(6, 20834, 9.9)], false).unwrap();
            s.add_history(14, &[(5, 20748, 0.5)], true).unwrap();
            s.asked(15, 5, 1000).unwrap();
            s.asked(15, 5, 2000).unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.history().unwrap(), [(14, 5, 20748, 0.5, true), (15, 5, 20834, 1.2, false), (15, 6, 20833, 8.0, true), (15, 6, 20834, 8.5, true)]);
        assert_eq!(s.all_asked().unwrap(), [((15, 5), 2000)].into());
    }

    #[test]
    fn survives_reopening() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deeper/hideout.db");
        let past = |id| PastSession { id, start: id, end: id + 5, elapsed_ms: 5, maps: 1, profit: 2.0, loot: 3.0, cost: 1.0, per_hour: Some(4.0), per_hour_plain: None, per_minute: None, lucky: None };
        {
            let s = Store::open(&path).unwrap();
            s.keep("spot", &("a", 3)).unwrap();
            s.keep("spot", &("b", 4)).unwrap();
            s.save_session(&past(1), &Session { id: 1, ..Session::default() }).unwrap();
            s.save_session(&past(2), &Session { id: 2, ..Session::default() }).unwrap();
            s.save_build("x", 1, &"first").unwrap();
            s.save_build("y", 2, &"second").unwrap();
            s.save_picture("p", b"png").unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.kept::<(String, i32)>("spot"), Some(("b".into(), 4)));
        assert_eq!(s.kept::<i32>("spot"), None, "another shape is nothing kept");
        assert_eq!(s.kept::<i32>("nope"), None);
        assert_eq!(s.sessions(10).unwrap().iter().map(|p| p.id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(s.session(1).unwrap().unwrap().1.id, 1);
        assert!(s.delete_session(1).unwrap());
        assert!(s.session(1).unwrap().is_none());
        assert_eq!(s.builds::<String>().unwrap(), ["second", "first"]);
        assert_eq!(s.picture("p").unwrap(), b"png");
    }
}
