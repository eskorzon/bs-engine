// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two models that estimate a person's body fat on every morning between
//! body composition scans, from daily weigh-ins, food totals and phase marks.
//!
//! * The original model, version 0.1.3.
//! * The revised model, version 0.1.4.
//!
//! Both are specified in the technical report in `science/`. The code follows
//! it section by section:
//!
//! | Report                                  | Module       |
//! |-----------------------------------------|--------------|
//! | 2 Inputs and notation                   | [`record`], `state` |
//! | 3.1 The reported quantity               | `report`     |
//! | 3.2 Energy and its split, 3.3 Dynamics  | `day`        |
//! | 3.4 Phase marks                         | `state`, `filter` |
//! | 3.5 Observations                        | `observe`    |
//! | 3.6 Priors                              | `state`      |
//! | 3.7 Inference                           | `filter`, `smooth` |
//! | 4 The revised model                     | `model`, `training` |
//! | Appendix A, Frozen values               | [`values`]   |
//!
//! A request and its reply are text (`wire`), and `interface.json` describes
//! every member of a reply. Both are written from one set of declarations
//! (`json`).
//!
//! Mass is in kg, energy in kcal, and a calendar day is a count of days
//! since 1970-01-01. Use `units=lb` in a text request or [`Units::Pounds`]
//! with [`Record::screen_in`] for an input record in pounds.
//!
//! ```
//! use bs_engine::{Model, Record, Row, Scan};
//!
//! // Sixty mornings of weigh-ins, with a scan on the first.
//! let mut rows: Vec<Row> = (0..60)
//!     .map(|day| Row { day, weight: Some(82. - 0.025 * day as f64), ..Row::default() })
//!     .collect();
//! rows[0].scan = Some(Scan { fat: Some(16.), ..Scan::default() });
//!
//! let record = Record::screen(&rows, 59)?;
//! let series = Model::Original.series(&record, false)?;
//! let [day, low, median, high] = *series.points.last().unwrap();
//! assert_eq!(day, 59.);
//! assert!(low < median && median < high);
//! # Ok::<(), bs_engine::Error>(())
//! ```
#![deny(unsafe_code)]

mod day;
mod filter;
mod json;
mod model;
mod normal;
mod observe;
pub mod record;
mod report;
mod smooth;
mod state;
mod training;
mod units;
pub mod values;
#[cfg(target_arch = "wasm32")]
mod wasm;
mod wire;

pub use filter::Fit;
pub use model::{Model, Told};
pub use normal::Distribution;
pub use record::{Day, Exclusion, Phase, Record, Row, Scan};
pub use report::{Joint, Morning, Quantity, Series, RECENT, SINCE};
pub use training::{After, Block};
pub use units::{Units, KG_PER_LB};
pub use wire::{estimates, interface, run};

/// The engine's version, which follows Semantic Versioning. It is the version
/// of the interface: the request, the reply, this crate's API and the
/// WebAssembly exports (README, "Versions"). A model has a version of its
/// own, [`Model::version`], which names what the model computes.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The request or the record cannot be used, and why.
    Invalid(&'static str),
    /// The arithmetic broke down. No estimate is given.
    Numerical,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid(why) => why,
            Self::Numerical => "numerical failure",
        })
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
