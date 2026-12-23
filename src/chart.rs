// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The body fat estimates as a chart in the terminal.

use crate::csv::date;

/// Columns between the two ends of the axis, and the most mornings shown.
const WIDTH: usize = 48;
const LINES: usize = 20;

/// One line for a morning, evenly spaced and the latest always among them:
/// the median, its 1σ interval, and both drawn.
pub fn draw(points: &[[f64; 4]]) -> String {
    let every = points.len().div_ceil(LINES).max(1);
    let mut shown: Vec<_> = points.iter().rev().step_by(every).collect();
    shown.reverse();
    let low = shown.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min).floor();
    let high = shown.iter().map(|p| p[3]).fold(f64::NEG_INFINITY, f64::max).ceil();
    let column = |x: f64| ((x - low) / (high - low) * WIDTH as f64).round() as usize;

    let ends = [format!("{low}%"), format!("{high}%")];
    let mut out = format!("{:<12}{:>8}  {:<14}", "morning", "body fat", "1σ interval");
    out += &format!("{}{:>width$}\n", ends[0], ends[1], width = WIDTH + 1 - ends[0].len());
    for &&[day, from, median, to] in &shown {
        let mut line = vec![' '; WIDTH + 1];
        line[column(from)..=column(to)].fill('─');
        line[column(median)] = '●';
        let line: String = line.into_iter().collect();
        let interval = format!("{from:.1} to {to:.1}");
        out +=
            &format!("{:<12}{median:>7.1}%  {interval:<14}{}\n", date(day as i32), line.trim_end());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_ends_on_the_latest_morning() {
        let points: Vec<_> = (0..50).map(|d| [d as f64, 19.2, 20.0, 20.9]).collect();
        let chart = draw(&points);
        let lines: Vec<_> = chart.lines().collect();
        assert!(lines[0].ends_with("19%                                           21%"), "{chart}");
        assert_eq!(lines.len(), 1 + 17);
        let last = lines.last().unwrap();
        assert!(last.starts_with("1970-02-19     20.0%  19.2 to 20.9  "), "{last}");
        assert_eq!(last.matches('●').count(), 1);
    }
}
