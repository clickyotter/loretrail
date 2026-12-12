use super::*;
use session_providers::{Checkpoint, Example, examples, same_project};
use session_store::Observation;
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Default, Clone, Serialize)]
pub struct ScanReport {
    pub sources: usize,
    pub discovered: usize,
    pub seen: usize,
    pub parsed: usize,
    pub appended: usize,
    pub skipped: usize,
    pub excluded: usize,
    pub stale: usize,
    pub issues: usize,
    pub offline: usize,
    pub evicted: usize,
    pub cancelled: bool,
}

pub struct Grant {
    pub provider: Provider,
    pub profile: String,
    pub host: Option<String>,
    pub project: String,
    pub root: PathBuf,
    pub cwd: String,
    pub content: bool,
}

pub fn validate_label(label: &str) -> Result<()> {
    ensure!(
        !label.is_empty()
            && label.trim() == label
            && label.chars().count() <= 80
            && !label.chars().any(char::is_control)
            && !label.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            && label != "."
            && label != ".."
            && redact(label) == label,
        "项目或标签名称不合法，不能包含路径、凭证或控制符"
    );
    Ok(())
}

impl Manager {
    pub fn grant(&mut self, grant: Grant) -> Result<Source> {
        ensure!(
            !self.config.demo(),
            "演示分区只使用内置记录，请使用自己的分区"
        );
        validate_label(&grant.project)?;
        validate_domain(&grant.profile)?;
        let host = match grant.host {
            Some(h) => {
                validate_domain(&h)?;
                h
            }
            None => self.db.host()?,
        };
        let cwd = grant.cwd.trim();
        let path = cwd.replace('\\', "/");
        let absolute = path.starts_with('/')
            || (path.as_bytes().get(1) == Some(&b':') && path.as_bytes().get(2) == Some(&b'/'));
        ensure!(
            (absolute || (grant.provider.extended() && path == "@folder"))
                && !path.trim_matches('/').is_empty()
                && !path.starts_with("//")
                && !path.split('/').any(|piece| matches!(piece, ".." | "."))
                && !cwd.chars().any(char::is_control)
                && cwd.len() <= 4096,
            "请明确填写日志中项目的绝对工作目录"
        );
        let p = DiskProvider::open(Source {
            id: String::new(),
            provider: grant.provider,
            host,
            profile: grant.profile,
            project: grant.project,
            root: grant.root,
            cwd: cwd.to_string(),
            content: grant.content,
        })?;
        let mut source = p.source().clone();
        let data_path = self.config.base.canonicalize()?;
        ensure!(
            !source.root.starts_with(&data_path) && !data_path.starts_with(&source.root),
            "来源与索引目录不能重叠"
        );
        let root = source.root.to_str().context("目录名无法精确表示")?;
        source.id = fingerprint(&[
            source.provider.slug(),
            &source.host,
            &source.profile,
            root,
            &source.cwd,
        ]);
        for old in self.db.registrations()? {
            let s = old.source;
            if s.id == source.id {
                continue;
            }
            if s.host == source.host
                && s.provider == source.provider
                && s.profile == source.profile
                && same_project(&s.cwd, &source.cwd)
            {
                ensure!(s.project == source.project, "同一来源工作区已归入其他项目");
                ensure!(
                    !s.root.starts_with(&source.root) && !source.root.starts_with(&s.root),
                    "已有重叠的来源登记"
                );
            }
        }
        self.db.register(&source)?;
        Ok(source)
    }

    pub fn registrations(&self) -> Result<Vec<Registration>> {
        self.db.registrations()
    }

    pub fn revoke(&mut self, id: &str) -> Result<usize> {
        ensure!(!self.config.demo(), "无需撤销离线示例");
        self.db.revoke(id)
    }

    pub(crate) fn load_demo(&mut self) -> Result<ScanReport> {
        let mut groups: BTreeMap<String, Vec<Example>> = BTreeMap::new();
        for ex in examples()? {
            groups.entry(ex.source.id.clone()).or_default().push(ex);
        }
        let mut report = ScanReport {
            sources: groups.len(),
            ..Default::default()
        };
        for (id, batch) in groups {
            let src = &batch[0].source;
            self.db.register(src)?;
            let stamps = self.db.stamps(&id)?;
            let mut seen = HashSet::new();
            let mut generation = None;
            for e in &batch {
                report.seen += 1;
                let slot = fingerprint(&[&id, e.name]);
                seen.insert(slot.clone());
                if stamps
                    .get(&slot)
                    .is_some_and(|v| v.current && !v.stale && v.stamp == e.record.head.revision)
                {
                    report.skipped += 1;
                    continue;
                }
                if generation.is_none() {
                    generation = Some(self.db.begin_scan(&id)?);
                }
                self.db.observe(Observation {
                    source: src,
                    generation: generation.unwrap(),
                    slot: &slot,
                    path: e.name,
                    stamp: &e.record.head.revision,
                    checkpoint: None,
                    record: &e.record,
                })?;
                report.parsed += 1;
            }
            if let Some(generation) = generation {
                report.stale += self.db.finish_scan(&id, generation, &seen, "embedded")?;
            }
        }
        Ok(report)
    }

    pub fn refresh(&mut self, project: Option<&str>, force: bool) -> Result<ScanReport> {
        self.scan(project, force, &AtomicBool::new(false), |_| {})
    }

    pub fn scan(
        &mut self,
        project: Option<&str>,
        force: bool,
        cancel: &AtomicBool,
        mut progress: impl FnMut(&ScanReport),
    ) -> Result<ScanReport> {
        if self.config.demo() {
            return self.load_demo();
        }
        let mut result = ScanReport::default();
        for reg in self.db.registrations()? {
            let src = &reg.source;
            if project.is_some_and(|p| p != src.project) {
                continue;
            }
            if cancel.load(Ordering::Relaxed) {
                result.cancelled = true;
                break;
            }
            result.sources += 1;
            let generation = self.db.begin_scan(&src.id)?;
            let mut seen = HashSet::new();
            let setup = DiskProvider::open(src.clone()).and_then(|p| Ok((p.enumerate()?, p)));
            let Ok((inventory, reader)) = setup else {
                result.offline += 1;
                result.stale += self.db.finish_scan(&src.id, generation, &seen, "offline")?;
                continue;
            };
            let mut incomplete = inventory.incomplete;
            result.issues +=
                inventory.refused + usize::from(inventory.incomplete && inventory.refused == 0);
            let stamps = self.db.stamps(&src.id)?;
            for file in inventory.files {
                if cancel.load(Ordering::Relaxed) {
                    result.cancelled = true;
                    break;
                }
                result.seen += 1;
                if result.seen % 20 == 0 {
                    progress(&result);
                }
                let previous = stamps.get(&file.slot).filter(|stamp| {
                    !force && stamp.current && !stamp.stale && stamp.name == file.name
                });
                if let Some(v) = previous.filter(|v| v.stamp == file.stamp) {
                    if v.incomplete {
                        result.issues += 1;
                        incomplete = true;
                    }
                    result.skipped += 1;
                    seen.insert(file.slot);
                    continue;
                }
                let prior = if previous.is_some() {
                    self.db.previous(&file.slot)?.and_then(|(json, r)| {
                        serde_json::from_str::<Checkpoint>(&json)
                            .ok()
                            .map(|cp| (cp, r))
                    })
                } else {
                    None
                };
                match reader.read(&file, prior) {
                    Ok(ReadOutcome::Unchanged) => {
                        result.skipped += 1;
                        seen.insert(file.slot);
                    }
                    Ok(ReadOutcome::Excluded) => {
                        result.excluded += 1;
                    }
                    Ok(ReadOutcome::Parsed {
                        record,
                        checkpoint,
                        appended,
                    }) => {
                        if matches!(
                            record.head.coverage,
                            Coverage::Partial | Coverage::Unsupported
                        ) {
                            result.issues += 1;
                            incomplete = true;
                        }
                        self.db.observe(Observation {
                            source: src,
                            generation,
                            slot: &file.slot,
                            path: &file.name,
                            stamp: &file.stamp,
                            record: &record,
                            checkpoint: Some(&serde_json::to_string(&checkpoint)?),
                        })?;
                        seen.insert(file.slot);
                        result.parsed += 1;
                        if appended {
                            result.appended += 1;
                        }
                        if result.parsed % 25 == 0 {
                            result.evicted += self.db.trim_cache()?;
                        }
                    }
                    Err(_) => {
                        result.issues += 1;
                        incomplete = true;
                    }
                }
            }
            let status = if result.cancelled {
                // Untouched entries have not been checked. Cancellation is not an absence observation.
                seen.extend(stamps.keys().cloned());
                "cancelled"
            } else if incomplete {
                "partial"
            } else {
                "ready"
            };
            result.stale += self.db.finish_scan(&src.id, generation, &seen, status)?;
            if result.cancelled {
                break;
            }
        }
        result.evicted += self.db.trim_cache()?;
        progress(&result);
        Ok(result)
    }
}
