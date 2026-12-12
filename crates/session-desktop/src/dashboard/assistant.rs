use super::*;
use crate::ai::{Advice, Vault, bridge::Harness};
mod views;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AiPage {
    Welcome,
    Setup,
    Form(Protocol),
    Working,
    Preview,
    Results,
    Error,
}
#[derive(Clone, Copy)]
pub(super) enum AiCmd {
    Setup,
    Form(Protocol),
    DeepSeek,
    Select(Harness),
    Restore,
    Forget,
    Remember,
    Probe,
    Review(bool),
    Exclude(usize, usize),
    Results,
    Draft(usize, usize),
    Archive(usize),
    Clear,
    Disable,
    Sources,
    Confirm(AiPage),
}
fn event(cmd: AiCmd) -> Ui {
    Ui::Ai(cmd)
}
impl Dashboard {
    fn ai_page(&mut self, page: AiPage, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Dialog::Ai(page), &[], window, cx);
    }
    fn ai_form(&mut self, p: Profile, window: &mut Window, cx: &mut Context<Self>) {
        self.model.remember = false;
        self.open(
            Dialog::Ai(AiPage::Form(p.protocol)),
            &[
                ("服务地址", &p.address, 512),
                ("模型名称", &p.model, 160),
                ("留空代表无密钥", "", 4096),
                ("请求 JSON", &p.template, 4096),
                ("响应文本 JSON Pointer", &p.pointer, 256),
                ("认证标头", &p.auth, 40),
            ],
            window,
            cx,
        );
        self.fields[2].update(cx, |f, _| f.mask_secret());
    }
    fn form_profile(&self, cx: &App) -> Result<Profile> {
        let Some(Dialog::Ai(AiPage::Form(protocol))) = &self.dialog else {
            anyhow::bail!("请先选择 API 协议")
        };
        let mut p = Profile::preset(*protocol);
        p.address = self.value(0, cx);
        p.model = self.value(1, cx);
        if *protocol == Protocol::Custom {
            p.template = self.value(3, cx);
            p.pointer = self.value(4, cx);
            p.auth = self.value(5, cx);
        }
        p.url()?;
        Ok(p)
    }
    fn begin_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        self.analysis.cancel = Some(stop.clone());
        self.ai_page(AiPage::Working, window, cx);
        stop
    }
    fn accept_job(&mut self, stop: &Arc<AtomicBool>) -> bool {
        if !self
            .analysis
            .cancel
            .as_ref()
            .is_some_and(|job| Arc::ptr_eq(job, stop))
            || stop.load(Ordering::Relaxed)
        {
            return false;
        }
        self.analysis.cancel = None;
        true
    }
    fn analyze(&mut self, probe: bool, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let runner = self.model.runner()?;
        runner.target()?;
        if !probe {
            ensure!(
                !self.analysis.samples.is_empty()
                    && self.analysis.samples.iter().all(|s| !s.lines.is_empty()),
                "至少保留一条消息"
            );
        }
        let samples = if probe {
            vec![]
        } else {
            self.analysis.samples.clone()
        };
        let cleanup = self.analysis.cleanup;
        let config = self.app.config().clone();
        let stop = self.begin_ai(window, cx);
        let cancel = stop.clone();
        let job = cx.background_spawn(async move {
            if probe {
                let response = runner.run(ai::PROBE, &cancel)?;
                ensure!(
                    response
                        .trim()
                        .trim_matches(['.', '!', '"'])
                        .eq_ignore_ascii_case("ok"),
                    "连接成功，但测试回答不符合预期。请检查模型和协议"
                );
                return Ok::<_, anyhow::Error>(vec![]);
            }
            {
                let manager = Manager::open(config.clone())?;
                ai::recheck(&manager, &samples)?;
            }
            let output = runner.run(&ai::prompt(&samples, cleanup), &cancel)?;
            ensure!(!cancel.load(Ordering::Relaxed), "已停止");
            let reports = ai::parse(&output, &samples)?;
            ai::recheck(&Manager::open(config)?, &samples)?;
            Ok(reports)
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            this.update(cx, |this, cx| {
                if !this.accept_job(&stop) {
                    return;
                }
                let page = match result {
                    Ok(_) if probe => {
                        this.notice = Some((false, "已收到 OK · 未使用会话内容".into()));
                        AiPage::Setup
                    }
                    Ok(reports) => {
                        this.analysis.reports = reports;
                        AiPage::Results
                    }
                    Err(e) => {
                        this.notice = Some((true, e.to_string()));
                        if probe {
                            AiPage::Setup
                        } else {
                            this.analysis.clear();
                            AiPage::Error
                        }
                    }
                };
                this.dialog = Some(Dialog::Ai(page));
                cx.notify();
            })
            .ok();
        })
        .detach();
        Ok(())
    }
    pub(super) fn ai_action(
        &mut self,
        cmd: AiCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        match cmd {
            AiCmd::Setup => {
                self.model.tools = ai::bridge::detect();
                self.ai_page(AiPage::Setup, window, cx);
            }
            AiCmd::Form(protocol) => {
                let profile = match &self.model.active {
                    Some(Backend::Api(p)) if p.protocol == protocol => p.clone(),
                    _ => Profile::preset(protocol),
                };
                self.ai_form(profile, window, cx);
            }
            AiCmd::DeepSeek => {
                let mut profile = Profile::preset(Protocol::Chat);
                profile.address = "https://api.deepseek.com/v1".into();
                profile.model = "deepseek-flash".into();
                self.ai_form(profile, window, cx)
            }
            AiCmd::Select(cli) => {
                ensure!(
                    self.model.tools.iter().any(|t| t.cli == cli),
                    "未检测到该工具"
                );
                self.model.select(Backend::Cli(cli), Secret::default())?;
                self.analysis.clear();
                self.ai_page(AiPage::Setup, window, cx);
                self.notice = Some((false, "已选用本机工具，尚未发送任何内容".into()));
            }
            AiCmd::Remember => self.model.remember = !self.model.remember,
            AiCmd::Restore | AiCmd::Forget => {
                let p = self.form_profile(cx)?;
                let forget = matches!(cmd, AiCmd::Forget);
                let key = ai::vault(
                    &self.model.dir,
                    &p,
                    if forget { Vault::Forget } else { Vault::Read },
                )?;
                // Bind a retrieved secret to this exact endpoint, not an editable address field.
                if !forget {
                    self.model.select(Backend::Api(p), key)?;
                    self.analysis.clear();
                    self.ai_page(AiPage::Setup, window, cx);
                    self.notice = Some((false, "已从系统凭据库启用此模型".into()));
                } else {
                    if matches!(&self.model.active,Some(Backend::Api(old)) if *old==p) {
                        self.model.key = Secret::default();
                    }
                    self.fields[2].update(cx, |f, cx| f.set("", cx));
                    self.notice = Some((false, "当前配置的系统密钥已移除".into()));
                }
            }
            AiCmd::Confirm(AiPage::Form(_)) => {
                let p = self.form_profile(cx)?;
                let key = Secret::new(self.value(2, cx));
                if self.model.remember {
                    ensure!(!key.is_empty(), "记住密钥前请先填写密钥");
                    ai::vault(&self.model.dir, &p, Vault::Write(&key))?;
                }
                self.model.select(Backend::Api(p), key)?;
                self.analysis.clear();
                self.ai_page(AiPage::Setup, window, cx);
                self.notice = Some((false, "已应用模型。可以用固定短句测试连接。".into()));
            }
            AiCmd::Probe => self.analyze(true, window, cx)?,
            AiCmd::Review(cleanup) => {
                if self.model.active.is_none() {
                    self.ai_page(AiPage::Setup, window, cx);
                    return Ok(());
                }
                let ids = if self.view == View::Knowledge {
                    vec![
                        self.versions
                            .get(self.version_index)
                            .context("请选择一条知识")?
                            .session_id
                            .clone(),
                    ]
                } else {
                    self.targets()
                };
                ensure!(
                    (1..=ai::LIMIT).contains(&ids.len()),
                    "请选择同一项目或渠道下的 1 至 5 条会话"
                );
                self.model.runner()?.target()?;
                self.analysis.clear();
                self.analysis.cleanup = cleanup;
                let config = self.app.config().clone();
                let stop = self.begin_ai(window, cx);
                let cancel = stop.clone();
                let job = cx.background_spawn(async move { ai::prepare(config, ids, &cancel) });
                cx.spawn(async move |this, cx| {
                    let result = job.await;
                    this.update(cx, |this, cx| {
                        if !this.accept_job(&stop) {
                            return;
                        }
                        this.dialog = Some(Dialog::Ai(match result {
                            Ok(samples) => {
                                this.analysis.samples = samples;
                                AiPage::Preview
                            }
                            Err(e) => {
                                this.notice = Some((true, e.to_string()));
                                AiPage::Error
                            }
                        }));
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            AiCmd::Exclude(i, j) => {
                let s = self.analysis.samples.get_mut(i).context("找不到会话")?;
                ensure!(
                    s.lines.len() > 1 && j < s.lines.len(),
                    "每条会话至少保留一条消息。可取消后重新选择会话。"
                );
                s.lines.remove(j);
                s.omitted += 1;
            }
            AiCmd::Confirm(AiPage::Preview) => self.analyze(false, window, cx)?,
            AiCmd::Results => self.ai_page(AiPage::Results, window, cx),
            AiCmd::Draft(i, k) => {
                let sample = self.analysis.samples.get(i).context("分析已失效")?;
                let item = self
                    .analysis
                    .reports
                    .get(i)
                    .and_then(|r| r.knowledge.get(k))
                    .context("结果已失效")?;
                let line = sample.lines.get(item.evidence - 1).context("证据已失效")?;
                let id = sample.card.id();
                let evidence = self.app.live_evidence(&id, &line.reference)?;
                let draft = item.body.clone();
                self.open(
                    Dialog::Edit {
                        reference: line.reference.clone(),
                        session_id: id,
                        kind: item.kind,
                        quote: evidence.message.text,
                        revising: None,
                    },
                    &[("请与原话核对 AI 草稿", &draft, 1200)],
                    window,
                    cx,
                );
                self.notice = Some((false, "AI 草稿 · 核实陈述与原文一致后再采纳".into()));
            }
            AiCmd::Archive(i) => {
                let s = self.analysis.samples.get(i).context("建议已失效")?;
                let id = s.card.id();
                let card = self.app.card(&id)?;
                ensure!(
                    self.analysis
                        .reports
                        .get(i)
                        .is_some_and(|r| r.advice == Advice::Archive)
                        && card.head.revision == s.card.head.revision
                        && card.review_version == s.card.review_version
                        && ai::may_archive(&card),
                    "本地保护规则不允许归档，请重新核对"
                );
                ai::recheck(&self.app, std::slice::from_ref(s))?;
                let preview = self
                    .app
                    .preview(std::slice::from_ref(&id), ReviewAction::Archive)?;
                self.checks.clear();
                self.checks.insert(id);
                self.open(Dialog::Preview(preview), &[], window, cx);
            }
            AiCmd::Clear => {
                self.analysis.clear();
                self.ai_page(AiPage::Setup, window, cx);
            }
            AiCmd::Disable => {
                self.model.disable()?;
                self.analysis.clear();
                self.ai_page(AiPage::Setup, window, cx);
            }
            AiCmd::Sources => {
                self.close(window, cx);
                self.dispatch(Ui::Navigate(View::Sources), window, cx);
            }
            AiCmd::Confirm(_) => {}
        }
        Ok(())
    }
}
