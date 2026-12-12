use super::*;
use serde::Deserialize;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewChange {
    pub id: String,
    pub revision: String,
    pub project: String,
    pub old_version: u64,
    pub state: ReviewState,
    pub tags: Vec<String>,
    pub class: Option<SessionClass>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub seq: i64,
    pub at: i64,
    pub action: String,
    pub subject: String,
    pub outcome: String,
    pub batch: String,
}

fn current_epoch(db: &Connection) -> Result<i64> {
    Ok(db.query_row(
        "SELECT CAST(value AS INTEGER) FROM settings WHERE name='epoch'",
        [],
        |r| r.get(0),
    )?)
}

impl Store {
    pub fn epoch(&self) -> Result<i64> {
        current_epoch(&self.conn)
    }

    pub fn cancel_preview(&mut self, token: &str) -> Result<bool> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let hash = fingerprint(&[token]);
        let changed = tx.execute(
            "UPDATE approvals SET consumed=1 WHERE token_hash=? AND consumed=0",
            [&hash],
        )? > 0;
        if changed {
            audit(&tx, "cancel", "preview", "cancelled", &hash)?;
        }
        tx.commit()?;
        Ok(changed)
    }

    pub fn authorize_preview(
        &mut self,
        action: &str,
        digest: &str,
        epoch: i64,
        expires: i64,
    ) -> Result<String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(current_epoch(&tx)? == epoch, "数据已更新，请重新预览");
        let now = unix_now();
        ensure!(expires > now && expires <= now + 300, "预览期限不正确");
        tx.execute(
            "DELETE FROM approvals WHERE expires<=? OR consumed=1",
            [now],
        )?;
        let token = uuid::Uuid::new_v4().simple().to_string();
        let hash = fingerprint(&[&token]);
        tx.execute(
            "INSERT INTO approvals(token_hash,expires,action,digest) VALUES(?,?,?,?)",
            params![hash, expires, action, digest],
        )?;
        audit(&tx, action, "preview", "ready", &hash)?;
        tx.commit()?;
        Ok(token)
    }

    /// Consume the one-shot consent before crossing the process boundary.
    pub fn reserve_native(
        &mut self,
        action: &str,
        digest: &str,
        epoch: i64,
        token: &str,
        sid: &str,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let hash = fingerprint(&[token]);
        let n=tx.execute("UPDATE approvals SET consumed=1 WHERE token_hash=? AND expires>? AND action=? AND digest=? AND consumed=0",params![hash,unix_now(),action,digest])?;
        if n != 1 || current_epoch(&tx)? != epoch {
            audit(&tx, action, sid, "expired_or_changed", &hash)?;
            tx.commit()?;
            anyhow::bail!("确认已使用、过期或内容已变化，请重新预览");
        }
        tx.execute("DELETE FROM approvals", [])?;
        audit(&tx, action, sid, "reserved", &hash)?;
        tx.commit()?;
        Ok(())
    }

    pub fn finish_native(
        &mut self,
        action: &str,
        sid: &str,
        token: &str,
        verified: bool,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if verified {
            tx.execute("DELETE FROM message_fts WHERE rowid IN (SELECT seq FROM messages JOIN observations USING(slot) WHERE sid=?)",[sid])?;
            tx.execute("DELETE FROM observations WHERE sid=?", [sid])?;
        } else {
            tx.execute("UPDATE observations SET stale=1 WHERE sid=?", [sid])?;
        }
        audit(
            &tx,
            action,
            sid,
            if verified { "verified" } else { "uncertain" },
            &fingerprint(&[token]),
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn commit_review(
        &mut self,
        action: &str,
        digest: &str,
        epoch: i64,
        token: &str,
        changes: &[ReviewChange],
    ) -> Result<()> {
        ensure!(
            !changes.is_empty() && changes.len() <= 100,
            "每次可确认 1 到 100 条"
        );
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let hash = fingerprint(&[token]);
        let valid = tx.execute(
            "UPDATE approvals SET consumed=1 WHERE token_hash=? AND expires>? AND action=?
            AND digest=? AND consumed=0",
            params![hash, unix_now(), action, digest],
        )?;
        if valid != 1 || current_epoch(&tx)? != epoch {
            audit(&tx, action, "confirmation", "expired_or_changed", &hash)?;
            tx.commit()?;
            anyhow::bail!("确认已使用、过期或内容已变化，请重新预览");
        }
        for c in changes {
            let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM current_observations o
                LEFT JOIN reviews r ON o.sid=r.sid WHERE o.sid=? AND o.project=? AND json_extract(o.head,'$.revision')=?
                AND COALESCE(r.version,0)=?)",params![c.id,c.project,c.revision,i64::try_from(c.old_version)?],|r|r.get(0))?;
            ensure!(valid, "会话或用户判断已变化，请重试");
            tx.execute("INSERT INTO reviews(sid,project,state,class,tags,revision,version) VALUES(?,?,?,?,?,?,?)
                ON CONFLICT(sid) DO UPDATE SET state=excluded.state,class=excluded.class,tags=excluded.tags,
                revision=excluded.revision,version=excluded.version",
                params![c.id,c.project,name(c.state)?,c.class.map(name).transpose()?,json(&c.tags)?,c.revision,i64::try_from(c.old_version)?+1])?;
            audit(&tx, action, &c.id, "ok", &hash)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn audit_event(&self, action: &str, subject: &str, outcome: &str) -> Result<()> {
        audit(&self.conn, action, subject, outcome, "")
    }

    pub fn history(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT seq,at,action,subject,outcome,batch FROM audit ORDER BY seq DESC LIMIT ?",
        )?;
        let rows = stmt.query_map([limit.clamp(1, 200) as i64], |r| {
            Ok(AuditEntry {
                seq: r.get(0)?,
                at: r.get(1)?,
                action: r.get(2)?,
                subject: r.get(3)?,
                outcome: r.get(4)?,
                batch: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
