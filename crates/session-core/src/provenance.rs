//! Extract untrusted, non-executable hints from explicitly adopted artifact descriptions.
//! A hash-shaped token in conversation is not proof that a commit exists.
use crate::redact;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactHint {
    pub kind: ArtifactType,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactType {
    PullRequest,
    Issue,
    Commit,
    RelativeFile,
}

impl ArtifactType {
    pub fn label(self) -> &'static str {
        match self {
            Self::PullRequest => "PR",
            Self::Issue => "任务",
            Self::Commit => "提交",
            Self::RelativeFile => "相对文件",
        }
    }
}

static REFERENCES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)(?P<pr>\b(?:pr|pull request)\s*#[0-9]{1,10})|(?P<issue>\bissue\s*#[0-9]{1,10})|(?P<commit>(?:\bcommit|提交)\s+[a-f0-9]{7,64}\b)|(?P<path>[a-z0-9_.-]+(?:/[a-z0-9_.-]+)+\.(?:rs|md|ts|tsx|js|py|json|txt|css|toml|html|csv|png|pdf|zip)(?::[0-9]{1,8})?)"
).expect("artifact matchers")
});

pub fn artifact_hints(body: &str) -> Vec<ArtifactHint> {
    let mut out = Vec::new();
    for m in REFERENCES.captures_iter(body) {
        let (kind, v) = if let Some(v) = m.name("pr") {
            (ArtifactType::PullRequest, v)
        } else if let Some(v) = m.name("issue") {
            (ArtifactType::Issue, v)
        } else if let Some(v) = m.name("commit") {
            (ArtifactType::Commit, v)
        } else if let Some(v) = m.name("path") {
            (ArtifactType::RelativeFile, v)
        } else {
            continue;
        };
        let value = v.as_str();
        if value.len() > 240 || redact(value) != value {
            continue;
        }
        if kind == ArtifactType::RelativeFile
            && (value.split('/').any(|s| s.starts_with('.'))
                || body[..v.start()].ends_with([':', '/', '\\', '@']))
        {
            continue;
        }
        let next = ArtifactHint {
            kind,
            value: value.to_owned(),
        };
        if !out.contains(&next) {
            out.push(next);
        }
        if out.len() >= 12 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn references_are_hints_only_and_never_absolute_paths() {
        let refs = artifact_hints("PR #42 重试，commit abcdef123，docs/guide.md 和 src/io.rs:77");
        assert_eq!(refs.len(), 4);
        assert_eq!(refs[3].value, "src/io.rs:77");
        for s in [
            "https://example.invalid/a/b.rs",
            "../src/data.py",
            "C:/user/private/data.md",
            "/home/test/a.json",
        ] {
            assert!(artifact_hints(s).is_empty());
        }
    }
}
