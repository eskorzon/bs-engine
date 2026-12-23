// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Measurements (report, Section 3.5). Each reading is an ordinary one or,
//! now and then, a bad one, and the filter keeps both explanations.

use crate::normal::LOG_SQRT_TAU;
use crate::record::Day;
use crate::state::{rank_one, Component, Terms, FAT, INTAKE, WEIGHT};
use crate::values;

/// The error of one kind of reading: the ordinary variance, the extra
/// variance of a bad reading, and the chance of a bad one.
#[derive(Clone, Copy)]
pub(crate) struct Noise(f64, f64, f64);

impl Noise {
    const SCALE: Self = Self(values::SCALE.0, values::SCALE.1, values::SCALE.2);
    const FOOD: Self = Self(values::FOOD.0, values::FOOD.1, values::FOOD.2);

    /// A scan's fat, at a controlled visit or otherwise.
    pub fn scan(controlled: bool) -> Self {
        Self(
            if controlled { values::SCAN_CONTROLLED } else { values::SCAN_ORDINARY },
            values::SCAN_DISCORDANT_SD.powi(2),
            values::SCAN_DISCORDANT,
        )
    }

    /// Variance and prior chance of the ordinary reading, then of the bad one.
    pub fn classes(self) -> [(f64, f64); 2] {
        [(self.0, 1. - self.2), (self.0 + self.1, self.2)]
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Channel {
    Food,
    Scale,
    Scan,
}

/// One reading: what it measures, its value and its error.
#[derive(Clone, Copy)]
pub(crate) struct Reading {
    channel: Channel,
    terms: Terms<'static>,
    value: f64,
    noise: Noise,
}

impl Reading {
    pub fn is_food(&self) -> bool {
        self.channel == Channel::Food
    }
}

/// What a morning brings: yesterday's food total, then this morning's
/// weigh-in, then the fat of this morning's scan.
pub(crate) fn readings(yesterday: Option<&Day>, today: &Day) -> Vec<Reading> {
    let mut out = Vec::with_capacity(3);
    let mut add = |channel, terms, value, noise| out.push(Reading { channel, terms, value, noise });
    if let Some(kcal) = yesterday.and_then(Day::food_total) {
        add(Channel::Food, INTAKE, kcal, Noise::FOOD);
    }
    if let Some(weight) = today.weight {
        add(Channel::Scale, WEIGHT, weight, Noise::SCALE);
    }
    if let Some((fat, controlled)) = today.scan.and_then(|s| Some((s.fat?, s.controlled))) {
        add(Channel::Scan, FAT, fat, Noise::scan(controlled));
    }
    out
}

/// Which readings a component took as ordinary (0) or bad (1): one bit for
/// each scan and each food total, the newest in the low bit. A weigh-in's two
/// explanations are merged the same morning.
#[derive(Clone, Copy, Default)]
pub(crate) struct Classes {
    pub scan: usize,
    pub food: usize,
}

/// Condition a component on a morning's readings, one at a time. Each reading
/// splits it in two, so a morning yields at most eight. Every branch is
/// weighted by how well it predicted the reading.
pub(crate) fn condition(
    c: Component,
    readings: &[Reading],
    history: Classes,
    emit: &mut impl FnMut(Component, Classes),
) {
    let Some((&Reading { channel, terms, value, noise }, rest)) = readings.split_first() else {
        return emit(c, history);
    };
    let (mean, cov, var) = c.project(terms);
    for (class, ((error, prior), mut next)) in
        noise.classes().into_iter().zip([c.clone(), c]).enumerate()
    {
        let v = var + error;
        let r = value - mean;
        for pair in &mut next.past {
            pair.observe(terms, &cov, r, v);
        }
        next.log_weight += prior.ln() - LOG_SQRT_TAU - 0.5 * (v.ln() + r * r / v);
        for (m, k) in next.mean.iter_mut().zip(cov) {
            *m += k * (r / v);
        }
        rank_one(&mut next.cov, &cov, -1. / v);
        let mut id = history;
        match channel {
            Channel::Scan => id.scan = (history.scan << 1) | class,
            Channel::Food => id.food = (history.food << 1) | class,
            Channel::Scale => (),
        }
        condition(next, rest, id, emit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::day::Step;
    use crate::state::{H, J, N, ZERO};

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-8 * (1. + a.abs() + b.abs()), "{a} versus {b}");
    }

    /// With the state known exactly, a food total of 3,100 against a usual
    /// 2,800 meets the day's departure alone: 300² against 150² pulls the
    /// estimate four fifths of the way, and food-related weight goes with it.
    #[test]
    fn a_food_total_updates_the_days_intake_and_the_weight_it_carries() {
        let mut known = Component::prior();
        known.cov = [ZERO; N];
        // The intake walk is small beside the day's departure.
        let day = Step::new(values::SHARE, 0., false).advance(known, false);
        let mut out = Vec::new();
        let food =
            Reading { channel: Channel::Food, terms: INTAKE, value: 3100., noise: Noise::FOOD };
        condition(day.clone(), &[food], Classes::default(), &mut |c, id| out.push((c, id)));
        assert_eq!(out.len(), 2);
        let (ordinary, bad) = (&out[0], &out[1]);
        assert_eq!((ordinary.1.food, bad.1.food), (0, 1));
        let prior = day.cov[J][J];
        close(ordinary.0.mean[J], 2800. + 300. * prior / (prior + 22500.));
        close(ordinary.0.cov[J][J], prior * 22500. / (prior + 22500.));
        close(bad.0.cov[J][J], prior * 810000. / (prior + 810000.));
        assert!(ordinary.0.mean[H] > day.mean[H] && ordinary.0.log_weight > bad.0.log_weight);
    }
}
