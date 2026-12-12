use super::*;
use rusqlite::{params_from_iter, types::Value};

#[derive(Debug, Default, Clone, Serialize)]
pub struct Counts {
    pub project: String,
    pub visible: u32,
    pub pending: u32,
    pub kept: u32,
    pub archived: u32,
    pub hidden: u32,
    pub assets: u32,
}

const STATE: &str =
    "CASE WHEN r.state='reviewed' AND r.revision!=json_extract(o.head,'$.revision') THEN 'pending'
    ELSE COALESCE(r.state,'pending') END";
const GROUP: &str = "(SELECT d.sid FROM current_observations d
    WHERE d.project=o.project AND d.duplicate_hash=o.duplicate_hash AND d.stale=0
    ORDER BY d.updated,d.sid LIMIT 1)";

fn snippet(text: &str, query: &str) -> String {
    let at = text
        .to_lowercase()
        .find(&query.to_lowercase())
        .unwrap_or_default();
    let start = text
        .char_indices()
        .take_while(|(i, _)| *i < at)
        .count()
        .saturating_sub(20);
    let mut value = if start > 0 {
        String::from("…")
    } else {
        String::new()
    };
    value.extend(text.chars().skip(start).take(90));
    if text.chars().nth(start + 90).is_some() {
        value.push('…');
    }
    value.replace(['\r', '\n'], " ")
}

impl Store {
    pub fn search(&self, filter: &Filter) -> Result<Vec<Hit>> {
        let query = filter.query.trim();
        ensure!(
            query.chars().count() <= 200 && !query.chars().any(char::is_control),
            "搜索内容过长或含控制字符"
        );
        let mut args: Vec<Value> = Vec::new();
        let mut clauses = vec![String::from("1=1")];
        let mut sql = String::new();
        let searching = !query.is_empty();
        if searching {
            let terms = search_terms(query);
            let literal = terms.is_empty()
                || terms
                    .iter()
                    .any(|s| s.chars().count() == 1 && !s.is_ascii());
            if literal {
                sql.push_str(
                    "WITH matched AS(SELECT slot,min(seq) AS seq FROM messages
                    WHERE instr(lower(json_extract(message,'$.text')),lower(?))>0 GROUP BY slot) ",
                );
                args.push(query.to_owned().into());
            } else {
                sql.push_str("WITH matched AS(SELECT m.slot,min(m.seq) AS seq FROM message_fts
                    JOIN messages m ON m.seq=message_fts.rowid WHERE message_fts MATCH ? GROUP BY m.slot) ");
                let fts = terms
                    .iter()
                    .map(|v| format!("\"{v}\""))
                    .collect::<Vec<_>>()
                    .join(" AND ");
                args.push(fts.into());
            }
        }
        sql.push_str(&format!("SELECT o.sid,o.head,o.signals,o.stale,{STATE},r.class,COALESCE(r.tags,'[]'),COALESCE(r.version,0),
            (SELECT json_group_array(kind) FROM latest_assets a WHERE a.sid=o.sid AND a.project=o.project),
            CASE WHEN o.duplicate_hash IS NOT NULL AND o.stale=0 THEN {GROUP} END,
            (SELECT COUNT(*) FROM current_observations c WHERE c.parent=o.sid AND c.project=o.project),"));
        if searching {
            sql.push_str("m.reference,m.message FROM current_observations o LEFT JOIN reviews r ON r.sid=o.sid
                LEFT JOIN matched h ON h.slot=o.slot LEFT JOIN messages m ON m.seq=h.seq ");
            clauses.push("(m.seq IS NOT NULL OR instr(lower(o.title),lower(?))>0)".into());
            args.push(query.to_owned().into());
        } else {
            sql.push_str(
                "NULL,NULL FROM current_observations o LEFT JOIN reviews r ON r.sid=o.sid ",
            );
        }
        if let Some(id) = &filter.session_id {
            clauses.push("o.sid=?".into());
            args.push(id.clone().into());
        }
        if let Some(p) = &filter.project {
            clauses.push("o.project=?".into());
            args.push(p.clone().into());
        }
        if let Some(p) = filter.provider {
            clauses.push("o.agent=?".into());
            args.push(p.slug().to_owned().into());
        }
        if let Some(a) = filter.archive {
            clauses.push("(CASE WHEN o.stale THEN 'unknown' ELSE o.native_archive END)=?".into());
            args.push(name(a)?.into());
        }
        if let Some(s) = filter.review {
            clauses.push(format!("({STATE})=?"));
            args.push(name(s)?.into());
        } else if !filter.include_hidden {
            clauses.push("COALESCE(r.state,'pending') NOT IN ('hidden','local_archive')".into());
        }
        if let Some(class) = filter.class {
            clauses.push("COALESCE(r.class,CASE WHEN EXISTS(SELECT 1 FROM assets a WHERE a.sid=o.sid AND a.project=o.project)
                THEN CASE WHEN o.category IN ('casual','mixed') THEN 'mixed' ELSE 'work' END ELSE o.category END)=?".into());
            args.push(name(class)?.into());
        }
        if let Some(tag) = &filter.tag {
            clauses.push("EXISTS(SELECT 1 FROM json_each(r.tags) WHERE value=?)".into());
            args.push(tag.clone().into());
        }
        if let Some(since) = filter.since {
            clauses.push("o.updated>=?".into());
            args.push(since.into());
        }
        if let Some(until) = filter.until {
            clauses.push("o.updated<?".into());
            args.push(until.into());
        }
        if filter.only_duplicates {
            clauses.push("o.stale=0 AND o.duplicate_hash IS NOT NULL AND EXISTS(SELECT 1 FROM current_observations d
                WHERE d.project=o.project AND d.stale=0 AND d.duplicate_hash=o.duplicate_hash AND d.sid<>o.sid)".into());
        }
        if filter.only_suggestions {
            clauses.push(format!("o.stale=0 AND o.parent IS NULL AND o.quality=3 AND ({STATE})='pending'
                AND NOT EXISTS(SELECT 1 FROM assets a WHERE a.sid=o.sid)
                AND (COALESCE(r.class,o.category)='casual' OR json_extract(o.head,'$.message_count')=0)"));
        }
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
        sql.push_str(" ORDER BY o.updated DESC,o.sid LIMIT ? OFFSET ?");
        let limit = if filter.limit == 0 {
            50
        } else {
            filter.limit.min(200)
        };
        // Rules depend on the current date. Evaluate on demand, then page the eligible rows.
        if filter.only_suggestions {
            args.push((-1i64).into());
            args.push(0i64.into());
        } else {
            args.push((limit as i64).into());
            args.push(i64::try_from(filter.offset)?.into());
        }
        let mut skip = filter.offset;
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(args))?;
        let mut hits = Vec::new();
        let now = unix_now();
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let mut head: Head = decode(&r.get::<_, String>(1)?)?;
            if r.get::<_, bool>(3)? {
                head.coverage = Coverage::Stale;
                head.archive = Archive::Unknown;
                head.activity = Activity::Unknown;
            }
            let signals: Signals = decode(&r.get::<_, String>(2)?)?;
            let review: ReviewState = from_name(&r.get::<_, String>(4)?)?;
            let manual = r
                .get::<_, Option<String>>(5)?
                .as_deref()
                .map(from_name::<SessionClass>)
                .transpose()?;
            let tags = decode(&r.get::<_, String>(6)?)?;
            let approved: Vec<AssetKind> = decode(&r.get::<_, String>(8)?)?;
            let duplicate_of = r.get::<_, Option<String>>(9)?.filter(|k| *k != id);
            let mut assessment = assess(
                &head,
                signals,
                now,
                &approved,
                review == ReviewState::Keep,
                duplicate_of.is_some(),
                manual,
            );
            let children = r.get(10)?;
            if children > 0 {
                assessment.protected = true;
                assessment.reasons.push(Reason {
                    note: "含子会话或分支".into(),
                    points: 0,
                    line: None,
                });
                if assessment.suggested == "可本地整理" {
                    assessment.suggested = "待审阅".into();
                }
            }
            if filter.only_suggestions {
                if assessment.suggested != "可本地整理" {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
            }
            let card = Card {
                head,
                review,
                assessment,
                tags,
                knowledge_count: approved.len() as u32,
                duplicate_of,
                children,
                manual_class: manual,
                review_version: u64::try_from(r.get::<_, i64>(7)?)?,
            };
            let msg = r
                .get::<_, Option<String>>(12)?
                .as_deref()
                .map(decode::<Message>)
                .transpose()?;
            hits.push(Hit {
                card,
                evidence: r.get(11)?,
                snippet: msg.map(|m| snippet(&m.text, query)),
            });
            if hits.len() >= limit {
                break;
            }
        }
        Ok(hits)
    }

    pub fn card(&self, id: &str) -> Result<Card> {
        let filter = Filter {
            session_id: Some(id.to_string()),
            include_hidden: true,
            limit: 1,
            ..Default::default()
        };
        Ok(self
            .search(&filter)?
            .pop()
            .context("会话不在本分区或来源授权已撤销")?
            .card)
    }

    pub fn counts(&self) -> Result<Vec<Counts>> {
        let mut stmt=self.conn.prepare(&format!(
            "WITH projects AS (SELECT project FROM sources UNION SELECT project FROM assets),
                entries AS (SELECT o.project,{STATE} AS state FROM current_observations o LEFT JOIN reviews r ON r.sid=o.sid)
            SELECT p.project,
                count(e.state) FILTER(WHERE e.state NOT IN('hidden','local_archive')),
                count(e.state) FILTER(WHERE e.state='pending'),
                count(e.state) FILTER(WHERE e.state='keep'),
                count(e.state) FILTER(WHERE e.state='local_archive'),
                count(e.state) FILTER(WHERE e.state='hidden'),
                (SELECT count(*) FROM latest_assets a WHERE a.project=p.project)
            FROM projects p LEFT JOIN entries e ON p.project=e.project GROUP BY p.project ORDER BY 2 DESC,1"))?;
        let rows = stmt.query_map([], |r| {
            Ok(Counts {
                project: r.get(0)?,
                visible: r.get(1)?,
                pending: r.get(2)?,
                kept: r.get(3)?,
                archived: r.get(4)?,
                hidden: r.get(5)?,
                assets: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn children(&self, id: &str) -> Result<Vec<String>> {
        let mut stmt=self.conn.prepare("SELECT sid FROM current_observations WHERE parent=?1
            AND project=(SELECT project FROM current_observations WHERE sid=?1) ORDER BY sid LIMIT 201")?;
        let rows = stmt.query_map([id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
