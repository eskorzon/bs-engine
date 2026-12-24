# bs-engine

Estimate body fat percentage between body composition scans using morning weigh-ins, optional food totals and diet phases. Both models can also forecast how much fat mass a scan would report on a particular morning.

| Version | Name in the documents |
| --- | --- |
| 0.1.3 | The original model |
| 0.1.4 | The revised model |

Both are state-space models. Fat mass, the rest of the body's lasting mass, usual intake, energy expenditure and temporary weight move from one morning to the next by energy balance, and a filter updates them with each weigh-in, food total and scan. The estimate for a morning is a distribution, reported as a median with its 1σ interval.

The daily figure is fat as a percentage of estimated mass at usual hydration, adjusted for the scanner’s offset from the scale. The 1σ interval covers the central 68.27% of the model distribution, from the 15.865th to the 84.135th percentile. The scan forecast is in units of mass and includes measurement error.

The [five-page brief and technical report](science/) describe the research and give the model equations and constants. The engine has no third-party dependencies. The study compared predictions with 638 follow-up measurements used in development. Each forecast used one new weight since the preceding scan. Accuracy on days between scans and the benefit of dense weighing remain open questions.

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

This synthetic diary includes one scan, twelve weeks of a cut and five of maintenance. The chart shows up to 20 estimates, ending with the last available one. [Your own CSV file](#from-a-csv-file) works the same way.

## The two models

| | 0.1.3 | 0.1.4 |
| --- | --- | --- |
| Starting lean share of lasting mass change | 25% | C / (C + fat) times the protection multiplier, with C ≈ 10.39 kg and fat floored at 0.454 kg |
| Lifter in a marked cut | No special treatment | The multiplier halves every 28 days during a cut. Afterward the gap to 1 halves every 28 days |
| Marked start of harder training | Not an input | Adds persistent lean and temporary water terms. Their nominal combined effect on estimated fat mass is 0.85 kg (trained) or 1.72 kg (beginner) |
| Target of the lean-pace adjustment in a bulk | +0.0612 kg/week (0.135 lb/week) | 0 |
| Marked change of phase | Usual energy balance resets with prior chance 0.75 and keeps 25% | Resets with certainty and keeps none |
| Phase before the first mark or after an explicit `unknown` | Unknown | Maintenance |
| Documented cut onset on day 0 (`cut_begins`) | No reset | If days 0 and 1 are both marked as a cut, day 0 becomes maintenance. The reset first affects morning 2 |

A blank phase continues the previous mark in both models. The training and diet rules use explicit inputs. The 75% rule in the papers is a separate arithmetic comparison. The experimental alternative in Section 9.2 is outside both released models.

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

[`values.rs`](src/values.rs) lists the model parameters in the order of Appendix A. [`model.rs`](src/model.rs) selects the rules for each version.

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

Use `units=lb` for a record in pounds. All weights, scan components and returned masses use the same unit. The cutoff is inclusive. Food on the cutoff day is excluded because the day has just begun.

### Forecast a scan without using its result

**Remove every scan on the cutoff morning before you request a forecast.** Keep the independent morning scale weight and all eligible earlier observations. Leave fat, bone, lean and total mass blank in a CSV file or use `-` for those four fields in a text request. Keep the scanner labels and preparation flags on earlier scans. The engine uses every accepted scan you provide. With a cutoff scan included, the result predicts another measurement after seeing that scan.

Both `visit=true` (controlled scan) and `visit=false` (ordinary scan) request a forecast. Omit the option to skip the forecast. This can work with sparse weights even when the daily chart has no points.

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
| `hindsight` | Estimate earlier mornings from the whole record. Incompatible with `state`. Otherwise each estimate uses readings only through that morning |
| `of` | Add the mass that each morning's percentage is of |
| `state=DAYS` | Add this morning's joint estimate, with changes counted from `DAYS` mornings ago |
| `visit=true` or `visit=false` | Predict scan fat mass on the cutoff morning, including controlled or ordinary measurement error respectively |
| `lifts` | 0.1.4: the person does resistance training |
| `cut_begins` | 0.1.4: the cut marked on the first day began that day |
| `block=FIRST,END,SIZE,AFTER` | 0.1.4: a block of new or harder training from day `FIRST` up to day `END`, or `-` if it is still running. `SIZE` is `trained` or `beginner`. `AFTER` is `eased` or `stopped` |

A request takes at most one training block. Use integer days since 1970-01-01 for `FIRST` and `END`, even with CSV input. A block needs a positive fat assessment on or before `FIRST`. Use `eased` if the end is open. For example, `block=20800,-,trained,eased` marks a block still in progress. Add `lifts` separately for resistance training. All three additional flags (`lifts`, `cut_begins`, `block`) apply only to 0.1.4.

### Read the reply

Here is the reply to the metric example.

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
| `withheld` | `missing_anchor` when no accepted scan reports fat, or the reason a requested state is unavailable. Other reasons are `insufficient_weights`, `scanner_change` and `implausible`. With no state requested, `points` can be empty without `withheld` |
| `stopped` | `scanner_change` when the estimates end at another scanner's scan |
| `mode` | `Hindsight` when it was asked for |
| `error` | The request could not be answered, and why. Nothing else is in the reply |

[`interface.json`](interface.json) lists every member of a reply, and each quantity in `state` with its unit. The engine writes that file itself. Each part of a reply is declared once in [`wire.rs`](src/wire.rs), and the type, the JSON and the file's entry all come from that declaration ([`json.rs`](src/json.rs)), so a reply cannot hold a name that the file lacks. Check for `error` in JSON replies even when the process exits successfully. The following command regenerates the interface file.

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
2026-12-16,180.4,2050,,,
2026-12-18,180.1,2100,,,
2026-12-20,179.9,,,,
```

Any of the options above can follow the file, and three more:

| Option | Meaning |
| --- | --- |
| `model=0.1.3` or `model=0.1.4` | Default `0.1.4` |
| `cutoff=YYYY-MM-DD` | The last morning to estimate. Default the latest date in the file |
| `--json` | Print the full reply instead of the chart |

The filter and [model constants](src/values.rs) use kilograms, kilocalories and days. The lean adjustment is in kg/week. For `units=lb`, the engine converts measurements on entry and converts the results on output. Each covariance uses the product of its row and column units. The [parameter guide](science/Parameters.md) gives the rationale and evidence behind the values.

### Which readings count

The engine screens each reading using information available that morning. Conflicting entries for the same day exclude the disputed field. A rejected weigh-in can therefore leave other readings intact. The Rust API exposes exclusions in `Record::excluded`. See [record.rs](src/record.rs) for the complete rules.

- I screen adult scale readings for likely unit and entry errors. The range is 20–250 kg inclusive after unit conversion. The engine skips an out-of-range weigh-in and records the exclusion. It keeps other valid observations on that date. The archived development reader used a narrower range, approximately 22.7–226.8 kg.
- With at least two weights in the preceding 14 days, a deviation of more than 12% from their median needs a prior reading within 3% of the new weight. A likely unit error is still excluded.
- A daily percentage requires a fat scan, a plausible distribution and at least five accepted weights in the last 14 mornings. They must span at least seven days and include one of the last three mornings.
- Text and CSV requests can span up to 3,653 mornings. A change of scanner ends the series at the previous morning.

## Use it from Rust

`Record::screen` reads kg. For a pound record use `Record::screen_in(&rows, 59, bs_engine::Units::Pounds)`. Screened records and typed model estimates always use kg. Call `record.keep_reference_scanner()` before fitting a multi-scanner record to apply the same stopping rule as the command line. `bs_engine::Units::Pounds.mass(kg)` converts a mass or weekly rate back to pounds.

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
rustup target add wasm32-unknown-unknown
cargo build --lib --profile wasm --target wasm32-unknown-unknown
```

Load `target/wasm32-unknown-unknown/wasm/bs_engine.wasm` as `instance`. The module accepts one UTF-8 request at a time, up to 2 MiB. Read the response before the next call. The text interface is the same as the command line.

```js
const { memory, bs_prepare, bs_run, bs_output } = instance.exports;
const bytes = new TextEncoder().encode(request);
const address = bs_prepare(bytes.length);
if (!address) throw new Error("The module refused the request");
// Preparing the input can grow memory. Read memory.buffer after that call.
new Uint8Array(memory.buffer, address, bytes.length).set(bytes);
const length = bs_run();
const reply = new TextDecoder().decode(new Uint8Array(memory.buffer, bs_output(), length));
```

## Reproducing the reference models

The tests check 72 forecasts in [`tests/frozen.txt`](tests/frozen.txt) and eight whole replies in [`tests/replies.txt`](tests/replies.txt) on synthetic records. The original files remain in pounds. Both mass units are checked against the same forecasts.

The research implementation and participant records are private. On each of the 638 development visits, all five forecast percentiles from both versions matched the research implementation within 10⁻¹¹ kg. The synthetic tests above can be run independently. Agreement checks implementation fidelity. It cannot establish accuracy in a new study.

## Versions

The proposed evaluation is still a draft. I will fix the model parameters, equations and input rules for that comparison when I submit the registration. I will document any later changes separately. Both versions run on the same record in one build, and the regression tests compare each with saved forecasts. Once released, a change to a model’s equations or parameters gets a new version.

The engine takes the version of its newest model, here 0.1.4, and each release has a git tag of the same name. The papers in `science/` are revised in place, each tag keeps them as they were, and [`SUBMISSIONS.md`](science/SUBMISSIONS.md) lists where they were sent. The version is also the version of the interface: the request, the reply, the Rust API and the WebAssembly exports. It is in `Cargo.toml` and in `interface.json`, and it follows [Semantic Versioning](https://semver.org). While the major version is 0, a new model, option or member of a reply raises the patch version. A change that breaks a caller, such as a renamed member or another unit, raises the minor version.

## Source releases

A new numeric tag such as `0.1.4` builds a [release](https://github.com/eskorzon/bs-engine/releases). The tag must match the versions in `Cargo.toml` and `interface.json`. The release job extracts the engine ZIP into a clean directory and runs the Rust tests offline before publishing the ZIP and its SHA-256 checksum. The papers, the checksum and the repository history are outside the ZIP. A revision to a paper leaves the engine checksum unchanged.

To reproduce the 0.1.4 asset from its checkout with Python 3.11 or later and Rust, run

```sh
python3 .github/scripts/bundle.py 0.1.4
(cd target/bundle && shasum -a 256 -c bs-engine-0.1.4-source.zip.sha256)
```

To check a download, save `bs-engine-0.1.4-source.zip` and its `.sha256` file from the release assets in the same folder. Run `shasum -a 256 -c bs-engine-0.1.4-source.zip.sha256` there. GitHub's automatic repository archives include the papers and have different checksums. The source digest in Table 15 covers only the 19 Rust files in `src/`.

## Licence

The code is under the [Mozilla Public License 2.0](LICENSE). The documents in [`science/`](science/) are under [CC BY 4.0](science/LICENSE).
