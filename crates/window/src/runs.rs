//! What the window of runs shows, before anything is drawn: the runs a state folder keeps,
//! a run's steps and a step's log, read through provable's reader (`provable_steps::runs`)
//! and through nothing else. No layout of a file is known here.
//!
//! The third rule is kept in the types. A thing read is held, is not there, or could not be
//! read ([`Not`]), and which of those is carried to whoever draws it: none of them is ever
//! turned into an empty list or a zero.

use provable_records::Error;
use provable_steps::output::{Observed, Said, Usage};
use provable_steps::runs::{Removed, Run, Standing};
use provable_steps::{State, StepRecord};
use std::io::{ErrorKind, Read as _, Seek, SeekFrom};
use std::path::Path;

/// Why something that is there could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Not {
    /// A record of a form this nixmon does not know, which says which it is: one a later
    /// provable wrote, or a record of another kind. `said` is the reader's own account of it.
    Unknown { schema: String, said: String },
    /// A record that is not what it claims to be. One being written is never seen, so this
    /// one is damaged.
    Damaged { why: String },
    /// The machine would not give it: the person who opened nixmon may not read it, or the
    /// disk failed.
    Refused { why: String },
}

impl Not {
    fn of(error: Error) -> Not {
        let said = error.to_string();
        match error {
            Error::Schema {
                found: Some(schema), ..
            } => Not::Unknown { schema, said },
            Error::Io { .. } => Not::Refused {
                why: error.to_string(),
            },
            // A record that does not name its form, or bytes that are no record.
            other => Not::Damaged {
                why: other.to_string(),
            },
        }
    }

    /// For a person, in a few words.
    pub fn said(&self) -> String {
        match self {
            // The reader says whether a later provable wrote it, and what to read it with.
            Not::Unknown { said, .. } => format!("a record nixmon cannot read: {said}"),
            Not::Damaged { why } => format!("damaged: {why}"),
            Not::Refused { why } => format!("not readable: {why}"),
        }
    }
}

/// What was read: it, none where there is none, or why not.
pub type Read<T> = Result<Option<T>, Not>;

fn read<T>(read: Result<Option<T>, Error>) -> Read<T> {
    read.map_err(Not::of)
}

/// The runs of the state folder `state`, the newest first, by name: nothing of them is
/// opened, so a window takes the part it shows and reads only that.
pub fn newest(state: &Path) -> Result<Vec<Run>, Not> {
    provable_steps::runs::newest(state).map_err(Not::of)
}

/// What a run said as it began.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Began {
    /// The provable command that made it.
    pub command: String,
    pub started: String,
    /// The checks it meant to run; none when it had not come to say.
    pub checks: Option<Vec<String>>,
    /// What it is a run of, in a few words, when it said.
    pub of: Option<String>,
}

/// How a run stands, as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands {
    GoingOn,
    /// Worked out, not recorded: every check it meant to run has a step's record.
    Ended,
    /// It ended with no report, and said why.
    Stopped {
        at: String,
        why: String,
    },
    /// Its process is gone, it did not say why, and a check it meant to run has no record.
    WithoutSaying,
}

/// One run, as a row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunShown {
    pub id: String,
    /// None: the run said nothing of itself.
    pub began: Read<Began>,
    /// None: the run said nothing of itself.
    pub stands: Read<Stands>,
    /// That what its commands printed was let go, when it was.
    pub removed: Read<Removed>,
}

/// The row of `run`.
pub fn shown(run: &Run) -> RunShown {
    let began = match read(run.record()) {
        Ok(Some(record)) => Ok(Some(Began {
            command: record.command,
            started: record.started,
            checks: Some(record.checks),
            of: record.subject.map(|subject| subject.said()),
        })),
        // It has not come to say what it runs, or never did.
        Ok(None) => read(run.beginning()).map(|beginning| {
            beginning.map(|beginning| Began {
                command: beginning.command,
                started: beginning.started,
                checks: None,
                of: None,
            })
        }),
        Err(not) => Err(not),
    };
    let stands = read(run.standing()).map(|standing| {
        standing.map(|standing| match standing {
            Standing::GoingOn => Stands::GoingOn,
            Standing::Ended => Stands::Ended,
            Standing::Stopped(stopped) => Stands::Stopped {
                at: stopped.at,
                why: stopped.why,
            },
            Standing::CutShort => Stands::WithoutSaying,
        })
    });
    RunShown {
        id: run.id.clone(),
        began,
        stands,
        removed: read(run.removed()),
    }
}

/// What a step's record says that the window shows.
#[derive(Debug, Clone, PartialEq)]
pub struct StepLine {
    /// What its command's processes used of the machine, as provable itself counted it:
    /// seen, not seen and why, or nothing said. An error: the value is not of the shape its
    /// record's form gives it.
    pub usage: Result<Said<Usage>, String>,
    /// What the machine's observer saw of it, the same.
    pub seen: Result<Said<Observed>, String>,
    pub state: State,
    pub attempt: u32,
    /// Why it is not a success, in a line.
    pub why: Option<String>,
    /// The pass a reused step stands on.
    pub reused_from: Option<String>,
    pub started: Option<String>,
    pub ended: Option<String>,
    /// From its start to its end, when it said both.
    pub took_ms: Option<u64>,
    /// How long its command took; none when it did not run.
    pub command_seconds: Option<f64>,
}

impl StepLine {
    fn of(record: StepRecord) -> StepLine {
        let took_ms = match (&record.started, &record.ended) {
            (Some(started), Some(ended)) => ms(started)
                .zip(ms(ended))
                .and_then(|(started, ended)| u64::try_from(ended - started).ok()),
            _ => None,
        };
        StepLine {
            usage: record.usage().map_err(|unreadable| unreadable.to_string()),
            seen: record.seen().map_err(|unreadable| unreadable.to_string()),
            state: record.state,
            attempt: record.attempt,
            command_seconds: record.command_seconds(),
            why: record.cause.map(|cause| cause.summary),
            reused_from: record.reused_from,
            started: record.started,
            ended: record.ended,
            took_ms,
        }
    }
}

/// One step that ended.
#[derive(Debug, Clone, PartialEq)]
pub struct StepShown {
    pub position: u32,
    pub step: String,
    /// Never none: a step is listed by its record.
    pub record: Result<StepLine, Not>,
}

/// The steps of a run.
#[derive(Debug, Clone, PartialEq)]
pub struct StepsShown {
    /// Those that ended, in their order.
    pub ended: Vec<StepShown>,
    /// Those that began and have no record: going on in a run that goes on, and cut off in
    /// one that does not. An error: which have begun could not be listed.
    pub begun: Result<Vec<String>, Not>,
}

/// The steps of `run`; an error when those that ended could not be listed.
pub fn steps(run: &Run) -> Result<StepsShown, Not> {
    let ended: Vec<StepShown> = run
        .steps()
        .map_err(Not::of)?
        .into_iter()
        .map(|step| StepShown {
            position: step.position,
            record: step.read().map(StepLine::of).map_err(Not::of),
            step: step.step,
        })
        .collect();
    let begun = run.begun().map_err(Not::of).map(|begun| {
        begun
            .into_iter()
            .filter(|step| ended.iter().all(|ended| &ended.step != step))
            .collect()
    });
    Ok(StepsShown { ended, begun })
}

/// A part of what a step's command printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Log {
    /// The bytes from where it was asked, and where to ask from next. No bytes: nothing was
    /// added since. A part may end in the middle of a character.
    Part {
        bytes: Vec<u8>,
        next: u64,
    },
    /// There is none: the step printed nothing yet, or was never run.
    None,
    /// It was let go, and the run says so.
    NotKept(Removed),
    Not(Not),
}

/// What the step `step` of `run` printed from the byte `from`, `most` bytes of it at most.
/// A log only grows while its step runs, so whoever follows one asks again from `next`.
pub fn log(run: &Run, step: &str, from: u64, most: usize) -> Log {
    let path = run.log(step);
    let refused = |error: std::io::Error| {
        Log::Not(Not::Refused {
            why: format!("{}: {error}", path.display()),
        })
    };
    let mut file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return match read(run.removed()) {
                Ok(Some(removed)) if removed.parts.iter().any(|part| part == "logs") => Log::NotKept(removed),
                Ok(_) => Log::None,
                Err(not) => Log::Not(not),
            };
        }
        Err(error) => return refused(error),
    };
    if let Err(error) = file.seek(SeekFrom::Start(from)) {
        return refused(error);
    }
    let mut bytes = vec![];
    match file.take(most as u64).read_to_end(&mut bytes) {
        Ok(read) => Log::Part {
            bytes,
            next: from + read as u64,
        },
        Err(error) => refused(error),
    }
}

/// Milliseconds since 1970 of a timestamp as provable's records write one,
/// `2026-11-23T10:15:00.123Z`; none for anything else.
pub fn ms(timestamp: &str) -> Option<i64> {
    let bytes = timestamp.as_bytes();
    let marks = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'.'),
        (23, b'Z'),
    ];
    if bytes.len() != 24 || marks.iter().any(|(at, mark)| bytes[*at] != *mark) {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = &timestamp[from..to];
        digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second, milli) = (number(11, 13)?, number(14, 16)?, number(17, 19)?, number(20, 23)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // Days since 1970-01-01 from a civil date (Howard Hinnant's days_from_civil).
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + milli)
}

#[cfg(test)]
pub(crate) mod tests;
