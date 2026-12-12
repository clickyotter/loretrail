//! Preview and confirm are the only public review paths. There is intentionally
//! no native writer in this build. File access cannot prove idle or cascade scope.
use super::*;
use serde::Deserialize;
use session_store::ReviewChange;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Keep,
    Reviewed,
    Pending,
    Hide,
    Archive,
    Restore,
    AddTag(String),
    RemoveTag(String),
    Class(Option<SessionClass>),
    NativeArchive,
    NativeUnarchive,
    NativeDelete,
}

impl Action {
    pub fn native(&self) -> bool {
        matches!(
            self,
            Self::NativeArchive | Self::NativeUnarchive | Self::NativeDelete
        )
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Keep => "锁定保留",
            Self::Reviewed => "标为已审阅",
            Self::Pending => "转回待审阅",
            Self::Hide => "本地隐藏",
            Self::Archive => "本地归档",
            Self::Restore => "恢复展示",
            Self::AddTag(_) => "添加标签",
            Self::RemoveTag(_) => "移除标签",
            Self::Class(_) => "调整分类",
            Self::NativeArchive => "原生归档",
            Self::NativeUnarchive => "原生取消归档",
            Self::NativeDelete => "永久删除",
        }
    }
    fn audit_name(&self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Reviewed => "review",
            Self::Pending => "pending",
            Self::Hide => "hide",
            Self::Archive => "local_archive",
            Self::Restore => "restore_view",
            Self::AddTag(_) => "tag",
            Self::RemoveTag(_) => "untag",
            Self::Class(_) => "classify",
            Self::NativeArchive => "native_archive",
            Self::NativeUnarchive => "native_unarchive",
            Self::NativeDelete => "native_delete",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Impact {
    pub id: String,
    pub title: String,
    pub provider: Provider,
    pub before: ReviewState,
    pub after: ReviewState,
    pub activity: Activity,
    pub coverage: Coverage,
    pub children: u32,
    pub knowledge_count: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preview {
    pub action: Action,
    pub project: String,
    pub items: Vec<Impact>,
    pub blockers: Vec<String>,
    pub explanation: String,
    pub expires: i64,
    pub confirmation: Option<String>,
}

struct Planned {
    view: Preview,
    changes: Vec<ReviewChange>,
    epoch: i64,
    digest: String,
}

impl Manager {
    fn plan(&self, ids: &[String], action: Action) -> Result<Planned> {
        ensure!(
            !ids.is_empty() && ids.len() <= 100,
            "每批请选择 1 至 100 条"
        );
        let sorted = ids.iter().collect::<BTreeSet<_>>();
        ensure!(sorted.len() == ids.len(), "同一批中不能重复选择会话");
        let epoch = self.db.epoch()?;
        let mut changes = Vec::new();
        let mut blockers = BTreeSet::new();
        let mut items = Vec::new();
        let mut project = String::new();
        for id in sorted {
            let card = self.db.card(id)?;
            if project.is_empty() {
                project = card.head.project.clone();
            }
            ensure!(project == card.head.project, "批量操作需限定在同一项目");
            let mut state = card.review;
            let mut class = card.manual_class;
            let mut tags = card.tags.clone();
            let mut warnings = Vec::new();
            if card.knowledge_count > 0 {
                warnings.push(format!("保留 {} 条已确认知识", card.knowledge_count));
            }
            if card.children > 0 {
                warnings.push(format!("有 {} 个子会话或分支，不会连带更改", card.children));
            }
            if card.head.relation.is_some() {
                warnings.push("关联的父会话保持原样".into());
            }
            if card.assessment.protected {
                warnings.push("有保留理由，请检查证据".into());
            }
            if card.head.activity == Activity::Unknown {
                warnings.push("无法从文件证明已停止".into());
            }
            if matches!(action, Action::Archive | Action::Hide) {
                if !self.stamp_matches(&card) {
                    blockers.insert("来源文件已变化或不可用，请先刷新".into());
                }
                if card.review == ReviewState::Keep {
                    blockers.insert("存在已锁定条目，请先显式转回待审阅".into());
                }
                if card.head.activity == Activity::Running {
                    blockers.insert("存在未结束的回合".into());
                }
                if card.head.coverage != Coverage::Fresh {
                    blockers.insert("请先核对不完整或不可用的来源".into());
                }
                if card.children > 0 && self.has_unresolved_child(id)? {
                    blockers.insert("子会话仍活动、依赖不完整或存在环".into());
                }
                if matches!(card.review, ReviewState::Hidden | ReviewState::LocalArchive) {
                    blockers.insert("请先恢复已整理的条目".into());
                }
            }
            if card.review == ReviewState::Keep && action == Action::Reviewed {
                blockers.insert("锁定保留需先显式转回待审阅".into());
            }
            match &action {
                Action::Keep => state = ReviewState::Keep,
                Action::Reviewed => state = ReviewState::Reviewed,
                Action::Pending => state = ReviewState::Pending,
                Action::Hide => state = ReviewState::Hidden,
                Action::Archive => state = ReviewState::LocalArchive,
                Action::Restore => {
                    if !matches!(card.review, ReviewState::Hidden | ReviewState::LocalArchive) {
                        blockers.insert("只能恢复已隐藏或本地归档的条目".into());
                    }
                    state = ReviewState::Pending;
                }
                Action::Class(choice) => class = *choice,
                Action::AddTag(tag) => {
                    validate_label(tag)?;
                    ensure!(tag.chars().count() <= 24, "标签最多 24 个字");
                    if !tags.contains(tag) {
                        tags.push(tag.to_string());
                        tags.sort();
                    }
                    ensure!(tags.len() <= 16, "每条最多 16 个标签");
                }
                Action::RemoveTag(tag) => {
                    tags.retain(|v| v != tag);
                }
                Action::NativeArchive | Action::NativeUnarchive | Action::NativeDelete => {
                    let cap = capabilities(card.head.key.agent);
                    blockers.insert(format!("{} 暂不支持。{}", cap.provider.label(), cap.reason));
                    if card.head.activity != Activity::Ended {
                        blockers.insert("无法证明会话处于空闲状态".into());
                    }
                    if card.children > 0 || card.head.relation.is_some() {
                        blockers.insert("原生级联范围尚未验证".into());
                    }
                    if card.assessment.protected {
                        blockers.insert("会话受保留规则保护".into());
                    }
                }
            }
            items.push(Impact {
                id: id.clone(),
                title: card.head.title,
                provider: card.head.key.agent,
                before: card.review,
                after: state,
                activity: card.head.activity,
                coverage: card.head.coverage,
                children: card.children,
                knowledge_count: card.knowledge_count,
                warnings,
            });
            changes.push(ReviewChange {
                id: id.clone(),
                revision: card.head.revision,
                project: project.clone(),
                old_version: card.review_version,
                state,
                tags,
                class,
            });
        }
        let digest = fingerprint(&[
            &self.config.domain,
            &epoch.to_string(),
            &serde_json::to_string(&action)?,
            &serde_json::to_string(&changes)?,
        ]);
        let explanation = if action.native() {
            "只展示能力缺口。本版本未提供原生写入接口。"
        } else if action == Action::Restore {
            "恢复至待审阅。客户端内的原生归档状态不变。"
        } else if action == Action::Pending {
            "解除本地保留或整理标记，回到待审阅。原始会话不变。"
        } else {
            "只更改本地管理记录。不会移动、修改或删除原始会话，也不会连带处理子会话。"
        };
        let view = Preview {
            action,
            project,
            items,
            blockers: blockers.into_iter().collect(),
            explanation: explanation.into(),
            expires: unix_now() + 180,
            confirmation: None,
        };
        Ok(Planned {
            view,
            changes,
            epoch,
            digest,
        })
    }

    fn stamp_matches(&self, card: &Card) -> bool {
        if self.config.demo() {
            return true;
        }
        let Ok(loc) = self.db.location(&card.id()) else {
            return false;
        };
        if loc.stale {
            return false;
        }
        let Ok(source) = DiskProvider::open(loc.source) else {
            return false;
        };
        let Ok(entry) = source.inspect(&loc.name) else {
            return false;
        };
        fingerprint(&[&source.source().id, &entry.name, &entry.stamp]) == card.head.revision
    }

    fn has_unresolved_child(&self, id: &str) -> Result<bool> {
        let mut seen = BTreeSet::from([id.to_string()]);
        let mut queue = self.db.children(id)?;
        while let Some(child) = queue.pop() {
            if !seen.insert(child.clone()) || seen.len() > 200 {
                return Ok(true);
            }
            let c = self.db.card(&child)?;
            if c.head.activity == Activity::Running
                || c.head.coverage != Coverage::Fresh
                || c.review == ReviewState::Keep
                || !self.stamp_matches(&c)
            {
                return Ok(true);
            }
            queue.extend(self.db.children(&child)?);
        }
        Ok(false)
    }

    pub fn preview(&mut self, ids: &[String], action: Action) -> Result<Preview> {
        let mut plan = self.plan(ids, action)?;
        if plan.view.blockers.is_empty() && !plan.view.action.native() {
            let token = self.db.authorize_preview(
                plan.view.action.audit_name(),
                &plan.digest,
                plan.epoch,
                plan.view.expires,
            )?;
            plan.view.confirmation = Some(token);
        } else {
            self.db
                .audit_event(plan.view.action.audit_name(), &plan.digest, "blocked")?;
        }
        Ok(plan.view)
    }

    pub fn confirm(&mut self, ids: &[String], action: Action, token: &str) -> Result<()> {
        ensure!(!action.native(), "此构建不支持任何原生写入");
        let plan = self.plan(ids, action)?;
        if !plan.view.blockers.is_empty() {
            self.db.cancel_preview(token)?;
            anyhow::bail!("保护规则已变化，请重新预览");
        }
        self.db.commit_review(
            plan.view.action.audit_name(),
            &plan.digest,
            plan.epoch,
            token,
            &plan.changes,
        )
    }

    pub fn cancel(&mut self, token: &str) -> Result<bool> {
        self.db.cancel_preview(token)
    }
}
