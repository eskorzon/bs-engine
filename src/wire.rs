// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Requests and replies as text, so that one engine serves a command line and
//! a browser with nothing between. The README describes both.
//!
//! A request is lines of tab-separated fields. The first names the model, the
//! cutoff day and any options. Each of the rest is one day of the record.

use crate::model::{Model, Told};
use crate::record::{Phase, Record, Row, Scan};
use crate::report::{Joint, Morning};
use crate::training::{After, Block};
use crate::values;
use crate::{Error, Result};
use std::fmt::Write;

fn number<T: std::str::FromStr>(s: &str) -> Result<T> {
    s.parse().map_err(|_| Error::Invalid("invalid number"))
}

/// A reading, or `-` for none. A value that is not finite is left for
/// screening to set aside, so that the rest of its row is still used.
fn reading(s: &str) -> Result<Option<f64>> {
    (s != "-").then(|| number(s)).transpose()
}

fn phase(s: &str) -> Result<Option<Phase>> {
    Ok(match s {
        "-" => None,
        "unknown" => Some(Phase::Unknown),
        "cut" => Some(Phase::Cut),
        "maintenance" => Some(Phase::Maintenance),
        "bulk" => Some(Phase::Bulk),
        _ => return Err(Error::Invalid("invalid phase")),
    })
}

/// One day: day, weight, food total, phase mark, then a scan's fat, bone,
/// lean and total, whether the visit was controlled (0 or 1), and the
/// scanner's label.
fn row(line: &str, cutoff: i32) -> Result<Row> {
    let fields: Vec<_> = line.split('\t').collect();
    let &[day, weight, food, mark, fat, bone, lean, total, controlled, scanner] = fields.as_slice()
    else {
        return Err(Error::Invalid("a day has 10 fields"));
    };
    let phase = phase(mark)?;
    let controlled = match controlled {
        "0" => false,
        "1" => true,
        _ => return Err(Error::Invalid("invalid controlled flag")),
    };
    let scan = if [fat, bone, lean, total] == ["-"; 4] {
        None
    } else {
        Some(Scan {
            fat: reading(fat)?,
            bone: reading(bone)?,
            lean: reading(lean)?,
            total: reading(total)?,
            controlled,
            scanner: 0,
        })
    };
    let day = number(day)?;
    Ok(Row {
        day,
        weight: reading(weight)?,
        food: if day == cutoff { None } else { reading(food)? },
        phase,
        scan,
        scanner: if scanner == "-" { String::new() } else { scanner.into() },
    })
}

/// `first,end,trained|beginner,eased|stopped`, with `-` for the end of a
/// block that is still running.
fn block(text: &str) -> Result<Block> {
    let invalid = Error::Invalid("invalid training block");
    let &[first, end, size, after] = text.split(',').collect::<Vec<_>>().as_slice() else {
        return Err(invalid);
    };
    Ok(Block {
        first: number(first)?,
        end: if end == "-" { None } else { Some(number(end)?) },
        beginner: match size {
            "trained" => false,
            "beginner" => true,
            _ => return Err(invalid),
        },
        after: match after {
            "eased" => After::Eased,
            "stopped" => After::Stopped,
            _ => return Err(invalid),
        },
    })
}

/// The models are run on at most ten years of mornings.
const LONGEST: usize = 3653;

/// What a request asks for.
struct Asked {
    model: Model,
    /// Estimate every morning from the whole record.
    hindsight: bool,
    /// Also give this morning's joint estimate, with changes counted from
    /// this many mornings ago.
    state: Option<usize>,
    /// Also forecast the fat that a scan on the cutoff morning would report,
    /// at a controlled visit or otherwise.
    visit: Option<bool>,
}

impl Asked {
    fn parse(version: &str, options: &[&str]) -> Result<Self> {
        let (mut hindsight, mut state, mut visit) = (false, None, None);
        let mut told = Told::default();
        for option in options {
            match option.split_once('=').unwrap_or((option, "")) {
                ("hindsight", "") => hindsight = true,
                ("state", days) => state = Some(number(days)?),
                ("visit", controlled) => {
                    let flag = controlled.parse().map_err(|_| Error::Invalid("invalid visit"))?;
                    visit = Some(flag);
                }
                ("lifts", "") => told.lifts = true,
                ("cut_begins", "") => told.cut_begins = true,
                ("block", marked) if told.block.is_none() => told.block = Some(block(marked)?),
                ("block", _) => return Err(Error::Invalid("a record takes one training block")),
                _ => return Err(Error::Invalid("unknown option")),
            }
        }
        if hindsight && state.is_some() {
            return Err(Error::Invalid("hindsight has no state"));
        }
        let model = match version {
            "0.1.3_c" if told == Told::default() => Model::Original,
            "0.1.3_c" => return Err(Error::Invalid("0.1.3_c takes no training marks")),
            "0.1.4" => Model::Revised(told),
            _ => return Err(Error::Invalid("unknown model")),
        };
        Ok(Self { model, hindsight, state, visit })
    }
}

/// Why the cutoff morning has no estimate, by its name in `interface.json`.
#[derive(Clone, Copy)]
pub(crate) enum Withheld {
    MissingAnchor,
    InsufficientWeights,
    ScannerChange,
    Implausible,
}

impl Withheld {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 4] =
        [Self::MissingAnchor, Self::InsufficientWeights, Self::ScannerChange, Self::Implausible];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::MissingAnchor => "missing_anchor",
            Self::InsufficientWeights => "insufficient_weights",
            Self::ScannerChange => "scanner_change",
            Self::Implausible => "implausible",
        }
    }
}

fn joint(out: &mut String, q: &Joint) {
    let (names, mean, cov) = (q.names, q.mean(), q.covariance());
    write!(out, r#"{{"names":{names:?},"mean":{mean:?},"cov":{cov:?}}}"#).unwrap();
}

fn state(out: &mut String, m: &Morning, model: Model) {
    write!(out, r#","state":{{"days":{},"recent":"#, m.days).unwrap();
    joint(out, &m.recent);
    out.push_str(r#","since":"#);
    joint(out, &m.since);
    let share = [m.share, values::PACE_HALF_LIFE, values::PACE_SD];
    write!(out, r#","share":{share:?}"#).unwrap();
    if let Some(told) = model.told() {
        let halves = if told.lifts { values::LEAN_HALF_LIFE } else { 0. };
        write!(out, r#","curve":{:?}"#, [values::FORBES, m.protection, halves]).unwrap();
    }
    out.push('}');
}

/// Answer one request. A request that cannot be answered gets
/// `{"error": "…"}`.
pub fn run(input: &str) -> String {
    reply(input).unwrap_or_else(|e| format!(r#"{{"error":"{e}"}}"#))
}

fn reply(input: &str) -> Result<String> {
    let mut lines = input.lines();
    let head: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
    let [version, cutoff, options @ ..] = head.as_slice() else {
        return Err(Error::Invalid("a request starts with a model and a cutoff day"));
    };
    let Asked { model, hindsight, state: interval, visit } = Asked::parse(version, options)?;
    let cutoff: i32 = number(cutoff)?;
    let rows =
        lines.filter(|s| !s.is_empty()).map(|s| row(s, cutoff)).collect::<Result<Vec<_>>>()?;
    let mut record = Record::screen(&rows, cutoff)?;
    let mut out = format!(r#"{{"model":"{}","cutoff":{cutoff}"#, model.version());
    if hindsight {
        out.push_str(r#","mode":"Hindsight""#);
    }
    let withheld = |out: &mut String, why: Withheld| {
        write!(out, r#","withheld":"{}""#, why.name()).unwrap();
    };
    if record.reference.is_none() {
        withheld(&mut out, Withheld::MissingAnchor);
    } else if record.days.len() > LONGEST {
        return Err(Error::Invalid("a request spans at most ten years"));
    } else {
        // The estimates stop where another scanner's fat begins.
        if record.keep_reference_scanner() {
            out.push_str(r#","stopped":"scanner_change""#);
        }
        let series = model.series(&record, hindsight)?;
        write!(out, r#","points":{:?}"#, series.points).unwrap();
        // Asked for the cutoff morning: its state, or why there is none.
        if let Some(interval) = interval {
            if series.points.last().is_some_and(|p| p[0] == cutoff as f64) {
                state(&mut out, &model.morning(&record, interval, series.offset)?, model);
            } else if record.end() < cutoff {
                withheld(&mut out, Withheld::ScannerChange);
            } else if !record.eligible(record.days.len() - 1) {
                withheld(&mut out, Withheld::InsufficientWeights);
            } else {
                withheld(&mut out, Withheld::Implausible);
            }
        }
        let forecast = visit.and_then(|controlled| series.fit.scan_fat(controlled));
        if let Some(fat) = forecast.filter(|_| record.end() == cutoff) {
            write!(out, r#","visit":{{"fat":{:?}}}"#, fat.quantiles()).unwrap();
        }
    }
    out.push('}');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{RECENT, SINCE};

    /// A reply has exactly the quantities that `interface.json` defines.
    #[test]
    fn replies_match_the_interface() {
        let text = include_str!("../interface.json");
        let section = |name: &str| -> Vec<&str> {
            let body = text.split_once(&format!("\n  \"{name}\": {{")).unwrap().1;
            let body = body.split_once("\n  }").unwrap().0;
            body.lines()
                .filter_map(|l| l.trim().strip_prefix('"')?.split_once('"'))
                .map(|p| p.0)
                .collect()
        };
        let same = |has: &[&str], mut defined: Vec<&str>| {
            let mut has = has.to_vec();
            has.sort_unstable();
            defined.sort_unstable();
            assert_eq!(has, defined);
        };
        same(&RECENT, section("recent"));
        same(&SINCE, section("since"));
        same(&Withheld::ALL.map(Withheld::name), section("withheld"));
        same(&["days", "recent", "since", "share", "curve"], section("state"));
    }

    #[test]
    fn a_request_says_what_is_wrong_with_it() {
        let error = |request: &str| run(request).split('"').nth(3).unwrap().to_owned();
        assert_eq!(error(""), "a request starts with a model and a cutoff day");
        assert_eq!(error("0.2\t5"), "unknown model");
        assert_eq!(error("0.1.4\tfive"), "invalid number");
        assert_eq!(error("0.1.4\t5\tstate=3\thindsight"), "hindsight has no state");
        assert_eq!(error("0.1.3_c\t5\tlifts"), "0.1.3_c takes no training marks");
        assert_eq!(error("0.1.4\t5\tblock=1,9,strong,eased"), "invalid training block");
        assert_eq!(error("0.1.4\t5\n1\t180"), "a day has 10 fields");
        assert_eq!(error("0.1.4\t5\n1\t180\t-\tdiet\t-\t-\t-\t-\t0\t-"), "invalid phase");
        let scan = "0\t180\t-\t-\t30\t-\t-\t-\t0\t-";
        assert_eq!(
            error(&format!("0.1.4\t5\tblock=3,2,trained,eased\n{scan}")),
            "a block ends after it starts"
        );
        assert_eq!(
            run("0.1.3_c\t5"),
            r#"{"model":"0.1.3_c","cutoff":5,"withheld":"missing_anchor"}"#
        );
    }
}
