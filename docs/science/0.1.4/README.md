# BS Engine 0.1.4

[Research history](../) · [Evaluated release](https://github.com/eskorzon/bs-engine/tree/0.1.4) · [Parameter guide](Parameters.md)

## External evaluation

[Preliminary results (PDF, 5 pages)](BS-Engine-0.1.4-External-Evaluation.pdf) · 30 December 2026

Across 221 follow-up DXA scans in 138 participants, version 0.1.4 reduced mean absolute error by 0.28 points compared with 0.1.3 and by 0.44 points compared with the 75% rule. Most of the improvement came from correcting bias in one trial of adults beginning resistance training. Without that trial, neither comparison was conclusive.

| Method | Mean absolute error (points) | 95% confidence interval |
| --- | ---: | ---: |
| 0.1.4 | 1.089 | 0.968 to 1.219 |
| 0.1.3 | 1.369 | 1.224 to 1.520 |
| 75% rule | 1.533 | 1.359 to 1.719 |

One point equals 1% of body weight at the visit, or 0.8 kg of fat mass at 80 kg. Four of the six preregistered studies met the eligibility criteria. The OSF registration is under embargo.

Individual errors remained variable. The 68% prediction intervals covered 58.8% of scans. A [separate exploratory analysis](BS-Engine-0.1.4-External-Evaluation.pdf#page=4) found that 0.1.4 tended to overestimate fat mass after substantial weight loss and underestimate it after regain. That analysis reused development and evaluation data.

## Technical report

**30 December 2026 revision.** [Section 8](Fat-Mass-Prediction-Technical-Report.pdf#page=30) and [Appendix D](Fat-Mass-Prediction-Technical-Report.pdf#page=46) of the [technical report](Fat-Mass-Prediction-Technical-Report.pdf) now follow the final OSF registration. The [original release](https://github.com/eskorzon/bs-engine/blob/0.1.4/docs/science/Fat-Mass-Prediction-Technical-Report.pdf) preserves the earlier numbering. The equations, parameters and development results are unchanged.

| Hypothesis | Registered comparison |
| --- | --- |
| H1 · Co-primary | Mean absolute error for 0.1.4 versus 0.1.3 |
| H2 · Co-primary | Mean absolute error versus the 75% rule at H1 visits with an independent baseline weight |
| H3 · Secondary | Mean absolute error and absolute group bias versus 0.1.3 after new or intensified training |
| H4 · Secondary | Mean absolute error versus 0.1.3 during or after prescribed energy restriction |

Both co-primary comparisons had to succeed. Weighing frequency was exploratory. No visits qualified for that analysis. See the [completed evaluation](BS-Engine-0.1.4-External-Evaluation.pdf) for the results.

## Development

The [development brief](Fat-Mass-Prediction.pdf) predates registration and summarizes 638 follow-up scans from 353 participants in 11 studies.

[Section 3.7 on pages 9–10](Fat-Mass-Prediction-Technical-Report.pdf#page=9) explains the three rows of the observation matrix and shows how one weigh-in changes two estimates. [Page 59](Fat-Mass-Prediction-Technical-Report.pdf#page=59) puts the equations beside the full 10 × 10 transition matrix for the example in 0.1.3. Read across a row to see how the starting values on the right contribute to one prediction on the left.

The [parameter guide](Parameters.md) links to the evaluated source. [Appendix B](Fat-Mass-Prediction-Technical-Report.pdf#page=44) describes the training calibration. Appendices E and F (pages 47–59) give the derivations and sensitivity tests. [Appendix G (pages 60–62)](Fat-Mass-Prediction-Technical-Report.pdf#page=60) shows how different assumptions can yield similar forecasts and checks whether the largest errors improve on both sides.

The engine accepts scale readings from 20 to 250 kg inclusive as a first check for gross entry errors. [Page 58](Fat-Mass-Prediction-Technical-Report.pdf#page=58) explains how the other checks work and why widening this range left the development forecasts unchanged.

Table 15 identifies the [engine release](../../../README.md#source-releases) and the private research implementation used for the development results.
