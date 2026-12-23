// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Both models are frozen. These tests hold the engine to what the models
//! computed when they were frozen, on made-up records. The numbers in the two
//! text files are never recorded again. A model that moves them is a new
//! version.

/// Every number in a reply, and the reply with its numbers taken out.
fn numbers(reply: &str) -> (Vec<f64>, String) {
    let mut values = Vec::new();
    let mut shape = String::new();
    let mut rest = reply;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit() || c == '-') {
        let end = rest[start..]
            .find(|c: char| !(c.is_ascii_digit() || "-.e".contains(c)))
            .map_or(rest.len(), |n| start + n);
        match rest[start..end].parse() {
            Ok(value) => {
                values.push(value);
                shape.push_str(&rest[..start]);
                shape.push('#');
            }
            Err(_) => shape.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    (values, shape + rest)
}

/// `frozen.txt` holds what the research build of each model forecast for the
/// fat that a scan would report on the last morning of a record: the 2.5th,
/// 15.865th, 50th, 84.135th and 97.5th percentiles, in lb.
///
/// A case is a name, one line of forecasts for each model that has them, the
/// cutoff with the options, and the record. The research program was given a
/// few of the records in another form, with the phase of every day written
/// out. For the original model, which reads the two forms differently, that
/// form is a case of its own.
#[test]
fn forecasts_what_the_research_builds_did() {
    let mut forecasts = 0;
    for case in include_str!("frozen.txt").trim_end().split("\n\n") {
        let mut lines = case.lines();
        let name = lines.next().unwrap();
        let mut frozen = Vec::new();
        let asked = loop {
            let line = lines.next().unwrap();
            match line.split_once('\t') {
                Some((model @ ("0.1.3" | "0.1.4"), numbers)) => frozen.push((model, numbers)),
                _ => break line,
            }
        };
        let record: Vec<_> = lines.collect();
        for (model, frozen) in frozen {
            // The original model takes no training marks.
            let mark = |o: &&str| ["lifts", "cut_begins"].contains(o) || o.starts_with("block=");
            let options: Vec<_> =
                asked.split('\t').filter(|o| model == "0.1.4" || !mark(o)).collect();
            let request =
                format!("{model}\t{}\tunits=lb\n{}", options.join("\t"), record.join("\n"));
            let reply = bs_engine::run(&request);
            let fat = reply.split_once(r#""visit":{"fat":"#).unwrap_or_else(|| panic!("{reply}")).1;
            let (fat, _) = numbers(fat.split_once(']').unwrap().0);
            let frozen: Vec<f64> = frozen.split('\t').map(|x| x.parse().unwrap()).collect();
            assert_eq!((fat.len(), frozen.len()), (5, 5));
            // A millionth of a body-fat point, at 150 lb or more.
            for (a, b) in fat.iter().zip(&frozen) {
                assert!((a - b).abs() < 1.5e-6, "{name}, {model}: {a} vs {b}");
            }
            let kg_request = format!("{model}\t{}\n{}", options.join("\t"), metric_record(&record));
            let kg_reply = bs_engine::run(&kg_request);
            let (kg, _) = numbers(kg_reply.split_once(r#""visit":{"fat":"#).unwrap().1);
            assert_eq!(kg.len(), 5);
            for (a, b) in kg.iter().zip(fat) {
                assert!((a - b * bs_engine::KG_PER_LB).abs() < 1e-10, "{name}, {model}");
            }
            forecasts += 1;
        }
    }
    assert_eq!(forecasts, 72);
}

/// `replies.txt` holds whole replies as the engine gave them when the models
/// were frozen: estimates morning by morning, this morning's joint estimate,
/// hindsight, and each way of having nothing to report. A case is a name, the
/// reply and the request.
#[test]
fn replies_as_it_did_when_the_models_were_frozen() {
    let cases: Vec<_> = include_str!("replies.txt").trim_end().split("\n\n").collect();
    assert_eq!(cases.len(), 8);
    for case in cases {
        let (name, rest) = case.split_once('\n').unwrap();
        let (frozen, request) = rest.split_once('\n').unwrap();
        // The reference input and output were recorded in pounds. Keep both
        // fixtures intact, accounting for the new unit label in the reply.
        let request = request.replacen('\n', "\tunits=lb\n", 1);
        let reply = bs_engine::run(&request);
        let units = r#""units":"lb","#;
        assert_eq!(reply.contains(units), !frozen.starts_with(r#"{"error""#), "{name}");
        let (got, shape) = numbers(&reply.replacen(units, "", 1));
        let (want, frozen_shape) = numbers(frozen);
        assert_eq!(shape, frozen_shape, "{name}");
        // The last digits of an exponential differ from one platform to the next.
        for (a, b) in got.iter().zip(&want) {
            assert!((a - b).abs() <= 1e-9 * (1. + b.abs()), "{name}: {a} vs {b}");
        }
    }
}

/// Convert only the weigh-in and four scan columns. Food, phase, day,
/// scanner and controlled status must enter both runs unchanged.
fn metric_record(rows: &[&str]) -> String {
    rows.iter()
        .map(|row| {
            row.split('\t')
                .enumerate()
                .map(|(i, field)| {
                    if matches!(i, 1 | 4..=7) && field != "-" {
                        (field.parse::<f64>().unwrap() * bs_engine::KG_PER_LB).to_string()
                    } else {
                        field.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn one_record_one_unit() {
    for bad in ["units=", "units=g", "units=kg\tunits=lb", "units=lb\tunits=lb"] {
        let reply = bs_engine::run(&format!("0.1.4\t7\t{bad}"));
        assert!(reply.contains(r#""error""#), "{reply}");
    }
    let rows = (0..=14)
        .map(|day| {
            let scan = if day == 0 { "cut\t34\t6\t140\t180" } else { "-\t-\t-\t-\t-" };
            format!("{day}\t180\t2222\t{scan}\t1\tA")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let metric = metric_record(&rows.lines().collect::<Vec<_>>());
    for model in ["0.1.3", "0.1.4"] {
        let header = format!("{model}\t14\tstate=7\tvisit=true");
        let kg = bs_engine::run(&format!("{header}\n{metric}"));
        assert_eq!(kg, bs_engine::run(&format!("{header}\tunits=kg\n{metric}")));
        let lb = bs_engine::run(&format!("{header}\tunits=lb\n{rows}"));
        assert!(kg.contains(r#""units":"kg""#) && lb.contains(r#""units":"lb""#));
        // Equal percentiles of body fat in percent, regardless of the mass unit.
        let points = |s: &str| {
            s.split_once(r#""points":"#).unwrap().1.split_once(r#","state":"#).unwrap().0.to_owned()
        };
        assert_eq!(points(&kg), points(&lb));
        check_joint_units(&kg, &lb, "recent", &bs_engine::RECENT);
        check_joint_units(&kg, &lb, "since", &bs_engine::SINCE);
        let visit = |s: &str| numbers(s.split_once(r#""visit":{"fat":"#).unwrap().1).0;
        let (a, b) = (visit(&kg), visit(&lb));
        assert_eq!((a.len(), b.len()), (5, 5));
        for (k, p) in a.iter().zip(b) {
            assert!((k - p * bs_engine::KG_PER_LB).abs() < 1e-12);
        }
    }
}

/// Check both axes of every covariance. In particular, the expenditure E
/// keeps its own variance, while covariance with a mass scales once.
fn check_joint_units(kg: &str, lb: &str, key: &str, quantities: &[bs_engine::Quantity]) {
    let values = |reply: &str| {
        let joint = reply.split_once(&format!(r#""{key}":"#)).unwrap().1;
        let fields = joint.split_once(r#""mean":"#).unwrap().1.split_once('}').unwrap().0;
        numbers(fields).0
    };
    let factor = |q: &bs_engine::Quantity| if q.name == "E" { 1. } else { bs_engine::KG_PER_LB };
    let (a, b) = (values(kg), values(lb));
    let n = quantities.len();
    assert_eq!((a.len(), b.len()), (n + n * n, n + n * n));
    let same = |i: usize, scale: f64| {
        assert!((a[i] - b[i] * scale).abs() < 1e-12 * (1. + a[i].abs()), "{key}[{i}]");
    };
    for (i, x) in quantities.iter().enumerate() {
        same(i, factor(x));
        for (j, y) in quantities.iter().enumerate() {
            same(n + i * n + j, factor(x) * factor(y));
        }
    }
}
