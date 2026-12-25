# bs-engine

Estimate **body fat, tissue change and energy expenditure** from morning weigh-ins and a body composition scan. Add calorie logs, diet phases and training dates when available.

[Use your own CSV](docs/usage.md) · [JSON output](docs/interface.md#read-the-reply) · [Rust](docs/interface.md#rust) · [WebAssembly](docs/interface.md#webassembly) · [Research brief](science/Fat-Mass-Prediction.pdf)

## Try it

Run the [synthetic diary](examples/diary.csv) with [Rust](https://rustup.rs) 1.75 or later. The crate has no third-party dependencies. The `lifts` flag tells the model this person trains with weights.

```sh
cargo run --release -- --csv examples/diary.csv lifts
```

![Synthetic lifter over 17 weeks. Morning weights and estimated mass fall during a cut and rise slightly during maintenance. Estimated body fat ends at 20.9%, with a 68% interval of 19.3% to 22.5%.](docs/diary.svg)

From April 1 to April 8, scale weight rises **1.2 kg**. The model attributes **0.4 kg** to tissue and the rest to temporary weight. Gaps mark mornings with too few recent weigh-ins.

## Read the estimates

The terminal chart shows daily body fat at usual hydration. Request JSON for the underlying estimates and a scan forecast. Mass defaults to kg. Use `units=lb` for a diary in pounds.

```sh
cargo run --release -- --csv examples/diary.csv lifts --json of state=28 visit=true
```

| From the same diary | May 4 |
| --- | ---: |
| Body fat, median and central 68% interval | 20.9% (19.3–22.5%) |
| Estimated fat mass | 16.2 kg |
| Mass excluding temporary weight | 77.7 kg |
| Average energy expenditure over 14 days | 2,586 kcal/day |
| Rate of tissue change over 14 days | +0.11 kg/week |
| Controlled scan forecast, median and 95% interval | 16.2 kg (13.7–18.7) |

`state=28` also returns estimates at both ends of a 28-day interval and their covariance. [Calculate uncertainty in a change](docs/interface.md#the-joint-estimate).

## Versions

Both Bayesian models use energy balance to predict the next morning’s state, then update it with the available measurements. Run either on the same diary with `model=0.1.3` or `model=0.1.4`.

| Model | How it treats weight change |
| --- | --- |
| 0.1.3 | Starts with a fixed split of 75% fat and 25% lean tissue. |
| 0.1.4 (default) | Varies the split with fat mass and, for lifters, time in a cut and recovery. Separates temporary water and lasting lean changes when training increases. |

[Compare the models](docs/models.md) · [Forecast a scan](docs/usage.md#forecast-a-scan) · [Run the tests](docs/models.md#build-and-test)

## Research

Across 638 follow-up visits from 353 people in 11 studies, mean absolute scan forecast error was **1.09 body-fat percentage points** for 0.1.3 and **0.88** for 0.1.4.

**These are development results.** Each forecast used one new weigh-in since the preceding scan. Daily accuracy between scans and the benefit of frequent weighing remain open questions.

[Technical report](science/Fat-Mass-Prediction-Technical-Report.pdf) · [Parameter guide](science/Parameters.md) · [Proposed external evaluation](science/Fat-Mass-Prediction-Technical-Report.pdf#page=30)

## Source releases

[Download the engine](https://github.com/eskorzon/bs-engine/releases) · [Versioning and source verification](docs/models.md#source-releases)

Code [MPL 2.0](LICENSE) · Research documents [CC BY 4.0](science/LICENSE)
