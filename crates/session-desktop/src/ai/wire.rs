//! Stateless, non-streaming text transports. No tools, remote files or server-side threads.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{io::Read, time::Duration};
use url::Url;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    #[serde(rename = "openai-completions")]
    Chat,
    #[serde(rename = "openai-responses")]
    Responses,
    #[serde(rename = "anthropic-messages")]
    Anthropic,
    #[serde(rename = "google-generative-ai")]
    Gemini,
    #[serde(rename = "ollama")]
    Ollama,
    #[serde(rename = "custom-json")]
    Custom,
}

impl Protocol {
    pub const ALL: [Self; 6] = [
        Self::Chat,
        Self::Responses,
        Self::Anthropic,
        Self::Gemini,
        Self::Ollama,
        Self::Custom,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => "OpenAI Chat",
            Self::Responses => "Responses",
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Gemini",
            Self::Ollama => "Ollama",
            Self::Custom => "自定义 JSON",
        }
    }
    pub fn preset(self) -> (&'static str, &'static str) {
        match self {
            Self::Chat => ("https://api.openai.com/v1", "gpt-4.1-mini"),
            Self::Responses => ("https://api.openai.com/v1", "gpt-4.1-mini"),
            Self::Anthropic => ("https://api.anthropic.com/v1", "claude-sonnet-4-5"),
            Self::Gemini => (
                "https://generativelanguage.googleapis.com/v1beta",
                "gemini-2.5-flash",
            ),
            Self::Ollama => ("http://127.0.0.1:11434", "qwen3:8b"),
            Self::Custom => ("http://127.0.0.1:8080/generate", "local"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub protocol: Protocol,
    pub address: String,
    pub model: String,
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub pointer: String,
    #[serde(default)]
    pub auth: String,
}
impl Profile {
    pub fn preset(protocol: Protocol) -> Self {
        let (address, model) = protocol.preset();
        Self {
            protocol,
            address: address.into(),
            model: model.into(),
            template: r#"{"model":"$model","prompt":"$prompt"}"#.into(),
            pointer: "/text".into(),
            auth: "Bearer".into(),
        }
    }
    pub fn url(&self) -> Result<Url> {
        let raw = self.address.trim_end_matches('/');
        ensure!(
            raw.len() <= 512
                && !raw.contains(['\\', '?', '#', '@'])
                && !raw.chars().any(char::is_whitespace),
            "请填写不含凭据、查询参数或片段的 HTTP(S) 地址"
        );
        ensure!(
            !self.model.is_empty()
                && self.model.len() <= 160
                && self
                    .model
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-:/@".contains(&b))
                && !self.model.contains(".."),
            "请核对模型标识"
        );
        ensure!(
            session_core::redact(&self.model) == self.model && session_core::redact(raw) == raw,
            "请勿把密钥写入模型或地址"
        );
        let mut url = Url::parse(raw).ok().context("模型地址格式不正确")?;
        ensure!(
            url.has_host() && url.username().is_empty() && url.password().is_none(),
            "模型地址不合法"
        );
        ensure!(
            url.scheme() == "https" || (url.scheme() == "http" && loopback(&url)),
            "远端地址必须使用 HTTPS，HTTP 仅允许本机回环地址"
        );
        let path = url.path().trim_end_matches('/');
        let suffix = match self.protocol {
            Protocol::Chat => "/chat/completions",
            Protocol::Responses => "/responses",
            Protocol::Anthropic => "/messages",
            Protocol::Gemini => {
                ensure!(
                    !self.model.contains([':', '@', '/']) && self.model != ".",
                    "Gemini 请填写不带 models/ 的模型名称"
                );
                if path.ends_with(":generateContent") {
                    ensure!(
                        path.ends_with(&format!("/models/{}:generateContent", self.model)),
                        "Gemini 完整地址与模型名称不一致"
                    );
                    return Ok(url);
                }
                url.set_path(&format!("{path}/models/{}:generateContent", self.model));
                return Ok(url);
            }
            Protocol::Ollama if path.ends_with("/api") => "/chat",
            Protocol::Ollama => "/api/chat",
            Protocol::Custom => {
                ensure!(
                    self.pointer.starts_with('/') && self.pointer.len() <= 256,
                    "返回字段请填写 JSON Pointer，例如 /data/text"
                );
                ensure!(
                    matches!(
                        self.auth.as_str(),
                        "Bearer" | "x-api-key" | "api-key" | "x-goog-api-key" | "Authorization"
                    ),
                    "仅支持 Bearer、x-api-key、api-key、x-goog-api-key、Authorization"
                );
                self.payload("test")?;
                return Ok(url);
            }
        };
        if !path.ends_with(suffix) {
            let prefix = if path.is_empty()
                && matches!(
                    self.protocol,
                    Protocol::Chat | Protocol::Responses | Protocol::Anthropic
                ) {
                "/v1"
            } else {
                path
            };
            url.set_path(&format!("{prefix}{suffix}"));
        }
        Ok(url)
    }

    fn payload(&self, prompt: &str) -> Result<Value> {
        let msg = json!([{"role":"user","content":prompt}]);
        let model = &self.model;
        Ok(match self.protocol {
            Protocol::Chat => json!({"model":model,"messages":msg,"stream":false}),
            Protocol::Responses => {
                json!({"model":model,"input":prompt,"store":false,"stream":false})
            }
            Protocol::Anthropic => json!({"model":model,"max_tokens":4096,"messages":msg}),
            Protocol::Gemini => json!({"contents":[{"role":"user","parts":[{"text":prompt}]}]}),
            Protocol::Ollama => json!({"model":model,"messages":msg,"stream":false,"think":false}),
            Protocol::Custom => {
                ensure!(
                    self.template.len() <= 4096
                        && session_core::redact(&self.template) == self.template,
                    "请求模板过长或含疑似凭据"
                );
                let mut v: Value = serde_json::from_str(&self.template)
                    .ok()
                    .context("请填写有效的 JSON 对象模板")?;
                ensure!(
                    v.is_object() && fill(&mut v, model, prompt) == 1,
                    "请在 JSON 对象中使用一次字符串 \"$prompt\"，可选 \"$model\""
                );
                v
            }
        })
    }
    fn answer(&self, v: &Value) -> Result<String> {
        ensure!(
            v.get("error").is_none_or(Value::is_null),
            "服务返回错误，请检查模型或权限"
        );
        let text = match self.protocol {
            Protocol::Chat => v
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str),
            Protocol::Responses => v.get("output_text").and_then(Value::as_str).or_else(|| {
                v["output"]
                    .as_array()?
                    .iter()
                    .filter(|m| m["type"] == "message")
                    .find_map(|m| {
                        m["content"]
                            .as_array()?
                            .iter()
                            .filter(|b| b["type"] == "output_text")
                            .find_map(|b| b["text"].as_str())
                    })
            }),
            Protocol::Anthropic => v["content"].as_array().and_then(|blocks| {
                blocks
                    .iter()
                    .filter(|b| b["type"] == "text")
                    .find_map(|b| b["text"].as_str())
            }),
            Protocol::Gemini => v
                .pointer("/candidates/0/content/parts")
                .and_then(Value::as_array)
                .and_then(|p| {
                    p.iter()
                        .filter(|i| i["thought"] != true)
                        .find_map(|i| i["text"].as_str())
                }),
            Protocol::Ollama => v.pointer("/message/content").and_then(Value::as_str),
            Protocol::Custom => v.pointer(&self.pointer).and_then(Value::as_str),
        }
        .context("没有可用的文本结果，请检查协议、返回字段或模型的输出限制")?;
        ensure!(
            !text.trim().is_empty() && text.len() <= 128 * 1024,
            "模型返回为空或文本过长"
        );
        Ok(text.to_owned())
    }
    pub fn run(&self, key: &str, prompt: &str) -> Result<String> {
        self.run_timeout(key, prompt, Duration::from_secs(90))
    }
    pub(super) fn run_timeout(&self, key: &str, prompt: &str, timeout: Duration) -> Result<String> {
        let url = self.url()?;
        ensure!(
            key.len() <= 4096 && key.bytes().all(|b| b.is_ascii_graphic()),
            "密钥含空格或非法字符"
        );
        // The Windows GNU target cannot link aws-lc-sys on our toolchain.
        // ring supplies conventional TLS 1.2/1.3, without hybrid post-quantum groups.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let config = ureq::Agent::config_builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .unversioned_rustls_crypto_provider(std::sync::Arc::new(provider))
                    .build(),
            )
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .timeout_connect(Some(Duration::from_secs(10)))
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let mut request = agent
            .post(url.as_str())
            .header("Content-Type", "application/json")
            .header("Accept", "application/json");
        if self.protocol == Protocol::Anthropic {
            request = request.header("anthropic-version", "2023-06-01");
        }
        if !key.is_empty() {
            let auth = match self.protocol {
                Protocol::Anthropic => "x-api-key",
                Protocol::Gemini => "x-goog-api-key",
                Protocol::Custom => &self.auth,
                _ => "Bearer",
            };
            request = if auth == "Bearer" {
                request.header("Authorization", format!("Bearer {key}"))
            } else {
                request.header(auth, key)
            };
        }
        let data = self.payload(prompt)?.to_string();
        let mut response = request.send(data.as_bytes()).map_err(|err| match err {
            ureq::Error::Timeout(_) => anyhow::anyhow!("模型请求超时，请检查服务状态或减少内容"),
            _ => anyhow::anyhow!("无法连接模型，请检查地址、端口和 TLS 证书"),
        })?;
        match response.status().as_u16() {
            200..=299 => {}
            300..=399 => bail!("已拒绝重定向，请直接填写最终服务地址"),
            401 | 403 => bail!("密钥或模型权限无效，请检查授权"),
            429 => bail!("模型限流或余额不足，请稍后再试"),
            n => bail!("模型服务返回 HTTP {n}，请核对协议、地址和模型名"),
        }
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(1048577)
            .read_to_end(&mut bytes)
            .ok()
            .context("响应中断或读取超时")?;
        ensure!(bytes.len() <= 1048576, "模型响应超过 1 MiB");
        let value: Value = serde_json::from_slice(&bytes)
            .ok()
            .context("模型服务未返回 JSON，请关闭流式响应")?;
        let out = self.answer(&value)?;
        ensure!(
            key.is_empty() || !out.contains(key),
            "服务意外回显凭据，已丢弃结果"
        );
        Ok(out)
    }
}
fn fill(v: &mut Value, model: &str, prompt: &str) -> usize {
    match v {
        Value::String(s) if s == "$model" => {
            *s = model.to_owned();
            0
        }
        Value::String(s) if s == "$prompt" => {
            *s = prompt.to_owned();
            1
        }
        Value::Array(items) => items.iter_mut().map(|x| fill(x, model, prompt)).sum(),
        Value::Object(obj) => obj.values_mut().map(|x| fill(x, model, prompt)).sum(),
        _ => 0,
    }
}
pub fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain("localhost")) => true,
        Some(url::Host::Ipv4(v)) => v.is_loopback(),
        Some(url::Host::Ipv6(v)) => v.is_loopback(),
        _ => false,
    }
}
pub type Secret = Zeroizing<String>;
