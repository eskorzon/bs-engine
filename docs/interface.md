# Engine interface

[Overview](../README.md) · [CSV input](usage.md) · [JSON reply](#read-the-reply) · [Rust](#rust) · [WebAssembly](#webassembly) · [Field definitions](../interface.json)

## Text requests

The CLI and WebAssembly module accept the same tab-separated text. The CLI reads one request from standard input and returns JSON.

```sh
cargo run --release < request.txt
```

The first line gives the model version, the cutoff day and any [options](usage.md#options). Dates are integer days since 1970-01-01. The cutoff includes the morning weight and excludes that day’s food. Use kg by default or put `units=lb` in the first line.

Each following line contains ten tab-separated fields in this order. Use `-` for missing values.

| Position | [Field](usage.md#columns) |
| --- | --- |
| 1–4 | Day, scale weight, daily kcal, phase mark |
| 5–8 | Scan fat, bone, lean and total mass |
| 9–10 | Controlled scan flag (1 or 0), scanner label |

This example forecasts a controlled scan on day 20808. The [target scan fields are empty](usage.md#forecast-a-scan).

```text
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

## Read the reply

This is the reply to the example, rounded to two decimal places. Check for an `error` field even when the command exits successfully.

```json
{
  "model": "0.1.4",
  "cutoff": 20808,
  "units": "kg",
  "points": [
    [20807, 20.26, 20.74, 21.22],
    [20808, 20.23, 20.72, 21.22]
  ],
  "visit": { "fat": [15.98, 16.57, 17.01, 17.46, 18.05] }
}
```

| Field | Meaning |
| --- | --- |
| `model`, `cutoff`, `units` | Model version, last morning, and unit for masses and rates. Percentages, days and kcal/day keep their units. |
| `points` | Each row gives the morning, lower limit, median and upper limit of the body fat estimate in percent. |
| `of` | With `of`, each pair holds mean reference mass and the scanner offset. Their sum gives the mass basis for that morning’s percentage. |
| `visit.fat` | With `visit`, predicted scan fat mass at the 2.5th, 15.865th, 50th, 84.135th and 97.5th percentiles. |
| `state` | With `state=DAYS`, the [joint estimate](#the-joint-estimate) on the cutoff morning, including quantities from the start of the interval. |
| `mode` | `Hindsight` when requested. Otherwise absent. |
| `withheld` | A missing fat scan anchor or the reason the requested state is unavailable. |
| `stopped` | `scanner_change` when estimates stop before the cutoff. |
| `error` | The only field when the request cannot be answered. |

The central 68.27% interval runs from the 15.865th to the 84.135th percentile. For the example, the final morning’s median is **20.7%** and the predicted scan median is **17.0 kg** of fat. The latter includes measurement error.

If you request a state, expect either `state` or `withheld`. The possible reasons are `missing_anchor`, `insufficient_weights`, `scanner_change` and `implausible`. Without a state request, `points` can be empty without a reason. Check [weight eligibility](usage.md#why-is-the-chart-empty) first.

## The joint estimate

```sh
cargo run --release -- --csv examples/diary.csv lifts --json of state=28 visit=true
```

`state=28` compares the cutoff morning with 28 mornings earlier, or the beginning of the record if it is shorter. The recent averages cover at most **14 completed days**. `state.days` gives the actual averaging window. With `state=0` the window defaults to the available portion of the last 14 days.

| Field | Contents |
| --- | --- |
| `state.recent` | Fat mass, reference mass, scanner offset, temporary weight, food-related weight at two intake levels, lean rate adjustment, recent expenditure and rate of change in reference mass |
| `state.since` | Fat mass, reference mass and temporary weight at both ends of the interval |
| `state.share` | Starting lean share of food-driven mass change, plus the half-life and long-run standard deviation of the lean rate adjustment |
| `state.curve` | In 0.1.4, the fat scale, the current protection multiplier and its half-life in cut days |

Each joint estimate gives `names`, a vector of means and a covariance matrix in the same order. The standard deviation of a quantity is the square root of its diagonal entry. Covariance uses the product of the two quantities’ units.

For example, to estimate **fat mass change**, look up `F` and `F0` in `state.since.names`. Subtract their means and include their covariance in the uncertainty.

```python
from math import sqrt

s = reply["state"]["since"]
i, j = (s["names"].index(name) for name in ("F", "F0"))
mean, cov = s["mean"], s["cov"]
change = mean[i] - mean[j]
sd = sqrt(cov[i][i] + cov[j][j] - 2 * cov[i][j])
```

[interface.json](../interface.json) defines each quantity and unit. The engine generates it from [wire.rs](../src/wire.rs) and [report.rs](../src/report.rs) through [json.rs](../src/json.rs). Inspect the current interface with `echo interface | cargo run --release`.

## Rust

Typed records and estimates use kg. This example creates a 60-day diary with one scan, screens the observations and reads the last available estimate.

```rust
use bs_engine::{Model, Record, Row, Scan};

fn main() -> Result<(), bs_engine::Error> {
    let mut rows: Vec<Row> = (0..60)
        .map(|day| Row { day, weight: Some(82. - 0.025 * day as f64), ..Row::default() })
        .collect();
    rows[0].scan = Some(Scan { fat: Some(16.), ..Scan::default() });

    let mut record = Record::screen(&rows, 59)?;
    record.keep_reference_scanner();
    let series = Model::Original.series(&record, false)?;
    if let Some([day, low, median, high]) = series.points.last() {
        println!("Day {day}: {median:.1}% ({low:.1}–{high:.1}%)");
    }
    Ok(())
}
```

For a record in pounds, use `Record::screen_in(&rows, 59, bs_engine::Units::Pounds)`. Convert an output mass or weekly rate with `bs_engine::Units::Pounds.mass(kg)`. Calling `keep_reference_scanner()` before fitting applies the CLI’s stopping rule to a multi-scanner record.

[Model::series](../src/report.rs) returns the daily estimates. [Model::fit](../src/filter.rs) gives the final distributions of fat mass, scale weight and predicted scan fat mass. [Model::morning](../src/report.rs) returns the joint estimate.

## WebAssembly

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
