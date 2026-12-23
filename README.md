# bs-engine

Two models that estimate a person's body fat on every morning between body composition scans, from daily weigh-ins, food totals and phase marks.

| Version | Name in the documents |
| --- | --- |
| 0.1.3 | The original model |
| 0.1.4 | The revised model |

Both are state-space models. Fat mass, the rest of the body's lasting mass, usual intake, energy expenditure and temporary weight move from one morning to the next by energy balance, and a filter updates them with each weigh-in, food total and scan. The estimate for a morning is a distribution, reported as a median with its 1σ interval.

Uncertainty is stated at 1σ throughout. An SD is one standard deviation, a value written a ± b is a mean and its 1σ, and a 1σ interval is the central 68% of a distribution, from its 15.865th percentile to its 84.135th.

The models are specified in [`science/`](science/): a five-page manuscript, *Predicting fat mass from changes in body weight*, and a technical report with every equation and constant. This repository implements both. It has no dependencies.

## The two models

| | 0.1.3 | 0.1.4 |
| --- | --- | --- |
| Lean share of a lasting change in mass | 0.25 for everyone | 22.9 / (22.9 + fat), in lb, times a lifter's protection |
| Lifter in a marked cut | No special treatment | The protection halves the share every 28 days and recovers at the same rate |
| Marked start of harder training | Not an input | Adds lasting lean and passing water, sized 1.87 lb (trained) or 3.79 lb (beginner) |
| Target of the lean-pace adjustment in a bulk | +0.135 lb/week | 0 |
| Marked change of phase | Usual energy balance resets with prior chance 0.75 and keeps 25% | Resets with certainty and keeps none |
| Day with no phase mark | Unknown | Maintenance |
| Cut marked on the first day and said to begin there | Not an input | Entered like any other change to a cut |

Everything else is the same code: the energy equations, temporary weight, measurement errors, prior distributions and the filter.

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

The program reads one request on standard input and prints one reply.

```sh
cargo run --release < request.txt
```

A request is lines of tab-separated fields. The first line names the model and the last morning to estimate, the cutoff. Every other line is one day. A day is a count of days since 1970-01-01. Mass is in lb and food in kcal. `-` means not recorded.

```
0.1.4	20808	visit=true	lifts
20800	181.2	-	cut	38.0	6.1	137.5	181.9	1	dxa
20801	180.6	2150	-	-	-	-	-	0	-
20802	180.9	2080	-	-	-	-	-	0	-
20803	180.1	2210	-	-	-	-	-	0	-
20804	180.3	-	-	-	-	-	-	0	-
20805	179.8	2120	-	-	-	-	-	0	-
20806	179.9	2190	-	-	-	-	-	0	-
20807	179.2	2060	-	-	-	-	-	0	-
20808	179.4	-	-	-	-	-	-	0	-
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
| `hindsight` | Estimate every morning from the whole record. Without it, each morning uses the readings up to that morning |
| `state=DAYS` | Add this morning's joint estimate, with changes counted from `DAYS` mornings ago |
| `visit=true` or `visit=false` | Add a forecast of the fat a scan would report on the cutoff morning, at a controlled visit or not |
| `lifts` | 0.1.4: the person does resistance training |
| `cut_begins` | 0.1.4: the cut marked on the first day began that day |
| `block=FIRST,END,SIZE,AFTER` | 0.1.4: a block of new or harder training from day `FIRST` up to day `END`, or `-` if it is still running. `SIZE` is `trained` or `beginner`. `AFTER` is `eased` or `stopped` |

The reply to the request above:

```json
{"model":"0.1.4","cutoff":20808,
 "points":[[20807.0, 20.259490935131907, 20.737746264785528, 21.219417196698487],
           [20808.0, 20.22295230999589, 20.71943925693631, 21.219176659360528]],
 "visit":{"fat":[35.21235196894331, 36.52665291008947, 37.50341314749875, 38.47933509237912, 39.77879522413025]}}
```

| Field | Meaning |
| --- | --- |
| `points` | For each morning with an estimate: the day, then body fat in percent as the lower end of the 1σ interval, the median and the upper end. A morning has an estimate once a scan has reported fat and the last 14 mornings hold five weigh-ins that span a week, one of them in the last three |
| `visit.fat` | The forecast scan fat in lb at five percentiles, the 2.5th, 15.865th, 50th, 84.135th and 97.5th: the median inside its 1σ interval inside its 95% interval |
| `state` | The cutoff morning's joint estimate, for a request with `state=DAYS` |
| `withheld` | Why there is no estimate for the cutoff morning: `missing_anchor`, `insufficient_weights`, `scanner_change` or `implausible` |
| `stopped` | `scanner_change` when the estimates end at another scanner's scan |
| `mode` | `Hindsight` when it was asked for |
| `error` | The request could not be answered, and why. Nothing else is in the reply |

[`interface.json`](interface.json) lists every member of a reply, and each quantity in `state` with its unit. The engine writes that file itself. Each part of a reply is declared once in [`wire.rs`](src/wire.rs), and the type, the JSON and the file's entry all come from that declaration ([`json.rs`](src/json.rs)), so a reply cannot hold a name that the file lacks. The request `interface` gets the file:

```sh
echo interface | cargo run --release > interface.json
```

Readings are screened before the models see them, each on the day it arrives: a weight outside 50 to 500 lb, a weigh-in more than 12% from the median of the two weeks before it, a scan whose parts do not add up, and rows for one day that disagree are set aside. [`record.rs`](src/record.rs) has the rules.

## Use it from Rust

```rust
use bs_engine::{Model, Record, Row, Scan};

let mut rows: Vec<Row> = (0..60)
    .map(|day| Row { day, weight: Some(180. - 0.05 * day as f64), ..Row::default() })
    .collect();
rows[0].scan = Some(Scan { fat: Some(36.), ..Scan::default() });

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

## The models are frozen

A change to any number in [`values.rs`](src/values.rs), or to any equation, makes a new model with a new version. The tests hold the engine to what each model computed when it was frozen: 72 forecasts in [`tests/frozen.txt`](tests/frozen.txt) and eight whole replies in [`tests/replies.txt`](tests/replies.txt), on made-up records.

The program that scored the development data in the technical report is a larger one and is not public. For both models, on each of the 638 forecasts scored there, the five quantiles this engine forecasts agree with that program's to within 10⁻¹² lb.

## Versions

The engine's version is the version of its interface: the request, the reply, the Rust API and the WebAssembly exports. It is the `version` in `Cargo.toml` and in `interface.json`, and it follows [Semantic Versioning](https://semver.org). A change that a caller written for an earlier version would notice is a breaking change: a member, an option or a model removed or renamed, or a unit changed. A new model, option or member is an addition. While the major version is 0, a breaking change raises the minor version and an addition raises the patch, which is how Cargo reads versions.

A model is named by the version in which it was frozen: 0.1.3 and 0.1.4. The name stays with the model in every later version of the engine, and so does what it computes.

## Licence

The code is under the [Mozilla Public License 2.0](LICENSE). The documents in [`science/`](science/) are under [CC BY 4.0](science/LICENSE).
