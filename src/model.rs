// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The two models (report, Table "What changes between the two models").
//! Everything not named here is the same in both: the energy equations, the
//! temporary weight, the measurement errors, the priors and the filter.

use crate::record::{Phase, Record};
use crate::training::Block;
use crate::values;
use crate::Result;

/// What the revised model is told besides the daily record. Each is a mark,
/// never an inference: a cut is not read from weight loss, and harder
/// training is not read from anything.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    /// The person does resistance training, which protects lean tissue
    /// during a marked cut.
    pub lifts: bool,
    /// A marked block of new or harder training.
    pub block: Option<Block>,
    /// The cut marked on the record's first day is known to have begun that
    /// day (rule S).
    pub cut_begins: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Model {
    /// Version 0.1.3_c.
    Original,
    /// Version 0.1.4.
    Revised(Told),
}

impl Model {
    /// The models' versions, as a request and a reply give them.
    pub const ORIGINAL: &'static str = "0.1.3_c";
    pub const REVISED: &'static str = "0.1.4";

    pub fn version(self) -> &'static str {
        match self {
            Self::Original => Self::ORIGINAL,
            Self::Revised(_) => Self::REVISED,
        }
    }

    pub(crate) fn told(self) -> Option<Told> {
        match self {
            Self::Original => None,
            Self::Revised(told) => Some(told),
        }
    }

    /// At a marked change of phase: the prior chance of a reset of the usual
    /// energy balance, and the share of the old balance that a reset keeps.
    pub(crate) fn reset(self) -> (f64, f64) {
        match self {
            Self::Original => values::RESET,
            Self::Revised(_) => values::RESET_REVISED,
        }
    }

    /// The target of the lean-pace adjustment during a marked bulk, in
    /// lb/week.
    pub(crate) fn bulk_pace(self) -> f64 {
        match self {
            Self::Original => values::BULK_PACE,
            Self::Revised(_) => 0.,
        }
    }

    /// The phase of each day as the model takes it. The original model takes
    /// the marks as they are. The revised model takes a day with no mark as
    /// maintenance. Under rule S it takes the first day as maintenance too,
    /// so that the cut is entered like any other marked change.
    pub(crate) fn phases(self, record: &Record) -> Vec<Phase> {
        let mut phases: Vec<Phase> = record.days.iter().map(|day| day.phase).collect();
        let Self::Revised(told) = self else { return phases };
        for phase in &mut phases {
            if *phase == Phase::Unknown {
                *phase = Phase::Maintenance;
            }
        }
        if let [first, Phase::Cut, ..] = phases.as_mut_slice() {
            if told.cut_begins && *first == Phase::Cut {
                *first = Phase::Maintenance;
            }
        }
        phases
    }

    pub(crate) fn check(self) -> Result<()> {
        self.told().and_then(|told| told.block).map_or(Ok(()), Block::check)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Day;
    use Phase::{Bulk, Cut, Maintenance, Unknown};

    #[test]
    fn each_model_reads_the_marks_its_own_way() {
        let record = |phases: &[Phase]| Record {
            days: phases.iter().map(|&phase| Day { phase, ..Day::default() }).collect(),
            ..Record::default()
        };
        let revised = |cut_begins| Model::Revised(Told { cut_begins, ..Told::default() });
        let marks = record(&[Cut, Cut, Unknown, Bulk]);
        assert_eq!(Model::Original.phases(&marks), [Cut, Cut, Unknown, Bulk]);
        assert_eq!(revised(false).phases(&marks), [Cut, Cut, Maintenance, Bulk]);
        assert_eq!(revised(true).phases(&marks), [Maintenance, Cut, Maintenance, Bulk]);
        // Rule S is for a cut that runs on from the first day.
        assert_eq!(revised(true).phases(&record(&[Cut, Bulk])), [Cut, Bulk]);
        assert_eq!(revised(true).phases(&record(&[Unknown, Cut])), [Maintenance, Cut]);
        assert_eq!(revised(true).phases(&record(&[Cut])), [Cut]);
    }
}
