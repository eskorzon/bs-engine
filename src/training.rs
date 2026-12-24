// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Training in the revised model (report, Sections 4.1 to 4.3): the lean share
//! on Forbes's curve, the protection of a lifter's lean in a cut, and a marked
//! block of new or harder training.

use crate::record::Record;
use crate::values::{self, FORBES};
use crate::{Error, Result};

/// The lean share of a food-driven change at this much fat, in kg (report,
/// Equation "forbes"), before any protection.
pub(crate) fn share(fat: f64) -> f64 {
    FORBES / (FORBES + fat.max(values::FORBES_FLOOR))
}

/// The multiplier h on a lifter's lean share (report, Equation "protect"). It
/// halves every 28 days of a marked cut and climbs back towards 1 at the same
/// rate on every other day.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Protection(f64);

impl Protection {
    pub const NONE: Self = Self(1.);

    /// The multiplier this morning.
    pub fn now(self) -> f64 {
        self.0
    }

    /// Step over one day. Returns the multiplier averaged over the day, which
    /// is what the day's share uses.
    pub fn step(&mut self, cut: bool) -> f64 {
        self.advance(cut, values::CUT_HALF_LIFE, values::RECOVERY_HALF_LIFE)
    }

    fn advance(&mut self, cut: bool, entry: f64, recovery: f64) -> f64 {
        let half_life = if cut { entry } else { recovery };
        let a = 2_f64.powf(-1. / half_life);
        let was = self.0;
        self.0 = if cut { was * a } else { 1. - (1. - was) * a };
        0.5 * (was + self.0)
    }
}

/// What follows a block. Easier training keeps the lean gained. A full stop
/// lets it fade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Eased,
    Stopped,
}

/// A marked block of new or harder training, in calendar days. It runs from
/// `first` up to, and not including, `end`. A mark states a programme. It is
/// not a measurement of adherence or of muscle gained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub first: i32,
    /// `None` while the block is still running.
    pub end: Option<i32>,
    /// The person is new to resistance training.
    pub beginner: bool,
    pub after: After,
}

impl Block {
    /// A block ends after it starts, and only a block that has ended can
    /// have been followed by a stop.
    pub(crate) fn check(self) -> Result<()> {
        match self.end {
            Some(end) if end <= self.first => Err(Error::Invalid("a block ends after it starts")),
            None if self.after == After::Stopped => {
                Err(Error::Invalid("a block that is still running has not stopped"))
            }
            _ => Ok(()),
        }
    }
}

/// One block's effect on one step from a morning to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Push {
    /// Added to the mean and to the variance of the lean-pace adjustment g.
    pub pace: f64,
    pub variance: f64,
    /// Added to the slow temporary weight S by the next morning, in kg.
    pub water: f64,
}

/// A block sized for one person, once, by the last scan on or before its
/// first day.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drive {
    block: Block,
    pace: f64,
    water: f64,
    rates: Rates,
    lean_days: f64,
}

/// The filter carries posterior deviations at its own rates. Each programmed
/// trajectory has a separate clock. All fields below are one-day retentions.
#[derive(Clone, Copy, Debug)]
struct Rates {
    pace: f64,
    lean: f64,
    slow: f64,
    rise: f64,
    drain: f64,
    fade: f64,
}

impl Drive {
    /// Without such a scan, or with one whose fat is not above zero, the
    /// block is not applied at all.
    pub fn new(block: Block, record: &Record) -> Option<Self> {
        let known = usize::try_from(i64::from(block.first) - i64::from(record.start)).ok()?;
        let fat = record.days.iter().take(known + 1).rev().find_map(|day| day.scan?.fat)?;
        if fat <= 0. {
            return None;
        }
        Some(Self::from_anchor(
            block,
            fat,
            values::PACE_HALF_LIFE,
            values::SLOW_RATE,
            values::BLOCK_LEAN_HALF_LIFE,
            values::BLOCK_WATER_RISE_DAYS,
            values::BLOCK_WATER_DRAIN_DAYS,
        ))
    }

    fn from_anchor(
        block: Block,
        fat: f64,
        pace_days: f64,
        slow_rate: f64,
        lean_days: f64,
        rise_days: f64,
        drain_days: f64,
    ) -> Self {
        let (size, nominal) = if block.beginner {
            (values::BLOCK_BEGINNER, values::BLOCK_PACE_BEGINNER)
        } else {
            (values::BLOCK_TRAINED, values::BLOCK_PACE_TRAINED)
        };
        let rates = Rates {
            pace: 2_f64.powf(-1. / pace_days),
            lean: 2_f64.powf(-1. / lean_days),
            slow: (-slow_rate).exp(),
            rise: (-1. / rise_days).exp(),
            drain: (-1. / drain_days).exp(),
            fade: 2_f64.powf(-1. / values::FADE_HALF_LIFE),
        };
        // A step starting at g contributes g (1 - pace) / (7 k_g) kg.
        // Convert the block's desired first-day increment to that initial
        // rate. Keep the original rounded rate for the published model.
        let pace = if pace_days == lean_days && lean_days == values::BLOCK_LEAN_HALF_LIFE {
            nominal
        } else {
            let lean = size * (1. - values::BLOCK_WATER_SHARE);
            let k = std::f64::consts::LN_2 / pace_days;
            7. * k * lean * (1. - rates.lean) / (1. - rates.pace)
        };
        let water = size * values::BLOCK_WATER_SHARE / (1. - FORBES / (FORBES + fat));
        let step = values::BLOCK_RESOLUTION;
        Self { block, pace, water: (water / step).round() * step, rates, lean_days }
    }

    /// The step that leaves `day` (report, Table "The training rule" and
    /// Equation "drive").
    pub fn on(&self, day: i32) -> Push {
        let Block { first, end, after, .. } = self.block;
        let mut out = Push::default();
        if day < first {
            return out;
        }
        let r = self.rates;
        // Add only the difference between the desired path and the part
        // already carried by the stochastic state. Preserve all innovations.
        let Some(end) = end.filter(|&end| day >= end) else {
            let n = day - first;
            if n == 0 {
                out.pace = self.pace;
                out.variance = values::BLOCK_PACE_SD * values::BLOCK_PACE_SD;
            } else if r.lean != r.pace {
                out.pace = self.pace * (r.lean - r.pace) * r.lean.powi(n - 1);
            }
            out.water = self.water * (1. - r.rise);
            if r.rise != r.slow {
                let previous = self.water * (1. - r.rise.powi(n));
                out.water += (r.rise - r.slow) * previous;
            }
            return out;
        };
        let n = end - first;
        let days = day - end;
        let left = 2_f64.powf(-f64::from(n) / self.lean_days);
        if days == 0 {
            // The last programmed pace has already decayed once in g.
            out.pace =
                -self.pace * if r.lean == r.pace { left } else { r.pace * r.lean.powi(n - 1) };
        }
        if after == After::Stopped {
            let start = self.pace * (1. - left) * (r.fade - 1.) / (1. - r.lean);
            out.pace +=
                if days == 0 { start } else { start * (r.fade - r.pace) * r.fade.powi(days - 1) };
        }
        if r.drain != r.slow {
            let previous = self.water * (1. - r.rise.powi(n)) * r.drain.powi(days);
            out.water = (r.drain - r.slow) * previous;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Day, Scan};
    use crate::values::{BLOCK_BEGINNER, BLOCK_TRAINED};

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }
    fn scanned(days: &[(usize, f64)]) -> Record {
        let mut r = Record { start: 100, days: vec![Day::default(); 40], ..Record::default() };
        for &(i, fat) in days {
            r.days[i].scan = Some(Scan { fat: Some(fat), ..Scan::default() });
        }
        r
    }
    fn block(first: i32, end: Option<i32>, after: After) -> Block {
        Block { first, end, beginner: false, after }
    }

    /// The report's Table "The training rule", followed day by day.
    #[test]
    fn a_block_follows_its_nominal_path() {
        for (beginner, size) in [(false, BLOCK_TRAINED), (true, BLOCK_BEGINNER)] {
            for after in [After::Eased, After::Stopped] {
                let b = Block { beginner, ..block(103, Some(145), after) };
                let drive = Drive::new(b, &scanned(&[(0, 36.)])).unwrap();
                let (a, u) = (2_f64.powf(-1. / 28.), (-0.1_f64).exp());
                let f0 = 36. / (FORBES + 36.);
                let (mut g, mut p, mut lean, mut s, mut water) = (0., 0., 0., 0., 0.);
                for day in 100..400 {
                    let push = drive.on(day);
                    g += push.pace;
                    let weekly = 7. * 2_f64.ln() / 28.;
                    p += g * (1. - a) / weekly;
                    g *= a;
                    s = s * u + push.water;
                    let during = (103..145).contains(&day);
                    lean = match (day < 103, during, after) {
                        (true, _, _) => 0.,
                        (_, true, _) => a * lean + (1. - a) * 2. * size / 3.,
                        (_, _, After::Eased) => lean,
                        _ => lean * 2_f64.powf(-1. / 245.),
                    };
                    water = u * water + f64::from(u8::from(during)) * (1. - u) * size / (3. * f0);
                    assert!((p - lean).abs() < 1e-5, "{day}: {p} vs {lean}");
                    near(s, water);
                    assert_eq!(push.variance > 0., day == 103);
                }
            }
        }
    }

    #[test]
    fn the_reference_scan_is_the_last_on_or_before_the_first_day() {
        let b = block(110, None, After::Eased);
        let water = |r: &Record| Drive::new(b, r).map(|x| x.water);
        let one = water(&scanned(&[(10, 40.)]));
        near(one.unwrap(), BLOCK_TRAINED / 3. * (FORBES + 40.) / 40.);
        assert_eq!(water(&scanned(&[(0, 25.), (10, 40.), (11, 20.)])), one);
        assert_eq!(water(&scanned(&[(11, 40.)])), None);
        assert_eq!(water(&scanned(&[(0, 40.), (9, 0.)])), None);
        assert!(Drive::new(block(99, None, After::Eased), &scanned(&[(0, 40.)])).is_none());
    }

    #[test]
    fn distinct_clocks_leave_the_residuals_and_the_nominal_paths_separate() {
        // Deliberately choose unequal rates, simulate the filter carrying
        // extra initial residuals, and compare with independent closed forms.
        for after in [After::Eased, After::Stopped] {
            for (pace, slow, growth, rise, drain) in
                [(14., 0.20, 35., 6., 13.), (42., 0.05, 14., 15., 3.), (28., 0.10, 28., 7., 21.)]
            {
                let b = block(100, Some(140), after);
                let drive = Drive::from_anchor(b, 18., pace, slow, growth, rise, drain);
                let k = std::f64::consts::LN_2 / pace;
                let (mut g, mut s, mut lean) = (0.03, -0.14, 0.);
                let size = BLOCK_TRAINED * (1. - values::BLOCK_WATER_SHARE);
                for n in 1..=300 {
                    let p = drive.on(99 + n);
                    g += p.pace;
                    lean += g * (1. - (-k).exp()) / (7. * k);
                    g *= (-k).exp();
                    s = s * (-slow).exp() + p.water;
                    let active = f64::from(n.min(40));
                    let off = f64::from((n - 40).max(0));
                    let fade = if after == After::Stopped { 2_f64.powf(-off / 245.) } else { 1. };
                    let residual = 0.03 * (1. - (-k * f64::from(n)).exp()) / (7. * k);
                    let expected = size * (1. - 2_f64.powf(-active / growth)) * fade + residual;
                    assert!((lean - expected).abs() < 4e-6);
                    let water = drive.water * (1. - (-active / rise).exp()) * (-off / drain).exp();
                    near(s, water - 0.14 * (-slow * f64::from(n)).exp());
                    assert_eq!(p.variance > 0., n == 1);
                }
            }
        }
    }

    #[test]
    fn a_shorter_cut_clock_does_not_speed_up_recovery() {
        let mut h = Protection::NONE;
        for _ in 0..14 {
            h.advance(true, 14., 56.);
        }
        near(h.now(), 0.5);
        for _ in 0..56 {
            h.advance(false, 14., 56.);
        }
        near(h.now(), 0.75);
    }

    #[test]
    fn weekly_rates_match_the_reference_in_kg() {
        assert_eq!(values::BLOCK_PACE_TRAINED, 0.097_990_013_283_47);
        assert_eq!(values::BLOCK_PACE_BEGINNER, 0.198_599_976_096_06);
        assert_eq!(values::BLOCK_PACE_SD, 0.117_902_264_734_1);
    }

    #[test]
    fn protection_halves_in_28_days_and_recovers_at_the_same_rate() {
        let mut p = Protection::NONE;
        assert_eq!(p.step(false), 1.);
        for _ in 0..28 {
            p.step(true);
        }
        near(p.now(), 0.5);
        for _ in 0..28 {
            p.step(false);
        }
        near(p.now(), 0.75);
    }

    #[test]
    fn the_share_is_forbess_and_a_block_must_make_sense() {
        near(share(12.), 10.387_265_273 / (10.387_265_273 + 12.));
        assert_eq!(share(0.2), share(values::FORBES_FLOOR));
        assert!(block(10, Some(20), After::Stopped).check().is_ok());
        assert!(block(10, None, After::Eased).check().is_ok());
        assert!(block(10, Some(10), After::Eased).check().is_err());
        assert!(block(10, None, After::Stopped).check().is_err());
    }
}
