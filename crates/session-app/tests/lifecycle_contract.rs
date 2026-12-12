#![cfg(feature = "lifecycle-verification")]
//! Fake-only qualification harness. This test target never invokes a provider,
//! a CLI subprocess, a network transport or a file operation.
use session_core::{Activity, Provider, RelationKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Intent {
    Archive,
    Unarchive,
    Delete,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Active,
    Archived,
    Removed,
    Unreachable,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Blocked,
    AwaitingReadback,
    Verified,
    NotApplied,
    Partial,
    Unknown,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    provider: Provider,
    project: &'static str,
    revision: u64,
    activity: Activity,
    sole_evidence: bool,
    parent: Option<(&'static str, RelationKind)>,
    independent_job: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    version: &'static str,
    complete: bool,
    atomic_guard: bool,
    qualified: bool,
    recovery_tested: bool,
    targets: BTreeMap<&'static str, Target>,
}

impl Snapshot {
    fn impact(&self, intent: Intent) -> Option<BTreeSet<&'static str>> {
        if !self.complete || !self.atomic_guard || !self.qualified || !self.recovery_tested {
            return None;
        }
        let root = self.targets.get("root")?;
        if matches!(root.provider, Provider::Workbuddy | Provider::Claude)
            || (root.provider == Provider::Dsh && intent == Intent::Delete)
        {
            return None;
        }
        let mut closure = BTreeSet::from(["root"]);
        let mut queue = vec!["root"];
        while let Some(id) = queue.pop() {
            let node = self.targets.get(id)?;
            if node.provider != root.provider
                || node.project != root.project
                || node.activity != Activity::Ended
                || node.independent_job
                || (intent == Intent::Delete && node.sole_evidence)
            {
                return None;
            }
            for (&child, other) in &self.targets {
                if other.parent == Some((id, RelationKind::Spawned)) {
                    if !closure.insert(child) {
                        return None;
                    }
                    queue.push(child);
                }
            }
        }
        Some(closure)
    }
}

struct FakeOperation {
    expected: Snapshot,
    intent: Intent,
    signed_targets: BTreeSet<&'static str>,
    used: bool,
    sent: usize,
    ledger: Vec<Outcome>,
}

impl FakeOperation {
    fn new(expected: Snapshot, intent: Intent) -> Self {
        let signed_targets = expected.impact(intent).unwrap_or_default();
        Self {
            expected,
            intent,
            signed_targets,
            used: false,
            sent: 0,
            ledger: Vec::new(),
        }
    }

    fn dispatch(&mut self, current: &Snapshot, confirmed: bool) -> Outcome {
        if self.used {
            return Outcome::Blocked;
        }
        self.used = true;
        if !confirmed
            || current != &self.expected
            || current.impact(self.intent).as_ref() != Some(&self.signed_targets)
        {
            self.ledger.push(Outcome::Blocked);
            return Outcome::Blocked;
        }
        self.ledger.push(Outcome::AwaitingReadback);
        self.sent += 1;
        Outcome::AwaitingReadback
    }

    fn readback(&mut self, status: &BTreeMap<&str, State>) -> Outcome {
        if self.sent == 0 {
            return Outcome::Blocked;
        }
        let mut matched = 0;
        let expected = match self.intent {
            Intent::Archive => State::Archived,
            Intent::Unarchive => State::Active,
            Intent::Delete => State::Removed,
        };
        for id in &self.signed_targets {
            match status.get(id) {
                None | Some(State::Unreachable) => {
                    self.ledger.push(Outcome::Unknown);
                    return Outcome::Unknown;
                }
                Some(state) if *state == expected => matched += 1,
                _ => {}
            }
        }
        let result = if matched == 0 {
            Outcome::NotApplied
        } else if matched == self.signed_targets.len() {
            Outcome::Verified
        } else {
            Outcome::Partial
        };
        self.ledger.push(result);
        result
    }
}

fn fixture(p: Provider) -> Snapshot {
    let root = Target {
        provider: p,
        project: "fixture",
        revision: 1,
        activity: Activity::Ended,
        sole_evidence: false,
        parent: None,
        independent_job: false,
    };
    let mut child = root.clone();
    child.parent = Some(("root", RelationKind::Spawned));
    let mut fork = root.clone();
    fork.parent = Some(("root", RelationKind::Forked));
    Snapshot {
        version: "synthetic-v1",
        complete: true,
        atomic_guard: true,
        qualified: true,
        recovery_tested: true,
        targets: BTreeMap::from([("root", root), ("child", child), ("fork", fork)]),
    }
}

#[test]
fn fake_subtree_and_postcondition_win_over_acknowledgement() {
    let s = fixture(Provider::Codex);
    let mut op = FakeOperation::new(s.clone(), Intent::Archive);
    assert_eq!(op.signed_targets, BTreeSet::from(["root", "child"]));
    assert_eq!(op.dispatch(&s, true), Outcome::AwaitingReadback);
    assert_eq!(
        op.readback(&BTreeMap::from([
            ("root", State::Active),
            ("child", State::Archived)
        ])),
        Outcome::Partial
    );
    assert_eq!(op.dispatch(&s, true), Outcome::Blocked);
    assert_eq!(op.sent, 1);
}

#[test]
fn no_retry_after_dispatch_crash_or_lost_network() {
    let s = fixture(Provider::Codex);
    let mut op = FakeOperation::new(s.clone(), Intent::Delete);
    assert_eq!(op.dispatch(&s, true), Outcome::AwaitingReadback);
    assert_eq!(
        op.readback(&BTreeMap::from([("root", State::Unreachable)])),
        Outcome::Unknown
    );
    assert_eq!(op.dispatch(&s, true), Outcome::Blocked);
    assert_eq!(
        op.readback(&BTreeMap::from([
            ("root", State::Removed),
            ("child", State::Removed)
        ])),
        Outcome::Verified
    );
    assert_eq!(op.sent, 1);
}

#[test]
fn changing_dependencies_or_user_cancellation_prevent_dispatch() {
    let s = fixture(Provider::Codex);
    let mut cancelled = FakeOperation::new(s.clone(), Intent::Archive);
    assert_eq!(cancelled.dispatch(&s, false), Outcome::Blocked);
    assert_eq!(cancelled.dispatch(&s, true), Outcome::Blocked);
    assert_eq!(cancelled.sent, 0);
    for change in 0..10 {
        let mut changed = s.clone();
        let child = changed.targets.get_mut("child").unwrap();
        match change {
            0 => child.activity = Activity::Running,
            1 => child.project = "unrelated",
            2 => child.revision += 1,
            3 => changed.version = "unqualified",
            4 => changed.complete = false,
            5 => changed.atomic_guard = false,
            6 => changed.qualified = false,
            7 => changed.recovery_tested = false,
            8 => child.sole_evidence = true,
            _ => child.independent_job = true,
        }
        let mut op = FakeOperation::new(s.clone(), Intent::Delete);
        assert_eq!(op.dispatch(&changed, true), Outcome::Blocked);
        assert_eq!(op.sent, 0);
    }
}

#[test]
fn dsh_jobs_and_unsupported_providers_fail_closed() {
    for provider in Provider::DEMO {
        let mut s = fixture(provider);
        s.targets.get_mut("child").unwrap().independent_job = true;
        assert!(s.impact(Intent::Archive).is_none());
        s.targets.get_mut("child").unwrap().independent_job = false;
        if provider != Provider::Codex {
            assert!(s.impact(Intent::Delete).is_none());
        }
        if provider == Provider::Dsh {
            let mut op = FakeOperation::new(s.clone(), Intent::Unarchive);
            assert_eq!(op.dispatch(&s, true), Outcome::AwaitingReadback);
            assert_eq!(
                op.readback(&BTreeMap::from([
                    ("root", State::Archived),
                    ("child", State::Archived)
                ])),
                Outcome::NotApplied
            );
        }
    }
}
