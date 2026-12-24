// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The filter (report, Sections 3.4 and 3.7). What is known each morning is a
//! weighted mixture of normal components. Each day the filter
//!
//! 1. applies a marked change of phase, splitting each component into a
//!    reset and a continuation;
//! 2. carries each component over the day;
//! 3. conditions it on the morning's readings, splitting it by whether each
//!    reading was an ordinary or a bad one;
//! 4. merges components that describe the same history.

use crate::day::Step;
use crate::model::Model;
use crate::normal::Distribution;
use crate::observe::{condition, readings, Classes, Noise};
use crate::record::{Phase, Record};
use crate::state::{Component, Terms, EATEN, F, F0, FAT, G, MASS, N, S, SPENT, T0, W0, WEIGHT};
use crate::training::{self, Drive, Protection, Push};
use crate::values;
use crate::{Error, Result};

/// Components are kept apart by the days since their last reset, up to the
/// age at which reset histories are grouped.
const AGES: usize = values::RESET_MEMORY + 1;

/// The mixture, with one slot for each history that is kept apart: the age of
/// the last reset, and how the latest scans and food totals were read.
pub(crate) struct Bank {
    slots: Vec<Option<Component>>,
    scans: usize,
    foods: usize,
}

impl Bank {
    fn empty(scans: usize, foods: usize) -> Self {
        let scans = 1 << scans.min(values::SCAN_ERROR_MEMORY);
        let foods = 1 << foods.min(values::FOOD_ERROR_MEMORY);
        Self { slots: vec![None; AGES * scans * foods], scans, foods }
    }

    /// Add a component, merging it with the one that shares its history.
    fn add(&mut self, age: usize, classes: Classes, c: Component) {
        let class = (classes.scan % self.scans) * self.foods + classes.food % self.foods;
        match &mut self.slots[class * AGES + age.min(AGES - 1)] {
            Some(held) => held.merge(c),
            slot => *slot = Some(c),
        }
    }

    /// Each component with the age of its last reset and its error classes.
    fn histories(&self) -> impl Iterator<Item = (usize, Classes, &Component)> {
        self.slots.iter().enumerate().filter_map(|(i, c)| {
            let class = i / AGES;
            let classes =
                Classes { scan: class / self.foods % self.scans, food: class % self.foods };
            Some((i % AGES, classes, c.as_ref()?))
        })
    }

    pub fn components(&self) -> impl Iterator<Item = &Component> {
        self.slots.iter().flatten()
    }

    pub fn components_mut(&mut self) -> impl Iterator<Item = &mut Component> {
        self.slots.iter_mut().flatten()
    }

    /// The mean of fat mass, in kg.
    fn fat(&self) -> f64 {
        self.components().map(|c| c.log_weight.exp() * c.mean[F]).sum()
    }

    /// Copy this morning's fat, reference mass and scale weight into their
    /// saved entries, and start both energy totals from zero.
    fn keep_morning(&mut self) {
        for c in self.components_mut() {
            c.save(EATEN, &[]);
            c.save(SPENT, &[]);
            c.save(W0, WEIGHT);
            c.save(F0, FAT);
            c.save(T0, MASS);
        }
    }

    /// Scale the weights to sum to one.
    fn normalize(&mut self) -> Result<()> {
        let top = self.components().map(|c| c.log_weight).fold(f64::NEG_INFINITY, f64::max);
        let total = self.components().map(|c| (c.log_weight - top).exp()).sum::<f64>();
        let log_total = top + total.ln();
        if !log_total.is_finite() {
            return Err(Error::Numerical);
        }
        for c in self.components_mut() {
            c.log_weight -= log_total;
            if c.mean.iter().any(|x| !x.is_finite())
                || (0..N).any(|i| !c.cov[i][i].is_finite() || c.cov[i][i] < -1e-7)
            {
                return Err(Error::Numerical);
            }
        }
        Ok(())
    }
}

/// A day's step, worked out again only when the lean share has moved.
struct Steps {
    bulk_pace: f64,
    share: f64,
    fed: Option<Step>,
    fasted: Option<Step>,
}

impl Steps {
    fn get(&mut self, share: f64, fasted: bool) -> &Step {
        let bulk_pace = self.bulk_pace;
        if share != self.share {
            *self = Self { bulk_pace, share, fed: None, fasted: None };
        }
        let kept = if fasted { &mut self.fasted } else { &mut self.fed };
        kept.get_or_insert_with(|| Step::new(share, bulk_pace, fasted))
    }
}

/// What a model knows on the last morning of a record.
pub struct Fit {
    pub(crate) bank: Bank,
    /// A scan has reported fat, so fat is on a scanner's scale.
    anchored: bool,
    /// The lean share the next day would start from, and how much of it a
    /// lifter's protection leaves.
    pub(crate) share: f64,
    pub(crate) protection: f64,
}

impl Fit {
    pub(crate) fn distribution(&self, terms: Terms) -> Distribution {
        let part = |c: &Component| {
            let (mean, _, var) = c.project(terms);
            (c.log_weight.exp(), mean, var.max(0.).sqrt())
        };
        Distribution(self.bank.components().map(part).collect())
    }

    /// Fat mass this morning, in kg. `None` until a scan has reported fat.
    pub fn fat(&self) -> Option<Distribution> {
        self.anchored.then(|| self.distribution(FAT))
    }

    /// What a scan this morning would report for fat, with the scan's own
    /// error in it, at a controlled visit or otherwise. For a forecast,
    /// omit the scan being predicted before fitting the record. This
    /// distribution conditions on every scan that was supplied to the fit.
    pub fn scan_fat(&self, controlled: bool) -> Option<Distribution> {
        let mut out = Vec::new();
        for (w, m, s) in self.fat()?.0 {
            for (v, p) in Noise::scan(controlled).classes() {
                out.push((w * p, m, (s * s + v).sqrt()));
            }
        }
        Some(Distribution(out))
    }

    /// The scale weight expected this morning, in kg.
    pub fn weight(&self) -> Distribution {
        self.distribution(WEIGHT)
    }
}

impl Model {
    /// Filter a record through its last morning.
    pub fn fit(self, record: &Record) -> Result<Fit> {
        run(self, record, 0, |_, _| ())
    }
}

/// Filter a record through its last morning. Morning `since` is kept in the
/// state, so that a change from it to the last morning has its place in the
/// joint distribution. `each` sees the mixture of every morning in turn.
pub(crate) fn run(
    model: Model,
    record: &Record,
    since: usize,
    mut each: impl FnMut(usize, &mut Bank),
) -> Result<Fit> {
    model.check()?;
    let days = &record.days;
    if since >= days.len() {
        return Err(Error::Invalid("no such morning"));
    }
    if record.ambiguous_phase {
        return Err(Error::Invalid("the phase marks contradict each other"));
    }
    let phase = model.phases(record);
    let told = model.told();
    let lifts = told.is_some_and(|t| t.lifts);
    let drive = told.and_then(|t| t.block).and_then(|block| Drive::new(block, record));
    let (reset_chance, reset_carry) = model.reset();
    let mut steps =
        Steps { bulk_pace: model.bulk_pace(), share: values::SHARE, fed: None, fasted: None };
    let mut protection = Protection::NONE;
    let mut scanner = None;
    let (mut scans, mut foods) = (0, 0);
    let mut bank = Bank::empty(scans, foods);
    for (i, day) in days.iter().enumerate() {
        if let Some(scan) = day.scan.filter(|s| s.fat.is_some()) {
            scans += 1;
            if scanner.replace(scan.scanner).is_some_and(|first| first != scan.scanner) {
                return Err(Error::Invalid("fat scans must come from one scanner"));
            }
        }
        let yesterday = i.checked_sub(1);
        let readings = readings(yesterday.map(|j| &days[j]), day);
        foods += usize::from(readings.iter().any(|r| r.is_food()));
        let mut next = Bank::empty(scans, foods);
        if let Some(j) = yesterday {
            // A mark acts when the day just completed was in a different
            // known phase from the day before it.
            let marked = j >= 1
                && phase[j] != Phase::Unknown
                && phase[j - 1] != Phase::Unknown
                && phase[j] != phase[j - 1];
            let reset = if marked { reset_chance } else { 0. };
            let push = drive.map_or(Push::default(), |drive| drive.on(record.start + j as i32));
            if drive.is_some() {
                for c in bank.components_mut() {
                    c.mean[G] += push.pace;
                    c.cov[G][G] += push.variance;
                }
            }
            // The revised model sets the day's lean share from its own mean
            // fat this morning, which keeps the day linear.
            let share = match told {
                None => values::SHARE,
                Some(_) => {
                    let spared = protection.step(lifts && phase[j] == Phase::Cut);
                    training::share(bank.fat()) * spared
                }
            };
            let step = steps.get(share, days[j].fasted());
            for (age, classes, c) in bank.histories() {
                for (resets, chance) in [(false, 1. - reset), (true, reset)] {
                    if chance == 0. {
                        continue;
                    }
                    let mut start = c.clone();
                    if resets {
                        start = start.reset(phase[j], reset_carry);
                    }
                    if chance != 1. {
                        start.log_weight += chance.ln();
                    }
                    let age = if resets { 0 } else { age + 1 };
                    let mut arrived = step.advance(start, phase[j] == Phase::Bulk);
                    arrived.mean[S] += push.water;
                    condition(arrived, &readings, classes, &mut |c, classes| {
                        next.add(age, classes, c)
                    });
                }
            }
        } else {
            // The prior has no reset behind it. It starts in the oldest group.
            condition(Component::prior(), &readings, Classes::default(), &mut |c, classes| {
                next.add(AGES - 1, classes, c)
            });
        }
        next.normalize()?;
        if i == since {
            next.keep_morning();
        }
        each(i, &mut next);
        bank = next;
    }
    let protection = protection.now();
    let share = match told {
        None => values::SHARE,
        Some(_) => training::share(bank.fat()) * protection,
    };
    Ok(Fit { bank, anchored: scanner.is_some(), share, protection })
}
