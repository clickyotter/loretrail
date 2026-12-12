use crate::{Activity, AssetKind, Coverage, Head, Record, Role, clip, search_terms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionClass {
    Work,
    Casual,
    Mixed,
    Unknown,
}

impl SessionClass {
    pub const ALL: [Self; 4] = [Self::Work, Self::Casual, Self::Mixed, Self::Unknown];
    pub fn label(self) -> &'static str {
        match self {
            Self::Work => "工作",
            Self::Casual => "闲聊",
            Self::Mixed => "混合",
            Self::Unknown => "未判定",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reason {
    pub note: String,
    pub points: i32,
    pub line: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assessment {
    pub class: SessionClass,
    pub score: u8,
    pub confidence: String,
    pub reasons: Vec<Reason>,
    pub protected: bool,
    pub suggested: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub kind: AssetKind,
    pub body: String,
    pub reference: String,
    pub number: u64,
}

fn any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}

fn pending(text: &str) -> bool {
    any(
        text,
        &[
            "待办",
            "待复测",
            "待验证",
            "待处理",
            "待修复",
            "还没做",
            "还需要",
            "还需",
            "未解决",
            "未完成",
            "需要复测",
            "下一步",
            "尚未",
            "todo",
            "pending",
            "follow up",
            "not yet",
            "unresolved",
        ],
    )
}

fn decision(text: &str) -> bool {
    any(
        text,
        &[
            "决定",
            "确认采用",
            "就按",
            "同意用",
            "确定用",
            "定为",
            "we decided",
            "approved",
        ],
    )
}

fn artifact(text: &str) -> bool {
    any(
        text,
        &[
            "commit ",
            "提交 ",
            "pr #",
            "pull request",
            "生成了",
            "写入了",
            "产物",
            "已导出",
            "已保存",
            ".md",
            ".rs",
            ".zip",
        ],
    )
}

fn experience(text: &str) -> bool {
    any(
        text,
        &[
            "根因",
            "经验",
            "原因是",
            "解决方法",
            "回滚",
            "排查",
            "root cause",
            "workaround",
        ],
    )
}

fn work(text: &str) -> bool {
    any(
        text,
        &[
            "实现",
            "代码",
            "修复",
            "故障",
            "测试",
            "复测",
            "验证",
            "合并",
            "项目",
            "部署",
            "接口",
            "需求",
            "方案",
            "调研",
            "设计",
            "整理",
            "日志",
            "报告",
            "任务",
            "审核",
            "检查",
            "文档",
            "开发",
            "编译",
            "重构",
            "发布",
            "工作区",
            "排查",
            "调试",
            "交付",
            "导出",
            "审查",
            "输出",
            "备份",
            "bug",
            "fix ",
            "build ",
            "test ",
            "error ",
            "implement ",
            "deploy ",
        ],
    )
}

fn casual(text: &str) -> bool {
    any(
        text,
        &[
            "你好",
            "早上好",
            "晚安",
            "天气",
            "周末",
            "笑话",
            "聊聊",
            "吃什么",
            "谢谢你",
            "hello",
            "good morning",
            "how are you",
            "weather",
        ],
    )
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Signals {
    is_work: bool,
    is_chat: bool,
    open_task: Option<u64>,
    failure: Option<u64>,
    confirmed_decision: Option<u64>,
    useful: Option<u64>,
    user_messages: u32,
    has_tools: bool,
}

pub fn signals(record: &Record) -> Signals {
    let mut is_work = false;
    let mut is_chat = false;
    let mut open_task = None;
    let mut failure = None;
    let mut confirmed_decision = None;
    let mut useful = None;
    let mut user_messages = 0;
    let mut has_tools = false;
    for msg in &record.messages {
        let text = msg.text.to_lowercase();
        if msg.role == Role::User {
            user_messages += 1;
            is_chat |= casual(&text);
            is_work |= work(&text) || decision(&text) || pending(&text) || artifact(&text);
            if decision(&text) {
                confirmed_decision = Some(msg.number);
            }
            if pending(&text) {
                open_task = Some(msg.number);
            }
            if any(
                &text,
                &[
                    "故障",
                    "出错",
                    "崩溃",
                    "报错",
                    "回滚",
                    "复现",
                    "失败",
                    "蓝屏",
                    "宕机",
                    "异常退出",
                    "crash",
                    "failed",
                    "panic",
                    "timeout",
                    "out of memory",
                ],
            ) {
                failure = Some(msg.number);
            }
        }
        if msg.role == Role::Assistant && pending(&text) && open_task.is_none() {
            open_task = Some(msg.number);
        }
        if msg.role == Role::Tool {
            has_tools = true;
            if msg.failed {
                failure = Some(msg.number);
            }
        }
        if experience(&text) {
            useful = Some(msg.number);
        }
    }
    Signals {
        is_work,
        is_chat,
        open_task,
        failure,
        confirmed_decision,
        useful,
        user_messages,
        has_tools,
    }
}

pub fn classify(
    record: &Record,
    now: i64,
    confirmed: &[AssetKind],
    keep: bool,
    duplicate: bool,
) -> Assessment {
    assess(
        &record.head,
        signals(record),
        now,
        confirmed,
        keep,
        duplicate,
        None,
    )
}

pub fn assess(
    head: &Head,
    input: Signals,
    now: i64,
    confirmed: &[AssetKind],
    keep: bool,
    duplicate: bool,
    manual: Option<SessionClass>,
) -> Assessment {
    let Signals {
        mut is_work,
        is_chat,
        open_task,
        failure,
        confirmed_decision,
        useful,
        user_messages,
        has_tools,
    } = input;
    let mut reasons = Vec::new();
    is_work |= has_tools || failure.is_some() || open_task.is_some() || !confirmed.is_empty();
    let complete = head.coverage == Coverage::Fresh;
    let class = if let Some(choice) = manual {
        choice
    } else if !complete && head.message_count == 0 {
        SessionClass::Unknown
    } else {
        match (is_work, is_chat) {
            (true, true) => SessionClass::Mixed,
            (true, false) => SessionClass::Work,
            (false, true) => SessionClass::Casual,
            _ => SessionClass::Unknown,
        }
    };
    let mut add = |note: &str, points, line| {
        reasons.push(Reason {
            note: note.to_string(),
            points,
            line,
        })
    };
    if manual.is_some() {
        add("用户手动指定分类", 0, None);
    }
    if open_task.is_some() || confirmed.contains(&AssetKind::Task) {
        add("提及待处理的工作", 35, open_task);
    }
    if failure.is_some() {
        add("含故障或失败证据", 25, failure);
    }
    if confirmed_decision.is_some() || confirmed.contains(&AssetKind::Decision) {
        add("提及决策或已有采纳", 25, confirmed_decision);
    }
    if confirmed.contains(&AssetKind::Experience) {
        add("已采纳经验", 15, useful);
    }
    if confirmed.contains(&AssetKind::Artifact) {
        add("已确认成果", 30, None);
    }
    let age = now.saturating_sub(head.updated);
    if head.updated > 0 && (0..7 * 86400).contains(&age) && user_messages > 0 {
        add("近 7 天有用户活动", 12, None);
    }
    if class == SessionClass::Casual
        && user_messages <= 3
        && complete
        && age >= 14 * 86400
        && head.updated > 0
    {
        add("超过 14 天的短期闲聊", -15, None);
    }
    let empty = complete && head.message_count == 0 && head.relation.is_none();
    if empty {
        add("完整记录中没有对话", -25, None);
    }
    if duplicate && confirmed.is_empty() {
        add("发现文本一致的独立副本", -15, None);
    }
    if !complete {
        add("来源覆盖需要复核", 0, None);
    }
    if head.activity == Activity::Running {
        add("有尚未结束的回合", 0, None);
    }
    if keep {
        add("用户已锁定保留", 0, None);
    }
    let mut score = (30 + reasons.iter().map(|r| r.points).sum::<i32>()).clamp(0, 100) as u8;
    if keep {
        score = score.max(90);
    }
    let protected = keep
        || !confirmed.is_empty()
        || open_task.is_some()
        || failure.is_some()
        || confirmed_decision.is_some()
        || head.activity == Activity::Running
        || !complete;
    let confidence = if !complete || (class == SessionClass::Unknown && !empty) {
        "低"
    } else if (is_work && has_tools && user_messages > 0) || !confirmed.is_empty() || keep || empty
    {
        "高"
    } else {
        "中"
    };
    let suggested = if !complete {
        "需核对"
    } else if protected || score >= 60 {
        "建议保留"
    } else if confidence != "低"
        && score <= 24
        && head.relation.is_none()
        && (empty || (class == SessionClass::Casual && !is_work))
    {
        "可本地整理"
    } else {
        "待审阅"
    };
    Assessment {
        class,
        score,
        confidence: confidence.into(),
        reasons,
        protected,
        suggested: suggested.into(),
    }
}

pub fn candidates(record: &Record) -> Vec<Candidate> {
    let id = record.head.key.id();
    let mut out = Vec::new();
    for msg in &record.messages {
        if msg.text.is_empty() || msg.text.starts_with("[敏感") || msg.role == Role::Tool {
            continue;
        }
        let t = msg.text.to_lowercase();
        let kind = if msg.role == Role::User && decision(&t) {
            AssetKind::Decision
        } else if pending(&t) {
            AssetKind::Task
        } else if experience(&t) || msg.failed {
            AssetKind::Experience
        } else if artifact(&t) {
            AssetKind::Artifact
        } else {
            continue;
        };
        out.push(Candidate {
            kind,
            body: clip(&msg.text, 320),
            reference: msg.reference(&id),
            number: msg.number,
        });
        if out.len() >= 24 {
            break;
        }
    }
    out
}

pub fn similarity(left: &str, right: &str, a: &[String], b: &[String]) -> f32 {
    fn jaccard(a: BTreeSet<String>, b: BTreeSet<String>) -> f32 {
        a.intersection(&b).count() as f32 / a.union(&b).count().max(1) as f32
    }
    let overlap = jaccard(search_terms(left), search_terms(right));
    let tags = jaccard(a.iter().cloned().collect(), b.iter().cloned().collect());
    let identifiers = |s: &str| {
        s.split_whitespace()
            .filter(|v| v.chars().any(|c| c.is_ascii_digit()) && v.len() >= 3)
            .map(str::to_lowercase)
            .collect::<BTreeSet<_>>()
    };
    let same_identifier = !identifiers(left).is_disjoint(&identifiers(right));
    0.5 * overlap + 0.2 * tags + if same_identifier { 0.3 } else { 0.0 }
}
