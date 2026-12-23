// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The filter uses kilograms, kcal and days. A change of mass units also
//! changes mass rates and the corresponding rows and columns of a covariance.

use crate::Error;

/// Kilograms in one international pound, by definition.
pub const KG_PER_LB: f64 = 0.453_592_37;

/// Mass unit for the whole input record and the corresponding text reply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Kilograms,
    Pounds,
}

impl Units {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Kilograms => "kg",
            Self::Pounds => "lb",
        }
    }

    /// Convert a mass or mass rate in these units to kg or kg/week.
    pub fn to_kg(self, mass: f64) -> f64 {
        match self {
            Self::Kilograms => mass,
            Self::Pounds => mass * KG_PER_LB,
        }
    }

    /// Express a mass or mass rate from the filter in the selected unit.
    pub fn mass(self, kg: f64) -> f64 {
        match self {
            Self::Kilograms => kg,
            Self::Pounds => kg / KG_PER_LB,
        }
    }
}

impl std::str::FromStr for Units {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s {
            "kg" | "metric" => Ok(Self::Kilograms),
            "lb" | "imperial" => Ok(Self::Pounds),
            _ => Err(Error::Invalid("units must be kg or lb")),
        }
    }
}
