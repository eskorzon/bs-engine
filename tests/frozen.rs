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
                Some((model @ ("0.1.3_c" | "0.1.4"), numbers)) => frozen.push((model, numbers)),
                _ => break line,
            }
        };
        let record: Vec<_> = lines.collect();
        for (model, frozen) in frozen {
            // The original model takes no training marks.
            let mark = |o: &&str| ["lifts", "cut_begins"].contains(o) || o.starts_with("block=");
            let options: Vec<_> =
                asked.split('\t').filter(|o| model == "0.1.4" || !mark(o)).collect();
            let request = format!("{model}\t{}\n{}", options.join("\t"), record.join("\n"));
            let reply = bs_engine::run(&request);
            let fat = reply.split_once(r#""visit":{"fat":"#).unwrap_or_else(|| panic!("{reply}")).1;
            let (fat, _) = numbers(fat.split_once(']').unwrap().0);
            let frozen: Vec<f64> = frozen.split('\t').map(|x| x.parse().unwrap()).collect();
            assert_eq!((fat.len(), frozen.len()), (5, 5));
            // A millionth of a body-fat point, at 150 lb or more.
            for (a, b) in fat.iter().zip(&frozen) {
                assert!((a - b).abs() < 1.5e-6, "{name}, {model}: {a} vs {b}");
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
        let (got, shape) = numbers(&bs_engine::run(request));
        let (want, frozen_shape) = numbers(frozen);
        assert_eq!(shape, frozen_shape, "{name}");
        // The last digits of an exponential differ from one platform to the next.
        for (a, b) in got.iter().zip(&want) {
            assert!((a - b).abs() <= 1e-9 * (1. + b.abs()), "{name}: {a} vs {b}");
        }
    }
}
