//! A deterministic regression set, not a claim about performance on real histories.
//! The expected class and lookup phrase are defined alongside each synthetic task.
use serde_json::{Value, json};
use session_app::{Action, Config, Grant, Manager};
use session_core::*;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

const TASKS: [(&str, &str); 30] = [
    ("排查上传 403，待复测分块重试", "上传 403"),
    ("决定将读写分离切换到只读副本", "只读副本"),
    ("同步任务失败，请保留队列日志", "队列日志"),
    ("你好，文档迁移尚未完成，请帮忙检查", "文档迁移"),
    ("编译失败，错误 E0308 需要定位", "E0308"),
    ("导出发票的税率字段待验证", "税率字段"),
    ("版本发布回滚，请梳理触发条件", "发布回滚"),
    ("确认采用 Git LFS 管理模型资产", "模型资产"),
    ("部署故障发生在健康检查阶段", "健康检查"),
    ("梳理结算接口的未解决问题", "结算接口"),
    ("索引重建导致崩溃，保存故障证据", "索引重建"),
    ("设计颜色主题，最后的对比度还需复核", "对比度"),
    ("确定用 WebP 输出封面缩略图", "封面缩略图"),
    ("修复音频断续，下一步验证丢包恢复", "丢包恢复"),
    ("扫描器在长路径发生异常退出", "长路径"),
    ("实现分页游标，待办是检查空页", "分页游标"),
    ("接口缓存失效无法复现，请保留原报告", "缓存失效"),
    ("发布阶段签名失败，请查找签名日志", "签名日志"),
    ("确认采用 SQLite 管理离线词典", "离线词典"),
    ("实现离线模式，未完成冲突合并", "冲突合并"),
    ("请保留蓝屏现场的时间戳", "蓝屏"),
    ("周末也需要排查网络故障，重点是 DNS", "DNS"),
    ("构建任务出现 out of memory，保留内存快照", "内存快照"),
    ("导入重复书签失败，请保留样例", "重复书签"),
    ("团队决定在两周内完成无障碍改版", "无障碍改版"),
    ("程序报错 ERR_CACHE_MISS，保存最小复现", "ERR_CACHE_MISS"),
    ("某个线程触发 panic，保留堆栈", "堆栈"),
    ("导出配置需要复测中文路径", "中文路径"),
    ("任务超时 timeout，保留全部重试序号", "重试序号"),
    ("同意用轻量摘要进行本地归类", "轻量摘要"),
];
const CHATS: [&str; 10] = [
    "你好",
    "周末去哪",
    "讲个笑话",
    "天气怎么样",
    "聊聊晚饭",
    "晚安",
    "早上好",
    "午饭吃什么",
    "hello",
    "how are you",
];
const OTHER: [&str; 6] = [
    "给我一个灵感",
    "整理项目计划",
    "实现目录树",
    "输出文档目录",
    "新的阅读清单",
    "请解释一道数学题",
];

fn line(v: Value) -> String {
    format!("{v}\n")
}
fn header(p: Provider, id: &str, t: i64) -> String {
    line(match p {
        Provider::Codex => {
            json!({"type":"session_meta","timestamp":t,"payload":{"id":id,"cwd":"D:/bench","source":"cli"}})
        }
        Provider::Claude => json!({"type":"system","timestamp":t,"sessionId":id,"cwd":"D:/bench"}),
        Provider::Dsh => {
            json!({"type":"session","id":id,"version":4,"createdAt":t*1000,"cwd":"D:/bench"})
        }
        Provider::Workbuddy => {
            json!({"type":"session-meta","sessionId":id,"timestamp":t,"cwd":"D:/bench"})
        }
        _ => unreachable!("demo providers only"),
    })
}
fn event(p: Provider, id: &str, t: i64, n: usize, value: &str) -> String {
    let uid = format!("{id}-{n}");
    line(match p {
        Provider::Codex => json!({"type":"response_item","timestamp":t,"payload":{"type":"message",
            "id":uid,"role":"user","content":[{"type":"input_text","text":value}]}}),
        Provider::Claude => {
            json!({"type":"user","timestamp":t,"sessionId":id,"uuid":uid,"message":{"content":value}})
        }
        Provider::Dsh => {
            json!({"type":"user/message","seq":n,"time":t*1000,"data":{"source":{"kind":"user"},"content":[{"type":"text","text":value}]}})
        }
        Provider::Workbuddy => {
            json!({"type":"message","id":uid,"role":"user","timestamp":t,"content":[{"type":"input_text","text":value}]})
        }
        _ => unreachable!("demo providers only"),
    })
}
fn file(root: &Path, p: Provider, id: &str) -> PathBuf {
    let root = root.join(p.slug());
    match p {
        Provider::Codex => root.join("sessions").join(format!("rollout-{id}.jsonl")),
        Provider::Dsh => root.join(id).join("session.v4.jsonl"),
        _ => root.join(format!("{id}.jsonl")),
    }
}
fn p95(mut v: Vec<u128>) -> u128 {
    v.sort_unstable();
    v[(v.len() * 95).div_ceil(100) - 1]
}

#[test]
fn corpus_200_sessions_30_lookups_120_anchors_100_appends() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("synthetic");
    let mut manager =
        Manager::open(Config::new("lab", Some(tmp.path().join("index"))).unwrap()).unwrap();
    let now = unix_now();
    let mut ids = Vec::new();
    let mut originals = Vec::new();
    for p in Provider::DEMO {
        let folder = root.join(p.slug());
        fs::create_dir_all(&folder).unwrap();
        let source = manager
            .grant(Grant {
                provider: p,
                profile: "bench".into(),
                host: Some("local-test".into()),
                project: "基准".into(),
                root: folder,
                cwd: "D:/bench".into(),
                content: true,
            })
            .unwrap();
        for i in 0..50 {
            let native = format!("synthetic-{i:02}");
            let path = file(&root, p, &native);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let t = now
                - if i < 30 {
                    (i + 1) as i64 * 100
                } else {
                    20 * 86400
                };
            let mut content = header(p, &native, t);
            let message = match i {
                0..30 => Some(TASKS[i].0),
                30..40 => Some(CHATS[i - 30]),
                40..46 => Some(OTHER[i - 40]),
                _ => None,
            };
            if let Some(v) = message {
                content.push_str(&event(p, &native, t, 0, v));
            }
            fs::write(&path, &content).unwrap();
            originals.push((
                path.clone(),
                blake3::hash(content.as_bytes()),
                fs::metadata(&path).unwrap().modified().unwrap(),
            ));
            ids.push((p, i, native.clone(), path, source.key(&native).id()));
        }
    }
    let timer = Instant::now();
    let cold = manager.refresh(None, false).unwrap();
    let cold_ms = timer.elapsed().as_millis();
    assert_eq!(
        (cold.parsed, cold.issues, cold.offline, cold.excluded),
        (200, 0, 0, 0)
    );
    let timer = Instant::now();
    let warm = manager.refresh(None, false).unwrap();
    let warm_ms = timer.elapsed().as_millis();
    assert_eq!((warm.parsed, warm.skipped), (0, 200));
    for (path, digest, modified) in originals {
        assert_eq!(digest, blake3::hash(&fs::read(&path).unwrap()));
        assert_eq!(modified, fs::metadata(path).unwrap().modified().unwrap());
    }
    let all = manager
        .search(&Filter {
            limit: 200,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(all.len(), 200);
    let mut matched = 0;
    let mut retained = 0;
    let mut available = 0;
    let mut clean = 0;
    let mut true_clean = 0;
    let mut mixed = 0;
    let mut search_us = Vec::new();
    let mut anchor_us = Vec::new();
    for (p, i, _, _, sid) in &ids {
        let hit = all.iter().find(|h| h.card.id() == *sid).unwrap();
        if hit.card.assessment.suggested == "可本地整理" {
            clean += 1;
            if (30..40).contains(i) || *i >= 46 {
                true_clean += 1;
            }
        }
        if *i < 30 {
            if hit.card.assessment.protected {
                retained += 1;
            }
            if hit.card.assessment.class == SessionClass::Mixed {
                mixed += 1;
            }
            let (message, query) = TASKS[*i];
            let timer = Instant::now();
            let found = manager
                .search(&Filter {
                    query: query.into(),
                    project: Some("基准".into()),
                    limit: 5,
                    ..Default::default()
                })
                .unwrap();
            search_us.push(timer.elapsed().as_micros());
            if let Some(h) = found.iter().find(|h| h.card.id() == *sid) {
                assert_eq!(h.card.head.key.agent, *p);
                matched += 1;
                let timer = Instant::now();
                let evidence = manager.evidence(h.evidence.as_ref().unwrap()).unwrap();
                anchor_us.push(timer.elapsed().as_micros());
                assert_eq!(evidence.message.text, message);
                assert_eq!(evidence.session_id, *sid);
                available += 1;
            }
        }
    }
    assert!(mixed >= 8);
    assert!(clean >= 40 && true_clean * 100 >= clean * 90);
    assert_eq!(
        manager
            .search(&Filter {
                only_suggestions: true,
                limit: 200,
                ..Default::default()
            })
            .unwrap()
            .len(),
        clean
    );
    assert!(retained * 100 >= 120 * 95 && matched * 100 >= 120 * 85);
    assert_eq!(available, 120);
    for (p, i, native, path, sid) in &ids {
        if *i < 25 {
            fs::OpenOptions::new()
                .append(true)
                .open(path)
                .unwrap()
                .write_all(event(*p, native, now, 1, "追加核查").as_bytes())
                .unwrap();
        }
        if *i == 29 {
            assert!(
                manager
                    .preview(std::slice::from_ref(sid), Action::NativeDelete)
                    .unwrap()
                    .confirmation
                    .is_none()
            );
        }
    }
    let timer = Instant::now();
    let appended = manager.refresh(None, false).unwrap();
    let append_ms = timer.elapsed().as_millis();
    assert_eq!((appended.appended, appended.skipped), (100, 100));
    assert_eq!(
        manager
            .search(&Filter {
                query: "追加核查".into(),
                limit: 200,
                ..Default::default()
            })
            .unwrap()
            .len(),
        100
    );
    manager.verify().unwrap();
    println!(
        "synthetic=200 queries=30 targets_found={matched}/120 evidence={available}/120 protected={retained}/120 cleanup_precision={true_clean}/{clean} mixed={mixed}"
    );
    println!(
        "cold_ms={cold_ms} unchanged_ms={warm_ms} append_100_ms={append_ms} search_p95_us={} evidence_p95_us={}",
        p95(search_us),
        p95(anchor_us)
    );
}
