// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Answers one request from standard input, or shows the estimates for a
//! daily record in a CSV file.

use std::io::{self, Read};
use std::process::ExitCode;

mod chart;
mod csv;

const USAGE: &str = "\
Body fat on every morning between scans.

  bs-engine --csv FILE [OPTION ...]          a chart
  bs-engine --csv FILE --json [OPTION ...]   the full reply
  bs-engine < request.txt                    the reply to a request

CSV options include model=0.1.3 or model=0.1.4 (default), cutoff=YYYY-MM-DD,
units=kg (default) or units=lb, lifts, cut_begins, and the others in the README.
The first line of FILE names its columns. Only date is required.
date, weight, food, phase, fat, bone, lean, total, controlled, scanner

For a scan forecast, use --json with visit=true (controlled) or visit=false
(ordinary). Keep the cutoff weight and leave the scan fields blank that morning.";

fn answer(arguments: &[String]) -> Result<String, String> {
    match arguments {
        [] => {
            let mut request = String::new();
            io::stdin().read_to_string(&mut request).map_err(|e| e.to_string())?;
            Ok(bs_engine::run(&request))
        }
        [help] if help == "--help" => Ok(USAGE.into()),
        [flag, file, options @ ..] if flag == "--csv" => {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let (json, options): (Vec<_>, Vec<_>) =
                options.iter().cloned().partition(|option| option == "--json");
            let request = csv::request(&text, &options).map_err(|e| format!("{file}: {e}"))?;
            if json.is_empty() {
                Ok(chart::draw(&bs_engine::estimates(&request)?).trim_end().into())
            } else {
                Ok(bs_engine::run(&request))
            }
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match answer(&arguments) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}
