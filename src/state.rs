// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The state the filter carries from one morning to the next, and one normal
//! component of its distribution (report, Sections 2 and 3.7).

use crate::record::Phase;
use crate::smooth::Pair;
use crate::values::{self, NET};

// The eight quantities that change from day to day (report, Table "Notation").
/// Fat mass, on the scale of the reference scanner, in kg.
pub(crate) const F: usize = 0;
/// Reference mass: fat, lean and bone, everything that is not temporary.
pub(crate) const T: usize = 1;
/// Usual intake, in kcal/day.
pub(crate) const I: usize = 2;
/// Energy expenditure apart from the response to food, in kcal/day.
pub(crate) const X: usize = 3;
/// The lean-pace adjustment g, in kg/week.
pub(crate) const G: usize = 4;
/// Temporary weight that follows food intake, in kg.
pub(crate) const H: usize = 5;
/// Temporary weight that drifts over about ten days.
pub(crate) const S: usize = 6;
/// Temporary weight that changes from day to day.
pub(crate) const Z: usize = 7;

/// The reference intake I_ref: the intake that balanced expenditure on the
/// first morning. It never moves.
pub(crate) const R: usize = 8;
/// The completed day's intake J, kept for conditioning on its food total.
pub(crate) const J: usize = 9;

// One earlier morning and both energy totals since it, so that a change over
// an interval has its place in the same joint distribution.
pub(crate) const F0: usize = 10;
pub(crate) const T0: usize = 11;
/// Scale weight on that morning.
pub(crate) const W0: usize = 12;
/// Energy eaten and energy spent since that morning, in kcal.
pub(crate) const EATEN: usize = 13;
pub(crate) const SPENT: usize = 14;

pub(crate) const N: usize = 15;
pub(crate) type Vector = [f64; N];
pub(crate) type Matrix = [Vector; N];
pub(crate) const ZERO: Vector = [0.; N];

/// A linear combination of state entries.
pub(crate) type Terms<'a> = &'a [(usize, f64)];
pub(crate) const FAT: Terms = &[(F, 1.)];
pub(crate) const MASS: Terms = &[(T, 1.)];
/// Temporary weight apart from the day's own fluctuation.
pub(crate) const FLUID: Terms = &[(H, 1.), (S, 1.)];
/// The expected scale weight, W = T + H + S + Z.
pub(crate) const WEIGHT: Terms = &[(T, 1.), (H, 1.), (S, 1.), (Z, 1.)];
pub(crate) const INTAKE: Terms = &[(J, 1.)];
/// The usual energy balance, D = 0.9 I − X.
#[cfg(test)]
pub(crate) const BALANCE: Terms = &[(I, NET), (X, -1.)];

pub(crate) fn unit(i: usize) -> Vector {
    let mut v = ZERO;
    v[i] = 1.;
    v
}

pub(crate) fn dot(a: &[f64], b: &[f64]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// P += k v vᵀ.
pub(crate) fn rank_one(p: &mut Matrix, v: &Vector, k: f64) {
    for (i, row) in p.iter_mut().enumerate() {
        let a = k * v[i];
        for (x, y) in row.iter_mut().zip(v) {
            *x += a * y;
        }
    }
}

/// One normal component of the mixture.
#[derive(Clone)]
pub(crate) struct Component {
    pub mean: Vector,
    pub cov: Matrix,
    /// Log of the component's weight.
    pub log_weight: f64,
    /// Earlier mornings kept for hindsight. Empty in a forward run.
    pub past: Vec<Pair>,
}

impl Component {
    /// The first morning, before any measurement (report, Table "Prior
    /// distributions"). Usual intake starts where it balances expenditure, so
    /// the usual balance D starts at 0 ± 525 kcal/day.
    pub fn prior() -> Self {
        let mut c = Self { mean: ZERO, cov: [ZERO; N], log_weight: 0., past: Vec::new() };
        let (fat, fat_sd) = values::PRIOR_FAT;
        let (mass, mass_var) = values::PRIOR_MASS;
        let (spent, spent_sd) = values::PRIOR_EXPENDITURE;
        c.mean[F] = fat;
        c.mean[T] = mass;
        c.mean[X] = spent;
        c.mean[R] = c.mean[X] / NET;
        c.mean[I] = c.mean[R] + values::PRIOR_BALANCE / NET;
        c.mean[H] = values::PRIOR_FOOD_WEIGHT;
        c.mean[S] = values::PRIOR_SLOW;
        c.mean[Z] = values::PRIOR_DAILY;
        c.mean[G] = values::PRIOR_PACE;
        for (i, sd) in [
            (F, fat_sd),
            (H, values::PRIOR_FOOD_WEIGHT_SD),
            (S, values::PRIOR_SLOW_SD),
            (Z, values::PRIOR_DAILY_SD),
            (G, values::PRIOR_PACE_SD),
            (I, values::PRIOR_BALANCE_SD / NET),
        ] {
            c.cov[i][i] = sd * sd;
        }
        c.cov[T][T] = mass_var;
        // Expenditure is unknown, and intake and its reference share that
        // unknown in full.
        let mut level = ZERO;
        level[X] = spent_sd;
        level[R] = level[X] / NET;
        level[I] = level[R];
        rank_one(&mut c.cov, &level, 1.);
        c
    }

    /// Mean of a linear combination, its covariance with every state entry,
    /// and its variance.
    pub fn project(&self, terms: Terms) -> (f64, Vector, f64) {
        let mut cov = ZERO;
        let mut mean = 0.;
        for &(i, a) in terms {
            mean += a * self.mean[i];
            for (v, p) in cov.iter_mut().zip(self.cov[i]) {
                *v += a * p;
            }
        }
        let var = terms.iter().map(|&(i, a)| cov[i] * a).sum();
        (mean, cov, var)
    }

    /// Overwrite one entry with a linear combination of the state, keeping
    /// its covariance with every other entry.
    pub fn save(&mut self, i: usize, terms: Terms) {
        if i <= J {
            for pair in &mut self.past {
                pair.replace(i, terms);
            }
        }
        let (mean, cov, var) = self.project(terms);
        self.mean[i] = mean;
        self.cov[i] = cov;
        for (row, v) in self.cov.iter_mut().zip(cov) {
            row[i] = v;
        }
        self.cov[i][i] = var;
    }

    /// A reset of the usual energy balance on entering a phase (report,
    /// Equation "reset"): D⁺ = c D⁻ + (1 − c) μ + σ ε. It moves usual intake
    /// only, and keeps its covariance with expenditure and the rest.
    pub fn reset(mut self, phase: Phase, carry: f64) -> Self {
        let (centre, sd) = phase.entry_balance();
        self.save(I, &[(I, carry), (X, (1. - carry) / NET)]);
        self.mean[I] += (1. - carry) * centre / NET;
        self.cov[I][I] += (sd / NET).powi(2);
        self
    }

    /// Merge another component into this one, matching the mean and the
    /// covariance of the pair, the spread between their means included.
    pub fn merge(&mut self, mut other: Self) {
        if other.log_weight > self.log_weight {
            std::mem::swap(self, &mut other);
        }
        let ratio = (other.log_weight - self.log_weight).exp();
        self.log_weight += ratio.ln_1p();
        let b = ratio / (1. + ratio);
        let d: Vector = std::array::from_fn(|i| other.mean[i] - self.mean[i]);
        debug_assert_eq!(self.past.len(), other.past.len());
        for (a, z) in self.past.iter_mut().zip(&other.past) {
            a.merge(z, b, &d);
        }
        for i in 0..N {
            self.mean[i] += b * d[i];
            for j in 0..N {
                self.cov[i][j] += b * (other.cov[i][j] - self.cov[i][j] + (1. - b) * d[i] * d[j]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-8 * (1. + a.abs() + b.abs()), "{a} versus {b}");
    }

    #[test]
    fn the_prior_is_the_reports_table() {
        let c = Component::prior();
        let (balance, _, var) = c.project(BALANCE);
        close(balance, 0.);
        close(var.sqrt(), 525.);
        close(c.cov[X][X].sqrt(), 720.);
        close(c.cov[T][T].sqrt(), 45.379_644_066_092_77);
        for i in 0..N {
            for j in 0..N {
                close(c.cov[i][j], c.cov[j][i]);
            }
        }
    }

    #[test]
    fn a_reset_moves_only_usual_intake_and_keeps_the_joint_geometry() {
        let g = Component::prior();
        for (phase, centre, sd) in
            [(Phase::Cut, -500., 500.), (Phase::Maintenance, 0., 525.), (Phase::Bulk, 0., 250.)]
        {
            let h = g.clone().reset(phase, 0.25);
            let (balance, _, var) = h.project(BALANCE);
            close(balance, 0.75 * centre);
            close(var, (0.25_f64 * 525.).powi(2) + sd * sd);
            for i in (0..N).filter(|&i| i != I) {
                close(h.mean[i], g.mean[i]);
                close(h.cov[i][i], g.cov[i][i]);
                close(h.cov[i][I], 0.25 * g.cov[i][I] + 0.75 * g.cov[i][X] / NET);
                close(h.cov[I][i], h.cov[i][I]);
            }
            // Rule M keeps nothing of the old balance.
            let (balance, _, var) = g.clone().reset(phase, 0.).project(BALANCE);
            close(balance, centre);
            close(var, sd * sd);
        }
    }
}
