// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every constant of both models, in the order of the technical report's
//! Appendix A, "Frozen values". One value means both models use it. An SD is
//! one standard deviation, 1σ.
//!
//! Masses are in kg, energy in kcal and time in days unless stated otherwise.
//! These metric values preserve the reference forecasts at full precision.
//! The number of digits reflects reproducibility, not biological precision.
//! Input and output unit conversion lives in the units module.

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
/// C in the revised model's lean fraction C / (C + F), in kg of fat.
pub const FORBES: f64 = 10.387_265_273;
/// Smallest fat mass used in the share calculation, in kg.
pub const FORBES_FLOOR: f64 = 0.453_592_37;
/// β_F and β_L, the change in expenditure per kg of tissue, in kcal/(kg·day).
/// Resting plus activity costs give about 43 and 122 kJ/(kg·day).
/// Dividing by 4.184 kJ/kcal gives about 10.28 and 29.16 kcal/(kg·day).
/// The model retains the coefficients fixed after rounding (Appendix E).
pub const FAT_COST: f64 = 10.273_541_417_815_295;
pub const LEAN_COST: f64 = 29.167_157_287_059_304;
/// Random walk of expenditure X, in kcal/day per root day.
pub const EXPENDITURE_WALK: f64 = 24.5;
/// SD of a day's departure u from usual intake, in kcal/day.
pub const DEPARTURE_SD: f64 = 300.;

/// Random walk of usual intake I, in kcal/day per root day: a slow walk of
/// 12.8 plus the equivalent of one 500 kcal/day shift every 56 days,
/// √(12.8² + 500²/56) = 68.0.
pub fn intake_walk() -> f64 {
    const SLOW: f64 = 12.8;
    const SHIFT_SD: f64 = 500.;
    const DAYS_PER_SHIFT: f64 = 56.;
    SLOW.hypot(SHIFT_SD * (1. / DAYS_PER_SHIFT).sqrt())
}

// ---- Temporary weight and the lean-pace adjustment (Section 3.3) ----

/// H, food-related weight. A sustained 1,000 kcal/day difference from the
/// reference changes the target by 1.134 kg. Gain in kg/(kcal/day).
pub const FOOD_WEIGHT: f64 = 0.001_133_980_925;
/// Rate per day, reciprocal of the two-day time constant.
pub const FOOD_WEIGHT_RATE: f64 = 0.5;
/// S, slow temporary weight: decay rate per day and long-run SD in kg.
pub const SLOW_RATE: f64 = 0.1;
pub const SLOW_SD: f64 = 0.340_194_277_5;
/// Z, the day-to-day fluctuation: the share carried to the next morning and
/// the long-run SD in kg.
pub const DAILY_CARRY: f64 = 0.3;
pub const DAILY_SD: f64 = 0.317_514_659;
/// g, the lean-pace adjustment: half-life in days and long-run SD in kg/week.
pub const PACE_HALF_LIFE: f64 = 28.;
pub const PACE_SD: f64 = 0.090_718_474;
/// The original model's target for g during a marked bulk, in kg/week. The
/// revised model has none.
pub const BULK_PACE: f64 = 0.061_234_969_95;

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

/// Scale weight. Prior probabilities of 98% for the narrow error (SD 0.091 kg)
/// and 2% for the wide error (SD 0.648 kg). Store both variances in kg².
pub const SCALE: (f64, f64, f64) = {
    let sd_kg = 0.090_718_474;
    let extra_variance_kg2 = 0.411_492_076_244_433_85;
    (sd_kg * sd_kg, extra_variance_kg2, 0.02)
};
/// Food total. SDs of 150 and 900 kcal, variances in kcal².
pub const FOOD: (f64, f64, f64) = (150. * 150., 900. * 900. - 150. * 150., 0.05);
/// Scan fat variances (kg²) at controlled and ordinary visits.
pub const SCAN_CONTROLLED: f64 = 0.226_796_185 * 0.226_796_185;
pub const SCAN_ORDINARY: f64 = 0.453_592_37 * 0.453_592_37;
/// Additional SD (kg) and prior probability of the wider scan error.
pub const SCAN_DISCORDANT_SD: f64 = 1.496_854_821;
pub const SCAN_DISCORDANT: f64 = 0.04;

// ---- Training, revised model only (Sections 4.2 and 4.3) ----

/// Nominal size A of a training block, in kg.
pub const BLOCK_TRAINED: f64 = 0.848_217_731_9;
pub const BLOCK_BEGINNER: f64 = 1.719_115_082_3;
/// Share of A attributed to reversible weight in fat-equivalent units.
pub const BLOCK_WATER_SHARE: f64 = 1. / 3.;
/// The programmed training response and the stochastic residuals have
/// separate rates. The equality of their defaults in 0.1.4 is a design choice.
pub const BLOCK_LEAN_HALF_LIFE: f64 = 28.;
/// Time constants in days of the rise during a block and drain after it.
pub const BLOCK_WATER_RISE_DAYS: f64 = 10.;
pub const BLOCK_WATER_DRAIN_DAYS: f64 = 10.;
/// Half-lives in days of the cut multiplier and of its gap to one at recovery.
pub const CUT_HALF_LIFE: f64 = 28.;
pub const RECOVERY_HALF_LIFE: f64 = 28.;
/// Compatibility name for the cut half-life returned by the text interface.
pub const LEAN_HALF_LIFE: f64 = CUT_HALF_LIFE;
/// Prior SD of the integrated extra lean mass (kg), added once at onset.
pub const BLOCK_LEAN_SD: f64 = 0.680_388_555;
/// Reference rounding increment for a block mass (kg) or weekly pace (kg/week).
pub const BLOCK_RESOLUTION: f64 = 4.535_923_7e-7;

// Integrated mass (kg) × rate (1/day) × 7 days/week = onset pace (kg/week).
// Round positive rates in a const context on the minimum supported Rust.
const fn block_rate(amount_kg: f64, half_life_days: f64) -> f64 {
    let per_day = std::f64::consts::LN_2 / half_life_days;
    let kg_per_week = amount_kg * per_day * 7.;
    ((kg_per_week / BLOCK_RESOLUTION + 0.5) as u64 as f64) * BLOCK_RESOLUTION
}
/// Initial nominal rate (kg/week) of the programmed lean response.
pub const BLOCK_PACE_TRAINED: f64 =
    block_rate(BLOCK_TRAINED * (1. - BLOCK_WATER_SHARE), BLOCK_LEAN_HALF_LIFE);
pub const BLOCK_PACE_BEGINNER: f64 =
    block_rate(BLOCK_BEGINNER * (1. - BLOCK_WATER_SHARE), BLOCK_LEAN_HALF_LIFE);
/// Random deviations decay with the background rate. This converts the
/// specified integrated SD to the SD of a one-time change in g.
pub const BLOCK_PACE_SD: f64 = block_rate(BLOCK_LEAN_SD, PACE_HALF_LIFE);
/// Half-life in days of that lean once training stops.
pub const FADE_HALF_LIFE: f64 = 245.;

// ---- Prior distributions on the first morning (Section 3.6) ----

/// Fat F: mean and SD, in kg.
pub const PRIOR_FAT: (f64, f64) = (13.607_771_1, 18.143_694_8);
/// Reference mass T, mean in kg and variance in kg² (SD 45.38 kg).
pub const PRIOR_MASS: (f64, f64) = (80.285_849_49, 2_059.312_095_565_269_4);
/// Expenditure X: mean and SD, in kcal/day.
pub const PRIOR_EXPENDITURE: (f64, f64) = (2520., 720.);
/// Usual balance D: SD in kcal/day around zero.
pub const PRIOR_BALANCE_SD: f64 = 525.;
/// Starting deviations are centred at zero. Changing a long-run SD must
/// not silently change the assumed uncertainty on the first morning.
/// Initial SDs of H, S and Z (kg) and g (kg/week).
pub const PRIOR_FOOD_WEIGHT_SD: f64 = 1.133_980_925;
pub const PRIOR_SLOW_SD: f64 = 0.340_194_277_5;
pub const PRIOR_DAILY_SD: f64 = 0.317_514_659;
pub const PRIOR_PACE_SD: f64 = 0.090_718_474;
/// Initial means for H, S and Z (kg) and g (kg/week).
pub const PRIOR_FOOD_WEIGHT: f64 = 0.;
pub const PRIOR_SLOW: f64 = 0.;
pub const PRIOR_DAILY: f64 = 0.;
pub const PRIOR_PACE: f64 = 0.;
/// Initial usual energy balance, kcal/day.
pub const PRIOR_BALANCE: f64 = 0.;

// ---- Computation and reporting (Sections 3.1 and 3.7) ----

/// How many of the latest scans, and of the latest food totals, keep their
/// ordinary and bad readings apart before the two are merged.
pub const SCAN_ERROR_MEMORY: usize = 2;
pub const FOOD_ERROR_MEMORY: usize = 2;
/// Compatibility name for the original shared error memory.
pub const ERROR_MEMORY: usize = SCAN_ERROR_MEMORY;
/// Terms of the series that integrates one day.
pub const SERIES_TERMS: usize = 32;
/// The reported estimate is the median, and its 68% interval runs between
/// these percentiles.
pub const PERCENTILES: [f64; 3] = [0.15865, 0.5, 0.84135];
/// A body-fat percentage is reported only when each component's denominator
/// is at least this many SDs above zero.
pub const DENOMINATOR_SDS: f64 = 8.;
