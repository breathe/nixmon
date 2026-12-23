use super::*;
use provable_records::{DirectoryStore, Name, Schema, create};
use provable_steps::output::{Said, Usage};
use provable_steps::runs::{Rule, RunBeginning, RunRecord, RunStopped};
use provable_steps::{ActsAs, Cause, Kind};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A process id no process has: past the most the system gives.
pub(crate) const GONE: u32 = 0x3fff_ffff;

/// A state folder of this test's own, removed with it.
pub(crate) struct State(pub(crate) PathBuf);

impl State {
    pub(crate) fn new() -> State {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "nixmon-runs-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        State(folder)
    }

    /// A record, written as provable writes one.
    pub(crate) fn said<T: serde::Serialize + Schema>(&self, name: &str, record: &T) {
        create(&DirectoryStore::new(&self.0), &Name::new(name).unwrap(), record).unwrap();
    }

    /// Bytes that are not provable's to have written.
    pub(crate) fn wrote(&self, name: &str, bytes: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    pub(crate) fn begin(&self, run: &str, pid: u32, checks: &[&str]) {
        let record = RunRecord {
            run: run.into(),
            pid,
            started: "2026-11-23T10:15:00.000Z".into(),
            command: "prove".into(),
            checks: checks.iter().map(|check| (*check).to_owned()).collect(),
            subject: None,
        };
        self.said(&format!("runs/{run}/run.json"), &record);
    }

    pub(crate) fn end(&self, run: &str, position: u32, step: &str, change: impl FnOnce(&mut StepRecord)) {
        let mut record = StepRecord {
            run: run.into(),
            position,
            step: step.into(),
            attempt: 1,
            kind: Kind::Computation,
            acts_as: ActsAs::Nobody,
            state: State_::Succeeded,
            cause: None,
            key: None,
            reused_from: None,
            output: Default::default(),
            processes: vec![],
            trust: vec![],
            started: Some("2026-11-23T10:15:01.000Z".into()),
            ended: Some("2026-11-23T10:15:03.500Z".into()),
        };
        change(&mut record);
        self.said(&format!("runs/{run}/steps/{position:02}_{step}.json"), &record);
    }

    pub(crate) fn run(&self, run: &str) -> Run {
        Run::of(&self.0, run)
    }
}

use provable_steps::State as State_;

impl Drop for State {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_runs_are_listed_newest_first_and_none_is_no_error() {
    let state = State::new();
    assert_eq!(newest(&state.0), Ok(vec![]));
    state.begin("20261123T101500000Z-1", GONE, &[]);
    state.begin("20261124T101500000Z-2", GONE, &[]);
    let ids: Vec<String> = newest(&state.0).unwrap().into_iter().map(|run| run.id).collect();
    assert_eq!(ids, ["20261124T101500000Z-2", "20261123T101500000Z-1"]);
}

#[test]
fn a_run_is_shown_going_on_ended_stopped_or_ended_without_saying() {
    let state = State::new();
    let stands = |run: &str| shown(&state.run(run)).stands;

    state.begin("on", std::process::id(), &["unit"]);
    assert_eq!(stands("on"), Ok(Some(Stands::GoingOn)));

    state.begin("ended", GONE, &["unit"]);
    state.end("ended", 1, "unit", |_| {});
    assert_eq!(stands("ended"), Ok(Some(Stands::Ended)));

    state.begin("cut", GONE, &["unit", "lint"]);
    state.end("cut", 1, "unit", |_| {});
    assert_eq!(stands("cut"), Ok(Some(Stands::WithoutSaying)));

    state.begin("stopped", GONE, &["unit"]);
    let stopped = RunStopped {
        run: "stopped".into(),
        at: "2026-11-23T10:16:00.000Z".into(),
        why: "the flake did not evaluate".into(),
    };
    state.said("runs/stopped/stopped.json", &stopped);
    assert_eq!(
        stands("stopped"),
        Ok(Some(Stands::Stopped {
            at: stopped.at.clone(),
            why: stopped.why.clone()
        }))
    );
}

#[test]
fn a_run_that_said_nothing_of_itself_is_shown_as_that() {
    let state = State::new();
    fs::create_dir_all(state.0.join("runs/silent")).unwrap();
    let row = shown(&state.run("silent"));
    assert_eq!(
        (row.began, row.stands, row.removed),
        (Ok(None), Ok(None), Ok(None))
    );
}

#[test]
fn a_run_that_has_only_begun_says_its_command_and_not_yet_its_checks() {
    let state = State::new();
    let beginning = RunBeginning {
        run: "new".into(),
        pid: std::process::id(),
        started: "2026-11-23T10:15:00.000Z".into(),
        command: "admit".into(),
    };
    state.said("runs/new/beginning.json", &beginning);
    let row = shown(&state.run("new"));
    let began = row.began.unwrap().unwrap();
    assert_eq!((began.command.as_str(), began.checks), ("admit", None));
    assert_eq!(row.stands, Ok(Some(Stands::GoingOn)));
}

#[test]
fn a_run_record_of_a_form_not_known_is_told_from_a_damaged_one() {
    let state = State::new();
    state.wrote(
        "runs/later/run.json",
        r#"{"schema":"provable.run.v9","run":"later"}"#,
    );
    let row = shown(&state.run("later"));
    let Err(unknown @ Not::Unknown { .. }) = &row.began else {
        panic!("a form not known: {:?}", row.began)
    };
    assert!(matches!(unknown, Not::Unknown { schema, .. } if schema == "provable.run.v9"));
    assert_eq!(row.stands.as_ref(), Err(unknown));
    // The reader's own words for it are shown: that a later provable wrote it.
    let said = unknown.said();
    assert!(
        said.starts_with("a record nixmon cannot read: it is a provable.run.v9"),
        "{said}"
    );
    assert!(said.contains("a later provable wrote"), "{said}");

    state.wrote("runs/torn/run.json", r#"{"schema":"provable.run.v2","run":"#);
    assert!(matches!(
        shown(&state.run("torn")).began,
        Err(Not::Damaged { .. })
    ));
    // A record that does not say what it is was not written by provable.
    state.wrote("runs/unsaid/run.json", r#"{"run":"unsaid"}"#);
    assert!(matches!(
        shown(&state.run("unsaid")).began,
        Err(Not::Damaged { .. })
    ));
}

#[test]
fn the_steps_that_ended_are_in_their_order_with_how_each_ended_and_how_long_it_took() {
    let state = State::new();
    state.begin("run", GONE, &["unit", "lint"]);
    state.end("run", 2, "lint", |record| {
        record.state = State_::Failed;
        record.cause = Some(Cause {
            code: "command_failed".into(),
            summary: "the command ended with 1".into(),
            details: serde_json::Value::Null,
            see: vec![],
        });
        record.output.insert(
            "phases".into(),
            serde_json::json!([{"phase": "command", "seconds": 2.25}]),
        );
    });
    state.end("run", 1, "unit", |record| {
        record.state = State_::Reused;
        record.reused_from = Some("passes/abc".into());
        record.started = None;
        record.ended = None;
    });
    let steps = steps(&state.run("run")).unwrap();
    assert_eq!(steps.begun, Ok(vec![]));
    let [unit, lint] = &steps.ended[..] else {
        panic!("two steps ended: {steps:?}")
    };
    let unit_line = unit.record.as_ref().unwrap();
    assert_eq!((unit.position, unit.step.as_str()), (1, "unit"));
    assert_eq!(unit_line.state, State_::Reused);
    assert_eq!(unit_line.reused_from.as_deref(), Some("passes/abc"));
    // A step that did not say when it began has no time taken, which is not no time.
    assert_eq!((unit_line.took_ms, unit_line.command_seconds), (None, None));
    let lint_line = lint.record.as_ref().unwrap();
    assert_eq!(lint_line.state, State_::Failed);
    assert_eq!(lint_line.why.as_deref(), Some("the command ended with 1"));
    assert_eq!(
        (lint_line.took_ms, lint_line.command_seconds),
        (Some(2_500), Some(2.25))
    );
}

#[test]
fn a_step_whose_record_cannot_be_read_is_listed_with_why_and_the_others_are_read() {
    let state = State::new();
    state.begin("run", GONE, &["unit", "lint", "docs"]);
    state.end("run", 1, "unit", |_| {});
    state.wrote("runs/run/steps/02_lint.json", r#"{"schema":"provable.step.v7"}"#);
    state.wrote("runs/run/steps/03_docs.json", "not a record");
    let steps = steps(&state.run("run")).unwrap();
    let read: Vec<(&str, Option<&Not>)> = steps
        .ended
        .iter()
        .map(|step| (step.step.as_str(), step.record.as_ref().err()))
        .collect();
    assert_eq!(read[0], ("unit", None));
    assert!(matches!(read[1], ("lint", Some(Not::Unknown { schema, .. })) if schema == "provable.step.v7"));
    assert!(matches!(read[2], ("docs", Some(Not::Damaged { .. }))));
}

#[test]
fn what_a_step_used_is_seen_not_seen_with_why_or_not_said() {
    let state = State::new();
    state.begin("run", GONE, &["seen", "unseen", "unsaid", "odd"]);
    let usage = Usage {
        user_seconds: 1.5,
        system_seconds: 0.5,
        whole: true,
        ..Usage::default()
    };
    state.end("run", 1, "seen", |record| {
        record
            .output
            .insert("usage".into(), serde_json::to_value(&usage).unwrap());
    });
    state.end("run", 2, "unseen", |record| {
        let why = serde_json::json!({"unobserved": "the system does not say"});
        record.output.insert("usage".into(), why);
        let why = serde_json::json!({"not_observed": "the collector is stopped"});
        record.output.insert("observed".into(), why);
    });
    state.end("run", 3, "unsaid", |_| {});
    state.end("run", 4, "odd", |record| {
        record
            .output
            .insert("usage".into(), serde_json::json!({"user_seconds": "long"}));
    });
    let steps = steps(&state.run("run")).unwrap();
    let line = |at: usize| steps.ended[at].record.as_ref().unwrap();
    assert_eq!(line(0).usage, Ok(Said::Seen(usage)));
    assert_eq!(line(0).seen, Ok(Said::Nothing));
    assert_eq!(line(1).usage, Ok(Said::Unseen("the system does not say".into())));
    assert_eq!(line(1).seen, Ok(Said::Unseen("the collector is stopped".into())));
    assert_eq!(line(2).usage, Ok(Said::Nothing));
    // A value that is not of its shape is said as that, and the rest of the record is read.
    assert!(
        line(3)
            .usage
            .as_ref()
            .is_err_and(|why| why.contains("`usage` cannot be read"))
    );
    assert_eq!(line(3).state, State_::Succeeded);
}

#[test]
fn a_step_that_began_and_has_no_record_is_named_apart_from_those_that_ended() {
    let state = State::new();
    state.begin("run", std::process::id(), &["unit", "lint"]);
    state.end("run", 1, "unit", |_| {});
    state.wrote("runs/run/events/unit.jsonl", "");
    state.wrote("runs/run/events/lint.jsonl", "");
    let steps = steps(&state.run("run")).unwrap();
    assert_eq!(steps.ended.len(), 1);
    assert_eq!(steps.begun, Ok(vec!["lint".to_owned()]));
}

#[test]
fn a_log_is_read_in_parts_from_where_the_last_part_ended() {
    let state = State::new();
    state.begin("run", std::process::id(), &["unit"]);
    let run = state.run("run");
    assert_eq!(log(&run, "unit", 0, 1024), Log::None);

    state.wrote("runs/run/logs/unit.log", "one\ntwo\n");
    let Log::Part { bytes, next } = log(&run, "unit", 0, 5) else {
        panic!("a part")
    };
    assert_eq!((bytes.as_slice(), next), (&b"one\nt"[..], 5));
    let Log::Part { bytes, next } = log(&run, "unit", next, 1024) else {
        panic!("a part")
    };
    assert_eq!((bytes.as_slice(), next), (&b"wo\n"[..], 8));
    // Nothing added since is a part with nothing in it, at the same place.
    assert_eq!(
        log(&run, "unit", next, 1024),
        Log::Part {
            bytes: vec![],
            next: 8
        }
    );
    // The log grew.
    state.wrote("runs/run/logs/unit.log", "one\ntwo\nthree\n");
    let Log::Part { bytes, next } = log(&run, "unit", next, 1024) else {
        panic!("a part")
    };
    assert_eq!((bytes.as_slice(), next), (&b"three\n"[..], 14));
}

#[test]
fn a_log_that_was_let_go_is_not_kept_and_one_never_written_is_none() {
    let state = State::new();
    state.begin("old", GONE, &["unit"]);
    let removed = Removed {
        parts: vec!["logs".into(), "events".into()],
        bytes: 4_096,
        rule: Rule::Age,
        at: "2026-12-01T00:00:00.000Z".into(),
    };
    state.said("runs/old/removed.json", &removed);
    assert_eq!(
        log(&state.run("old"), "unit", 0, 1024),
        Log::NotKept(removed.clone())
    );
    assert_eq!(shown(&state.run("old")).removed, Ok(Some(removed)));

    // What was let go was something else: the log was never there.
    state.begin("other", GONE, &["unit"]);
    let usage_only = Removed {
        parts: vec!["usage".into()],
        bytes: 1,
        rule: Rule::Budget,
        at: "2026-12-01T00:00:00.000Z".into(),
    };
    state.said("runs/other/removed.json", &usage_only);
    assert_eq!(log(&state.run("other"), "unit", 0, 1024), Log::None);
}

#[test]
fn a_timestamp_of_a_record_is_read_and_anything_else_is_not() {
    assert_eq!(ms("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(ms("1970-01-02T00:00:01.500Z"), Some(86_401_500));
    assert_eq!(ms("2000-03-01T00:00:00.000Z"), Some(951_868_800_000));
    assert_eq!(ms("2026-11-23T10:15:00.123Z"), Some(1_795_428_900_123));
    for not in [
        "",
        "2026-11-23",
        "2026-11-23T10:15:00Z",
        "2026-13-23T10:15:00.123Z",
        "2026-11-23T10:15:00.123+",
        "2026-11-23 10:15:00.123Z",
        "20x6-11-23T10:15:00.123Z",
    ] {
        assert_eq!(ms(not), None, "{not:?}");
    }
    // What provable writes is read back.
    let now = std::time::SystemTime::now();
    let since = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    assert_eq!(ms(&provable_steps::timestamp(now)), Some(since));
}
