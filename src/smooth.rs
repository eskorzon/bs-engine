// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hindsight: what later measurements say about an earlier morning.
//!
//! Each saved morning keeps its fat and reference mass, with their covariance
//! with the live state. Every later step and measurement then updates the
//! pair through that covariance. A pair never drives a transition or a
//! measurement, so pairs need no covariance with each other.

use crate::state::{dot, Component, Matrix, Terms, Vector, F, J, T};

/// The entries of the state that later days depend on.
const LIVE: usize = J + 1;

#[derive(Clone, Copy)]
pub(crate) struct Pair {
    mean: [f64; 2],
    cov: [[f64; 2]; 2],
    cross: [[f64; LIVE]; 2],
}

impl Pair {
    /// Fat and reference mass as they stand this morning.
    pub fn new(c: &Component) -> Self {
        let ids = [F, T];
        Self {
            mean: ids.map(|i| c.mean[i]),
            cov: ids.map(|i| ids.map(|j| c.cov[i][j])),
            cross: ids.map(|i| std::array::from_fn(|j| c.cov[i][j])),
        }
    }

    /// Means of fat and mass, then var(fat), cov(fat, mass) and var(mass).
    pub fn moments(&self) -> [f64; 5] {
        [self.mean[0], self.mean[1], self.cov[0][0], self.cov[0][1], self.cov[1][1]]
    }

    /// A live entry was overwritten by a linear combination of the state.
    pub fn replace(&mut self, i: usize, terms: Terms) {
        for row in &mut self.cross {
            row[i] = terms.iter().map(|&(j, a)| row[j] * a).sum();
        }
    }

    /// A day passed: the cross-covariance C becomes C Aᵀ. The day's noise is
    /// independent of saved mornings.
    pub fn advance(&mut self, a: &Matrix) {
        for row in &mut self.cross {
            *row = std::array::from_fn(|j| dot(&a[j][..LIVE], row));
        }
    }

    /// A measurement of `terms` arrived, with this covariance with the state,
    /// residual and predictive variance.
    pub fn observe(&mut self, terms: Terms, cov: &Vector, residual: f64, variance: f64) {
        let c = self.cross.map(|row| terms.iter().map(|&(j, a)| row[j] * a).sum::<f64>());
        for (i, &value) in c.iter().enumerate() {
            self.mean[i] += value * (residual / variance);
            let gain = value * (-1. / variance);
            for (p, y) in self.cov[i].iter_mut().zip(c) {
                *p += gain * y;
            }
            for (p, y) in self.cross[i].iter_mut().zip(cov) {
                *p += gain * y;
            }
        }
    }

    /// Two components merged. Both covariance blocks take in the spread
    /// between the components' means.
    pub fn merge(&mut self, other: &Self, weight: f64, delta: &Vector) {
        let d = [other.mean[0] - self.mean[0], other.mean[1] - self.mean[1]];
        for (i, &diff) in d.iter().enumerate() {
            self.mean[i] += weight * diff;
            let factor = (1. - weight) * diff;
            for (j, &x) in d.iter().enumerate() {
                self.cov[i][j] += weight * (other.cov[i][j] - self.cov[i][j] + factor * x);
            }
            for (j, &x) in delta[..LIVE].iter().enumerate() {
                self.cross[i][j] += weight * (other.cross[i][j] - self.cross[i][j] + factor * x);
            }
        }
    }
}
