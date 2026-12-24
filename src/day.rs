// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One day of the state, from a morning to the next (report, Sections 3.2
//! and 3.3). The equations are linear, so a day is a matrix: the whole system
//! is integrated exactly, and its noise with it.

use crate::state::{
    dot, rank_one, unit, Component, Matrix, Vector, EATEN, F, G, H, I, J, N, R, S, SPENT, T, X, Z,
    ZERO,
};
use crate::values::{self, FAT_KCAL, LEAN_KCAL, NET, TEF};

/// Split stored energy (kcal) into fat and lean changes (kg) for a day.
/// The share is dimensionless. Weekly pace (kg/week) divided by 7 days/week
/// gives the day's adjustment. Each numerator is in kcal, density in kcal/kg.
/// In the continuous transition the same linear map takes kcal/day to kg/day.
pub(crate) fn split(energy: f64, share: f64, pace: f64) -> (f64, f64) {
    let density = (1. - share) * FAT_KCAL + share * LEAN_KCAL;
    (
        ((1. - share) * energy - LEAN_KCAL * pace / 7.) / density,
        (share * energy + FAT_KCAL * pace / 7.) / density,
    )
}

/// The rates of change that energy drives, at one instant: both energy
/// totals, food-related weight, tissue, and the expenditure that tissue costs.
/// Here J is the rate of intake.
fn flux(share: f64, m: &Vector) -> Vector {
    let mut f = ZERO;
    f[EATEN] = m[J];
    f[SPENT] = m[X] + TEF * m[J];
    f[H] = values::FOOD_WEIGHT_RATE * (values::FOOD_WEIGHT * (m[J] - m[R]) - m[H]);
    let (fat, lean) = split(NET * m[J] - m[X], share, m[G]);
    f[F] = fat;
    f[T] = fat + lean;
    // Each tissue cost in kcal/(kg·day) times its change in kg/day gives kcal/day².
    f[X] = values::FAT_COST * fat + values::LEAN_COST * lean;
    f
}

/// dm = A m dt + noise of intensity D. Within a day J holds the day's
/// departure from usual intake, so intake runs at I + J, or at nothing on a fast.
fn generator(share: f64, fasted: bool) -> (Matrix, Matrix) {
    let mut a = [ZERO; N];
    for j in 0..N {
        let mut m = unit(j);
        m[J] = if fasted { 0. } else { m[I] + m[J] };
        for (row, v) in a.iter_mut().zip(flux(share, &m)) {
            row[j] = v;
        }
    }
    let mut d = [ZERO; N];
    d[I][I] = values::intake_walk().powi(2);
    d[X][X] = values::EXPENDITURE_WALK.powi(2);
    // The three mean-reverting states (report, Table "The three mean-reverting
    // states"): rate κ and long-run SD s give a noise intensity of 2 κ s².
    for (i, rate, sd) in [
        (G, 2_f64.ln() / values::PACE_HALF_LIFE, values::PACE_SD),
        (S, values::SLOW_RATE, values::SLOW_SD),
        (Z, -values::DAILY_CARRY.ln(), values::DAILY_SD),
    ] {
        a[i][i] = -rate;
        d[i][i] = 2. * rate * sd * sd;
    }
    (a, d)
}

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    let mut c = [ZERO; N];
    for (row, out) in a.iter().zip(&mut c) {
        for (&x, y) in row.iter().zip(b) {
            if x != 0. {
                for (v, z) in out.iter_mut().zip(y) {
                    *v += x * z;
                }
            }
        }
    }
    c
}

/// E′ = A E and Q′ = A Q + Q Aᵀ + D from E(0) = 1 and Q(0) = 0, by their
/// series. For this system and a day or less the terms fall off fast. This is
/// not a general matrix solver.
fn integrate(a: Matrix, d: Matrix, dt: f64) -> (Matrix, Matrix) {
    let mut e = std::array::from_fn(unit);
    let mut q = [ZERO; N];
    let mut de = e;
    let mut dq = d.map(|row| row.map(|v| v * dt));
    for k in 1..=values::SERIES_TERMS {
        de = product(&a, &de);
        let p = product(&a, &dq);
        for i in 0..N {
            for j in 0..N {
                de[i][j] *= dt / k as f64;
                e[i][j] += de[i][j];
                q[i][j] += dq[i][j];
                dq[i][j] = (p[i][j] + p[j][i]) * (dt / (k + 1) as f64);
            }
        }
    }
    (e, q)
}

/// One day as a linear step: the next morning's state is `transition` times
/// this morning's, plus `noise`, plus `bulk` on a day marked as a bulk.
pub(crate) struct Step {
    transition: Matrix,
    noise: Matrix,
    bulk: Vector,
}

impl Step {
    /// A day at this lean share, with this target for g in a marked bulk.
    pub fn new(share: f64, bulk_pace: f64, fasted: bool) -> Self {
        let (generator, diffusion) = generator(share, fasted);
        let (mut a, mut q) = integrate(generator, diffusion, 1.);
        // By the next morning J is the day's own intake: the energy eaten
        // since this morning.
        a[J] = a[EATEN];
        a[J][EATEN] -= 1.;
        q[J] = q[EATEN];
        for row in &mut q {
            row[J] = row[EATEN];
        }
        // The day's departure from usual intake is new each day. It reaches
        // everything that intake drives. A fast has none.
        let departure = a.map(|row| values::DEPARTURE_SD * row[J]);
        rank_one(&mut q, &departure, 1.);
        for row in &mut a {
            row[J] = 0.;
        }
        // With target u, g(t) = g(0) e^(−κt) + u (1 − e^(−κt)). What the
        // target adds to every state is the difference between a day in which
        // g does not decay and the day itself, per unit of g.
        let mut bulk = ZERO;
        if bulk_pace != 0. {
            let mut held = generator;
            held[G][G] = 0.;
            let (steady, _) = integrate(held, [ZERO; N], 1.);
            bulk = std::array::from_fn(|i| bulk_pace * (steady[i][G] - a[i][G]));
        }
        Self { transition: a, noise: q, bulk }
    }

    /// Carry a component over the day.
    pub fn advance(&self, c: Component, bulk: bool) -> Component {
        let drift = if bulk { self.bulk } else { ZERO };
        let mut next =
            Component { mean: drift, cov: self.noise, log_weight: c.log_weight, past: c.past };
        for pair in &mut next.past {
            pair.advance(&self.transition);
        }
        // Each row of A P is needed once. Compute one triangle of A P Aᵀ.
        for (i, a) in self.transition.iter().enumerate() {
            next.mean[i] += dot(a, &c.mean);
            let ap: Vector = std::array::from_fn(|j| dot(a, &c.cov[j]));
            for j in 0..=i {
                next.cov[i][j] += dot(&ap, &self.transition[j]);
                next.cov[j][i] = next.cov[i][j];
            }
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::{DAILY_CARRY, DAILY_SD, DEPARTURE_SD, FOOD_WEIGHT, SHARE};

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1. + a.abs() + b.abs()), "{a} vs {b}");
    }

    #[test]
    fn two_half_days_make_one_day_and_its_noise() {
        for fasted in [true, false] {
            let (a, d) = generator(SHARE, fasted);
            let (full, noise) = integrate(a, d, 1.);
            let (half, v) = integrate(a, d, 0.5);
            let squared = product(&half, &half);
            let hv = product(&half, &v);
            for i in 0..N {
                for j in 0..N {
                    near(full[i][j], squared[i][j]);
                    near(noise[i][j], dot(&hv[i], &half[j]) + v[i][j]);
                }
            }
        }
    }

    #[test]
    fn a_day_has_the_reports_rates_and_stores_every_calorie() {
        for share in [SHARE, 0.4] {
            let d = Step::new(share, 0., false);
            let walk = values::intake_walk();
            near(d.noise[I][J], walk.powi(2) / 2.);
            near(d.noise[J][J], DEPARTURE_SD.powi(2) + walk.powi(2) / 3.);
            near(d.noise[J][EATEN], d.noise[J][J]);
            near(d.transition[Z][Z], DAILY_CARRY);
            near(d.noise[Z][Z], DAILY_SD.powi(2) * (1. - DAILY_CARRY.powi(2)));
            near(d.transition[G][G], 2_f64.powf(-1. / 28.));
            near(d.transition[H][I], FOOD_WEIGHT * (1. - (-0.5_f64).exp()));
            near(Step::new(share, 0., true).noise[J][J], 0.);
            // Energy eaten less energy spent is the energy of the tissue
            // gained, on every path: in the transition and in the noise.
            let mut stored = ZERO;
            stored[F] = FAT_KCAL - LEAN_KCAL;
            stored[T] = LEAN_KCAL;
            stored[SPENT] = 1.;
            stored[EATEN] = -1.;
            for i in 0..N {
                near(dot(&stored, &d.noise[i]), 0.);
                near(dot(&stored, &d.transition.map(|row| row[i])), stored[i]);
            }
        }
    }

    #[test]
    fn the_split_stores_the_energy_and_gives_lean_its_share() {
        for (energy, share, pace) in [(3500., 0.25, 0.), (-800., 0.4, 0.3), (0., 0.1, -0.2)] {
            let (fat, lean) = split(energy, share, pace);
            near(FAT_KCAL * fat + LEAN_KCAL * lean, energy);
            near(lean, share * (fat + lean) + pace / 7.);
        }
    }

    #[test]
    fn a_bulk_moves_g_towards_its_target() {
        let step = Step::new(SHARE, values::BULK_PACE, false);
        let mut c = Component { mean: ZERO, cov: [ZERO; N], log_weight: 0., past: Vec::new() };
        for _ in 0..28 {
            c = step.advance(c, true);
        }
        near(c.mean[G], values::BULK_PACE / 2.);
        near(step.advance(Component { mean: ZERO, ..c }, false).mean[G], 0.);
    }
}
