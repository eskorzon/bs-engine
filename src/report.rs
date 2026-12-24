// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a model reports: body fat as a percentage, morning by morning
//! (report, Sections 3.1 and 3.7), and this morning's joint estimate.

use crate::filter::{self, Bank, Fit};
use crate::model::Model;
use crate::normal::log_survival;
use crate::record::Record;
use crate::smooth::Pair;
use crate::state::{Terms, EATEN, F, F0, FAT, FLUID, G, MASS, R, SPENT, T, T0, W0, X};
use crate::values::{self, FOOD_WEIGHT, NET};
use crate::Result;

/// BF = 100 F / (T + O) at its 15.865th, 50th and 84.135th percentiles, with
/// the scanner's offset O held fixed. For a positive denominator, BF ≤ r is
/// the linear event F − r (T + O) ≤ 0, whose chance each component knows.
/// With `saved`, the same for an earlier morning kept for hindsight. The mean
/// of T comes with them.
fn percent(bank: &Bank, offset: f64, saved: Option<usize>) -> Option<([f64; 3], f64)> {
    let mut parts = Vec::new();
    let (mut reference, mut weight) = (0., 0.);
    for c in bank.components() {
        let [fat, mass, ff, ft, tt] = match saved {
            Some(morning) => c.past[morning].moments(),
            None => [c.mean[F], c.mean[T], c.cov[F][F], c.cov[F][T], c.cov[T][T]],
        };
        let total = mass + offset;
        if total <= values::DENOMINATOR_SDS * tt.sqrt() {
            return None;
        }
        let w = c.log_weight.exp();
        reference += w * mass;
        weight += w;
        parts.push([w, fat, total, ff, 2. * ft, tt]);
    }
    let below = |r: f64| {
        parts
            .iter()
            .map(|&[weight, fat, total, ff, twice_ft, tt]| {
                let m = fat - r * total;
                let v = ff - r * twice_ft + r * r * tt;
                weight * log_survival(m / v.sqrt()).exp()
            })
            .sum::<f64>()
    };
    // No estimate either when the central 95% reaches outside 0 to 100%.
    if !(below(0.) < 0.025 && below(1.) > 0.975) {
        return None;
    }
    let percentiles = values::PERCENTILES.map(|p| {
        let (mut a, mut b) = (0., 1.);
        for _ in 0..32 {
            let mid = (a + b) / 2.;
            if below(mid) < p {
                a = mid;
            } else {
                b = mid;
            }
        }
        100. * b
    });
    Some((percentiles, reference / weight))
}

/// Body fat over a record.
pub struct Series {
    /// For each morning with an estimate: the calendar day, then the lower
    /// end of the 1σ interval (the central 68%), the median and the upper end,
    /// in percent.
    pub points: Vec<[f64; 4]>,
    /// For each of `points`, what its percentage is of: the mean of the
    /// reference mass T and the scanner's offset O, in kg.
    pub of: Vec<[f64; 2]>,
    /// The scanner's total mass less the scale weight, averaged over the
    /// fat scan mornings that have both. Zero when there are none.
    pub offset: f64,
    /// The state on the last morning.
    pub fit: Fit,
}

impl Model {
    /// Body fat on every morning from the first fat scan on that has enough
    /// recent weigh-ins behind it ([`Record::eligible`]). Each estimate uses
    /// the readings through its own morning. In hindsight each uses every
    /// reading in the record.
    pub fn series(self, record: &Record, hindsight: bool) -> Result<Series> {
        let (mut points, mut of) = (Vec::new(), Vec::new());
        let mut saved = Vec::new();
        let (mut pairs, mut offset) = (0, 0.);
        let mut anchored = false;
        let fit = filter::run(self, record, 0, |i, bank| {
            let day = record.days[i];
            if let Some(scan) = day.scan.filter(|s| s.fat.is_some()) {
                anchored = true;
                if let (Some(mass), Some(weight)) = (scan.mass(), day.weight) {
                    pairs += 1;
                    offset += (mass - weight - offset) / pairs as f64;
                }
            }
            if anchored && record.eligible(i) {
                let date = (record.start + i as i32) as f64;
                if hindsight {
                    saved.push(date);
                    for c in bank.components_mut() {
                        c.past.push(Pair::new(c));
                    }
                } else if let Some(([lo, mid, hi], mass)) = percent(bank, offset, None) {
                    points.push([date, lo, mid, hi]);
                    of.push([mass, offset]);
                }
            }
        })?;
        // Hindsight uses the offset of the whole record throughout.
        for (i, date) in saved.into_iter().enumerate() {
            if let Some(([lo, mid, hi], mass)) = percent(&fit.bank, offset, Some(i)) {
                points.push([date, lo, mid, hi]);
                of.push([mass, offset]);
            }
        }
        Ok(Series { points, of, offset, fit })
    }
}

/// One quantity of a joint estimate: its name in a reply, its unit and what
/// it is. `interface.json` lists the quantities as they stand here.
#[derive(Debug, PartialEq)]
pub struct Quantity {
    pub name: &'static str,
    pub unit: &'static str,
    pub is: &'static str,
}

const fn quantity(name: &'static str, unit: &'static str, is: &'static str) -> Quantity {
    Quantity { name, unit, is }
}

/// Means and covariances of named quantities over the whole mixture. The
/// covariance has the spread between the components' means in it.
pub struct Joint {
    /// The quantities, in the order of the mean and of the covariance.
    pub names: &'static [Quantity],
    weight: f64,
    mean: Vec<f64>,
    square: Vec<Vec<f64>>,
}

impl Joint {
    fn new(names: &'static [Quantity]) -> Self {
        let n = names.len();
        Self { names, weight: 0., mean: vec![0.; n], square: vec![vec![0.; n]; n] }
    }

    /// Add one normal component.
    fn add(&mut self, w: f64, m: &[f64], cov: impl Fn(usize, usize) -> f64) {
        // A component with negligible likelihood can have exp(log_weight) == 0.
        // If it arrives first, w / self.weight would otherwise be 0 / 0.
        if w == 0. {
            return;
        }
        self.weight += w;
        let d: Vec<f64> = m.iter().zip(&self.mean).map(|(x, a)| x - a).collect();
        let step = w / self.weight;
        for (i, row) in self.square.iter_mut().enumerate() {
            self.mean[i] += step * d[i];
            for (j, s) in row.iter_mut().enumerate() {
                *s += w * (cov(i, j) + (1. - step) * d[i] * d[j]);
            }
        }
    }

    pub fn mean(&self) -> &[f64] {
        &self.mean
    }

    pub fn covariance(&self) -> Vec<Vec<f64>> {
        self.square.iter().map(|r| r.iter().map(|s| s / self.weight).collect()).collect()
    }
}

/// The quantities of [`Morning::recent`], in order.
pub const RECENT: [Quantity; 9] = [
    quantity("F", "kg", "fat this morning, on the reference scanner's scale"),
    quantity(
        "T",
        "kg",
        "reference mass this morning: fat, lean and bone, without temporary weight",
    ),
    quantity(
        "O",
        "kg",
        "the scanner's total mass less the scale weight, averaged over the fat scan mornings \
         that have both",
    ),
    quantity("W", "kg", "temporary weight this morning, the day's own fluctuation aside"),
    quantity("Wheld", "kg", "the food-related weight that the recent days' intake settles at"),
    quantity(
        "Wfed",
        "kg",
        "the food-related weight that an intake in balance with expenditure settles at",
    ),
    quantity("G", "kg/week", "the lean-pace adjustment: lean gained beyond its share"),
    quantity(
        "E",
        "kcal/day",
        "energy spent a day over the recent days, the response to food included, on the scale of \
         the food totals",
    ),
    quantity("P", "kg/week", "the change in reference mass over the recent days (below 0: a loss)"),
];
/// The quantities of [`Morning::since`], in order.
pub const SINCE: [Quantity; 6] = [
    quantity("F", "kg", "as in recent"),
    quantity("T", "kg", "as in recent"),
    quantity("W", "kg", "as in recent"),
    quantity("F0", "kg", "F on the first morning of the interval"),
    quantity("T0", "kg", "T on that morning"),
    quantity(
        "W0",
        "kg",
        "the scale weight expected on that morning less T0: its temporary weight, the day's \
         fluctuation included",
    ),
];
/// Pace and expenditure are taken over at most this many days.
const WINDOW: usize = 14;

/// This morning's estimate with its covariance, so that a caller can carry
/// the joint uncertainty into anything it derives.
pub struct Morning {
    /// The completed days that `recent` covers: up to 14, and none from
    /// before the interval asked for.
    pub days: usize,
    /// This morning's state, with expenditure and pace over the recent days.
    pub recent: Joint,
    /// This morning against the first morning of the interval asked for.
    pub since: Joint,
    /// The lean share that the next day would start from.
    pub share: f64,
    /// How much of the share a lifter's protection leaves this morning.
    pub protection: f64,
}

impl Fit {
    /// The joint moments of several linear combinations of the state, with
    /// constants added to some.
    fn joint<const K: usize>(
        &self,
        names: &'static [Quantity; K],
        terms: [Terms; K],
        constants: &[(usize, f64)],
    ) -> Joint {
        let mut out = Joint::new(names);
        for c in self.bank.components() {
            let parts = terms.map(|t| c.project(t));
            let mut m = parts.map(|(m, _, _)| m);
            constants.iter().for_each(|&(i, k)| m[i] += k);
            let cov = |i: usize, j: usize| terms[j].iter().map(|&(k, a)| a * parts[i].1[k]).sum();
            out.add(c.log_weight.exp(), &m, cov);
        }
        out
    }
}

impl Model {
    /// This morning, with changes counted from `interval` mornings ago.
    /// `offset` is the scanner's offset from [`Series::offset`]. The filter
    /// keeps one earlier morning at a time, so this takes two passes.
    pub fn morning(self, record: &Record, interval: usize, offset: f64) -> Result<Morning> {
        let last =
            record.days.len().checked_sub(1).ok_or(crate::Error::Invalid("no such morning"))?;
        let days = (if interval == 0 { WINDOW } else { interval.min(WINDOW) }).min(last);
        let (per_day, per_week) =
            if days > 0 { (1. / days as f64, 7. / days as f64) } else { (0., 0.) };
        let now = filter::run(self, record, last - days, |_, _| ())?;
        let recent = now.joint(
            &RECENT,
            [
                FAT,
                MASS,
                &[],
                FLUID,
                &[(EATEN, FOOD_WEIGHT * per_day), (R, -FOOD_WEIGHT)],
                &[(X, FOOD_WEIGHT / NET), (R, -FOOD_WEIGHT)],
                &[(G, 1.)],
                &[(SPENT, per_day)],
                &[(T, per_week), (T0, -per_week)],
            ],
            &[(2, offset)],
        );
        let since = filter::run(self, record, last.saturating_sub(interval), |_, _| ())?.joint(
            &SINCE,
            [FAT, MASS, FLUID, &[(F0, 1.)], &[(T0, 1.)], &[(W0, 1.), (T0, -1.)]],
            &[],
        );
        Ok(Morning { days, recent, since, share: now.share, protection: now.protection })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_morning_in_an_empty_record() {
        let record = Record::screen(&[], 59).unwrap();
        assert!(!record.eligible(0));
        assert!(matches!(Model::Original.morning(&record, 7, 0.), Err(crate::Error::Invalid(_))));
    }

    #[test]
    fn pooling_components_matches_the_moments_of_their_draws() {
        const NAMES: [Quantity; 2] = [quantity("a", "kg", "one"), quantity("b", "kg", "another")];
        let draws = [[1., 2.], [3., -1.], [4., 4.], [0., 7.]];
        let mut all = Joint::new(&NAMES);
        draws.iter().for_each(|d| all.add(1., d, |_, _| 0.));
        let direct = |i: usize, j: usize| {
            let m = |k: usize| draws.iter().map(|d| d[k]).sum::<f64>() / 4.;
            draws.iter().map(|d| (d[i] - m(i)) * (d[j] - m(j))).sum::<f64>() / 4.
        };
        // Two components with their own spread give the same total.
        let mut parts = Joint::new(&NAMES);
        parts.add(0., &[3., 8.], |_, _| 0.);
        for pair in draws.chunks(2) {
            let m: Vec<f64> = (0..2).map(|k| (pair[0][k] + pair[1][k]) / 2.).collect();
            parts.add(0.5, &m, |i, j| (pair[0][i] - pair[1][i]) * (pair[0][j] - pair[1][j]) / 4.);
        }
        assert_eq!(parts.mean(), all.mean());
        for (i, j) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            assert!((all.covariance()[i][j] - direct(i, j)).abs() < 1e-12);
            assert!((parts.covariance()[i][j] - direct(i, j)).abs() < 1e-12);
        }
    }
}
