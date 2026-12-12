use crate::parser::{ResumeState, State};
use crate::{ReadProvider, database};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use session_core::{PARSER_VERSION, Provider, Record, Source, fingerprint};
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAX_SOURCE_FILES: usize = 30_000;
const MAX_PHYSICAL_SIZE: u64 = 256 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 9;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Path relative to an allowlisted root, never accepted from an MCP request.
    pub name: String,
    pub slot: String,
    pub size: u64,
    pub stamp: String,
}

#[derive(Default)]
pub struct Inventory {
    pub files: Vec<Entry>,
    pub incomplete: bool,
    pub refused: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Checkpoint {
    version: i64,
    name: String,
    stamp: String,
    size: u64,
    prefix_hash: String,
    state: ResumeState,
}

#[derive(Debug)]
pub enum ReadOutcome {
    Unchanged,
    Excluded,
    Parsed {
        record: Box<Record>,
        checkpoint: Box<Checkpoint>,
        appended: bool,
    },
}

#[derive(Clone)]
pub struct DiskProvider {
    source: Source,
}

#[cfg(windows)]
fn linked(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn linked(meta: &Metadata) -> bool {
    meta.file_type().is_symlink()
}

pub fn validate_path(path: &Path) -> Result<()> {
    ensure!(path.is_absolute(), "需要绝对路径");
    #[cfg(windows)]
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        use std::path::Prefix;
        ensure!(
            matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
            "暂不接受 UNC 或设备路径"
        );
    }
    let mut cursor = PathBuf::new();
    for part in path.components() {
        ensure!(
            !matches!(part, Component::ParentDir | Component::CurDir),
            "路径包含越界段"
        );
        cursor.push(part);
        if matches!(part, Component::Normal(_)) {
            let meta = fs::symlink_metadata(&cursor).context("来源不可用或权限不足")?;
            ensure!(!linked(&meta), "拒绝符号链接或 Windows 重解析点");
        }
    }
    Ok(())
}

#[cfg(windows)]
fn verify_handle(file: &File, root: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFinalPathNameByHandleW(
            handle: *mut std::ffi::c_void,
            buffer: *mut u16,
            size: u32,
            flags: u32,
        ) -> u32;
    }
    let mut buf = vec![0u16; 32_768];
    // SAFETY: the File owns a live handle, and buf has room for the reported length.
    let n = unsafe {
        GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0)
    };
    ensure!(
        n > 0 && (n as usize) < buf.len(),
        "无法核对打开文件的最终路径"
    );
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n as usize]));
    ensure!(path.starts_with(root), "文件不在授权根下");
    Ok(())
}

#[cfg(not(windows))]
fn verify_handle(_file: &File, _root: &Path) -> Result<()> {
    Ok(())
}

fn stamp(meta: &Metadata) -> String {
    let nanos = |time: std::io::Result<std::time::SystemTime>| {
        time.ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|t| t.as_nanos())
            .unwrap_or_default()
    };
    format!(
        "{}:{}:{}",
        meta.len(),
        nanos(meta.modified()),
        nanos(meta.created())
    )
}

fn generation(name: &str) -> Option<u32> {
    let s = name
        .strip_suffix(".zstd")
        .or_else(|| name.strip_suffix(".zst"))
        .unwrap_or(name);
    let base = s.strip_suffix(".jsonl")?;
    if base == "session" {
        return Some(0);
    }
    let n = base.strip_prefix("session.v")?;
    if n.starts_with('0') {
        return None;
    }
    n.parse().ok()
}

fn recognized(provider: Provider, name: &str) -> bool {
    if name.len() > 512 || name.starts_with('.') || name.contains([':', '?', '*']) {
        return false;
    }
    match provider {
        Provider::Codex => {
            name.starts_with("rollout-")
                && (name.ends_with(".jsonl")
                    || name.ends_with(".jsonl.zst")
                    || name.ends_with(".jsonl.zstd"))
        }
        Provider::Dsh => generation(name).is_some(),
        p if database::matches(p, name) => true,
        Provider::Gemini => {
            name.starts_with("session-") && (name.ends_with(".json") || name.ends_with(".jsonl"))
        }
        Provider::Craft => name == "session.jsonl",
        Provider::Kimi => name == "wire.jsonl",
        Provider::Grok => name == "updates.jsonl",
        Provider::Doubao => name == "trajectory.jsonl",
        Provider::Antigravity => name == "transcript.jsonl",
        Provider::GrokBot => name.ends_with(".blob") || name.ends_with(".kblob"),
        Provider::Kilo => name == "api_conversation_history.json",
        Provider::Claude
        | Provider::Workbuddy
        | Provider::Codebuddy
        | Provider::Qoder
        | Provider::Qwen
        | Provider::Cursor
        | Provider::Pi
        | Provider::Omp
        | Provider::Openclaw
        | Provider::Kiro => {
            name.ends_with(".jsonl")
                && !matches!(name, "history.jsonl" | "debug.jsonl" | "telemetry.jsonl")
        }
        _ => false,
    }
}

fn physical(name: &str) -> &str {
    name.split_once(database::SEP)
        .map_or(name, |(file, _)| file)
}
impl DiskProvider {
    pub fn open(mut source: Source) -> Result<Self> {
        validate_path(&source.root)?;
        let root = fs::canonicalize(&source.root).context("无法解析来源目录")?;
        ensure!(
            root.is_dir() && root.parent().is_some() && root.components().count() >= 3,
            "请选择具体会话目录"
        );
        ensure!(
            !source.cwd.is_empty() && !source.project.trim().is_empty(),
            "需要明确的项目与工作目录"
        );
        source.root = root;
        Ok(Self { source })
    }

    fn file(&self, entry: &Entry) -> Result<File> {
        let path = Path::new(physical(&entry.name));
        ensure!(
            path.components().all(|c| matches!(c, Component::Normal(_)))
                && path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| recognized(self.source.provider, s)),
            "来源定位器不合法"
        );
        let full = self.source.root.join(path);
        validate_path(&full)?;
        let file = File::open(&full).context("读取来源失败")?;
        verify_handle(&file, &self.source.root)?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && stamp(&meta) == entry.stamp && meta.len() <= MAX_PHYSICAL_SIZE,
            "来源已变化或超过读取预算"
        );
        Ok(file)
    }

    pub fn inspect(&self, name: &str) -> Result<Entry> {
        ensure!(
            Path::new(name)
                .components()
                .all(|p| matches!(p, Component::Normal(_))),
            "超出授权目录"
        );
        let path = self.source.root.join(physical(name));
        validate_path(&path)?;
        let meta = fs::symlink_metadata(&path)?;
        Ok(Entry {
            name: name.into(),
            slot: name.into(),
            stamp: stamp(&meta),
            size: meta.len(),
        })
    }
}

fn digest_prefix(file: &mut File, end: u64) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = blake3::Hasher::new();
    let read = std::io::copy(&mut file.take(end), &mut hash)?;
    ensure!(read == end, "读取期间发生截断");
    Ok(hash.finalize().to_hex().to_string())
}

impl ReadProvider for DiskProvider {
    fn source(&self) -> &Source {
        &self.source
    }
    fn enumerate(&self) -> Result<Inventory> {
        validate_path(&self.source.root)?;
        let mut inventory = Inventory::default();
        let mut pending = vec![(self.source.root.clone(), 0usize)];
        let mut files: BTreeMap<String, (u32, Entry)> = BTreeMap::new();
        let mut visited = 0;
        'outer: while let Some((dir, depth)) = pending.pop() {
            if validate_path(&dir).is_err() {
                inventory.incomplete = true;
                continue;
            }
            let entries = match fs::read_dir(&dir) {
                Ok(v) => v,
                Err(_) if depth == 0 => bail!("无法访问已注册的来源目录"),
                Err(_) => {
                    inventory.incomplete = true;
                    continue;
                }
            };
            for item in entries {
                visited += 1;
                if visited > MAX_ENTRIES || files.len() >= MAX_SOURCE_FILES {
                    inventory.incomplete = true;
                    break 'outer;
                }
                let Ok(item) = item else {
                    inventory.incomplete = true;
                    continue;
                };
                let name = item.file_name();
                let Some(name) = name.to_str() else {
                    inventory.refused += 1;
                    continue;
                };
                let allowed = matches!(
                    (self.source.provider, name),
                    (Provider::Antigravity, ".system_generated" | "logs")
                        | (Provider::Doubao, ".sessions")
                );
                if name.chars().any(char::is_control)
                    || !allowed
                        && (name.starts_with('.')
                            || matches!(
                                name,
                                "node_modules"
                                    | "credentials"
                                    | "auth"
                                    | "secrets"
                                    | "blobs"
                                    | "cache"
                                    | "artifacts"
                                    | "logs"
                                    | "tmp"
                                    | "memories"
                                    | "skills"
                            ))
                {
                    continue;
                }
                let path = item.path();
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    inventory.incomplete = true;
                    continue;
                };
                if linked(&meta) {
                    inventory.refused += 1;
                    inventory.incomplete = true;
                    continue;
                }
                if self.source.discovered() {
                    let p = self.source.provider;
                    let base = self
                        .source
                        .root
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    if meta.is_dir() {
                        if matches!(
                            p,
                            Provider::Copilot
                                | Provider::Opencode
                                | Provider::Zcode
                                | Provider::Devin
                                | Provider::Mimo
                        ) || (p == Provider::Cursor && base == "globalStorage")
                            || (p == Provider::Kilo && base == "kilo")
                            || (p == Provider::Hermes
                                && ((depth == 0 && name != "profiles") || depth >= 2))
                            || (p == Provider::Codex
                                && depth == 0
                                && !matches!(name, "sessions" | "archived_sessions"))
                            || (p == Provider::Antigravity
                                && base == "antigravity-cli"
                                && depth == 0
                                && name != "brain")
                        {
                            continue;
                        }
                    } else {
                        let below = |folder: &str| {
                            dir.strip_prefix(&self.source.root)
                                .is_ok_and(|r| r.iter().any(|v| v == folder))
                        };
                        if (p == Provider::Codex && depth == 0)
                            || (p == Provider::Cursor
                                && !((base == "globalStorage" && name == "state.vscdb")
                                    || below("agent-transcripts")))
                            || (p == Provider::Gemini && !below("chats"))
                            || (p == Provider::Craft && !below("sessions"))
                            || (p == Provider::Openclaw
                                && !below("sessions")
                                && name != "openclaw-agent.sqlite")
                        {
                            continue;
                        }
                    }
                }
                if meta.is_dir() {
                    if depth >= MAX_DEPTH {
                        inventory.incomplete = true;
                        continue;
                    }
                    if self.source.provider == Provider::Codex
                        && depth == 0
                        && !matches!(name, "sessions" | "archived_sessions")
                        && !name.as_bytes().iter().all(u8::is_ascii_digit)
                    {
                        continue;
                    }
                    pending.push((path, depth + 1));
                    continue;
                }
                if !meta.is_file() || !recognized(self.source.provider, name) {
                    continue;
                }
                let relative = path.strip_prefix(&self.source.root)?;
                let rel = relative.to_str().context("无法精确解码路径")?;
                if database::matches(self.source.provider, name) {
                    let Ok(ids) = (|| -> Result<Vec<String>> {
                        ensure!(meta.len() <= MAX_PHYSICAL_SIZE, "快照超出限制");
                        let file = File::open(&path)?;
                        verify_handle(&file, &self.source.root)?;
                        database::ids(&database::open(&path)?, self.source.provider)
                    })() else {
                        inventory.refused += 1;
                        inventory.incomplete = true;
                        continue;
                    };
                    for id in ids {
                        if files.len() >= MAX_SOURCE_FILES {
                            inventory.incomplete = true;
                            break 'outer;
                        }
                        let slot = fingerprint(&[&self.source.id, rel, &id]);
                        let item = Entry {
                            name: format!("{rel}{}{id}", database::SEP),
                            slot: slot.clone(),
                            stamp: stamp(&meta),
                            size: meta.len(),
                        };
                        files.insert(slot, (0, item));
                    }
                    continue;
                }
                let (slot, rank) = if self.source.provider == Provider::Dsh {
                    (
                        relative.parent().and_then(Path::to_str).unwrap_or_default(),
                        generation(name).unwrap_or(0),
                    )
                } else {
                    (rel, 0)
                };
                let slot = fingerprint(&[&self.source.id, slot]);
                let entry = Entry {
                    name: rel.to_owned(),
                    slot: slot.clone(),
                    stamp: stamp(&meta),
                    size: meta.len(),
                };
                if let Some((prev_rank, old)) = files.get(&slot) {
                    if *prev_rank == rank {
                        inventory.incomplete = true;
                    }
                    if (*prev_rank, &old.name) >= (rank, &entry.name) {
                        continue;
                    }
                }
                files.insert(slot, (rank, entry));
            }
        }
        inventory.files = files.into_values().map(|(_, f)| f).collect();
        Ok(inventory)
    }

    fn read(&self, entry: &Entry, previous: Option<(Checkpoint, Record)>) -> Result<ReadOutcome> {
        let compressed = entry.name.ends_with(".zstd") || entry.name.ends_with(".zst");
        let mut file = self.file(entry)?;
        let mut state = State::new(&self.source, &entry.name);
        let mut appended = false;
        if let Some((cp, old)) = previous
            && cp.version == PARSER_VERSION
            && cp.name == entry.name
        {
            if cp.stamp == entry.stamp {
                return Ok(ReadOutcome::Unchanged);
            }
            if !compressed
                && !self.source.provider.extended()
                && entry.size > cp.size
                && cp.state.offset > 0
                && cp.state.offset <= cp.size
                && digest_prefix(&mut file, cp.state.offset)? == cp.prefix_hash
            {
                state = State::resume(&self.source, &entry.name, cp.state, old.messages);
                appended = true;
            }
        }
        if !appended {
            file.seek(SeekFrom::Start(0))?;
        }
        if let Some((file_name, key)) = entry.name.split_once(database::SEP) {
            let p = self.source.provider;
            ensure!(
                Path::new(file_name)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| database::matches(p, s))
                    && crate::parser::bounded_id(key),
                "无效的快照定位"
            );
            let db = database::open(&self.source.root.join(file_name))?;
            state.snapshot(
                &self.source,
                key,
                database::read(
                    &db,
                    p,
                    key,
                    if self.source.discovered() {
                        "@folder"
                    } else {
                        &self.source.cwd
                    },
                    self.source.content,
                )?,
            )?;
        } else if self.source.provider.extended() {
            state.extra_file(&self.source, &entry.name, BufReader::new(&mut file))?;
        } else if compressed {
            let mut decoder = zstd::stream::Decoder::new(&mut file)?;
            decoder.window_log_max(25)?;
            state.consume(BufReader::new(decoder), &self.source)?;
        } else {
            state.consume(BufReader::new(&mut file), &self.source)?;
        }
        if self.source.provider.extended() {
            state.fallback_time(
                file.metadata()?
                    .modified()?
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64,
            );
        }
        let revision = fingerprint(&[&self.source.id, &entry.name, &entry.stamp]);
        let Some((record, state)) = state.finish(&self.source, &revision) else {
            return Ok(ReadOutcome::Excluded);
        };
        let prefix_hash = if compressed || self.source.provider.extended() {
            String::new()
        } else {
            digest_prefix(&mut file, state.offset)?
        };
        ensure!(
            stamp(&file.metadata()?) == entry.stamp,
            "扫描期间来源已变化"
        );
        let checkpoint = Checkpoint {
            version: PARSER_VERSION,
            name: entry.name.clone(),
            stamp: entry.stamp.clone(),
            size: entry.size,
            prefix_hash,
            state,
        };
        Ok(ReadOutcome::Parsed {
            record: Box::new(record),
            checkpoint: Box::new(checkpoint),
            appended,
        })
    }
}
