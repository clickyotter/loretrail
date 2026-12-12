use super::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

pub const CACHE_BYTES: i64 = 100 * 1024 * 1024;
const RETENTION: i64 = 30 * 86400;

#[derive(Debug, Serialize, Deserialize)]
pub struct Registration {
    pub source: Source,
    pub status: String,
    pub scanned_at: Option<i64>,
}

#[derive(Debug)]
pub struct Stamp {
    pub name: String,
    pub stamp: String,
    pub stale: bool,
    pub current: bool,
    pub incomplete: bool,
}

pub struct Observation<'a> {
    pub source: &'a Source,
    pub generation: i64,
    pub slot: &'a str,
    pub path: &'a str,
    pub stamp: &'a str,
    pub checkpoint: Option<&'a str>,
    pub record: &'a Record,
}

pub struct Location {
    pub source: Source,
    pub name: String,
    pub stale: bool,
}

fn drop_messages(db: &Connection, slot: &str) -> Result<()> {
    db.execute(
        "DELETE FROM message_fts WHERE rowid IN(SELECT seq FROM messages WHERE slot=?)",
        [slot],
    )?;
    db.execute("DELETE FROM messages WHERE slot=?", [slot])?;
    Ok(())
}

fn generation_matches(db: &Connection, id: &str, generation: i64) -> Result<()> {
    let matched: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sources WHERE id=? AND generation=?)",
        params![id, generation],
        |r| r.get(0),
    )?;
    ensure!(matched, "来源登记已变化或有更新的扫描，请重新加载");
    Ok(())
}

fn metadata(head: &Head) -> Head {
    let mut h = head.clone();
    h.title = if h.key.profile.starts_with("device-") {
        let suffix: String = h
            .key
            .native_id
            .chars()
            .rev()
            .take(10)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("{} · {}", h.key.agent.label(), redact(&suffix))
    } else {
        format!("{} · 元数据", h.key.agent.label())
    };
    h.coverage = match h.coverage {
        Coverage::Fresh => Coverage::Metadata,
        x => x,
    };
    h.duplicate_digest = None;
    h.message_count = 0;
    h
}

pub(crate) fn record_for(db: &Connection, slot: &str) -> Result<Record> {
    let (head, stale): (String, bool) = db
        .query_row(
            "SELECT head,stale FROM observations WHERE slot=?",
            [slot],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("未找到会话")?;
    let mut head: Head = decode(&head)?;
    if stale {
        head.coverage = Coverage::Stale;
    }
    let mut statement =
        db.prepare_cached("SELECT message FROM messages WHERE slot=? ORDER BY line")?;
    let mut rows = statement.query([slot])?;
    let mut messages = Vec::new();
    while let Some(row) = rows.next()? {
        messages.push(decode(&row.get::<_, String>(0)?)?);
    }
    Ok(Record { head, messages })
}

impl Store {
    pub fn discovery_enabled(&self) -> Result<bool> {
        Ok(!self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings WHERE name='discovery_paused')",
            [],
            |r| r.get::<_, bool>(0),
        )?)
    }
    pub fn set_discovery(&mut self, enabled: bool) -> Result<()> {
        if enabled {
            self.conn
                .execute("DELETE FROM settings WHERE name='discovery_paused'", [])?;
        } else {
            self.conn.execute(
                "INSERT OR REPLACE INTO settings(name,value) VALUES('discovery_paused','1')",
                [],
            )?;
        }
        Ok(())
    }
    pub fn restore_discovery(&mut self) -> Result<()> {
        self.conn
            .execute("DELETE FROM settings WHERE name GLOB 'skip-device:*'", [])?;
        Ok(())
    }
    pub fn allow_device_content(&mut self, id: &str) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let raw: String = tx.query_row("SELECT settings FROM sources WHERE id=?", [id], |r| {
            r.get(0)
        })?;
        let mut source: Source = decode(&raw)?;
        ensure!(
            source.discovered() && !source.content,
            "来源不支持此操作或已授权正文"
        );
        source.content = true;
        tx.execute(
            "UPDATE sources SET settings=?,status='waiting',generation=generation+1 WHERE id=?",
            params![json(&source)?, id],
        )?;
        tx.execute("UPDATE observations SET parser=0 WHERE source_id=?", [id])?;
        audit(&tx, "grant_content", id, "ok", "")?;
        tx.commit()?;
        Ok(())
    }

    pub fn register(&mut self, source: &Source) -> Result<bool> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if source.discovered()
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE name='skip-device:'||?1)",
                [&source.id],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(false);
        }
        let existing: Option<String> = tx
            .query_row(
                "SELECT settings FROM sources WHERE id=?",
                [&source.id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(data) = existing {
            ensure!(
                decode::<Source>(&data)? == *source,
                "登记与现有授权冲突。修改范围前请撤销原授权"
            );
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO sources(id,project,settings) VALUES(?,?,?)",
            params![source.id, source.project, json(source)?],
        )?;
        audit(
            &tx,
            if source.content {
                "grant_content"
            } else {
                "grant_metadata"
            },
            &source.id,
            "ok",
            "",
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn registrations(&self) -> Result<Vec<Registration>> {
        let mut stmt = self
            .conn
            .prepare("SELECT settings,status,scanned_at FROM sources ORDER BY project,id")?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(Registration {
                source: decode(&r.get::<_, String>(0)?)?,
                status: r.get(1)?,
                scanned_at: r.get(2)?,
            });
        }
        Ok(out)
    }

    /// Revoke the reader and purge its rebuildable projection. Deliberately do not cascade to knowledge.
    pub fn revoke(&mut self, id: &str) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM sharing WHERE project=(SELECT project FROM sources WHERE id=?)",
            [id],
        )?;
        tx.execute(
            "DELETE FROM message_fts WHERE rowid IN(
            SELECT seq FROM messages JOIN observations USING(slot) WHERE source_id=?)",
            [id],
        )?;
        tx.execute("INSERT OR REPLACE INTO settings(name,value) SELECT 'skip-device:'||id,'1' FROM sources WHERE id=? AND json_extract(settings,'$.cwd')='@device'",[id])?;
        let count = tx.execute("DELETE FROM observations WHERE source_id=?", [id])?;
        ensure!(
            tx.execute("DELETE FROM sources WHERE id=?", [id])? == 1,
            "该来源未登记"
        );
        tx.execute("DELETE FROM approvals", [])?;
        audit(&tx, "revoke", id, "ok", "")?;
        tx.commit()?;
        self.conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);")?;
        Ok(count)
    }

    pub fn begin_scan(&self, id: &str) -> Result<i64> {
        Ok(self.conn.query_row("UPDATE sources SET generation=generation+1,status='scanning' WHERE id=? RETURNING generation",
            [id],|r|r.get(0))?)
    }

    pub fn stamps(&self, id: &str) -> Result<HashMap<String, Stamp>> {
        let mut stmt = self.conn.prepare(
            "SELECT slot,name,stamp,stale,parser,rules,json_extract(head,'$.coverage') IN ('partial','unsupported') FROM observations WHERE source_id=?",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok((
                r.get(0)?,
                Stamp {
                    name: r.get(1)?,
                    stamp: r.get(2)?,
                    stale: r.get(3)?,
                    current: r.get::<_, i64>(4)? == PARSER_VERSION
                        && r.get::<_, i64>(5)? == RULE_VERSION,
                    incomplete: r.get(6)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn previous(&self, slot: &str) -> Result<Option<(String, Record)>> {
        let cp:Option<String>=self.conn.query_row("SELECT checkpoint FROM observations WHERE slot=? AND checkpoint IS NOT NULL AND stale=0",
            [slot],|r|r.get(0)).optional()?;
        cp.map(|s| Ok((s, record_for(&self.conn, slot)?)))
            .transpose()
    }

    pub fn observe(&mut self, input: Observation<'_>) -> Result<()> {
        let Observation {
            source,
            generation,
            slot,
            path,
            stamp,
            record,
            checkpoint,
        } = input;
        let id = record.head.key.id();
        ensure!(
            source.project == record.head.project
                && source.key(&record.head.key.native_id) == record.head.key,
            "记录不属于授权项目"
        );
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        generation_matches(&tx, &source.id, generation)?;
        let conflict: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM observations WHERE sid=?1 AND project<>?2
            UNION ALL SELECT 1 FROM reviews WHERE sid=?1 AND project<>?2
            UNION ALL SELECT 1 FROM assets WHERE sid=?1 AND project<>?2
            UNION ALL SELECT 1 FROM observations WHERE slot=?3 AND source_id<>?4)",
            params![id, source.project, slot, source.id],
            |r| r.get(0),
        )?;
        ensure!(!conflict, "会话标识与其他范围冲突，请使用独立的 profile");
        let now = unix_now();
        let expired = !source.root.as_os_str().is_empty() && record.head.updated < now - RETENTION;
        let allowed = source.content && !expired;
        let head = if allowed {
            record.head.clone()
        } else {
            metadata(&record.head)
        };
        let signals = if allowed {
            signals(record)
        } else {
            Signals::default()
        };
        let category = assess(&head, signals, now, &[], false, false, None).class;
        let parent = head
            .relation
            .as_ref()
            .map(|r| head.key.sibling(&r.parent_native_id).id());
        let quality = match head.coverage {
            Coverage::Fresh => 3,
            Coverage::Partial => 2,
            Coverage::Metadata => 1,
            _ => 0,
        };
        let bytes = if allowed {
            record.messages.iter().map(|m| m.text.len()).sum::<usize>() + head.title.len()
        } else {
            0
        };
        drop_messages(&tx, slot)?;
        tx.execute("DELETE FROM observations WHERE slot=?", [slot])?;
        tx.execute("INSERT INTO observations(slot,source_id,sid,project,agent,name,stamp,parser,rules,checkpoint,
            head,signals,updated,quality,title,native_archive,category,duplicate_hash,parent,content_bytes,cached_at)
            VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![slot,source.id,id,head.project,head.key.agent.slug(),path,stamp,PARSER_VERSION,RULE_VERSION,
            if allowed {checkpoint}else{None},json(&head)?,json(&signals)?,head.updated,quality,head.title,
            name(head.archive)?,name(category)?,head.duplicate_digest,parent,i64::try_from(bytes)?,now])?;
        if allowed {
            let mut insert = tx.prepare_cached(
                "INSERT INTO messages(slot,line,reference,message) VALUES(?,?,?,?)",
            )?;
            let mut index =
                tx.prepare_cached("INSERT INTO message_fts(rowid,tokens) VALUES(?,?)")?;
            for m in &record.messages {
                insert.execute(params![
                    slot,
                    i64::try_from(m.number)?,
                    m.reference(&id),
                    json(m)?
                ])?;
                index.execute(params![tx.last_insert_rowid(), index_text(&m.text)])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Unseen files are uncertain, never interpreted as deleted.
    pub fn finish_scan(
        &mut self,
        id: &str,
        generation: i64,
        seen: &HashSet<String>,
        status: &str,
    ) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        generation_matches(&tx, id, generation)?;
        let mut affected = 0;
        {
            let mut query =
                tx.prepare("SELECT slot FROM observations WHERE source_id=? AND stale=0")?;
            let slots = query
                .query_map([id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut update = tx.prepare("UPDATE observations SET stale=1 WHERE slot=?")?;
            for slot in slots {
                if !seen.contains(&slot) {
                    affected += update.execute([slot])?;
                }
            }
        }
        tx.execute(
            "UPDATE sources SET status=?,scanned_at=? WHERE id=?",
            params![status, unix_now(), id],
        )?;
        tx.commit()?;
        Ok(affected)
    }

    pub fn trim_cache(&mut self) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut evicted = 0;
        {
            let mut query=tx.prepare("SELECT slot,head FROM (
                SELECT slot,head,updated,SUM(content_bytes) OVER(PARTITION BY project ORDER BY updated DESC,slot) AS accumulated
                FROM observations WHERE content_bytes>0
            ) WHERE updated<?1 OR accumulated>?2")?;
            let mut rows = query.query(params![unix_now() - RETENTION, CACHE_BYTES])?;
            let mut slots: Vec<(String, String)> = Vec::new();
            while let Some(r) = rows.next()? {
                slots.push((r.get(0)?, r.get(1)?));
            }
            drop(rows);
            for (slot, raw) in slots {
                let head = metadata(&decode(&raw)?);
                drop_messages(&tx, &slot)?;
                tx.execute("UPDATE observations SET checkpoint=NULL,head=?,signals=?,title=?,category='unknown',
                    content_bytes=0,duplicate_hash=NULL,quality=1 WHERE slot=?",
                    params![json(&head)?,json(&Signals::default())?,head.title,slot])?;
                evicted += 1;
            }
        }
        tx.commit()?;
        Ok(evicted)
    }

    pub fn record(&self, id: &str) -> Result<Record> {
        let tx = self.conn.unchecked_transaction()?;
        let (slot, stale): (String, bool) = tx
            .query_row(
                "SELECT slot,stale FROM current_observations WHERE sid=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .context("找不到本分区的会话")?;
        let mut r = record_for(&tx, &slot)?;
        if stale {
            r.head.coverage = Coverage::Stale;
            r.head.archive = Archive::Unknown;
            r.head.activity = Activity::Unknown;
        }
        tx.commit()?;
        Ok(r)
    }

    pub fn location(&self, id: &str) -> Result<Location> {
        let (settings,name,stale):(String,String,bool)=self.conn.query_row(
            "SELECT s.settings,o.name,o.stale FROM current_observations o JOIN sources s ON s.id=o.source_id WHERE o.sid=?",
            [id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).context("已撤销授权或未找到来源")?;
        Ok(Location {
            source: decode(&settings)?,
            name,
            stale,
        })
    }

    pub fn evidence(&self, reference: &str) -> Result<Evidence> {
        let (id,head,stale,message):(String,String,bool,String)=self.conn.query_row(
            "SELECT o.sid,o.head,o.stale,m.message FROM messages m JOIN current_observations o USING(slot) WHERE m.reference=?",
            [reference],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).context("锚点已变化、已过期或无权限")?;
        let h: Head = decode(&head)?;
        let message: Message = decode(&message)?;
        ensure!(message.reference(&id) == reference, "消息摘要已变化");
        Ok(Evidence {
            reference: reference.into(),
            session_id: id,
            project: h.project,
            title: h.title,
            provider: h.key.agent,
            message,
            coverage: if stale { Coverage::Stale } else { h.coverage },
        })
    }
}
