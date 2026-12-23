//! The window of runs: the runs of one state folder, the steps of the run picked, and what
//! the step picked printed. It reads when it opens, when something is picked and when asked
//! to read again; it follows nothing by itself yet (docs/status.md).
//!
//! Every word it shows of a gap is made in `said`, so that what a gap is called is in one
//! place and a test can ask for it by its words.

use crate::runs::{self, Log, Not, RunShown, Stands, StepShown, StepsShown};
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Font, Length};
use provable_steps::State;
use provable_steps::output::{Observed, Said, Usage};
use provable_steps::runs::{Removed, Rule, Run};
use std::path::PathBuf;

/// The rows of runs read at once, and how many more a press of "more" reads.
pub const ROWS: usize = 50;
/// The bytes of a log read at once.
pub const LOG_BYTES: usize = 64 * 1024;

/// The words for each thing shown, and for each way a thing is not there.
pub mod said {
    use super::*;

    pub const NO_RUNS: &str = "no run has begun here";
    pub const SAID_NOTHING: &str = "said nothing of itself";
    pub const GOING_ON: &str = "going on";
    pub const ENDED: &str = "ended";
    pub const WITHOUT_SAYING: &str = "ended without saying";
    pub const NO_STEPS: &str = "no step has ended";
    pub const NOTHING_PRINTED: &str = "nothing printed";
    pub const PICK_A_RUN: &str = "pick a run";
    pub const PICK_A_STEP: &str = "pick a step";
    pub const READ_AGAIN: &str = "read again";
    pub const MORE_OF_THE_LOG: &str = "more of the log";
    pub const DID_NOT_RUN: &str = "it did not run here: a pass stood in for it";

    pub fn stands(stands: &runs::Read<Stands>) -> String {
        match stands {
            Ok(Some(Stands::GoingOn)) => GOING_ON.into(),
            Ok(Some(Stands::Ended)) => ENDED.into(),
            Ok(Some(Stands::Stopped { why, .. })) => format!("stopped: {why}"),
            Ok(Some(Stands::WithoutSaying)) => WITHOUT_SAYING.into(),
            Ok(None) => SAID_NOTHING.into(),
            Err(not) => not.said(),
        }
    }

    /// When a run began and by which command, or why that is not known.
    pub fn began(run: &RunShown) -> String {
        match &run.began {
            Ok(Some(began)) => format!("{}  {}", began.started, began.command),
            Ok(None) => run.id.clone(),
            Err(_) => run.id.clone(),
        }
    }

    pub fn state(state: State) -> &'static str {
        match state {
            State::Succeeded => "succeeded",
            State::Failed => "failed",
            State::Reused => "reused",
            State::Blocked => "blocked",
            State::NotStarted => "not started",
            State::Uncertain => "uncertain",
        }
    }

    /// How long, to a person. A time that is not known has no words here: whoever shows it
    /// says that it is not known.
    pub fn took(ms: u64) -> String {
        match ms {
            0..1_000 => format!("{ms} ms"),
            1_000..60_000 => format!("{}.{} s", ms / 1_000, ms % 1_000 / 100),
            _ => format!("{} min {} s", ms / 60_000, ms % 60_000 / 1_000),
        }
    }

    /// A step that ended, in a line: how it ended and how long it took, or why its record
    /// could not be read.
    pub fn step(step: &StepShown) -> String {
        match &step.record {
            Ok(line) => {
                let took = match line.took_ms {
                    Some(ms) => took(ms),
                    None => "time not recorded".into(),
                };
                let why = line.why.as_ref().map_or(String::new(), |why| format!(": {why}"));
                format!("{}{why}  ({took})", state(line.state))
            }
            Err(not) => not.said(),
        }
    }

    /// A step that began and has no record, in a run that stands so.
    pub fn begun(goes_on: bool) -> &'static str {
        match goes_on {
            true => GOING_ON,
            false => "began, and has no record",
        }
    }

    pub fn not_kept(removed: &Removed) -> String {
        let rule = match removed.rule {
            Rule::Age => "it was older than any is kept",
            Rule::Budget => "the runs' printing was over its budget",
        };
        format!("not kept: let go at {}, because {rule}", removed.at)
    }

    fn bytes(bytes: u64) -> String {
        match bytes {
            0..1_024 => format!("{bytes} B"),
            1_024..1_048_576 => format!("{:.1} KiB", bytes as f64 / 1_024.0),
            1_048_576..1_073_741_824 => format!("{:.1} MiB", bytes as f64 / 1_048_576.0),
            _ => format!("{:.1} GiB", bytes as f64 / 1_073_741_824.0),
        }
    }

    /// What a step's command used of the machine, as provable counted it, a line for each
    /// thing. What was not seen is a line that says so, with why.
    pub fn usage(usage: &Result<Said<Usage>, String>) -> Vec<String> {
        let usage = match usage {
            Ok(Said::Seen(usage)) => usage,
            Ok(Said::Unseen(why)) => return vec![format!("what it used was not seen, because {why}")],
            Ok(Said::Nothing) => return vec!["what it used: nothing was said".into()],
            Err(why) => return vec![why.clone()],
        };
        let mut lines = vec![format!(
            "processor time {:.2} s ({:.2} s its own, {:.2} s the system's for it)",
            usage.user_seconds + usage.system_seconds,
            usage.user_seconds,
            usage.system_seconds
        )];
        lines.push(format!("memory at most {}", bytes(usage.memory_peak_bytes)));
        lines.push(format!(
            "disk: {} read, {} written",
            bytes(usage.disk_read_bytes),
            bytes(usage.disk_written_bytes)
        ));
        if let Some(joules) = usage.energy_joules {
            lines.push(format!("energy {joules:.1} J"));
        }
        if !usage.whole {
            lines.push("not all of it: it was read before the command had ended".into());
        }
        if let Some(covered) = usage.covered.filter(|covered| *covered < 1.0) {
            let percent = covered * 100.0;
            lines.push(format!(
                "memory and disk are of the processes that had {percent:.0}% of the time"
            ));
        }
        lines
    }

    /// What the machine's observer saw of a step, a line for each thing, and then the paths
    /// it reached outside its key, each with how.
    pub fn seen(seen: &Result<Said<Observed>, String>) -> (Vec<String>, Vec<String>) {
        let seen = match seen {
            Ok(Said::Seen(seen)) => seen,
            Ok(Said::Unseen(why)) => return (vec![format!("not watched, because {why}")], vec![]),
            Ok(Said::Nothing) => return (vec!["not watched: nothing was said".into()], vec![]),
            Err(why) => return (vec![why.clone()], vec![]),
        };
        let mut lines = vec![format!("watched by {} {}", seen.observer, seen.version)];
        // What is listed is not all there was: said before any count it bears on.
        if seen.lost {
            lines.push("events were lost while it ran: the counts below are not all there was".into());
        }
        if seen.behind {
            lines.push(
                "the observer had not written up to its end: the counts below are not all there was".into(),
            );
        }
        if seen.unread > 0 {
            lines.push(format!(
                "{} lines of the observer's could not be read",
                seen.unread
            ));
        }
        lines.push(format!(
            "{} processes, {} opens, {} looks",
            seen.processes, seen.opens, seen.looks
        ));
        let outside: usize = seen.outside.values().sum();
        lines.push(format!("{outside} outside its key"));
        if seen.refused > 0 {
            lines.push(format!("{} refused by its confinement", seen.refused));
        }
        if seen.unresolved > 0 {
            lines.push(format!(
                "{} of a path that could not be made whole",
                seen.unresolved
            ));
        }
        match &seen.used {
            None => lines.push("what it used was not counted by the observer".into()),
            Some(used) => {
                lines.push(format!(
                    "its processes ran {:.2} s of the {:.2} s anything ran",
                    used.cpu_seconds, used.machine_cpu_seconds
                ));
                lines.push(match (used.energy_joules, used.drawn_joules) {
                    _ if used.energy_by == "none" => "energy is not counted on this machine".into(),
                    (Some(its), Some(drawn)) => format!(
                        "energy {its:.1} J of the {drawn:.1} J drawn, reckoned by {}",
                        used.energy_by
                    ),
                    (Some(its), None) => format!("energy {its:.1} J, reckoned by {}", used.energy_by),
                    (None, _) => "energy: nothing was said".into(),
                });
                if let (Some(received), Some(sent)) = (used.received_bytes, used.sent_bytes) {
                    lines.push(format!(
                        "network: {} received, {} sent",
                        bytes(received),
                        bytes(sent)
                    ));
                }
                if !used.whole {
                    lines.push("not all of what it used was counted".into());
                }
            }
        }
        let mut paths: Vec<String> = seen
            .paths
            .iter()
            .map(|(path, how)| format!("{how:<2} {path}"))
            .collect();
        if seen.more > 0 {
            paths.push(format!("and {} more paths", seen.more));
        }
        (lines, paths)
    }

    /// How many more runs there are than are shown.
    pub fn more_runs(more: usize) -> String {
        format!("{more} more")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    ReadAgain,
    MoreRuns,
    Run(usize),
    Step(String),
    MoreOfTheLog,
}

/// What a step printed, as far as it has been read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Printed {
    /// The bytes read so far, and where to read from next. `whole`: the last reading came
    /// to the end of what was there.
    Text {
        bytes: Vec<u8>,
        next: u64,
        whole: bool,
    },
    None,
    NotKept(Removed),
    Not(Not),
}

pub struct Window {
    state: PathBuf,
    /// The runs by name, the newest first, or why they could not be listed.
    names: Result<Vec<Run>, Not>,
    /// The rows read: the first of `names`.
    rows: Vec<RunShown>,
    /// The run picked, by its place, and its steps.
    run: Option<(usize, Result<StepsShown, Not>)>,
    /// The step picked, and what it printed.
    step: Option<(String, Printed)>,
}

impl Window {
    /// The window of the state folder `state`, read now.
    pub fn open(state: PathBuf) -> Window {
        let mut window = Window {
            state,
            names: Ok(vec![]),
            rows: vec![],
            run: None,
            step: None,
        };
        window.read(ROWS);
        window
    }

    /// Read the list of runs and its first `rows` rows, and what is picked again.
    fn read(&mut self, rows: usize) {
        let picked = self
            .run
            .as_ref()
            .and_then(|(at, _)| self.rows.get(*at))
            .map(|row| row.id.clone());
        self.names = runs::newest(&self.state);
        let names = self.names.as_deref().unwrap_or_default();
        self.rows = names.iter().take(rows).map(runs::shown).collect();
        // The run picked is the same run, wherever it is in the list now.
        let at = picked.and_then(|id| self.rows.iter().position(|row| row.id == id));
        self.run = at.map(|at| (at, runs::steps(&names[at])));
        if self.run.is_none() {
            self.step = None;
        }
        if let Some((step, _)) = self.step.take() {
            self.pick_step(step);
        }
    }

    fn picked_run(&self) -> Option<&Run> {
        let (at, _) = self.run.as_ref()?;
        self.names.as_ref().ok()?.get(*at)
    }

    fn pick_step(&mut self, step: String) {
        let Some(run) = self.picked_run() else { return };
        let printed = match runs::log(run, &step, 0, LOG_BYTES) {
            Log::Part { bytes, next } => Printed::Text {
                whole: bytes.len() < LOG_BYTES,
                bytes,
                next,
            },
            Log::None => Printed::None,
            Log::NotKept(removed) => Printed::NotKept(removed),
            Log::Not(not) => Printed::Not(not),
        };
        self.step = Some((step, printed));
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::ReadAgain => self.read(self.rows.len().max(ROWS)),
            Message::MoreRuns => self.read(self.rows.len() + ROWS),
            Message::Run(at) => {
                let Some(run) = self.names.as_ref().ok().and_then(|names| names.get(at)) else {
                    return;
                };
                self.run = Some((at, runs::steps(run)));
                self.step = None;
            }
            Message::Step(step) => self.pick_step(step),
            Message::MoreOfTheLog => {
                let Some(run) = self.picked_run().cloned() else {
                    return;
                };
                let Some((step, Printed::Text { bytes, next, whole })) = &mut self.step else {
                    return;
                };
                match runs::log(&run, step, *next, LOG_BYTES) {
                    Log::Part {
                        bytes: more,
                        next: to,
                    } => {
                        *whole = more.len() < LOG_BYTES;
                        bytes.extend(more);
                        *next = to;
                    }
                    // It was there and is not: that is said, and what was read is not kept
                    // on the screen as though it were all.
                    Log::None => self.step = Some((step.clone(), Printed::None)),
                    Log::NotKept(removed) => self.step = Some((step.clone(), Printed::NotKept(removed))),
                    Log::Not(not) => self.step = Some((step.clone(), Printed::Not(not))),
                }
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let head = row![
            text(self.state.display().to_string()).width(Length::Fill),
            button(text(said::READ_AGAIN)).on_press(Message::ReadAgain),
        ]
        .spacing(12);
        let panes = row![
            pane(self.runs(), 3),
            pane(self.steps(), 3),
            pane(self.printed(), 5),
        ]
        .spacing(12)
        .height(Length::Fill);
        column![head, panes].spacing(12).padding(12).into()
    }

    fn runs(&self) -> Element<'_, Message> {
        let names = match &self.names {
            Ok(names) => names,
            Err(not) => return text(not.said()).into(),
        };
        if names.is_empty() {
            return text(said::NO_RUNS).into();
        }
        let picked = self.run.as_ref().map(|(at, _)| *at);
        let mut list = column![].spacing(4);
        for (at, run) in self.rows.iter().enumerate() {
            let mut lines = column![text(said::began(run)), text(said::stands(&run.stands)).size(13)];
            if let Err(not) = &run.began {
                lines = lines.push(text(not.said()).size(13));
            }
            let style = if picked == Some(at) {
                button::primary
            } else {
                button::secondary
            };
            list = list.push(
                button(lines)
                    .on_press(Message::Run(at))
                    .style(style)
                    .width(Length::Fill),
            );
        }
        if names.len() > self.rows.len() {
            let more = said::more_runs(names.len() - self.rows.len());
            list = list.push(button(text(more)).on_press(Message::MoreRuns));
        }
        scrollable(list).into()
    }

    fn steps(&self) -> Element<'_, Message> {
        let Some((at, steps)) = &self.run else {
            return text(said::PICK_A_RUN).into();
        };
        let steps = match steps {
            Ok(steps) => steps,
            Err(not) => return text(not.said()).into(),
        };
        let goes_on = matches!(
            self.rows.get(*at).map(|row| &row.stands),
            Some(Ok(Some(Stands::GoingOn)))
        );
        let picked = self.step.as_ref().map(|(step, _)| step.as_str());
        let line = |step: &str, said: String| {
            let style = if picked == Some(step) {
                button::primary
            } else {
                button::secondary
            };
            button(column![text(step.to_owned()), text(said).size(13)])
                .on_press(Message::Step(step.to_owned()))
                .style(style)
                .width(Length::Fill)
        };
        let mut list = column![].spacing(4);
        if steps.ended.is_empty() {
            list = list.push(text(said::NO_STEPS));
        }
        for step in &steps.ended {
            list = list.push(line(&step.step, said::step(step)));
        }
        match &steps.begun {
            Ok(begun) => {
                for step in begun {
                    list = list.push(line(step, said::begun(goes_on).to_owned()));
                }
            }
            Err(not) => list = list.push(text(not.said())),
        }
        scrollable(list).into()
    }

    fn printed(&self) -> Element<'_, Message> {
        let Some((step, printed)) = &self.step else {
            return text(said::PICK_A_STEP).into();
        };
        // A step a pass stood in for printed nothing because it did not run: what the pass's
        // own run printed is that run's.
        let reused = self
            .run
            .as_ref()
            .and_then(|(_, steps)| steps.as_ref().ok())
            .is_some_and(|steps| {
                let ended = steps.ended.iter().find(|ended| &ended.step == step);
                ended.is_some_and(|ended| matches!(&ended.record, Ok(line) if line.state == State::Reused))
            });
        let mut shown = column![].spacing(4);
        if let Some(line) = self.picked_line() {
            for words in said::usage(&line.usage) {
                shown = shown.push(text(words).size(13));
            }
            let (lines, paths) = said::seen(&line.seen);
            for words in lines {
                shown = shown.push(text(words).size(13));
            }
            if !paths.is_empty() {
                shown = shown.push(text(paths.join("\n")).font(Font::MONOSPACE).size(12));
            }
        }
        let printed: Element<'_, Message> = match printed {
            Printed::None if reused => text(said::DID_NOT_RUN).into(),
            Printed::Text { bytes, .. } if bytes.is_empty() => text(said::NOTHING_PRINTED).into(),
            Printed::Text { bytes, whole, .. } => {
                let mut log = column![
                    text(String::from_utf8_lossy(bytes).into_owned())
                        .font(Font::MONOSPACE)
                        .size(13)
                ];
                if !whole {
                    log = log.push(button(text(said::MORE_OF_THE_LOG)).on_press(Message::MoreOfTheLog));
                }
                log.into()
            }
            Printed::None => text(said::NOTHING_PRINTED).into(),
            Printed::NotKept(removed) => text(said::not_kept(removed)).into(),
            Printed::Not(not) => text(not.said()).into(),
        };
        scrollable(shown.push(printed)).width(Length::Fill).into()
    }

    /// The record of the step picked, when it ended and its record was read.
    fn picked_line(&self) -> Option<&runs::StepLine> {
        let (step, _) = self.step.as_ref()?;
        let (_, steps) = self.run.as_ref()?;
        let ended = steps
            .as_ref()
            .ok()?
            .ended
            .iter()
            .find(|ended| &ended.step == step)?;
        ended.record.as_ref().ok()
    }
}

fn pane<'a>(content: Element<'a, Message>, portion: u16) -> Element<'a, Message> {
    container(content)
        .width(Length::FillPortion(portion))
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests;
