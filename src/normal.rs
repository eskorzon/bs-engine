// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The normal distribution, and a scalar mixture of normals: the form in
//! which the filter knows any one quantity.

/// ln √(2π).
pub(crate) const LOG_SQRT_TAU: f64 = 0.9189385332046727;

/// ln P(Z > z) for a standard normal Z: a series near zero and a continued
/// fraction in the tails, in log space so that a far tail keeps its digits.
pub(crate) fn log_survival(z: f64) -> f64 {
    let log_pdf = -LOG_SQRT_TAU - 0.5 * z * z;
    if z.abs() <= 3. {
        let (mut sum, mut term) = (z, z);
        for i in 1..90 {
            term *= z * z / ((2 * i + 1) as f64);
            sum += term;
            if term.abs() <= sum.abs() * 1e-16 {
                break;
            }
        }
        (0.5 - log_pdf.exp() * sum).ln()
    } else {
        let mut t = z.abs();
        for i in (1..=64).rev() {
            t = z.abs() + i as f64 / t;
        }
        if z > 0. {
            log_pdf - t.ln()
        } else {
            (-(log_pdf.exp() / t)).ln_1p()
        }
    }
}

/// A mixture of normal distributions of one quantity: the weight, mean and SD
/// of each component.
#[derive(Clone, Debug)]
pub struct Distribution(pub(crate) Vec<(f64, f64, f64)>);

impl Distribution {
    pub fn mean(&self) -> f64 {
        self.0.iter().map(|&(w, m, _)| w * m).sum()
    }

    /// The SD, with the spread between the components' means in it.
    pub fn sd(&self) -> f64 {
        let center = self.mean();
        self.0.iter().map(|&(w, m, s)| w * ((m - center).powi(2) + s * s)).sum::<f64>().sqrt()
    }

    /// P(value ≤ x).
    pub fn cdf(&self, x: f64) -> f64 {
        self.0
            .iter()
            .map(|&(w, m, s)| {
                let p = if s == 0. {
                    if x >= m {
                        1.
                    } else {
                        0.
                    }
                } else {
                    log_survival((m - x) / s).exp()
                };
                w * p
            })
            .sum::<f64>()
            .clamp(0., 1.)
    }

    /// The 2.5th, 15.865th, 50th, 84.135th and 97.5th percentiles: the median
    /// with its central 68.27% and 95% intervals.
    pub fn quantiles(&self) -> [f64; 5] {
        let lo = self.0.iter().map(|&(_, m, s)| m - 3. * s).fold(f64::INFINITY, f64::min);
        let hi = self.0.iter().map(|&(_, m, s)| m + 3. * s).fold(f64::NEG_INFINITY, f64::max);
        [0.025, 0.15865, 0.5, 0.84135, 0.975].map(|p| {
            let (mut a, mut b) = (lo, hi);
            for _ in 0..50 {
                let mid = (a + b) / 2.;
                if self.cdf(mid) < p {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            b
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_matches_known_values_and_its_own_symmetry() {
        for (z, p) in [(0., 0.5), (1., 0.158655253931457), (-2., 0.977249868051821)] {
            assert!((log_survival(z).exp() - p).abs() < 1e-14, "{z}");
        }
        for z in [0.3, 2.9, 3.1, 6., 12.] {
            let both = log_survival(z).exp() + log_survival(-z).exp();
            assert!((both - 1.).abs() < 1e-14, "{z}");
        }
        assert!((log_survival(40.) + 804.608442013754).abs() < 1e-9);
    }

    #[test]
    fn quantiles_invert_the_cdf_of_a_mixture() {
        let d = Distribution(vec![(0.7, 30., 2.), (0.3, 36., 0.5)]);
        assert!((d.mean() - 31.8).abs() < 1e-12);
        let spread = 0.7 * (1.8_f64.powi(2) + 4.) + 0.3 * (4.2_f64.powi(2) + 0.25);
        assert!((d.sd() - spread.sqrt()).abs() < 1e-12);
        for (x, p) in d.quantiles().into_iter().zip([0.025, 0.15865, 0.5, 0.84135, 0.975]) {
            assert!((d.cdf(x) - p).abs() < 1e-9);
        }
    }
}
