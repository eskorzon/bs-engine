// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Requests and replies as text, so that one engine serves a command line and
//! a browser with nothing between.
//!
//! A request is lines of tab-separated fields. The first names the model, the
//! cutoff day and any options. Each of the rest is one day of the record. The
//! README describes it.
//!
//! A reply is JSON. Its parts are declared below, each once, and
//! `interface.json` is written from the same declarations.

use crate::json::{declare, Json, Object};
use crate::model::{Model, Told};
use crate::record::{Phase, Record, Row, Scan};
use crate::report::{Joint, Morning, Quantity, RECENT, SINCE};
use crate::training::{After, Block};
use crate::values;
use crate::{Error, Result, Units, VERSION};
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
    units: Units,
    /// Estimate every morning from the whole record.
    hindsight: bool,
    /// Also give the mass that each percentage is of.
    of: bool,
    /// Also give this morning's joint estimate, with changes counted from
    /// this many mornings ago.
    state: Option<usize>,
    /// Also forecast the fat that a scan on the cutoff morning would report,
    /// at a controlled visit or otherwise.
    visit: Option<bool>,
}

impl Asked {
    fn parse(version: &str, options: &[&str]) -> Result<Self> {
        let (mut hindsight, mut of, mut state, mut visit) = (false, false, None, None);
        let mut told = Told::default();
        let mut units = None;
        for option in options {
            match option.split_once('=').unwrap_or((option, "")) {
                ("units", name) if units.is_none() => units = Some(name.parse()?),
                ("units", _) => return Err(Error::Invalid("specify units only once")),
                ("hindsight", "") => hindsight = true,
                ("of", "") => of = true,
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
            Model::ORIGINAL if told == Told::default() => Model::Original,
            Model::ORIGINAL => return Err(Error::Invalid("0.1.3 takes no training marks")),
            Model::REVISED => Model::Revised(told),
            _ => return Err(Error::Invalid("unknown model")),
        };
        Ok(Self { model, units: units.unwrap_or_default(), hindsight, of, state, visit })
    }
}

declare! {
    /// Why a reply lacks an estimate.
    enum Withheld {
        /// no scan has reported fat yet
        MissingAnchor = "missing_anchor",
        /// fewer than five weigh-ins in the last 14 mornings, or less than a week from the oldest
        /// of them to the newest, or none in the last three
        InsufficientWeights = "insufficient_weights",
        /// a fat scan from another scanner, where the estimates stop
        ScannerChange = "scanner_change",
        /// a total mass too uncertain to be a body's, or a 95% interval for body fat that leaves
        /// 0 to 100%
        Implausible = "implausible",
    }
}

declare! {
    /// The reply to a request that cannot be answered.
    struct Refusal {
        /// why the request cannot be answered. A reply with `error` holds nothing else
        error: String,
    }
}

declare! {
    /// The reply to a request. A member that does not apply is left out.
    struct Reply {
        /// the model's version, as the request gave it
        model: &'static str,
        /// the cutoff day, as the request gave it
        cutoff: i32,
        /// `kg` (default) or `lb` for every scale and scan mass, mass rate and forecast.
        /// The `recent` and `since` units below are for kg. In lb mode, kg/week becomes
        /// lb/week, and each covariance uses the product of its row and column units.
        units: &'static str,
        /// `Hindsight` for a request with `hindsight`, where every morning is estimated from the
        /// whole record. Without it each morning is estimated from the readings up to it
        mode: Option<&'static str>,
        /// `scanner_change` when a fat scan from another scanner ends the estimates before the
        /// cutoff
        stopped: Option<Withheld>,
        /// body fat in percent on each morning that has an estimate: the day, then the lower end
        /// of the 1σ interval, the median and the upper end (the 15.865th, 50th and 84.135th
        /// percentiles)
        points: Option<Vec<[f64; 4]>>,
        /// for a request with `of`: for each of `points`, the two masses whose sum its percentage is
        /// of, which are the mean of T and the offset O (see `recent`), in the requested mass unit
        of: Option<Vec<[f64; 2]>>,
        /// the cutoff morning's joint estimate, for a request with `state=DAYS`
        state: Option<State>,
        /// why there are no `points` (`missing_anchor`), or why a request with `state=DAYS` gets
        /// no `state`. Such a request gets `state` or `withheld`: never both, never neither
        withheld: Option<Withheld>,
        /// for `visit=true` (controlled) or `visit=false` (ordinary), the distribution for a scan
        /// on the cutoff morning. To forecast a withheld scan, omit its scan fields and keep the
        /// independent scale reading. All supplied scans enter the fit. Absent without an anchor
        /// or after a change of scanner
        visit: Option<Visit>,
    }
}

declare! {
    /// The cutoff morning's joint estimate.
    struct State {
        /// how many completed days `recent` covers: up to 14, and none from before the interval
        /// asked for (the last 14 when the interval is 0)
        days: usize,
        /// this morning's quantities: their `names`, `mean` and covariance `cov`. A quantity's 1σ
        /// is the square root of its entry on the diagonal of `cov`
        recent: OutputJoint,
        /// this morning against the first morning of the interval asked for, in the same form
        since: OutputJoint,
        /// the lean share of a change in mass that food drives (0.1.4: this morning's), then the
        /// half-life in days and the long-run 1σ of G in the requested mass unit per week
        share: [f64; 3],
        /// 0.1.4 only. The three values are C in the requested unit, the multiplier h this morning,
        /// and the half-life of h in cut days (0 for a non-lifter, with h fixed at 1).
        /// The instantaneous share is h × C / (C + max(F, floor)), with a floor of 0.45359237 kg
        /// or 1 lb. The next step uses the average of the opening and closing multipliers.
        curve: Option<[f64; 3]>,
    }
}

declare! {
    /// A forecast of a scan on the cutoff morning.
    struct Visit {
        /// the fat that the scan would report, in the requested mass unit, with the scan's own error: the median
        /// inside its 1σ interval inside its 95% interval (the 2.5th, 15.865th, 50th, 84.135th and
        /// 97.5th percentiles)
        fat: [f64; 5],
    }
}

impl State {
    fn new(morning: Morning, model: Model, units: Units) -> Self {
        let curve = model.told().map(|told| {
            let halves = if told.lifts { values::LEAN_HALF_LIFE } else { 0. };
            [units.mass(values::FORBES), morning.protection, halves]
        });
        Self {
            days: morning.days,
            recent: OutputJoint(morning.recent, units),
            since: OutputJoint(morning.since, units),
            share: [morning.share, values::PACE_HALF_LIFE, units.mass(values::PACE_SD)],
            curve,
        }
    }
}

/// A quantity is written as its name.
impl Json for Quantity {
    fn write(&self, out: &mut String) {
        self.name.write(out);
    }
}

/// Change the unit of a joint estimate only on output. Scaling the mean by
/// D scales the covariance by D cov Dᵀ, including mass/energy cross terms.
struct OutputJoint(Joint, Units);

impl Json for OutputJoint {
    fn write(&self, out: &mut String) {
        let Self(joint, units) = self;
        let mut mean = joint.mean().to_vec();
        let mut cov = joint.covariance();
        if *units == Units::Pounds {
            let factors: Vec<_> = joint
                .names
                .iter()
                .map(|q| match q.unit {
                    "kg" | "kg/week" => units.mass(1.),
                    "kcal/day" => 1.,
                    _ => unreachable!("unknown joint unit"),
                })
                .collect();
            for (i, row) in cov.iter_mut().enumerate() {
                mean[i] *= factors[i];
                for (j, value) in row.iter_mut().enumerate() {
                    *value *= factors[i] * factors[j];
                }
            }
        }
        Object::open(out)
            .member("names", &joint.names)
            .member("mean", &mean)
            .member("cov", &cov)
            .close();
    }
}

/// Answer one request. A request that cannot be answered gets
/// `{"error":"…"}`. The request `interface` gets [`interface()`].
pub fn run(input: &str) -> String {
    if input.trim_end() == "interface" {
        return interface();
    }
    match reply(input, false) {
        Ok(reply) => reply.json(),
        Err(error) => refuse(error),
    }
}

/// The body fat estimates alone, which are a reply's `points`, or why there
/// are none.
pub fn estimates(request: &str) -> std::result::Result<Vec<[f64; 4]>, String> {
    let reply = reply(request, true).map_err(|error| error.to_string())?;
    match reply.points {
        Some(points) if !points.is_empty() => Ok(points),
        Some(_) => Err(reply.withheld.unwrap_or(Withheld::InsufficientWeights)),
        None => Err(Withheld::MissingAnchor),
    }
    .map_err(|why| {
        let is = Withheld::MEMBERS.iter().find(|(name, _)| name.json() == why.json());
        format!("no estimates: {}", is.map_or("", |(_, is)| is.trim()))
    })
}

/// The reply to a request that cannot be answered.
pub(crate) fn refuse(error: Error) -> String {
    Refusal { error: error.to_string() }.json()
}

fn reply(input: &str, explain_empty: bool) -> Result<Reply> {
    let mut lines = input.lines();
    let head: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
    let [version, cutoff, options @ ..] = head.as_slice() else {
        return Err(Error::Invalid("a request starts with a model and a cutoff day"));
    };
    let Asked { model, units, hindsight, of, state: interval, visit } =
        Asked::parse(version, options)?;
    let cutoff: i32 = number(cutoff)?;
    let rows =
        lines.filter(|s| !s.is_empty()).map(|s| row(s, cutoff)).collect::<Result<Vec<_>>>()?;
    let mut record = Record::screen_in(&rows, cutoff, units)?;
    let mut reply = Reply {
        model: model.version(),
        units: units.symbol(),
        cutoff,
        mode: hindsight.then_some("Hindsight"),
        stopped: None,
        points: None,
        of: None,
        state: None,
        withheld: None,
        visit: None,
    };
    if record.reference.is_none() {
        reply.withheld = Some(Withheld::MissingAnchor);
        return Ok(reply);
    }
    if record.days.len() > LONGEST {
        return Err(Error::Invalid("a request spans at most ten years"));
    }
    // The estimates stop where another scanner's fat begins.
    if record.keep_reference_scanner() {
        reply.stopped = Some(Withheld::ScannerChange);
    }
    let series = model.series(&record, hindsight)?;
    // The chart needs a reason even without a state request. The JSON
    // response keeps its existing contract for requests without state.
    if series.points.last().is_some_and(|p| p[0] == cutoff as f64) {
        if let Some(days) = interval {
            reply.state =
                Some(State::new(model.morning(&record, days, series.offset)?, model, units));
        }
    } else if interval.is_some() || (explain_empty && series.points.is_empty()) {
        reply.withheld = Some(if record.end() < cutoff {
            Withheld::ScannerChange
        } else if !record.eligible(record.days.len() - 1) {
            Withheld::InsufficientWeights
        } else {
            Withheld::Implausible
        });
    }
    let forecast = visit.and_then(|controlled| series.fit.scan_fat(controlled));
    reply.visit = forecast
        .filter(|_| record.end() == cutoff)
        .map(|fat| Visit { fat: fat.quantiles().map(|kg| units.mass(kg)) });
    reply.points = Some(series.points);
    reply.of = of.then(|| series.of.iter().map(|m| m.map(|kg| units.mass(kg))).collect());
    Ok(reply)
}

/// What `interface.json` says of itself.
const ABOUT: &str = "The interface of this version of the engine: every member of a reply and \
    every name it can hold, with what each means. The engine writes this file from the \
    declarations in src/wire.rs and src/report.rs. The request `interface` gets it, and a test \
    holds the copy in the repository to it. `version` follows Semantic Versioning (README, \
    Versions). Uncertainty is stated at 1σ: a 1σ interval is the central 68% of a distribution, \
    from its 15.865th percentile to its 84.135th. The README describes a request.";

/// `interface.json`: the engine's version, and what a reply holds.
pub fn interface() -> String {
    type Entries = Vec<(&'static str, String)>;
    let texts = |members: &[(&'static str, &'static str)]| -> Entries {
        members.iter().map(|&(name, is)| (name, is.trim().json())).collect()
    };
    let quantities = |all: &'static [Quantity]| -> Entries {
        let entry =
            |q: &Quantity| format!(r#"{{ "unit": {}, "is": {} }}"#, q.unit.json(), q.is.json());
        all.iter().map(|q| (q.name, entry(q))).collect()
    };
    let models = [(Model::ORIGINAL, "the original model"), (Model::REVISED, "the revised model")];
    let sections = [
        ("models", texts(&models)),
        ("reply", texts(&[Refusal::MEMBERS, Reply::MEMBERS].concat())),
        ("withheld", texts(Withheld::MEMBERS)),
        ("state", texts(State::MEMBERS)),
        ("recent", quantities(&RECENT)),
        ("since", quantities(&SINCE)),
        ("visit", texts(Visit::MEMBERS)),
    ];
    let mut out = format!("{{\n  \"about\": {},\n  \"version\": {}", ABOUT.json(), VERSION.json());
    for (section, entries) in sections {
        let lines: Vec<_> =
            entries.iter().map(|(name, entry)| format!("    {}: {entry}", name.json())).collect();
        write!(out, ",\n  {}: {{\n{}\n  }}", section.json(), lines.join(",\n")).unwrap();
    }
    out + "\n}"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `interface.json` is what this engine writes. To write it again:
    /// `echo interface | cargo run --release > interface.json`.
    #[test]
    fn the_interface_file_is_this_engines() {
        assert_eq!(run("interface\n") + "\n", include_str!("../interface.json"));
    }

    fn week(model: &str, options: &str, initial: &str, last: &str) -> String {
        let mut text = format!("{model}\t7{options}");
        for d in 0..8 {
            let fat = match d {
                0 => initial,
                7 => last,
                _ => "-",
            };
            write!(text, "\n{d}\t82\t-\t-\t{fat}\t-\t-\t-\t1\tdxa").unwrap();
        }
        text
    }

    #[test]
    fn inconsistent_scans_still_give_finite_joint_moments() {
        for model in [Model::ORIGINAL, Model::REVISED] {
            let text = week(model, "\tstate=7", "15", "32");
            let result = run(&text);
            assert!(result.contains("\"state\":"));
            assert!(!result.contains("NaN") && !result.contains("inf"));
        }
    }

    #[test]
    fn the_chart_reports_the_reason_for_an_empty_series() {
        let text = week(Model::REVISED, "", "0.46", "-");
        assert!(estimates(&text).unwrap_err().contains("95% interval"));
        let other = week(Model::ORIGINAL, "", "15", "16")
            .replace("16\t-\t-\t-\t1\tdxa", "16\t-\t-\t-\t1\tanother");
        assert!(estimates(&other).unwrap_err().contains("another scanner"));
    }

    #[test]
    fn a_visit_uses_the_observations_the_caller_supplies() {
        for model in [Model::ORIGINAL, Model::REVISED] {
            let forecast = |options, last| {
                reply(&week(model, options, "15", last), false).unwrap().visit.unwrap().fat
            };
            let blind = forecast("\tvisit=true", "-");
            let ordinary = forecast("\tvisit=false", "-");
            assert!(ordinary[4] - ordinary[0] > blind[4] - blind[0]);
            assert!(forecast("\tvisit=true", "16")[2] > blind[2]);
        }
    }

    #[test]
    fn a_request_says_what_is_wrong_with_it() {
        let error = |request: &str| run(request).split('"').nth(3).unwrap().to_owned();
        assert_eq!(error(""), "a request starts with a model and a cutoff day");
        assert_eq!(error("0.2\t5"), "unknown model");
        assert_eq!(error("0.1.4\tfive"), "invalid number");
        assert_eq!(error("0.1.4\t5\tstate=3\thindsight"), "hindsight has no state");
        assert_eq!(error("0.1.3\t5\tlifts"), "0.1.3 takes no training marks");
        assert_eq!(error("0.1.4\t5\tblock=1,9,strong,eased"), "invalid training block");
        assert_eq!(error("0.1.4\t5\n1\t180"), "a day has 10 fields");
        assert_eq!(error("0.1.4\t5\n1\t180\t-\tdiet\t-\t-\t-\t-\t0\t-"), "invalid phase");
        let scan = "0\t180\t-\t-\t30\t-\t-\t-\t0\t-";
        assert_eq!(
            error(&format!("0.1.4\t5\tblock=3,2,trained,eased\n{scan}")),
            "a block ends after it starts"
        );
        assert_eq!(
            run("0.1.3\t5"),
            r#"{"model":"0.1.3","cutoff":5,"units":"kg","withheld":"missing_anchor"}"#
        );
    }
}
