# bs-engine

Two models that estimate a person's body fat on every morning between body composition scans, from daily weigh-ins, food totals and phase marks.

| Version | Name in the documents |
| --- | --- |
| 0.1.3 | The original model |
| 0.1.4 | The revised model |

Both are state-space models. Fat mass, the rest of the body's lasting mass, usual intake, energy expenditure and temporary weight move from one morning to the next by energy balance, and a filter updates them with each weigh-in, food total and scan. The estimate for a morning is a distribution, reported as a median with its 1σ interval.

Uncertainty is stated at 1σ throughout. An SD is one standard deviation, a value written a ± b is a mean and its 1σ, and a 1σ interval is the central 68% of a distribution, from its 15.865th percentile to its 84.135th.

The [five-page brief and technical report](science/) describe the research and give the model equations and constants. This repository implements both. It has no dependencies.

## Try it

With [Rust](https://rustup.rs) installed:

```sh
cargo run --release -- --csv examples/diary.csv lifts
```

```
morning     body fat  1σ interval   18%                                           25%
2026-01-14     24.2%  23.5 to 25.0                                        ─────●─────
2026-01-20     23.7%  22.9 to 24.5                                   ──────●─────
...
2026-04-22     20.4%  18.9 to 21.9        ──────────●───────────
2026-04-28     20.9%  19.3 to 22.4           ───────────●──────────
2026-05-04     20.9%  19.3 to 22.5           ───────────●───────────
```

The example is a made-up diary with one scan, twelve weeks of a cut and five of maintenance. [Your own CSV file](#from-a-csv-file) works the same way.

## The two models

| | 0.1.3 | 0.1.4 |
| --- | --- | --- |
| Lean share of a lasting change in mass | 0.25 for everyone | C / (C + fat) times a lifter's protection, C ≈ 10.39 kg (22.9 lb) |
| Lifter in a marked cut | No special treatment | The protection halves the share every 28 days and recovers at the same rate |
| Marked start of harder training | Not an input | Adds lasting lean and passing water, sized about 0.85 kg (trained) or 1.72 kg (beginner) |
| Target of the lean-pace adjustment in a bulk | +0.0612 kg/week (0.135 lb/week) | 0 |
| Marked change of phase | Usual energy balance resets with prior chance 0.75 and keeps 25% | Resets with certainty and keeps none |
| Day with no phase mark | Unknown | Maintenance |
| Cut marked on the first day and said to begin there | Not an input | Entered like any other change to a cut |

The rounded metric figures above describe the original constants. The engine applies the exact conversion in [`values.rs`](src/values.rs).

Both models share the energy equations, temporary weight, measurement errors, prior distributions and the filter.

## The code follows the report

| Report | Code |
| --- | --- |
| 2 Inputs and notation | [`record.rs`](src/record.rs), [`state.rs`](src/state.rs) |
| 3.1 The reported quantity | [`report.rs`](src/report.rs) |
| 3.2 Energy and the split, 3.3 How the states move | [`day.rs`](src/day.rs) |
| 3.4 Phase marks | [`state.rs`](src/state.rs), [`filter.rs`](src/filter.rs) |
| 3.5 Observations | [`observe.rs`](src/observe.rs) |
| 3.6 Prior distributions | [`state.rs`](src/state.rs) |
| 3.7 Inference | [`filter.rs`](src/filter.rs), [`smooth.rs`](src/smooth.rs), [`normal.rs`](src/normal.rs) |
| 4 The revised model | [`model.rs`](src/model.rs), [`training.rs`](src/training.rs) |
| Appendix A, Frozen values | [`values.rs`](src/values.rs) |

Every constant of both models is in `values.rs`, in the order of the report's appendix. [`model.rs`](src/model.rs) is the whole difference between the two models.

## Build and test

```sh
cargo test
cargo build --release
```

Rust 1.75 or later.

## Run it

The program reads one request on standard input and prints one reply. It also reads a [CSV file](#from-a-csv-file).

```sh
cargo run --release < request.txt
```

A request is lines of tab-separated fields. The first line names the model and the last morning to estimate, the cutoff. Every other line is one day. A day is a count of days since 1970-01-01. Mass defaults to **kilograms** and food is in kcal. `-` means not recorded.

For a record in pounds, add the option `units=lb`. One unit holds for the whole request: the scale, every part of a scan and the reply. The engine never guesses the unit from a person's weight.

Here is a metric request. Omitting `units=kg` gives the same result.

```
0.1.4	20808	units=kg	visit=true	lifts
20800	82.19	-	cut	17.24	2.77	62.37	82.51	1	dxa
20801	81.92	2150	-	-	-	-	-	0	-
20802	82.05	2080	-	-	-	-	-	0	-
20803	81.69	2210	-	-	-	-	-	0	-
20804	81.78	-	-	-	-	-	-	0	-
20805	81.56	2120	-	-	-	-	-	0	-
20806	81.60	2190	-	-	-	-	-	0	-
20807	81.28	2060	-	-	-	-	-	0	-
20808	81.37	-	-	-	-	-	-	0	-
```

The fields of a day:

| # | Field | Notes |
| --- | --- | --- |
| 1 | Day | The morning of the weigh-in and scan. Food and the phase mark belong to the day that follows |
| 2 | Scale weight | That morning |
| 3 | Food total | Of that day. `1` marks a fast. `0` is not recorded |
| 4 | Phase mark | `cut`, `maintenance`, `bulk` or `unknown`. A mark starts a phase that lasts until the next mark |
| 5 to 8 | Scan | Fat, bone, lean and total mass. Any of them may be missing. The models read the fat |
| 9 | Controlled | `1` if the scan was taken rested, fasted and normally hydrated, else `0` |
| 10 | Scanner | A label. Estimates stop at the first fat scan from another scanner |

Options follow the cutoff on the first line:

| Option | Meaning |
| --- | --- |
| `units=kg` or `units=lb` | Scale and scan input, mass forecasts, state masses and weekly rates. `metric` and `imperial` are also accepted. Default `kg` |
| `hindsight` | Estimate every morning from the whole record. Without it, each morning uses the readings up to that morning |
| `of` | Add the mass that each morning's percentage is of |
| `state=DAYS` | Add this morning's joint estimate, with changes counted from `DAYS` mornings ago |
| `visit=true` or `visit=false` | Add a forecast of the fat a scan would report on the cutoff morning, at a controlled visit or not |
| `lifts` | 0.1.4: the person does resistance training |
| `cut_begins` | 0.1.4: the cut marked on the first day began that day |
| `block=FIRST,END,SIZE,AFTER` | 0.1.4: a block of new or harder training from day `FIRST` up to day `END`, or `-` if it is still running. `SIZE` is `trained` or `beginner`. `AFTER` is `eased` or `stopped` |

The reply to the request above:

```json
{"model":"0.1.4","cutoff":20808,"units":"kg",
 "points":[[20807.0, 20.2632894506678, 20.74156175367534, 21.223249565809965],
           [20808.0, 20.226432476192713, 20.722936186939478, 21.222690236754715]],
 "visit":{"fat":[15.975054391732685, 16.57121785394086, 17.01427349899089, 17.456948532727015, 18.04637391183152]}}
```

| Field | Meaning |
| --- | --- |
| `units` | `kg` or `lb` on every successful reply. Body fat percentages, calendar days and kcal/day keep their units |
| `points` | For each morning with an estimate: the day, then body fat in percent as the lower end of the 1σ interval, the median and the upper end. A morning has an estimate once a scan has reported fat and the last 14 mornings hold five weigh-ins that span a week, one of them in the last three |
| `of` | For each of `points`, two masses whose sum its percentage is of: the estimated reference mass, without temporary weight, and the scanner's offset from the scale. For a request with `of` |
| `visit.fat` | The forecast scan fat in the selected unit at five percentiles, the 2.5th, 15.865th, 50th, 84.135th and 97.5th: the median inside its 1σ interval inside its 95% interval |
| `state` | The cutoff morning's joint estimate, for a request with `state=DAYS` |
| `withheld` | Why there is no estimate for the cutoff morning: `missing_anchor`, `insufficient_weights`, `scanner_change` or `implausible` |
| `stopped` | `scanner_change` when the estimates end at another scanner's scan |
| `mode` | `Hindsight` when it was asked for |
| `error` | The request could not be answered, and why. Nothing else is in the reply |

[`interface.json`](interface.json) lists every member of a reply, and each quantity in `state` with its unit. The engine writes that file itself. Each part of a reply is declared once in [`wire.rs`](src/wire.rs), and the type, the JSON and the file's entry all come from that declaration ([`json.rs`](src/json.rs)), so a reply cannot hold a name that the file lacks. The request `interface` gets the file:

```sh
echo interface | cargo run --release > interface.json
```

### From a CSV file

```sh
cargo run --release -- --csv diary.csv units=lb lifts
```

The first line of the file names the columns, in any order: `date`, `weight`, `food`, `phase`, `fat`, `bone`, `lean`, `total`, `controlled` and `scanner`. They are the fields of a day above. Only `date` is required, as `YYYY-MM-DD`. Leave a cell blank when nothing was recorded.

```
date,weight,food,phase,fat,scanner
2026-12-13,181.2,,cut,38.0,dxa
2026-12-14,180.6,2150,,,
```

Any of the options above can follow the file, and three more:

| Option | Meaning |
| --- | --- |
| `model=0.1.3` or `model=0.1.4` | Default `0.1.4` |
| `cutoff=YYYY-MM-DD` | The last morning to estimate. Default the latest date in the file |
| `--json` | Print the full reply instead of the chart |

The filter runs in kilograms (1 lb = 0.45359237 kg exactly). The report gives the original constants in pounds. The engine converts them without rounding. Output covariances scale by the product of the units of both axes. A mass variance therefore changes by the squared conversion factor, and the covariance of mass and energy changes by a single factor.

Readings are screened before the models see them, each on the day it arrives: a weight at or outside 22.6796185 to 226.796185 kg (50 to 500 lb), a weigh-in more than 12% from the median of the two weeks before it, a scan whose parts do not add up, and rows for one day that disagree are set aside. [`record.rs`](src/record.rs) has the rules.

## Use it from Rust

`Record::screen` reads kg. For a pound record use `Record::screen_in(&rows, 59, bs_engine::Units::Pounds)`. Screened records and typed model estimates always use kg. `bs_engine::Units::Pounds.mass(kg)` converts a mass or weekly rate back to pounds.

```rust
use bs_engine::{Model, Record, Row, Scan};

let mut rows: Vec<Row> = (0..60)
    .map(|day| Row { day, weight: Some(82. - 0.025 * day as f64), ..Row::default() })
    .collect();
rows[0].scan = Some(Scan { fat: Some(16.), ..Scan::default() });

let record = Record::screen(&rows, 59)?;
let series = Model::Original.series(&record, false)?;
let [day, low, median, high] = *series.points.last().unwrap();
```

## Use it in a browser

```sh
cargo build --profile wasm --target wasm32-unknown-unknown
```

The module exports its `memory` and three functions. It takes the same request text and gives the same reply.

```js
const { memory, bs_prepare, bs_run, bs_output } = instance.exports;
const bytes = new TextEncoder().encode(request);
const address = bs_prepare(bytes.length); // 0: refused. It may grow the memory, so read memory.buffer after it
new Uint8Array(memory.buffer, address, bytes.length).set(bytes);
const length = bs_run();
const reply = new TextDecoder().decode(new Uint8Array(memory.buffer, bs_output(), length));
```

## Reproducing the reference models

The tests check 72 forecasts in [`tests/frozen.txt`](tests/frozen.txt) and eight whole replies in [`tests/replies.txt`](tests/replies.txt) on synthetic records. The original files remain in pounds. Both mass units are checked against the same forecasts.

The larger research program used to score the 638 development visits is private. This engine matches its five forecast percentiles within 10⁻¹¹ lb on those visits, for both models.

## Versions

Each model is frozen under its version. Its values and equations never change, and a changed model is a new model with a new version. The models live side by side in the source, so one build can run them on the same record, and the tests hold each to what it computed when it was frozen.

The engine takes the version of its newest model, here 0.1.4, and each release has a git tag of the same name. The papers in `science/` are revised in place, each tag keeps them as they were, and [`SUBMISSIONS.md`](science/SUBMISSIONS.md) lists where they were sent. The version is also the version of the interface: the request, the reply, the Rust API and the WebAssembly exports. It is in `Cargo.toml` and in `interface.json`, and it follows [Semantic Versioning](https://semver.org). While the major version is 0, a new model, option or member of a reply raises the patch version. A change that breaks a caller, such as a renamed member or another unit, raises the minor version.

## Licence

The code is under the [Mozilla Public License 2.0](LICENSE). The documents in [`science/`](science/) are under [CC BY 4.0](science/LICENSE).
