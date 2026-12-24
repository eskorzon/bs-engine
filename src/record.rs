// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The daily record: what a model is given (report, Section 2), and the
//! screening that decides which readings it uses.
//!
//! A day runs from one morning to the next. The morning's weigh-in and scan
//! come first. A phase marked on a day applies to the food of that day.

use crate::values;
use crate::{Error, Result, Units};

/// A prescribed or intended diet phase. A mark states an intention. It
/// carries no numbers and is not a measurement of intake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Unknown,
    Cut,
    Maintenance,
    Bulk,
}

impl Phase {
    /// The usual energy balance on entering this phase: centre and SD in
    /// kcal/day (report, Table "Usual energy balance on entering a marked
    /// phase").
    pub(crate) fn entry_balance(self) -> (f64, f64) {
        match self {
            Self::Cut => values::ENTER_CUT,
            Self::Bulk => values::ENTER_BULK,
            Self::Maintenance | Self::Unknown => values::ENTER_MAINTENANCE,
        }
    }
}

/// A body composition scan, in kg after screening. The models read its fat. Its total mass
/// enters only through the offset between the scanner and the scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scan {
    pub fat: Option<f64>,
    pub bone: Option<f64>,
    pub lean: Option<f64>,
    pub total: Option<f64>,
    /// The visit was under controlled conditions: rested, fasted and
    /// normally hydrated.
    pub controlled: bool,
    /// Which scanner, as an index into [`Record::scanners`]. Set by screening.
    pub scanner: usize,
}

// Broad check for likely entry errors in adult weigh-ins, applied after
// unit conversion. A value outside the range is omitted, never clipped.
// One rounding allowance keeps the endpoints inclusive after a unit round trip.
const SCALE_RANGE_KG: std::ops::RangeInclusive<f64> =
    (20.0 - ROUND_OFF_KG)..=(250.0 + ROUND_OFF_KG);

// Scan checks are separate. Only a reconstructed scan total is rounded.
// The small tolerance resolves ties when adding parts.
const SCAN_STEP_KG: f64 = 0.000_453_592_37;
const SCAN_TOLERANCE_KG: f64 = 0.226_796_185;
const ROUND_OFF_KG: f64 = 4.535_923_7e-13;
const RATIO_EPSILON: f64 = 1e-12;

fn rounded(kg: f64) -> f64 {
    ((kg + ROUND_OFF_KG) / SCAN_STEP_KG).round() * SCAN_STEP_KG
}

impl Scan {
    /// For a scan in kg, the reported total, or the sum of the three parts when it is blank.
    pub fn mass(self) -> Option<f64> {
        self.total.or_else(|| Some(rounded(self.fat? + self.lean? + self.bone?)))
    }

    /// Every reported part is in range, and the blanks can be filled so that
    /// the parts add up to the total within 0.227 kg. A body has no more
    /// fat than lean, or no more than a tenth as much bone as lean.
    fn valid(self) -> bool {
        // Reported mass, inclusive lower and upper limits in kg.
        let fields = [
            (self.fat, 0.453_592_37, 181.436_948),
            (self.bone, 0.453_592_37, 6.803_885_55),
            (self.lean, 18.143_694_8, 181.436_948),
            (self.mass(), 22.679_618_5, 362.873_896),
        ];
        if fields.iter().all(|(x, _, _)| x.is_none())
            || fields.iter().any(|&(x, a, b)| x.is_some_and(|y| !(a..=b).contains(&y)))
        {
            return false;
        }
        let [(f, ff), (b, bb), (l, ll), (t, tt)] =
            fields.map(|(x, a, b)| x.map_or((a, b), |v| (v, v)));
        let tolerance = SCAN_TOLERANCE_KG + ROUND_OFF_KG;
        let fits = |lo, hi| rounded(lo) - tt <= tolerance && t - rounded(hi) <= tolerance;
        (f <= ll && fits(f + l.max(f) + b, ff.min(ll) + ll + bb))
            || (10. * b <= ll && fits(f + l.max(10. * b) + b, ff + ll + bb.min(ll / 10.)))
    }
}

/// One line of input: a calendar day, in days since 1970-01-01, and what was
/// recorded for it. Mass in kg by default, food in kcal. [`Record::screen_in`]
/// accepts pounds as well.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub day: i32,
    pub weight: Option<f64>,
    /// The day's food total. 1 marks a fast. 0 is unknown.
    pub food: Option<f64>,
    /// A phase that starts on this day. It lasts until the next mark.
    pub phase: Option<Phase>,
    pub scan: Option<Scan>,
    /// The scanner's label.
    pub scanner: String,
}

/// One morning of a screened record, and the phase of the day that follows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Day {
    pub weight: Option<f64>,
    /// The food total of the day that starts this morning. 1 marks a fast.
    pub food: Option<f64>,
    pub phase: Phase,
    pub scan: Option<Scan>,
}

impl Day {
    /// The day was a recorded fast.
    pub fn fasted(&self) -> bool {
        self.food == Some(1.)
    }

    /// The day's recorded food total in kcal, when it is one.
    pub fn food_total(&self) -> Option<f64> {
        self.food.filter(|&kcal| kcal > 1.)
    }
}

/// A reading that screening set aside, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exclusion {
    pub day: i32,
    pub channel: &'static str,
    pub reason: &'static str,
}

impl Exclusion {
    fn new(day: i32, channel: &'static str, reason: &'static str) -> Self {
        Self { day, channel, reason }
    }
}

/// A screened record: one entry for every morning from the first reading
/// through the cutoff. Masses in a screened record are always kg.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    /// The calendar day of the first morning.
    pub start: i32,
    pub days: Vec<Day>,
    /// Scanner labels, in order of first appearance.
    pub scanners: Vec<String>,
    /// The scanner of the first scan that reports fat. Fat is estimated on
    /// that scanner's scale.
    pub reference: Option<usize>,
    pub excluded: Vec<Exclusion>,
    /// Two rows for one day disagree about its phase, and no later mark
    /// settles it.
    pub ambiguous_phase: bool,
}

/// Calendar days from 0001-01-01 through 9999-12-31.
const DATES: std::ops::RangeInclusive<i32> = -719162..=2932896;
/// A record spans at most a century, which bounds the memory that its
/// calendar of mornings takes.
const LONGEST: usize = 36_525;

impl Record {
    /// Screen rows through the morning of `cutoff`. Each reading is accepted
    /// or set aside on the day it arrives, from what was known by then: a
    /// later reading never changes an earlier decision.
    pub fn screen(rows: &[Row], cutoff: i32) -> Result<Self> {
        Self::screen_in(rows, cutoff, Units::Kilograms)
    }

    /// As [`Record::screen`], with one mass unit for all scale and scan readings.
    pub fn screen_in(rows: &[Row], cutoff: i32, units: Units) -> Result<Self> {
        if !DATES.contains(&cutoff) {
            return Err(Error::Invalid("invalid cutoff date"));
        }
        let mut record = Self::default();
        let mut ordered = Vec::new();
        for row in rows {
            if !DATES.contains(&row.day) {
                record.excluded.push(Exclusion::new(row.day, "date", "range"));
            } else if row.day <= cutoff {
                ordered.push(row);
            }
        }
        ordered.sort_unstable_by_key(|r| r.day);
        let mut rows = Vec::with_capacity(ordered.len());
        let mut pending = ordered.as_slice();
        while let Some(first) = pending.first() {
            let n = pending.partition_point(|r| r.day == first.day);
            let mut row = merge(&pending[..n], &mut record.excluded);
            row.weight = row.weight.map(|w| units.to_kg(w));
            if let Some(s) = &mut row.scan {
                for field in [&mut s.fat, &mut s.bone, &mut s.lean, &mut s.total] {
                    *field = field.map(|m| units.to_kg(m));
                }
            }
            rows.push(row);
            pending = &pending[n..];
        }
        let last_mark = rows.iter().rev().find(|r| r.phase.is_some()).map(|r| r.day);
        record.ambiguous_phase = record
            .excluded
            .iter()
            .any(|e| e.channel == "phase" && last_mark.map_or(true, |last| e.day >= last));
        screen_readings(&mut rows, cutoff, &mut record.excluded);
        let Some(first) = rows.iter().find(|r| {
            r.weight.is_some() || r.food.is_some() || r.scan.is_some_and(|s| s.fat.is_some())
        }) else {
            record.start = cutoff;
            return Ok(record);
        };
        record.start = first.day;
        let length = (cutoff - record.start + 1) as usize;
        if length > LONGEST {
            return Err(Error::Invalid("a record spans at most a century"));
        }
        record.days.reserve_exact(length);
        // A mark made before the first reading still sets the opening phase.
        let mut phase = Phase::Unknown;
        for row in rows {
            if row.day >= record.start {
                let unmeasured = Day { phase, ..Day::default() };
                record.days.resize((row.day - record.start) as usize, unmeasured);
            }
            phase = row.phase.unwrap_or(phase);
            if row.day < record.start {
                continue;
            }
            let mut scan = row.scan;
            if let Some(s) = &mut scan {
                let known = record.scanners.iter().position(|label| *label == row.scanner);
                s.scanner = known.unwrap_or_else(|| {
                    record.scanners.push(row.scanner);
                    record.scanners.len() - 1
                });
                if s.fat.is_some() {
                    record.reference.get_or_insert(s.scanner);
                }
            }
            record.days.push(Day { weight: row.weight, food: row.food, phase, scan });
        }
        record.days.resize(length, Day { phase, ..Day::default() });
        Ok(record)
    }

    /// End the record on the morning before the first fat scan from another
    /// scanner, whose scale the models cannot relate to the first. Returns
    /// whether there was one.
    pub fn keep_reference_scanner(&mut self) -> bool {
        let other = self.days.iter().position(|day| {
            day.scan.is_some_and(|s| s.fat.is_some() && Some(s.scanner) != self.reference)
        });
        if let Some(i) = other {
            self.days.truncate(i);
        }
        other.is_some()
    }

    /// The calendar day of the last morning.
    pub fn end(&self) -> i32 {
        self.start + self.days.len() as i32 - 1
    }

    /// Whether morning `i` has the weigh-ins behind it for an estimate to be
    /// reported: five in the last fourteen mornings, spanning at least seven
    /// days, one of them in the latest three.
    pub fn eligible(&self, i: usize) -> bool {
        let Some(days) = self.days.get(..=i) else { return false };
        let recent = days.iter().rev().take(14).enumerate();
        let ages: Vec<usize> =
            recent.filter(|(_, d)| d.weight.is_some()).map(|(age, _)| age).collect();
        match (ages.first(), ages.last()) {
            (Some(newest), Some(oldest)) => ages.len() >= 5 && *newest <= 2 && oldest - newest >= 7,
            _ => false,
        }
    }
}

/// Several rows for one day agree, or the reading they disagree on is unknown.
fn merge(rows: &[&Row], out: &mut Vec<Exclusion>) -> Row {
    let day = rows[0].day;
    fn one<T: PartialEq>(
        mut values: impl Iterator<Item = T>,
        day: i32,
        channel: &'static str,
        out: &mut Vec<Exclusion>,
    ) -> Option<T> {
        let first = values.next()?;
        if values.any(|v| v != first) {
            out.push(Exclusion::new(day, channel, "conflict"));
            None
        } else {
            Some(first)
        }
    }
    fn finite(
        values: impl Iterator<Item = f64>,
        day: i32,
        channel: &'static str,
        out: &mut Vec<Exclusion>,
    ) -> Option<f64> {
        let mut bad = false;
        let values = values.filter(|v| {
            bad |= !v.is_finite();
            v.is_finite()
        });
        let value = one(values, day, channel, out);
        if bad {
            out.push(Exclusion::new(day, channel, "nonfinite"));
        }
        value
    }
    let scans = rows.iter().filter_map(|r| {
        let mut scan = r.scan?;
        scan.scanner = 0;
        Some((scan, r.scanner.trim().to_lowercase()))
    });
    let scan = one(scans, day, "scan", out);
    Row {
        day,
        weight: finite(rows.iter().filter_map(|r| r.weight), day, "weight", out),
        food: finite(rows.iter().filter_map(|r| r.food), day, "calories", out),
        phase: one(rows.iter().filter_map(|r| r.phase), day, "phase", out),
        scan: scan.as_ref().map(|x| x.0),
        scanner: scan.map_or_else(String::new, |x| x.1),
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
}

/// A reading in kilograms or stones against a history in pounds, or with a
/// slipped decimal point.
fn unit_error(ratio: f64) -> bool {
    [(0.40, 0.52), (0.08, 0.125), (8., 12.5)]
        .iter()
        .any(|&(a, b)| ratio >= a - RATIO_EPSILON && ratio <= b + RATIO_EPSILON)
}

/// Weigh-ins within two weeks of a day.
fn neighbors(rows: &[Row], day: i32) -> impl Iterator<Item = (i32, f64)> + '_ {
    let left = rows.partition_point(|r| r.day < day - 14);
    rows[left..]
        .iter()
        .take_while(move |r| r.day <= day + 14)
        .filter_map(|r| r.weight.map(|w| (r.day, w)))
}

fn screen_readings(rows: &mut [Row], cutoff: i32, out: &mut Vec<Exclusion>) {
    for row in rows.iter_mut() {
        let day = row.day;
        if let Some(w) = row.weight {
            if !SCALE_RANGE_KG.contains(&w) {
                row.weight = None;
                out.push(Exclusion::new(day, "weight", "range"));
            }
        }
        if let Some(kcal) = row.food {
            // The cutoff day is not over, so it has no total yet.
            if day == cutoff || kcal == 0.0 {
                row.food = None;
            } else if !(1.0..=10_000.0).contains(&kcal) {
                row.food = None;
                out.push(Exclusion::new(day, "calories", "range"));
            }
        }
    }

    // A weigh-in more than 12% from the median of the two weeks before it is
    // set aside, unless an earlier weigh-in within 3% backs it and it is not
    // a likely unit error. Decide all of them before removing any, so that
    // one rejection does not change the next reading's neighbours.
    let mut rejected = Vec::new();
    let mut near = Vec::with_capacity(29);
    for (i, row) in rows.iter().enumerate() {
        let Some(w) = row.weight else { continue };
        near.clear();
        near.extend(neighbors(rows, row.day).filter_map(|(d, v)| (d < row.day).then_some(v)));
        if near.len() >= 2 {
            let m = median(&mut near);
            let backed = near.iter().any(|v| (w - v).abs() <= 0.03 * w + ROUND_OFF_KG);
            if (w - m).abs() > 0.12 * m + ROUND_OFF_KG && (!backed || unit_error(w / m)) {
                rejected.push(i);
            }
        }
    }
    for i in rejected {
        rows[i].weight = None;
        out.push(Exclusion::new(rows[i].day, "weight", "neighbors"));
    }
    for i in 0..rows.len() {
        let Some(scan) = rows[i].scan else { continue };
        let day = rows[i].day;
        near.clear();
        near.extend(neighbors(rows, day).filter_map(|(d, w)| (d <= day).then_some(w)));
        let sum = Scan { total: None, ..scan }.mass();
        let reason = if !scan.valid() {
            "components"
        } else if !near.is_empty() && {
            let m = median(&mut near);
            [scan.total, sum].into_iter().flatten().any(|w| unit_error(w / m))
        } {
            "units"
        } else {
            continue;
        };
        rows[i].scan = None;
        out.push(Exclusion::new(day, "scan", reason));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The existing input fixtures were recorded in pounds.
    use crate::KG_PER_LB as LB;

    #[test]
    fn mass_limits_and_scan_rounding_are_metric_in_both_input_modes() {
        for (kg, valid) in [
            (19.999, false),
            (20., true),
            (21., true),
            (81., true),
            (240., true),
            (250., true),
            (250.001, false),
            (f64::NAN, false),
        ] {
            for unit in [Units::Kilograms, Units::Pounds] {
                let weight = unit.mass(kg);
                let row = Row { day: 0, weight: Some(weight), ..Row::default() };
                let r = Record::screen_in(&[row], 0, unit).unwrap();
                assert_eq!(r.excluded.is_empty(), valid, "{kg} kg as {unit:?}");
                if valid {
                    assert!((r.days[0].weight.unwrap() - kg).abs() < 1e-12);
                } else {
                    let reason = if kg.is_finite() { "range" } else { "nonfinite" };
                    assert_eq!(r.excluded, [Exclusion::new(0, "weight", reason)]);
                }
            }
        }
        let step = SCAN_STEP_KG;
        assert_eq!(rounded(175_000.5 * step), 175_001. * step);
        assert_eq!(rounded(175_000.499 * step), 175_000. * step);
        let scan = Scan { fat: Some(13.), bone: Some(3.), lean: Some(64.), ..Scan::default() };
        let sum = scan.mass().unwrap();
        for sign in [-1., 1.] {
            assert!(Scan { total: Some(sum + sign * SCAN_TOLERANCE_KG), ..scan }.valid());
            assert!(!Scan { total: Some(sum + sign * (SCAN_TOLERANCE_KG + step)), ..scan }.valid());
        }
    }

    fn weighed(day: i32, pounds: f64) -> Row {
        Row { day, weight: Some(pounds * LB), ..Row::default() }
    }

    #[test]
    fn a_record_has_every_morning_and_carries_each_mark_forward() {
        let mut rows = vec![weighed(10, 180.), weighed(14, 179.)];
        rows.push(Row { day: 3, phase: Some(Phase::Cut), ..Row::default() });
        rows.push(Row { day: 12, phase: Some(Phase::Bulk), food: Some(2500.), ..Row::default() });
        rows.push(weighed(20, 178.));
        let r = Record::screen(&rows, 16).unwrap();
        assert_eq!((r.start, r.days.len(), r.end()), (10, 7, 16));
        let phases: Vec<_> = r.days.iter().map(|d| d.phase).collect();
        assert_eq!(phases[..2], [Phase::Cut; 2]);
        assert_eq!(phases[2..], [Phase::Bulk; 5]);
        assert_eq!(r.days[2].food_total(), Some(2500.));
        assert!(Record::screen(&rows, 9).unwrap().days.is_empty());
    }

    #[test]
    fn food_on_the_cutoff_day_is_not_read_and_a_fast_is_not_a_total() {
        let mut rows = vec![weighed(0, 180.), weighed(1, 180.), weighed(2, 180.)];
        rows[0].food = Some(1.);
        rows[1].food = Some(0.);
        rows[2].food = Some(2600.);
        let r = Record::screen(&rows, 2).unwrap();
        assert!(r.days[0].fasted() && r.days[0].food_total().is_none());
        assert_eq!((r.days[1].food, r.days[2].food), (None, None));
        let feast = Row { day: 0, food: Some(20_000.), ..Row::default() };
        let r = Record::screen(&[weighed(0, 180.), feast, weighed(1, 180.)], 1).unwrap();
        assert_eq!(
            (r.days[0].food, r.excluded),
            (None, vec![Exclusion::new(0, "calories", "range")])
        );
    }

    #[test]
    fn a_weigh_in_is_judged_by_the_readings_before_it() {
        let mut rows: Vec<_> = (0..10).map(|d| weighed(d, 180.)).collect();
        rows[5].weight = Some(81.6 * LB); // A reading in kg entered as pounds
        rows[8].weight = Some(205. * LB); // far off and alone
        let r = Record::screen(&rows, 9).unwrap();
        let weights: Vec<_> = r.days.iter().map(|d| d.weight.is_some()).collect();
        assert_eq!(weights, [true, true, true, true, true, false, true, true, false, true]);
        assert!(r.excluded.iter().all(|e| e.reason == "neighbors"));
        // The first readings have nothing before them. Later ones cannot
        // reach back to remove them.
        let mut rows: Vec<_> = (0..10).map(|d| weighed(d, 180.)).collect();
        rows[0].weight = Some(81.6 * LB);
        assert_eq!(Record::screen(&rows, 9).unwrap().days[0].weight, Some(81.6 * LB));
    }

    #[test]
    fn conflicting_rows_for_a_day_are_unknown() {
        let rows = [weighed(0, 180.), weighed(1, 180.), weighed(1, 181.), weighed(2, 180.)];
        let r = Record::screen(&rows, 2).unwrap();
        assert_eq!(r.days[1].weight, None);
        assert_eq!(r.excluded, [Exclusion::new(1, "weight", "conflict")]);
        let mark = |day, phase| Row { day, phase: Some(phase), ..Row::default() };
        let mut rows = vec![weighed(0, 180.), mark(1, Phase::Cut), mark(1, Phase::Bulk)];
        assert!(Record::screen(&rows, 2).unwrap().ambiguous_phase);
        rows.push(mark(2, Phase::Maintenance));
        assert!(!Record::screen(&rows, 2).unwrap().ambiguous_phase);
    }

    #[test]
    fn a_scan_must_add_up_and_the_first_with_fat_sets_the_scanner() {
        let scan =
            |fat: Option<f64>, bone: Option<f64>, lean: Option<f64>, total: Option<f64>| Scan {
                fat: fat.map(|m| m * LB),
                bone: bone.map(|m| m * LB),
                lean: lean.map(|m| m * LB),
                total: total.map(|m| m * LB),
                ..Scan::default()
            };
        assert!(scan(Some(30.), Some(6.), Some(140.), Some(176.)).valid());
        assert!(scan(Some(30.), None, None, None).valid());
        assert!(!scan(Some(30.), Some(6.), Some(140.), Some(190.)).valid());
        assert!(!scan(Some(0.5), None, None, None).valid());
        assert!(!scan(None, None, None, None).valid());
        assert_eq!(scan(Some(30.), Some(6.), Some(140.), None).mass(), Some(79.832_257_12));
        let visit = |day, label: &str, fat| Row {
            day,
            weight: Some(180. * LB),
            scan: Some(scan(fat, None, None, Some(181.))),
            scanner: label.into(),
            ..Row::default()
        };
        let rows = [visit(0, "A", None), visit(5, " b ", Some(30.)), visit(9, "A", Some(31.))];
        let mut r = Record::screen(&rows, 12).unwrap();
        assert_eq!(
            (r.scanners.as_slice(), r.reference),
            (&["a".to_owned(), "b".into()][..], Some(1))
        );
        assert!(r.keep_reference_scanner());
        assert_eq!(r.end(), 8);
        assert!(!r.keep_reference_scanner());
    }

    #[test]
    fn an_estimate_needs_five_recent_weigh_ins_over_a_week() {
        let rows: Vec<_> = [0, 2, 4, 6, 8, 9].map(|d| weighed(d, 180.)).into();
        let r = Record::screen(&rows, 20).unwrap();
        let eligible: Vec<_> = (0..=20).filter(|&i| r.eligible(i)).collect();
        assert_eq!(eligible, [8, 9, 10, 11]);
    }
}
