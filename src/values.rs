// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every constant of both models, in the order of the technical report's
//! Appendix A, "Frozen values". One value means both models use it. An SD is
//! one standard deviation, 1σ.
//!
//! All mass parameters here are in kilograms. LB converts the original
//! specifications to kg at compile time, without rounding the constants.

use crate::KG_PER_LB as LB;
const LB2: f64 = LB * LB;

// ---- Energy and tissue (report, Section 3.2) ----

/// The response to food, as a share of intake.
pub const TEF: f64 = 0.10;
/// The share of intake left after the response to food.
pub const NET: f64 = 1. - TEF;
/// Energy density of fat, ρ_F, in kcal/kg (9.4 kcal/g).
pub const FAT_KCAL: f64 = 9_400.;
/// Energy density of lean tissue, ρ_L, in kcal/kg (1.8 kcal/g).
pub const LEAN_KCAL: f64 = 1_800.;
/// The original model's lean share q of a lasting change in mass.
pub const SHARE: f64 = 0.25;
/// The revised model's share follows Forbes's curve, whose constant C is
/// 22.9 lb of fat, expressed in kg.
pub const FORBES: f64 = 22.9 * LB;
/// Smallest fat mass used in the share calculation, in kg.
pub const FORBES_FLOOR: f64 = LB;
/// Expenditure per kg of fat and per kg of lean, in kcal/day.
pub const FAT_COST: f64 = 4.66 / LB;
pub const LEAN_COST: f64 = 13.23 / LB;
/// Random walk of expenditure X, in kcal/day per root day.
pub const EXPENDITURE_WALK: f64 = 24.5;
/// SD of a day's departure u from usual intake, in kcal/day.
pub const DEPARTURE_SD: f64 = 300.;

/// Random walk of usual intake I, in kcal/day per root day: a slow walk of
/// 12.8 plus the equivalent of one 500 kcal/day shift every 56 days,
/// √(12.8² + 500²/56) = 68.0.
pub fn intake_walk() -> f64 {
    12.8_f64.hypot(500. * (1_f64 / 56.).sqrt())
}

// ---- Temporary weight and the lean-pace adjustment (Section 3.3) ----

/// H, food-related weight: kg per kcal/day of intake above the reference, and
/// the rate at which it gets there (a time constant of two days).
pub const FOOD_WEIGHT: f64 = 2.5 * LB / 1000.;
pub const FOOD_WEIGHT_RATE: f64 = 0.5;
/// S, slow temporary weight: decay rate per day and long-run SD in kg.
pub const SLOW_RATE: f64 = 0.1;
pub const SLOW_SD: f64 = 0.75 * LB;
/// Z, the day-to-day fluctuation: the share carried to the next morning and
/// the long-run SD in kg.
pub const DAILY_CARRY: f64 = 0.3;
pub const DAILY_SD: f64 = 0.7 * LB;
/// g, the lean-pace adjustment: half-life in days and long-run SD in kg/week.
pub const PACE_HALF_LIFE: f64 = 28.;
pub const PACE_SD: f64 = 0.20 * LB;
/// The original model's target for g during a marked bulk, in kg/week. The
/// revised model has none.
pub const BULK_PACE: f64 = 0.135 * LB;

// ---- Phase marks (Sections 3.4 and 4.4) ----

/// Usual energy balance on entering a marked phase: centre μ and SD σ, in
/// kcal/day.
pub const ENTER_CUT: (f64, f64) = (-500., 500.);
pub const ENTER_MAINTENANCE: (f64, f64) = (0., 525.);
pub const ENTER_BULK: (f64, f64) = (0., 250.);
/// A marked change of phase: the prior chance π of a reset and the share c of
/// the old balance that a reset keeps. Original, then revised (rule M).
pub const RESET: (f64, f64) = (0.75, 0.25);
pub const RESET_REVISED: (f64, f64) = (1., 0.);
/// Age in days at which reset histories are grouped.
pub const RESET_MEMORY: usize = 14;

// ---- Observations (Section 3.5) ----
// Each is (ordinary variance, extra variance of an occasional bad reading,
// chance of a bad reading).

/// Scale weight: 98% with SD 0.2 lb, 2% with variance 2.04 lb².
pub const SCALE: (f64, f64, f64) = (0.04 * LB2, 2. * LB2, 0.02);
/// Food total: 95% with SD 150 kcal, 5% with SD 900 kcal.
pub const FOOD: (f64, f64, f64) = (22500., 787500., 0.05);
/// Scan fat: variance at a controlled visit and otherwise, in kg². On 4% of
/// visits a further error of SD 3.3 lb.
pub const SCAN_CONTROLLED: f64 = 0.25 * LB2;
pub const SCAN_ORDINARY: f64 = LB2;
pub const SCAN_DISCORDANT_SD: f64 = 3.3 * LB;
pub const SCAN_DISCORDANT: f64 = 0.04;

// ---- Training, revised model only (Sections 4.2 and 4.3) ----

/// Nominal size A of a training block, in kg.
pub const BLOCK_TRAINED: f64 = 1.87 * LB;
pub const BLOCK_BEGINNER: f64 = 3.79 * LB;
/// 7λ·(2A/3), the pace in kg/week that a block adds on its first day, and
/// the SD that stands for 1.5 lb of eventual lean. The original rates were rounded
/// to six decimals in lb/week before conversion.
pub const BLOCK_PACE_TRAINED: f64 = 0.216031 * LB;
pub const BLOCK_PACE_BEGINNER: f64 = 0.437838 * LB;
pub const BLOCK_PACE_SD: f64 = 0.259930 * LB;
/// Half-life in days of lean gained in a block and of a lifter's protection.
pub const LEAN_HALF_LIFE: f64 = 28.;
/// Half-life in days of that lean once training stops.
pub const FADE_HALF_LIFE: f64 = 245.;

// ---- Prior distributions on the first morning (Section 3.6) ----

/// Fat F: mean and SD, in kg.
pub const PRIOR_FAT: (f64, f64) = (30. * LB, 40. * LB);
/// Reference mass T: mean in kg and variance in kg² (an SD of 100 lb).
pub const PRIOR_MASS: (f64, f64) = (177. * LB, 10_009. * LB2);
/// Expenditure X: mean and SD, in kcal/day.
pub const PRIOR_EXPENDITURE: (f64, f64) = (2520., 720.);
/// Usual balance D: SD in kcal/day around zero.
pub const PRIOR_BALANCE_SD: f64 = 525.;
/// Food-related weight H: SD in kg around zero. S, Z and g start at their
/// long-run SDs.
pub const PRIOR_FOOD_WEIGHT_SD: f64 = 2.5 * LB;

// ---- Computation and reporting (Sections 3.1 and 3.7) ----

/// How many of the latest scans, and of the latest food totals, keep their
/// ordinary and bad readings apart before the two are merged.
pub const ERROR_MEMORY: usize = 2;
/// Terms of the series that integrates one day.
pub const SERIES_TERMS: usize = 32;
/// The reported estimate is the median, and its 68% interval runs between
/// these percentiles.
pub const PERCENTILES: [f64; 3] = [0.15865, 0.5, 0.84135];
/// A body-fat percentage is reported only when each component's denominator
/// is at least this many SDs above zero.
pub const DENOMINATOR_SDS: f64 = 8.;
