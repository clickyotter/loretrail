//! Application-owned SQLite projections. Never attaches a provider's database.
mod ingest;
mod library;
mod review;
mod search;

pub use ingest::*;
pub use library::*;
pub use review::*;
pub use search::*;

use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};
use session_core::*;
use std::path::Path;
use std::time::Duration;

pub const SCHEMA_VERSION: i64 = 2;

pub struct Store {
    conn: Connection,
}

fn json<T: Serialize + ?Sized>(v: &T) -> Result<String> {
    Ok(serde_json::to_string(v)?)
}
fn decode<T: DeserializeOwned>(s: &str) -> Result<T> {
    Ok(serde_json::from_str(s)?)
}
fn name<T: Serialize>(v: T) -> Result<String> {
    Ok(serde_json::to_value(v)?
        .as_str()
        .context("枚举值无效")?
        .to_string())
}
fn from_name<T: DeserializeOwned>(s: &str) -> Result<T> {
    Ok(serde_json::from_value(s.into())?)
}

fn audit(db: &Connection, action: &str, subject: &str, outcome: &str, batch: &str) -> Result<()> {
    db.execute(
        "INSERT INTO audit(at,action,subject,outcome,batch) VALUES (?,?,?,?,?)",
        params![unix_now(), action, subject, outcome, batch],
    )?;
    Ok(())
}

impl Store {
    pub fn reader(path: &Path, domain: &str) -> Result<Self> {
        validate_domain(domain)?;
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.execute_batch(
            "PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;",
        )?;
        let app: i64 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        ensure!(
            app == 1095978289 && version == SCHEMA_VERSION,
            "不兼容的索引，请先在桌面版或 doctor 中打开本分区"
        );
        let actual: String =
            conn.query_row("SELECT value FROM settings WHERE name='domain'", [], |r| {
                r.get(0)
            })?;
        ensure!(actual == domain, "分区不匹配");
        Ok(Self { conn })
    }

    pub fn share(
        &mut self,
        project: &str,
        client: &str,
        hash: &str,
        expires: i64,
        quotes: bool,
    ) -> Result<()> {
        self.write_share(project, client, hash, expires, quotes, false)
    }

    /// Local projects may be connected before their first knowledge entry is saved.
    pub fn share_local(
        &mut self,
        project: &str,
        client: &str,
        hash: &str,
        expires: i64,
        quotes: bool,
        sessions: bool,
    ) -> Result<()> {
        ensure!(client.starts_with("harness/"), "无效的共享方式");
        self.write_share(project, client, hash, expires, quotes, sessions)
    }

    fn write_share(
        &mut self,
        project: &str,
        client: &str,
        hash: &str,
        expires: i64,
        quotes: bool,
        sessions: bool,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let yes: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM assets WHERE project=?1)
                OR (?2 AND EXISTS(SELECT 1 FROM current_observations WHERE project=?1))",
            params![project, client.starts_with("harness/")],
            |r| r.get(0),
        )?;
        ensure!(
            yes,
            "{}",
            if client.starts_with("harness/") {
                "找不到项目，请先运行 projects 核对名称"
            } else {
                "请先采纳该项目的知识"
            }
        );
        tx.execute("INSERT OR REPLACE INTO sharing(project,client,token_hash,expires,quotes) VALUES(?,?,?,?,?)",
            params![project,client,hash,expires,quotes])?;
        audit(
            &tx,
            if sessions {
                "mcp_grant_sessions"
            } else {
                "mcp_grant"
            },
            &fingerprint(&[project, client]),
            "ok",
            "",
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn unshare(&mut self, project: &str, client: &str) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM sharing WHERE project=? AND client=?",
            params![project, client],
        )?;
        audit(
            &tx,
            "mcp_revoke",
            &fingerprint(&[project, client]),
            "ok",
            "",
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn share_expiry(&self, project: &str, client: &str) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT expires FROM sharing WHERE project=? AND client=? AND expires>?",
            params![project, client, unix_now()],
            |r| r.get(0),
        )?)
    }

    pub fn share_permission(&self, project: &str, client: &str, hash: &str) -> Result<bool> {
        self.conn.query_row("SELECT quotes FROM sharing WHERE project=? AND client=? AND token_hash=? AND expires>?",
            params![project,client,hash,unix_now()],|r|r.get(0)).context("共享授权无效或已过期")
    }

    pub fn open(path: &Path, domain: &str) -> Result<Self> {
        validate_domain(domain)?;
        ensure!(
            rusqlite::version_number() >= 3_051_003,
            "SQLite 版本未达到 WAL 修复基线"
        );
        let mut conn = Connection::open(path).context("无法打开本地索引")?;
        conn.busy_timeout(Duration::from_millis(2200))?;
        conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-8192;
            PRAGMA secure_delete=ON; PRAGMA trusted_schema=OFF;",
        )?;
        {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
            let app: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
            match (version, app) {
                (0, 0) => {
                    let tables: i64 =
                        tx.query_row("SELECT COUNT(*) FROM sqlite_schema", [], |r| r.get(0))?;
                    ensure!(tables == 0, "发现不属于本应用的数据库，已停止");
                    tx.execute_batch(include_str!("../migrations/001_initial.sql"))?;
                    tx.execute("INSERT INTO settings(name,value) VALUES ('domain',?1),('host',?2),('fts_schema','1')",
                        params![domain,uuid::Uuid::new_v4().to_string()])?;
                }
                (1 | SCHEMA_VERSION, 1095978289) => {}
                _ => anyhow::bail!("不兼容的索引或版本，请使用匹配版本"),
            }
            let actual: String =
                tx.query_row("SELECT value FROM settings WHERE name='domain'", [], |r| {
                    r.get(0)
                })?;
            ensure!(actual == domain, "索引属于其他分区，拒绝打开");
            if version < 2 {
                tx.execute_batch(include_str!("../migrations/002_source_agreement.sql"))?;
            }
            tx.commit()?;
        }
        let mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        ensure!(mode == "wal", "需要可用的本地 WAL 目录");
        conn.execute_batch("PRAGMA synchronous=FULL; PRAGMA wal_autocheckpoint=512; PRAGMA journal_size_limit=8388608;")?;
        Ok(Self { conn })
    }

    pub fn version(&self) -> &'static str {
        rusqlite::version()
    }
    pub fn host(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE name='host'", [], |r| {
                r.get(0)
            })?)
    }
    pub fn verify(&self) -> Result<()> {
        let result: String = self
            .conn
            .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
        ensure!(result == "ok", "本地索引完整性检查失败");
        let mut stmt = self.conn.prepare("PRAGMA foreign_key_check")?;
        ensure!(stmt.query([])?.next()?.is_none(), "本地索引外键检查失败");
        let (messages, fts): (i64, i64) = self.conn.query_row(
            "SELECT (SELECT count(*) FROM messages),(SELECT count(*) FROM message_fts)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        ensure!(messages == fts, "全文索引需重建");
        Ok(())
    }
}
