//! The window with no screen: what it shows of a state folder, and of each gap.

use super::*;
use crate::runs::tests::{GONE, State as Folder};
use iced_test::simulator;
use provable_steps::runs::RunStopped;

/// Whether the window shows a text that is exactly `words`.
fn shows(window: &Window, words: &str) -> bool {
    simulator(window.view()).find(words).is_ok()
}

/// Click the text `words`, and let the window take what that asks.
fn click(window: &mut Window, words: &str) {
    let mut ui = simulator(window.view());
    ui.click(words)
        .unwrap_or_else(|error| panic!("{words:?} is not shown: {error}"));
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(!messages.is_empty(), "clicking {words:?} asked nothing");
    for message in messages {
        window.update(message);
    }
}

#[test]
fn a_folder_with_no_runs_says_so() {
    let folder = Folder::new();
    let window = Window::open(folder.0.clone());
    assert!(shows(&window, said::NO_RUNS));
    assert!(shows(&window, said::PICK_A_RUN));
}

#[test]
fn each_run_is_shown_with_how_it_stands() {
    let folder = Folder::new();
    folder.begin("1-ended", GONE, &["unit"]);
    folder.end("1-ended", 1, "unit", |_| {});
    folder.begin("2-cut", GONE, &["unit", "lint"]);
    folder.begin("3-on", std::process::id(), &["unit"]);
    folder.begin("4-stopped", GONE, &["unit"]);
    let stopped = RunStopped {
        run: "4-stopped".into(),
        at: "2026-11-23T10:16:00.000Z".into(),
        why: "the flake did not evaluate".into(),
    };
    folder.said("runs/4-stopped/stopped.json", &stopped);
    std::fs::create_dir_all(folder.0.join("runs/5-silent")).unwrap();
    folder.wrote("runs/6-other/run.json", r#"{"schema":"provable.run.v9"}"#);
    folder.wrote("runs/7-torn/run.json", "{");

    let window = Window::open(folder.0.clone());
    for words in [
        said::ENDED,
        said::WITHOUT_SAYING,
        said::GOING_ON,
        "stopped: the flake did not evaluate",
        said::SAID_NOTHING,
    ] {
        assert!(shows(&window, words), "{words:?}");
    }
    // A run whose record cannot be read is listed by its name, with why.
    assert!(shows(&window, "6-other"));
    assert!(shows(&window, "7-torn"));
    assert!(!shows(&window, said::NO_RUNS));
}

#[test]
fn a_run_picked_shows_its_steps_and_a_step_picked_what_it_printed() {
    let folder = Folder::new();
    folder.begin("run", GONE, &["unit", "lint"]);
    folder.end("run", 1, "unit", |_| {});
    folder.end("run", 2, "lint", |record| {
        record.state = State::Failed;
        record.started = None;
    });
    folder.wrote("runs/run/logs/unit.log", "compiled\nran 3 tests\n");

    let mut window = Window::open(folder.0.clone());
    assert!(!shows(&window, "unit"));
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    assert!(shows(&window, "unit") && shows(&window, "lint"));
    assert!(shows(&window, "succeeded  (2.5 s)"));
    // A time that was not recorded is said to be that, and is not a time of nothing.
    assert!(shows(&window, "failed  (time not recorded)"));
    assert!(shows(&window, said::PICK_A_STEP));

    click(&mut window, "unit");
    assert!(shows(&window, "compiled\nran 3 tests\n"));
    // A step that printed nothing says so.
    click(&mut window, "lint");
    assert!(shows(&window, said::NOTHING_PRINTED));
}

#[test]
fn a_step_a_pass_stood_in_for_is_not_said_to_have_printed_nothing() {
    let folder = Folder::new();
    folder.begin("run", GONE, &["unit"]);
    folder.end("run", 1, "unit", |record| record.state = State::Reused);
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    click(&mut window, "unit");
    assert!(shows(&window, said::DID_NOT_RUN));
    assert!(!shows(&window, said::NOTHING_PRINTED));
}

#[test]
fn a_step_whose_record_cannot_be_read_is_shown_with_why_beside_those_that_can() {
    let folder = Folder::new();
    folder.begin("run", GONE, &["unit", "lint", "docs"]);
    folder.end("run", 1, "unit", |_| {});
    folder.wrote("runs/run/steps/02_lint.json", r#"{"schema":"provable.step.v7"}"#);
    folder.wrote("runs/run/steps/03_docs.json", "not a record");
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    assert!(shows(&window, "succeeded  (2.5 s)"));
    // In the reader's own words, which say that a later provable wrote it.
    let steps = runs::steps(&folder.run("run")).unwrap();
    let cannot = steps.ended[1].record.as_ref().unwrap_err().said();
    assert!(
        cannot.contains("provable.step.v7, which a later provable wrote"),
        "{cannot}"
    );
    assert!(shows(&window, &cannot));
    assert!(shows(&window, "lint") && shows(&window, "docs"));
}

#[test]
fn a_step_picked_shows_what_it_used_and_what_was_seen_of_it() {
    use provable_steps::output::{Observed, Usage, Used};
    let folder = Folder::new();
    folder.begin("run", GONE, &["unit", "lint", "docs"]);
    folder.end("run", 1, "unit", |record| {
        let usage = Usage {
            user_seconds: 1.5,
            system_seconds: 0.5,
            memory_peak_bytes: 3 * 1_048_576,
            disk_read_bytes: 2_048,
            whole: true,
            ..Usage::default()
        };
        record
            .output
            .insert("usage".into(), serde_json::to_value(usage).unwrap());
        let seen = Observed {
            observer: "provable-collector".into(),
            version: "1".into(),
            processes: 4,
            opens: 90,
            looks: 7,
            outside: [("/etc/ssl".to_owned(), 2), ("/usr/share".to_owned(), 1)].into(),
            paths: vec![
                ("/etc/ssl/openssl.cnf".into(), "r".into()),
                ("/usr/share/zoneinfo/UTC".into(), "-".into()),
            ],
            more: 5,
            lost: true,
            used: Some(Used {
                cpu_seconds: 2.0,
                machine_cpu_seconds: 2.5,
                energy_joules: Some(30.0),
                drawn_joules: Some(40.0),
                energy_by: "cores".into(),
                whole: false,
                ..Used::default()
            }),
            ..Observed::default()
        };
        record
            .output
            .insert("observed".into(), serde_json::to_value(seen).unwrap());
    });
    folder.end("run", 2, "lint", |record| {
        let why = serde_json::json!({"unobserved": "the system does not say"});
        record.output.insert("usage".into(), why);
        let why = serde_json::json!({"not_observed": "the collector is stopped"});
        record.output.insert("observed".into(), why);
    });
    folder.end("run", 3, "docs", |record| {
        let seen = Observed {
            used: Some(Used {
                energy_by: "none".into(),
                whole: true,
                ..Used::default()
            }),
            ..Observed::default()
        };
        record
            .output
            .insert("observed".into(), serde_json::to_value(seen).unwrap());
    });
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");

    click(&mut window, "unit");
    for words in [
        "processor time 2.00 s (1.50 s its own, 0.50 s the system's for it)",
        "memory at most 3.0 MiB",
        "disk: 2.0 KiB read, 0 B written",
        "watched by provable-collector 1",
        "events were lost while it ran: the counts below are not all there was",
        "4 processes, 90 opens, 7 looks",
        "3 outside its key",
        "its processes ran 2.00 s of the 2.50 s anything ran",
        "energy 30.0 J of the 40.0 J drawn, reckoned by cores",
        "not all of what it used was counted",
        "r  /etc/ssl/openssl.cnf\n-  /usr/share/zoneinfo/UTC\nand 5 more paths",
    ] {
        assert!(shows(&window, words), "{words:?}");
    }

    // What was not seen is said with why, apart from nothing having been used.
    click(&mut window, "lint");
    assert!(shows(
        &window,
        "what it used was not seen, because the system does not say"
    ));
    assert!(shows(&window, "not watched, because the collector is stopped"));

    // A machine that counts no energy has no figure for it, and a step nothing was said of
    // is not one that used nothing.
    click(&mut window, "docs");
    assert!(shows(&window, "energy is not counted on this machine"));
    assert!(shows(&window, "what it used: nothing was said"));
    assert!(!shows(
        &window,
        "events were lost while it ran: the counts below are not all there was"
    ));
}

#[test]
fn a_step_that_began_and_has_no_record_goes_on_only_while_its_run_does() {
    let folder = Folder::new();
    folder.begin("1-cut", GONE, &["unit"]);
    folder.wrote("runs/1-cut/events/unit.jsonl", "");
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    assert!(shows(&window, said::NO_STEPS));
    assert!(shows(&window, said::begun(false)));

    let folder = Folder::new();
    folder.begin("2-on", std::process::id(), &["unit"]);
    folder.wrote("runs/2-on/events/unit.jsonl", "");
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    assert!(!shows(&window, said::begun(false)));
    assert!(shows(&window, "unit"));
}

#[test]
fn a_log_that_was_let_go_is_shown_as_not_kept() {
    let folder = Folder::new();
    folder.begin("old", GONE, &["unit"]);
    folder.end("old", 1, "unit", |_| {});
    let removed = Removed {
        parts: vec!["logs".into()],
        bytes: 10,
        rule: Rule::Age,
        at: "2026-12-01T00:00:00.000Z".into(),
    };
    folder.said("runs/old/removed.json", &removed);
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    click(&mut window, "unit");
    assert!(shows(&window, &said::not_kept(&removed)));
    assert!(!shows(&window, said::NOTHING_PRINTED));
}

#[test]
fn a_long_log_is_read_in_parts_and_says_there_is_more() {
    let folder = Folder::new();
    folder.begin("run", GONE, &["unit"]);
    folder.end("run", 1, "unit", |_| {});
    let whole = "x".repeat(LOG_BYTES + 10);
    folder.wrote("runs/run/logs/unit.log", &whole);
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    click(&mut window, "unit");
    assert!(shows(&window, said::MORE_OF_THE_LOG));
    assert!(!shows(&window, &whole));
    window.update(Message::MoreOfTheLog);
    assert!(shows(&window, &whole));
    assert!(!shows(&window, said::MORE_OF_THE_LOG));
}

#[test]
fn reading_again_shows_what_was_added_and_keeps_what_was_picked() {
    let folder = Folder::new();
    folder.begin("1-first", std::process::id(), &["unit", "lint"]);
    folder.end("1-first", 1, "unit", |_| {});
    let mut window = Window::open(folder.0.clone());
    click(&mut window, "2026-11-23T10:15:00.000Z  prove");
    assert!(shows(&window, "unit") && !shows(&window, "lint"));

    // A step ends, and a newer run begins above the one picked.
    folder.end("1-first", 2, "lint", |_| {});
    folder.begin("2-second", GONE, &[]);
    click(&mut window, said::READ_AGAIN);
    assert!(
        shows(&window, "lint"),
        "the run picked is still the one whose steps are shown"
    );
}

#[test]
fn more_runs_than_a_page_are_counted_and_read_when_asked() {
    let folder = Folder::new();
    for run in 0..ROWS + 3 {
        std::fs::create_dir_all(folder.0.join(format!("runs/{run:04}"))).unwrap();
    }
    let mut window = Window::open(folder.0.clone());
    assert!(shows(&window, "3 more"));
    assert!(!shows(&window, "0000"));
    window.update(Message::MoreRuns);
    assert!(shows(&window, "0000"));
    assert!(!shows(&window, "3 more"));
}

/// Not a test of anything: draws the window of the state folder `NIXMON_PICTURE_OF`, with
/// its newest run and that run's first step picked, into the PNG `NIXMON_PICTURE`. For
/// looking at the window where there is no screen.
#[test]
#[ignore = "draws a picture when asked to"]
fn a_picture_of_a_folder() {
    let (Some(of), Some(picture)) = (
        std::env::var_os("NIXMON_PICTURE_OF"),
        std::env::var_os("NIXMON_PICTURE"),
    ) else {
        return;
    };
    let mut window = Window::open(of.into());
    window.update(Message::Run(
        std::env::var("NIXMON_PICTURE_RUN")
            .ok()
            .and_then(|at| at.parse().ok())
            .unwrap_or(0),
    ));
    let first = window
        .run
        .as_ref()
        .and_then(|(_, steps)| steps.as_ref().ok()?.ended.first().map(|step| step.step.clone()));
    if let Some(step) = first {
        window.update(Message::Step(step));
    }
    let _ = std::fs::remove_file(&picture);
    let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), [1400.0, 900.0], window.view());
    let snapshot = ui.snapshot(&iced::Theme::Dark).unwrap();
    assert!(snapshot.matches_image(&picture).unwrap());
}
