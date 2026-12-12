use super::*;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibrarySnapshot {
    pub format: u32,
    pub domain: String,
    pub created_at: i64,
    pub assets: Vec<Asset>,
}

pub fn validate_body(body: &str) -> Result<()> {
    ensure!(
        !body.trim().is_empty() && body.chars().count() <= 1200 && body.trim() == body,
        "知识正文需要 1 到 1200 字，首尾不能有空格"
    );
    ensure!(
        !body.chars().any(|ch| ch.is_control() && ch != '\n')
            && redact(body) == body
            && !body.contains("[敏感内容已省略]"),
        "正文含敏感信息、路径或控制字符，请先清理"
    );
    Ok(())
}

fn insert_asset(tx: &Connection, asset: &Asset) -> Result<()> {
    tx.execute("INSERT INTO assets(id,version,sid,project,reference,kind,data,saved_at) VALUES(?,?,?,?,?,?,?,?)",
        params![asset.id,asset.version,asset.session_id,asset.project,asset.reference,name(asset.kind)?,json(asset)?,asset.saved_at])?;
    Ok(())
}

fn latest(db: &Connection, id: &str) -> Result<Asset> {
    let data: String = db
        .query_row("SELECT data FROM latest_assets WHERE id=?", [id], |r| {
            r.get(0)
        })
        .context("找不到知识条目")?;
    decode(&data)
}

impl Store {
    pub fn adopt(&mut self, asset: &Asset) -> Result<Asset> {
        validate_body(&asset.body)?;
        ensure!(
            asset.version == 1 && asset.verified_source,
            "请先核对证据来源"
        );
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let found: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM current_observations o JOIN sources s ON s.id=o.source_id
            WHERE o.sid=?1 AND o.project=?2 AND o.stale=0 AND json_extract(o.head,'$.revision')=?4
            AND json_extract(s.settings,'$.content')=1 AND (
                (json_extract(o.head,'$.coverage')='fresh' AND EXISTS(
                    SELECT 1 FROM messages m WHERE m.slot=o.slot AND m.reference=?3 AND m.line=?5))
                OR json_extract(o.head,'$.coverage')='metadata'))",
            params![
                asset.session_id,
                asset.project,
                asset.reference,
                asset.source_revision,
                i64::try_from(asset.message_number)?
            ],
            |r| r.get(0),
        )?;
        ensure!(found, "提交时证据已变化，请刷新");
        let existing: Option<String> = tx
            .query_row(
                "SELECT data FROM latest_assets WHERE project=? AND reference=?
            AND kind=? AND json_extract(data,'$.body')=? LIMIT 1",
                params![
                    asset.project,
                    asset.reference,
                    name(asset.kind)?,
                    asset.body
                ],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(data) = existing {
            return decode(&data);
        }
        insert_asset(&tx, asset)?;
        audit(&tx, "adopt", &asset.id, "ok", "")?;
        tx.commit()?;
        Ok(asset.clone())
    }

    pub fn revise(&mut self, id: &str, version: u32, body: &str) -> Result<Asset> {
        validate_body(body)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut asset = latest(&tx, id)?;
        ensure!(asset.version == version, "该知识已有新版本，请重新打开");
        if asset.body == body {
            return Ok(asset);
        }
        asset.body = body.to_string();
        asset.supersedes = Some(version);
        asset.content_hash = fingerprint(&[body]);
        asset.artifacts = if asset.kind == AssetKind::Artifact {
            artifact_hints(body)
        } else {
            Vec::new()
        };
        asset.version = version.checked_add(1).context("版本号越界")?;
        asset.saved_at = unix_now();
        // The adoption-time quote remains immutable. A rewrite is an editorial decision.
        asset.verified_source = false;
        insert_asset(&tx, &asset)?;
        audit(&tx, "revise", id, "ok", "")?;
        tx.commit()?;
        Ok(asset)
    }

    pub fn asset(&self, id: &str) -> Result<Asset> {
        latest(&self.conn, id)
    }

    pub fn saved_anchor(&self, reference: &str) -> Result<(String, String)> {
        self.conn
            .query_row(
                "SELECT sid,project FROM assets WHERE reference=? LIMIT 1",
                [reference],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .context("锚点未建索引或没有采纳记录")
    }

    pub fn versions(&self, id: &str) -> Result<Vec<Asset>> {
        let mut stmt = self
            .conn
            .prepare("SELECT data FROM assets WHERE id=? ORDER BY version DESC LIMIT 200")?;
        let mut rows = stmt.query([id])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(decode(&r.get::<_, String>(0)?)?);
        }
        Ok(out)
    }

    pub fn assets(
        &self,
        project: Option<&str>,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Asset>> {
        ensure!(query.chars().count() <= 200, "查询过长");
        let mut stmt = self.conn.prepare(
            "SELECT data FROM latest_assets WHERE (?1 IS NULL OR project=?1)
            AND (?2='' OR instr(lower(json_extract(data,'$.body')),lower(?2))>0)
            ORDER BY saved_at DESC,id LIMIT ?3 OFFSET ?4",
        )?;
        let mut rows = stmt.query(params![
            project,
            query.trim(),
            limit.clamp(1, 200) as i64,
            i64::try_from(offset)?
        ])?;
        let mut assets = Vec::new();
        while let Some(r) = rows.next()? {
            assets.push(decode(&r.get::<_, String>(0)?)?);
        }
        Ok(assets)
    }

    pub fn snapshot(&self) -> Result<LibrarySnapshot> {
        let tx = self.conn.unchecked_transaction()?;
        let domain: String =
            tx.query_row("SELECT value FROM settings WHERE name='domain'", [], |r| {
                r.get(0)
            })?;
        let total: i64 = tx.query_row(
            "SELECT COALESCE(SUM(length(cast(data AS BLOB))),0) FROM assets",
            [],
            |r| r.get(0),
        )?;
        ensure!(total <= 30 * 1024 * 1024, "知识库超过单包备份限制");
        let mut assets = Vec::new();
        {
            let mut stmt = tx.prepare("SELECT data FROM assets ORDER BY id,version")?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                assets.push(decode(&r.get::<_, String>(0)?)?);
            }
        }
        tx.commit()?;
        Ok(LibrarySnapshot {
            format: 1,
            domain,
            created_at: unix_now(),
            assets,
        })
    }

    /// Import into an unused partition. No file path, grant or live evidence status is restored.
    pub fn restore(&mut self, backup: LibrarySnapshot) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let domain: String =
            tx.query_row("SELECT value FROM settings WHERE name='domain'", [], |r| {
                r.get(0)
            })?;
        ensure!(
            backup.format == 1 && backup.domain == domain,
            "备份版本或分区不匹配"
        );
        let used: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM assets UNION ALL SELECT 1 FROM sources
            UNION ALL SELECT 1 FROM reviews UNION ALL SELECT 1 FROM audit)",
            [],
            |r| r.get(0),
        )?;
        ensure!(!used, "只能恢复至空白分区，请另选新的数据目录");
        let count = backup.assets.len();
        ensure!(count > 0, "没有可还原的资产");
        let mut prev: HashMap<String, Asset> = HashMap::new();
        for mut asset in backup.assets {
            validate_body(&asset.body)?;
            if asset.content_hash.is_empty() {
                asset.content_hash = fingerprint(&[&asset.body]);
            }
            ensure!(
                asset.content_hash == fingerprint(&[&asset.body])
                    && asset.artifacts.len() <= 12
                    && asset.artifacts.iter().all(|h| h.value.len() <= 240
                        && !h.value.chars().any(char::is_control)
                        && redact(&h.value) == h.value),
                "资产内容摘要或成果标识不合法"
            );
            ensure!(
                uuid::Uuid::parse_str(&asset.id).is_ok()
                    && !asset.project.is_empty()
                    && asset.project.chars().count() <= 80
                    && !asset.project.chars().any(char::is_control)
                    && asset.quote.chars().count() <= 321
                    && redact(&asset.quote) == asset.quote
                    && redact(&asset.project) == asset.project
                    && [&asset.session_id, &asset.reference, &asset.source_revision]
                        .iter()
                        .all(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())),
                "备份记录校验失败"
            );
            if let Some(old) = prev.get(&asset.id) {
                ensure!(
                    old.version.checked_add(1) == Some(asset.version)
                        && old.reference == asset.reference
                        && old.project == asset.project
                        && old.session_id == asset.session_id
                        && old.kind == asset.kind
                        && old.quote == asset.quote,
                    "知识版本链不连续"
                );
            } else {
                ensure!(asset.version == 1, "缺少知识初始版本");
            }
            asset.verified_source = false;
            insert_asset(&tx, &asset)?;
            prev.insert(asset.id.clone(), asset);
        }
        audit(&tx, "restore", "partition", "ok", "")?;
        tx.commit()?;
        Ok(count)
    }
}
