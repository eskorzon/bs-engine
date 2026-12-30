# Run the engine on a diary

[Overview](../README.md) · [Worked example](#worked-example) · [Columns](#columns) · [Options](#options) · [Forecast a scan](#forecast-a-scan) · [Missing estimates](#why-is-the-chart-empty) · [JSON output](interface.md#read-the-reply)

## From a CSV file

Use [the example](../examples/diary.csv) or save these rows as `diary.csv`. This short record has one scan and five morning weights in kilograms.

```csv
date,weight,food,phase,fat,scanner
2026-12-13,82.2,,cut,17.2,dxa
2026-12-14,81.9,2150,,,
2026-12-16,81.7,2050,,,
2026-12-18,81.8,2100,,,
2026-12-20,81.6,,,,
```

Run from the repository root.

```sh
cargo run --release -- --csv diary.csv
```

The chart shows up to 20 estimates, ending with the last available morning. Add `--json` for every estimate. If all your masses are in pounds, add `units=lb`. Use the same unit for the scale and all scan fields.

## Columns

Use a header row. Column order is flexible. Only `date` is required to parse a row. Leave missing cells blank. To get daily estimates you also need [a fat measurement and enough recent weights](#why-is-the-chart-empty).

| Column | What to record |
| --- | --- |
| `date` | Calendar date in `YYYY-MM-DD` format |
| `weight` | Independent morning scale reading |
| `food` | Total kcal for the day that follows that morning. Use `1` for a fast. The engine treats `0` as missing. |
| `phase` | `cut`, `maintenance`, `bulk` or `unknown`. A blank continues the last mark. |
| `fat`, `bone`, `lean`, `total` | Morning scan masses. Enter fat in kg or lb. A percentage would be read as a mass. The engine uses the scan’s fat measurement as its anchor. |
| `controlled` | `1` for a rested, fasted, normally hydrated scan. Otherwise `0` or blank. |
| `scanner` | A consistent label for the scanner. A fat scan from a different scanner ends the series. |

## Options

Append options after the CSV path. The first three are specific to CSV input. The rest also work in a [text request](interface.md#text-requests).

| Option | Effect |
| --- | --- |
| `model=0.1.4` | Select the default model. Use `model=0.1.3` for the original. |
| `cutoff=YYYY-MM-DD` | Last morning to estimate. Defaults to the latest date in the file. |
| `--json` | Return the [full reply](interface.md#read-the-reply) in place of the terminal chart. |
| `units=kg` or `units=lb` | Unit for scale and scan masses, forecast mass and weekly rates. Defaults to kg. `metric` and `imperial` also work. |
| `hindsight` | Use the full record through the cutoff to re-estimate earlier mornings. By default each estimate uses only readings through its own morning. Incompatible with `state`. |
| `of` | Include reference mass and scanner offset for each daily percentage. |
| `state=DAYS` | Estimate the state on the cutoff morning and compare it with `DAYS` mornings earlier. |
| `visit=true` | Forecast a controlled scan on the cutoff morning. Use `visit=false` for an ordinary scan. Omit both to skip the forecast. |

### Training and diet in 0.1.4

| Option | What it tells the model |
| --- | --- |
| `lifts` | The person does resistance training. This alone does not start a harder training block. |
| `cut_begins` | A cut marked on the first diary day began that day. |
| `block=FIRST,END,SIZE,AFTER` | One new or harder training block. Set `SIZE` to `trained` or `beginner` and `AFTER` to `eased` or `stopped`. |

`FIRST` is the first day of harder training. `END` is the first day after the block. Both are integer day counts from 1970-01-01, even for CSV input. The block needs a positive fat assessment on or before `FIRST`.

For an ongoing block, use `-` for the end and `eased` for the last field, for example `block=20800,-,trained,eased`. Add `lifts` separately for resistance training.

## Forecast a scan

**Leave the scan you are predicting out of the input.** The engine uses every accepted scan you supply.

1. Set the cutoff to the visit date. Keep the independent morning weight.
2. Clear `fat`, `bone`, `lean` and `total` for every scan that morning. Keep the scanner labels and preparation flags on earlier scans.
3. Request a forecast with `--json` and `visit=true` or `visit=false`. Read [`visit.fat`](interface.md#read-the-reply).

```sh
cargo run --release -- --csv examples/diary.csv lifts --json cutoff=2026-05-04 visit=true
```

The engine excludes food consumed on the cutoff day because the forecast is for that morning. If you include a scan taken that morning, the forecast describes a repeat measurement after seeing that scan.

## Worked example

The [synthetic diary](../examples/diary.csv) follows a lifter through 12 weeks of cutting and five weeks of maintenance. Start with the terminal chart or request the full estimates as JSON.

```sh
cargo run --release -- --csv examples/diary.csv lifts
cargo run --release -- --csv examples/diary.csv lifts --json of state=28 visit=true
```

The figure uses the JSON fields `points` for body fat and `of` for mass excluding temporary weight.

![Synthetic lifter over 17 weeks. Morning weights and estimated mass fall during a cut and rise slightly during maintenance. Estimated body fat ends at 20.9%, with a 68% interval of 19.3% to 22.5%.](diary.svg)

From April 1 to April 8, scale weight rises **1.2 kg**. The model attributes **0.4 kg** to tissue and the rest to temporary weight. Gaps mark mornings with too few recent weigh-ins.

The last morning is May 4. Recent expenditure and tissue change use the last 14 completed days, even though the requested comparison spans 28 days.

| From the same diary | May 4 |
| --- | ---: |
| Body fat, median and central 68% interval | 20.9% (19.3–22.5%) |
| Estimated fat mass | 16.2 kg |
| Mass excluding temporary weight | 77.7 kg |
| Average energy expenditure over 14 days | 2,586 kcal/day |
| Rate of tissue change over 14 days | +0.11 kg/week |
| Controlled scan forecast, median and 95% interval | 16.2 kg (13.7–18.7) |

`state=28` also returns estimates at both ends of a 28-day interval and their covariance. [Calculate uncertainty in a change](interface.md#the-joint-estimate).

### Track changes in energy expenditure

To compare two weeks with the next two, request `state=14` at two cutoffs 14 days apart. For each result, find `E` in `state.recent.names` and read the matching entry in `state.recent.mean`. Check `state.days` for the number of completed days in each average.

```sh
./target/release/bs-engine --csv examples/diary.csv lifts --json state=14 cutoff=2026-04-20
./target/release/bs-engine --csv examples/diary.csv lifts --json state=14 cutoff=2026-05-04
```

In the synthetic diary, estimated expenditure averages 2,660 kcal/day for the first period and 2,586 kcal/day for the second. The difference of −74 kcal/day is a change in the model’s estimate. Both averages carry uncertainty.

## Why is the chart empty?

A daily percentage requires a plausible estimate, a scan reporting fat, and at least **five accepted weights in the last 14 mornings**. The weights must span seven days or more and include one of the last three mornings. A scan forecast can still be available with fewer weigh-ins.

| Check | What happens |
| --- | --- |
| Conflicting entries on a date | Only the disputed field is excluded. Other valid observations count. |
| Scale reading outside 20–250 kg | The engine converts units first and accepts both endpoints. An out-of-range reading is skipped. |
| Abrupt change | With two or more weights in the preceding 14 days, a change of more than 12% from their median needs a prior weight within 3% of the new value. Likely unit errors are still excluded. |
| Different scanner | The series ends on the morning before a fat scan from another scanner. |

Text and CSV requests can span up to 3,653 mornings. The Rust API exposes exclusions in `Record::excluded`. See [record.rs](../src/record.rs) for the screening rules and the [parameter guide](science/0.1.4/Parameters.md) for their rationale.
