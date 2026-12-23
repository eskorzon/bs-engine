// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A daily record in a CSV file, written as a request. Only the command line
//! reads files, so this is part of the program and not of the library.

use bs_engine::Model;

/// The fields of a day in a request's order, as a file's header names them.
const COLUMNS: [&str; 10] =
    ["date", "weight", "food", "phase", "fat", "bone", "lean", "total", "controlled", "scanner"];

/// The request about the record in `text`. `model=VERSION` picks the model,
/// else it is the newest. `cutoff=YYYY-MM-DD` sets the last morning, else it is
/// the latest date in the file. The other options are a request's own.
pub fn request(text: &str, options: &[String]) -> Result<String, String> {
    let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
    let header = lines.next().map(|(_, line)| cells(line)).transpose()?.unwrap_or_default();
    let mut order = Vec::new();
    for name in &header {
        let name = name.to_lowercase();
        let known = COLUMNS.iter().position(|column| *column == name);
        let column = known.ok_or_else(|| {
            format!("unknown column \"{name}\". The columns are {}", COLUMNS.join(", "))
        })?;
        if order.contains(&column) {
            return Err(format!("two columns are named \"{name}\""));
        }
        order.push(column);
    }
    if !order.contains(&0) {
        return Err("the first line must name the columns, one of them \"date\"".into());
    }

    let mut last = None;
    let mut rows = String::new();
    for (i, line) in lines.filter(|(_, line)| !line.trim().is_empty()) {
        let at = |problem: String| format!("line {}: {problem}", i + 1);
        let values = cells(line).map_err(at)?;
        if values.len() != order.len() {
            return Err(at(format!("{} fields under {} columns", values.len(), order.len())));
        }
        let mut row = COLUMNS.map(|column| if column == "controlled" { "0" } else { "-" }.into());
        for (&column, value) in order.iter().zip(values) {
            if !value.is_empty() {
                row[column] = value;
            }
        }
        let date =
            day(&row[0]).ok_or_else(|| at(format!("\"{}\" is not a YYYY-MM-DD date", row[0])))?;
        last = last.max(Some(date));
        row[0] = date.to_string();
        rows += &row.join("\t");
        rows.push('\n');
    }

    let (mut model, mut head) = (Model::REVISED, Vec::new());
    for option in options {
        match option.split_once('=') {
            Some(("model", version)) => model = version,
            Some(("cutoff", date)) => {
                last = Some(day(date).ok_or(format!("\"{date}\" is not a YYYY-MM-DD date"))?);
            }
            _ => head.push(option.as_str()),
        }
    }
    let cutoff = last.ok_or("the file has no days")?.to_string();
    head.splice(0..0, [model, cutoff.as_str()]);
    Ok(format!("{}\n{rows}", head.join("\t")))
}

/// The cells of one line. A cell in double quotes may hold commas, and `""` for a quote.
fn cells(line: &str) -> Result<Vec<String>, String> {
    let (mut cells, mut cell, mut quoted) = (Vec::new(), String::new(), false);
    let mut rest = line.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '"' if quoted && rest.peek() == Some(&'"') => cell.extend(rest.next()),
            '"' => quoted = !quoted,
            ',' if !quoted => cells.push(std::mem::take(&mut cell)),
            '\t' => return Err("a cell holds a tab".into()),
            _ => cell.push(c),
        }
    }
    if quoted {
        return Err("a quote is not closed".into());
    }
    cells.push(cell);
    Ok(cells.iter().map(|cell| cell.trim().to_string()).collect())
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date in the Gregorian calendar.
fn day(date: &str) -> Option<i32> {
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let &[year, month, day] = date.split('-').collect::<Vec<_>>().as_slice() else { return None };
    if [year.len(), month.len(), day.len()] != [4, 2, 2]
        || ![year, month, day].into_iter().all(digits)
    {
        return None;
    }
    let (year, month, day): (i32, i32, i32) =
        (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + i32::from(leap),
        _ => return None,
    };
    if year == 0 || !(1..=length).contains(&day) {
        return None;
    }
    // Years counted from March, so that a leap day comes last.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let years = 365 * year + year / 4 - year / 100 + year / 400;
    Some(years + (153 * month + 2) / 5 + day - 719_469)
}

/// The `YYYY-MM-DD` date of a count of days since 1970-01-01.
pub fn date(day: i32) -> String {
    let days = day + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (next, month) = if month < 10 { (0, month + 3) } else { (1, month - 9) };
    format!("{:04}-{month:02}-{day:02}", year + 400 * era + next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_days_since_1970() {
        for (date, expected) in [
            ("1970-01-01", 0),
            ("1969-12-31", -1),
            ("2000-02-29", 11016),
            ("2000-03-01", 11017),
            ("2026-12-20", 20807),
            ("0001-01-01", -719162),
            ("9999-12-31", 2932896),
        ] {
            assert_eq!(day(date), Some(expected), "{date}");
            assert_eq!(super::date(expected), date);
        }
        // Every day of eight centuries there and back.
        assert!((-150_000..150_000).all(|n| day(&super::date(n)) == Some(n)));
        for date in
            ["2026-02-29", "1900-02-29", "2026-13-01", "2026-04-31", "12/20/2026", "2026-1-5", ""]
        {
            assert_eq!(day(date), None, "{date}");
        }
    }

    #[test]
    fn a_file_is_the_request_it_stands_for() {
        let file = "\u{feff}Date,fat,weight,phase,scanner,food\r\n\
                    2026-12-19,17.24,82.19,cut,\"DXA, \"\"one\"\"\",\r\n\r\n\
                    2026-12-20,,81.92,,,2150\r\n";
        let rows = "20806\t82.19\t-\tcut\t17.24\t-\t-\t-\t0\tDXA, \"one\"\n\
                    20807\t81.92\t2150\t-\t-\t-\t-\t-\t0\t-\n";
        let options = ["lifts".to_string(), "units=kg".to_string()];
        let asked = request(file, &options).unwrap();
        assert_eq!(asked, format!("0.1.4\t20807\tlifts\tunits=kg\n{rows}"));
        let asked = request(file, &["model=0.1.3".into(), "cutoff=2026-12-31".into()]).unwrap();
        assert_eq!(asked, format!("0.1.3\t20818\n{rows}"));
    }

    #[test]
    fn a_file_that_cannot_be_read_says_where() {
        for (file, problem) in [
            ("", "the first line must name"),
            ("weight\n82", "the first line must name"),
            ("date,wieght\n", "unknown column \"wieght\""),
            ("date,fat,fat\n", "two columns"),
            ("date,weight\n", "no days"),
            ("date,weight\n2026-12-19,82\n19/12/2026,82", "line 3: \"19/12/2026\""),
            ("date,weight\n2026-12-19", "line 2: 1 fields"),
            ("date,scanner\n2026-12-19,\"a", "line 2: a quote"),
        ] {
            let said = request(file, &[]).unwrap_err();
            assert!(said.contains(problem), "{file:?}: {said}");
        }
    }
}
