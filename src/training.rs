// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Training in the revised model (report, Sections 4.1 to 4.3): the lean share
//! on Forbes's curve, the protection of a lifter's lean in a cut, and a marked
//! block of new or harder training.

use crate::record::Record;
use crate::values::{self, FORBES, LEAN_HALF_LIFE};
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
        let a = 2_f64.powf(-1. / LEAN_HALF_LIFE);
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
        let (size, pace) = if block.beginner {
            (values::BLOCK_BEGINNER, values::BLOCK_PACE_BEGINNER)
        } else {
            (values::BLOCK_TRAINED, values::BLOCK_PACE_TRAINED)
        };
        // A third of the size A is the water's effect on reported fat, so the
        // water itself is A / (3 f₀), with f₀ the fat share at that scan.
        let water = size / 3. / (1. - FORBES / (FORBES + fat));
        // Retain the original resolution of one millionth of a pound.
        let step = crate::KG_PER_LB / 1e6;
        Some(Self { block, pace, water: (water / step).round() * step })
    }

    /// The step that leaves `day` (report, Table "The training rule" and
    /// Equation "drive").
    pub fn on(&self, day: i32) -> Push {
        let Block { first, end, after, .. } = self.block;
        let mut out = Push::default();
        if day < first {
            return out;
        }
        if day == first {
            out.pace = self.pace;
            out.variance = values::BLOCK_PACE_SD * values::BLOCK_PACE_SD;
        }
        let Some(end) = end.filter(|&end| day >= end) else {
            out.water = self.water * (1. - (-values::SLOW_RATE).exp());
            return out;
        };
        let left = 2_f64.powf(-f64::from(end - first) / LEAN_HALF_LIFE);
        if day == end {
            // Take out what remains of the first day's addition.
            out.pace -= self.pace * left;
        }
        if after == After::Stopped {
            // The pace that takes the lean down by the factor b a day, less
            // what yesterday's own addition still carries.
            let a = 2_f64.powf(-1. / LEAN_HALF_LIFE);
            let b = 2_f64.powf(-1. / values::FADE_HALF_LIFE);
            let start = self.pace * (1. - left) * (b - 1.) / (1. - a);
            let days = day - end;
            out.pace += if days == 0 { start } else { start * (b - a) * b.powi(days - 1) };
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
        near(share(27. * crate::KG_PER_LB), 22.9 / 49.9);
        assert_eq!(share(0.2), share(values::FORBES_FLOOR));
        assert!(block(10, Some(20), After::Stopped).check().is_ok());
        assert!(block(10, None, After::Eased).check().is_ok());
        assert!(block(10, Some(10), After::Eased).check().is_err());
        assert!(block(10, None, After::Stopped).check().is_err());
    }
}
