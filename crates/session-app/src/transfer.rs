use super::*;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use rand_core::{OsRng, RngCore};
use session_store::LibrarySnapshot;
use std::io::{Read, Write};
use zeroize::Zeroizing;

const MAGIC: &[u8; 8] = b"ASMKB001";
const MAX_PACKAGE: usize = 32 * 1024 * 1024;

fn derive(pass: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    ensure!(
        (12..=1024).contains(&pass.len()),
        "备份口令要求 12 至 1024 个 UTF-8 字节"
    );
    let params = Params::new(32768, 3, 1, Some(32)).map_err(|_| anyhow::anyhow!("口令参数无效"))?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(pass, salt, key.as_mut())
        .map_err(|_| anyhow::anyhow!("无法生成备份密钥"))?;
    Ok(key)
}

fn seal(data: &[u8], pass: &[u8]) -> Result<Vec<u8>> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    OsRng
        .try_fill_bytes(&mut salt)
        .map_err(|_| anyhow::anyhow!("系统随机源不可用"))?;
    OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| anyhow::anyhow!("系统随机源不可用"))?;
    let key = derive(pass, &salt)?;
    let cipher = XChaCha20Poly1305::new((&*key).into());
    let mut package = Vec::from(MAGIC.as_slice());
    package.extend(salt);
    package.extend(nonce);
    package.extend(
        cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: data,
                    aad: MAGIC,
                },
            )
            .map_err(|_| anyhow::anyhow!("加密失败"))?,
    );
    Ok(package)
}

fn unseal(data: &[u8], pass: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(
        (64..=MAX_PACKAGE).contains(&data.len()) && data.starts_with(MAGIC),
        "无效或不支持的备份格式"
    );
    let key = derive(pass, &data[8..24])?;
    let cipher = XChaCha20Poly1305::new((&*key).into());
    cipher
        .decrypt(
            XNonce::from_slice(&data[24..48]),
            Payload {
                msg: &data[48..],
                aad: MAGIC,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| anyhow::anyhow!("口令不正确或备份内容已损坏"))
}

fn destination(path: &Path, ext: &str) -> Result<PathBuf> {
    let full = std::path::absolute(path)?;
    let parent = full.parent().context("请指定完整文件名")?;
    validate_path(parent)?;
    let file = full
        .file_name()
        .and_then(|s| s.to_str())
        .context("文件名不合法")?;
    ensure!(
        parent.is_dir()
            && !file.contains([':', '*', '?', '\n', '\r'])
            && file.ends_with(ext)
            && !full.try_exists()?,
        "请使用未占用的 {ext} 文件名，已存在文件不会被覆盖"
    );
    Ok(full)
}

fn write_new(path: &Path, data: &[u8]) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("目录无效")?)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)
        .map_err(|_| anyhow::anyhow!("目标已存在或无法安全提交，未覆盖目标"))?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct ExportPreview {
    pub project: String,
    pub count: usize,
    pub destination: PathBuf,
    pub markdown: String,
    pub digest: String,
}

fn literal(text: &str) -> String {
    text.lines()
        .map(|line| format!("    {line}\n"))
        .collect::<String>()
}

impl Manager {
    pub fn backup(&self, path: &Path, pass: &[u8]) -> Result<usize> {
        let path = destination(path, ".asmkb")?;
        self.check_output(&path)?;
        let snapshot = self.db.snapshot()?;
        ensure!(!snapshot.assets.is_empty(), "请先采纳知识");
        let count = snapshot.assets.len();
        let raw = Zeroizing::new(serde_json::to_vec(&snapshot)?);
        ensure!(raw.len() + 64 <= MAX_PACKAGE, "备份包超过限制");
        let sealed = seal(&raw, pass)?;
        write_new(&path, &sealed)?;
        self.db.audit_event("backup", "partition", "ok")?;
        Ok(count)
    }

    pub fn restore_to(config: Config, path: &Path, pass: &[u8]) -> Result<usize> {
        let path = std::path::absolute(path)?;
        validate_path(&path)?;
        ensure!(
            path.extension().is_some_and(|s| s == "asmkb") && path.is_file(),
            "请选择知识备份包"
        );
        let mut raw = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_PACKAGE as u64 + 1)
            .read_to_end(&mut raw)?;
        let backup: LibrarySnapshot = serde_json::from_slice(&unseal(&raw, pass)?)?;
        ensure!(
            backup.domain == config.domain,
            "仅可还原到同名分区的空白数据目录"
        );
        ensure!(
            !config.file().try_exists()?,
            "目标分区已有数据，请选择新的数据目录"
        );
        let mut manager = Self::open_empty(config)?;
        let count = manager.db.restore(backup)?;
        manager.verify()?;
        Ok(count)
    }

    fn check_output(&self, path: &Path) -> Result<()> {
        let parent = path.parent().context("输出目录不可用")?.canonicalize()?;
        for reg in self.registrations()? {
            if !reg.source.root.as_os_str().is_empty() {
                ensure!(
                    !parent.starts_with(&reg.source.root),
                    "不能向已登记的来源目录写入"
                );
            }
        }
        ensure!(
            !parent.starts_with(
                self.config
                    .file()
                    .parent()
                    .context("索引目录无效")?
                    .canonicalize()?
            ),
            "请将输出与索引目录分开存放"
        );
        Ok(())
    }

    pub fn preview_export(
        &self,
        project: &str,
        path: &Path,
        quotes: bool,
    ) -> Result<ExportPreview> {
        validate_label(project)?;
        let path = destination(path, ".md")?;
        self.check_output(&path)?;
        let mut markdown = String::from("# 已采纳的项目知识\n\n");
        markdown.push_str(&literal(project));
        markdown.push_str("\n以下内容由用户采纳，证据仅用于定位。来源状态以再次核对为准。\n\n");
        let mut count = 0;
        let epoch = self.db.epoch()?;
        loop {
            let batch = self.assets(Some(project), "", count, 100)?;
            if batch.is_empty() {
                break;
            }
            for asset in batch {
                let anchored = self
                    .db
                    .evidence(&asset.reference)
                    .is_ok_and(|e| e.project == project && e.coverage == Coverage::Fresh);
                let status = if anchored {
                    "索引可定位，未实时复核"
                } else {
                    "离线摘录或来源待核"
                };
                markdown.push_str(&format!(
                    "## {} · v{}\n\n{}\n",
                    asset.kind.label(),
                    asset.version,
                    literal(&asset.body)
                ));
                markdown.push_str(&format!(
                    "- 条目 `{}`\n- {} · 记录 {} · {}\n- 锚点 `{}`\n- 采纳或修订于 {}\n\n",
                    asset.id,
                    asset.provider.label(),
                    asset.message_number,
                    status,
                    asset.reference,
                    date_time(asset.saved_at)
                ));
                if quotes {
                    markdown.push_str("采纳时的脱敏摘录\n\n");
                    markdown.push_str(&literal(&asset.quote));
                    markdown.push('\n');
                }
                count += 1;
                ensure!(
                    count <= 5000 && markdown.len() <= 8 * 1024 * 1024,
                    "导出超过单包限制"
                );
            }
        }
        ensure!(count > 0, "该项目尚无采纳的知识");
        ensure!(epoch == self.db.epoch()?, "导出准备期间知识已更新");
        let digest = fingerprint(&[
            &self.config.domain,
            path.to_str().context("输出路径无法精确表示")?,
            &markdown,
        ]);
        Ok(ExportPreview {
            project: project.to_string(),
            count,
            destination: path,
            markdown,
            digest,
        })
    }

    pub fn export(
        &self,
        project: &str,
        path: &Path,
        quotes: bool,
        approved_digest: &str,
    ) -> Result<usize> {
        let preview = self.preview_export(project, path, quotes)?;
        ensure!(
            approved_digest == preview.digest,
            "导出内容或路径已变化，请重新预览"
        );
        write_new(&preview.destination, preview.markdown.as_bytes())?;
        self.db
            .audit_event("markdown_export", &preview.digest, "ok")?;
        Ok(preview.count)
    }
}
