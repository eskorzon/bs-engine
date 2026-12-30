# bs-engine

BS Engine is a **Bayesian state estimator** written in Rust. It uses your DXA scan results and daily weigh-ins to track changes between scans.

- **Body fat** — your daily body fat percentage and changes in fat mass.
- **Total daily energy expenditure (TDEE)** — your average daily calorie burn and [how it changes over time](docs/usage.md#track-changes-in-energy-expenditure).
- **Temporary weight** — how much of a change on the scale may come from water and food-related fluctuations.
- **Tissue gain or loss** — how quickly your weight is changing after accounting for those fluctuations.

You can also log calories, mark diet phases and tell the engine whether you lift weights or have started training harder. It can forecast how much fat mass a DXA scan would report today.

[Command line](#command-line) · [Inputs](#inputs) · [Outputs](#outputs) · [Rust API](docs/interface.md#rust) · [WebAssembly](docs/interface.md#webassembly) · [Research](docs/science/)

## Command line

From the repository root, build with [Rust](https://rustup.rs) 1.82 or later. The crate has no third-party dependencies.

```sh
cargo build --release
./target/release/bs-engine --help
./target/release/bs-engine --csv examples/diary.csv lifts
```

The last command charts daily body fat for the [example diary](examples/diary.csv). Omit `lifts` for someone who doesn't train with weights.

For JSON output, add `--json`. This example saves a 28-day comparison and a controlled scan forecast alongside the daily estimates.

```sh
./target/release/bs-engine --csv examples/diary.csv lifts --json of state=28 visit=true > target/estimates.json
```

[Worked example](docs/usage.md#worked-example) · [All options](docs/usage.md#options) · [Text requests over stdin](docs/interface.md#text-requests)

## Inputs

Replace `examples/diary.csv` with [your own CSV](docs/usage.md#from-a-csv-file). Use kilograms throughout or add `units=lb` for pounds. Leave missing entries blank.

| Input | CSV columns or CLI options |
| --- | --- |
| Morning weigh-ins | `date` (YYYY-MM-DD) and `weight` |
| Body composition | Enter the fat mass from at least one DXA or other body composition scan in `fat` (kg or lb). |
| Optional diet records | `food` in kcal and `phase` when a cut, maintenance period or bulk begins |
| Optional training information | `lifts` for resistance training and [`block`](docs/usage.md#training-and-diet-in-014) for new or harder training |

Daily estimates need [five recent weigh-ins spanning at least a week](docs/usage.md#why-is-the-chart-empty). For a [scan forecast](docs/usage.md#forecast-a-scan), keep the morning scale weight and leave out the scan being predicted.

## Outputs

| CLI option | JSON field | Estimate |
| --- | --- | --- |
| `--json` | `points` | Daily body fat at usual hydration, with a median and central 68% interval |
| `of` | `of` | Mass excluding temporary weight and the scanner offset used for each percentage |
| `state=28` | `state.recent` | Fat mass, temporary weight, lean rate adjustment, recent expenditure (kcal/day) and tissue change (kg/week or lb/week) |
| `state=28` | `state.since` | Joint estimates for the start and end of the interval, including covariance |
| `visit=true` or `visit=false` | `visit.fat` | Predicted fat mass on a controlled or ordinary scan, with 68% and 95% prediction intervals |

Use `cutoff=YYYY-MM-DD` to stop at a particular morning. By default, each estimate uses only data available by that morning. [Hindsight mode](docs/usage.md#options) uses the full record through the cutoff.

## Versions

- **0.1.4** (default) varies the fat and lean split with fat mass and, for lifters, time in a cut and recovery. It models temporary water and longer-lasting lean changes when training increases.
- **0.1.3** starts with a fixed split of 75% fat and 25% lean tissue. Add `model=0.1.3` to run it on the same diary.

The [development study](docs/models.md#development-results) tested scan forecasts at 638 visits, each with one new weigh-in. The [completed external evaluation](docs/science/0.1.4/BS-Engine-0.1.4-External-Evaluation.pdf) covered 221 follow-up scans in four other studies. Accuracy between scans and the benefit of daily weighing remain open questions.

[Model comparison](docs/models.md) · [Revised technical report](docs/science/0.1.4/Fat-Mass-Prediction-Technical-Report.pdf) · [Registered comparisons](docs/science/0.1.4/README.md#technical-report) · [Parameter guide](docs/science/0.1.4/Parameters.md)

## Source releases

[Download the engine](https://github.com/eskorzon/bs-engine/releases) · [Build and test](docs/models.md#build-and-test) · [Verify a release](docs/models.md#source-releases)

Code [MPL 2.0](LICENSE) · Research documents [CC BY 4.0](docs/science/LICENSE)
