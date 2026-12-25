# Models and evidence

[Overview](../README.md) · [Compare versions](#the-two-models) · [Source map](#the-code-follows-the-report) · [Build and test](#build-and-test) · [Releases](#source-releases)

## From a scan to a daily estimate

A scan provides a fat measurement. Morning weights then tell the engine how total mass is changing. A Bayesian filter updates the joint estimates of fat, lasting body mass, temporary weight, usual intake and expenditure.

1. **Predict.** Use energy balance and the recorded phase to predict the next morning. The model determines how to divide lasting weight change between fat and lean tissue.
2. **Update.** Incorporate the available scale reading, completed day’s food total and scan. The observation model allows both routine measurement error and less common large errors.
3. **Report.** Calculate daily body fat at usual hydration. On request, also predict what a scan would report, including its own measurement error.

The daily percentage uses fat mass divided by reference mass plus the scanner offset, multiplied by 100. Reference mass excludes temporary weight. The offset is the average scanner total minus scale weight on mornings with both readings and a fat scan. It defaults to zero when there are no such pairs.

The reported median and bounds come from the joint distribution of fat and mass. The [interface guide](interface.md#read-the-reply) explains the intervals. Section 3 of the [technical report](science/Fat-Mass-Prediction-Technical-Report.pdf#page=5) gives the equations.

## The two models

Both versions use the same energy equations, temporary weight dynamics, measurement errors and filter. They differ in how they interpret phase changes and training. A blank phase carries the last mark forward.

| Assumption | 0.1.3 | 0.1.4 |
| --- | --- | --- |
| Starting lean share of lasting mass change | 25% | `C / (C + fat)` times the protection multiplier. C ≈ 10.39 kg and the fat floor is 0.454 kg. |
| Lifter in a marked cut | No special treatment | The multiplier halves every 28 days during a cut. Afterward the gap to 1 halves every 28 days. |
| Marked start of harder training | No training input | Separate persistent lean and temporary water terms. Their nominal combined effect on estimated fat mass is 0.85 kg for a trained person or 1.72 kg for a beginner. |
| Target of the lean rate adjustment in a bulk | +0.0612 kg/week | 0 |
| Marked phase change | 75% prior probability of resetting usual energy balance and 25% of carrying it forward | Always reset |
| Before the first phase mark or after explicit `unknown` | Unknown | Maintenance |
| Documented cut onset on day 0 (`cut_begins`) | No reset | If days 0 and 1 both indicate a cut, treat day 0 as maintenance. The reset first affects morning 2. |

See [training and diet inputs](usage.md#training-and-diet-in-014) for the required markers. The [parameter guide](science/Parameters.md) covers the evidence and sensitivity of the settings. The alternative in Section 9.2 of the report is exploratory and excluded from both models.

## Development results

The study withheld the current scan when making each forecast. Earlier scans were available. Each forecast used one new scale reading since the preceding scan. Across 638 follow-up visits from 353 people in 11 studies, the errors in body-fat percentage points were as follows.

| Method | Mean absolute error | Root mean square error | Within one point |
| --- | ---: | ---: | ---: |
| 75% rule | 1.07 | 1.40 | 57% |
| 0.1.3 | 1.09 | 1.41 | 56% |
| 0.1.4 | 0.88 | 1.16 | 65% |

One point is an error in forecast fat mass equal to 1% of scale weight at that visit. The simple 75% rule adds three quarters of the change in scale weight to the preceding scan’s fat mass. It has no filter or model of temporary weight.

All visits informed development. The [external evaluation](science/Fat-Mass-Prediction-Technical-Report.pdf#page=30) is still a proposal. The research priority is to follow people through substantial weight changes with frequent weigh-ins and repeated scans.

## The code follows the report

| Report | Code |
| --- | --- |
| 2 Inputs and notation | [`record.rs`](../src/record.rs), [`state.rs`](../src/state.rs) |
| 3.1 The reported quantity | [`report.rs`](../src/report.rs) |
| 3.2 Energy and the split, 3.3 How the states move | [`day.rs`](../src/day.rs) |
| 3.4 Phase marks | [`state.rs`](../src/state.rs), [`filter.rs`](../src/filter.rs) |
| 3.5 Observations | [`observe.rs`](../src/observe.rs) |
| 3.6 Prior distributions | [`state.rs`](../src/state.rs) |
| 3.7 Inference | [`filter.rs`](../src/filter.rs), [`smooth.rs`](../src/smooth.rs), [`normal.rs`](../src/normal.rs) |
| 4 The revised model | [`model.rs`](../src/model.rs), [`training.rs`](../src/training.rs) |
| Appendix A, Model parameters | [`values.rs`](../src/values.rs) |

[`values.rs`](../src/values.rs) lists the model parameters in the order of Appendix A. [`model.rs`](../src/model.rs) selects the rules for each version.

## Build and test

From the repository root with Rust 1.75 or later, run

```sh
cargo test
cargo build --release
```

The tests check [72 saved forecasts](../tests/frozen.txt) and [eight complete replies](../tests/replies.txt) on synthetic records. Both kg and lb inputs are tested against the saved results. The engine uses kg internally.

The participant records and research implementation are private. At all 638 development visits, all five forecast percentiles from both versions matched the research implementation within 10⁻¹¹ kg. This checks agreement between implementations. External accuracy remains untested.

The archived development reader originally accepted scale weights from about 22.7 to 226.8 kg. The current 20–250 kg screen left the development forecasts unchanged. See [reading eligibility](usage.md#why-is-the-chart-empty).

## Versions

The engine takes the version of its newest model. The [manifest](../Cargo.toml) and [interface](../interface.json) use the same version for the CLI, Rust API and WebAssembly exports.

- A change to model equations or parameters gets a new version after release.
- While the major version is zero, adding a model, option or reply field raises the patch version. A breaking change, such as renaming a field or changing a unit, raises the minor version.
- Each numeric tag preserves the code and papers at that release. The [submission log](science/SUBMISSIONS.md) tracks the versions sent for review.

## Source releases

A new numeric tag matching both version fields starts the [release workflow](../.github/workflows/release.yml), whether the tag is pushed from a terminal or made with a release on GitHub's Releases page. The workflow builds an engine-only ZIP, tests a clean extraction offline and attaches the ZIP and its checksum to that release as [release assets](https://github.com/eskorzon/bs-engine/releases). It creates the release if there is none. Papers, checksums and repository history stay outside the ZIP.

To reproduce the 0.1.4 asset from its checkout with Python 3.11 or later and Rust, run

```sh
python3 .github/scripts/bundle.py 0.1.4
(cd target/bundle && shasum -a 256 -c bs-engine-0.1.4-source.zip.sha256)
```

To check a download, save `bs-engine-0.1.4-source.zip` and its `.sha256` file from the release assets in the same folder. Run `shasum -a 256 -c bs-engine-0.1.4-source.zip.sha256` there. GitHub's automatic repository archives include the papers and have different checksums. The source digest in Table 15 covers only the 19 Rust files in `src/`.
