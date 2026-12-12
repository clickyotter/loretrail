use crate::MAX_MESSAGE_CHARS;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static SECRETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?ix)
        -----BEGIN\x20(?:[A-Z0-9]+\x20)*PRIVATE\x20KEY-----
        | \b(?:bearer|basic)\s+[A-Za-z0-9_./+~=-]{6,}
        | \b(?:sk-[A-Za-z0-9_-]{10,}|gh[pousr]_[A-Za-z0-9_]{12,}|github_pat_[A-Za-z0-9_]{12,}|AKIA[A-Z0-9]{16}|eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+)
        | (?:api[_\x20-]?key|password|passphrase|passwd|authorization|sessionid|cookie|(?:access|refresh|auth)?[_\x20-]?token|client[_\x20-]?secret|密钥|口令|密码|密碼|令牌|验证码)["']?\s*[:=：]\s*\S+
        | https?://[^\s/?@]+:[^\s/?@]+@
    "#).expect("valid secret signatures")
});

static PRIVATE_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:https?://[^\s<>()]+[?][^\s<>()]+|[\w.+-]+@[\w-]+(?:\.[\w-]+)+|(?:[A-Z]:[\\/](?:Users|Documents[ ]and[ ]Settings)[\\/]|/(?:Users|home)/)[^\\/\s]+)"#)
        .expect("valid private text patterns")
});

/// Reject whole sensitive records before clipping, so a suffix cannot escape a match.
pub fn redact(text: &str) -> String {
    if SECRETS.is_match(text) {
        return "[敏感内容已省略]".to_string();
    }
    PRIVATE_TEXT.replace_all(text, "[已脱敏]").into_owned()
}

pub fn clip(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((offset, _)) => format!("{}…", &text[..offset]),
        None => text.to_owned(),
    }
}

pub fn safe_text(text: &str) -> (String, bool) {
    let clean = redact(text.trim());
    let clipped = clean.chars().nth(MAX_MESSAGE_CHARS).is_some();
    (clip(&clean, MAX_MESSAGE_CHARS), clipped)
}

pub fn is_context(text: &str) -> bool {
    let trimmed = text.trim_start();
    [
        "<environment_context>",
        "<system-reminder>",
        "<system_prompt>",
        "<instructions>",
        "<turn_aborted>",
        "<user_instructions>",
        "<permissions instructions>",
        "<cb_summary>",
        "<conversation_history_summary>",
        "<teammate-message",
        "A session-scoped Stop hook",
        "Stop hook feedback:",
        "<command-name>",
        "<local-command-",
        "<task-notification>",
        "<ide_opened_file>",
        "# AGENTS.md instructions",
        "## AGENTS.md",
        "This session is being continued from a previous conversation",
    ]
    .iter()
    .any(|prefix| trimmed.starts_with(prefix))
}

fn is_cjk(ch: char) -> bool {
    matches!(ch as u32, 0x3400..=0x9fff | 0x20000..=0x2fa1f | 0x3040..=0x30ff | 0xac00..=0xd7af)
}

/// The application supplies CJK bigrams and code tokens to SQLite unicode61.
pub fn search_terms(input: &str) -> BTreeSet<String> {
    let mut terms = BTreeSet::new();
    let mut latin = String::new();
    let mut previous = None;
    let mut count = 0;
    for ch in input.chars().chain(std::iter::once(' ')) {
        if is_cjk(ch) {
            if !latin.is_empty() {
                terms.insert(std::mem::take(&mut latin));
            }
            if let Some(a) = previous {
                terms.insert(format!("{a}{ch}"));
            }
            previous = Some(ch);
            count += 1;
        } else {
            if count == 1
                && let Some(a) = previous
            {
                terms.insert(a.to_string());
            }
            count = 0;
            previous = None;
            if ch.is_alphanumeric() {
                latin.extend(ch.to_lowercase());
            } else if !latin.is_empty() {
                terms.insert(std::mem::take(&mut latin));
            }
        }
    }
    terms
}

pub fn index_text(input: &str) -> String {
    search_terms(input)
        .into_iter()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_credentials_and_query_strings() {
        for value in [
            "authorization: Bearer sampleSecret",
            "api_key = sk-123456789012",
            r#"{"password":"abc"}"#,
            "我的密码：abc",
            "-----BEGIN RSA PRIVATE KEY-----",
        ] {
            assert_eq!(redact(value), "[敏感内容已省略]");
        }
        assert_eq!(redact("看 https://demo.invalid/item?a=one"), "看 [已脱敏]");
        assert_eq!(redact("去 test@demo.invalid"), "去 [已脱敏]");
    }

    #[test]
    fn searchable_chinese_words_and_code() {
        let terms = search_terms("上传文件 403 useEffect(x)");
        assert!(
            terms.contains("上传")
                && terms.contains("文件")
                && terms.contains("useeffect")
                && terms.contains("403")
        );
        assert_eq!(clip("来源记录", 2), "来源…");
    }
}
