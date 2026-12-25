# Science

The model estimates daily body fat percentage between scans. The study tested how well it predicted fat mass at the next visit.

| Document | What it holds |
| --- | --- |
| [Fat-Mass-Prediction.pdf](Fat-Mass-Prediction.pdf) | Five-page research brief covering the two models, results at 638 follow-up visits in eleven studies and the need for daily weights during substantial weight loss or gain |
| [Fat-Mass-Prediction-Technical-Report.pdf](Fat-Mass-Prediction-Technical-Report.pdf) | Model equations and parameters, development methods and results, limitations, the proposed external evaluation and the measurements needed to distinguish competing explanations |

[Section 3.7 on pages 9–10](Fat-Mass-Prediction-Technical-Report.pdf#page=9) explains the three rows of the observation matrix and shows how one weigh-in changes two estimates. [Page 59](Fat-Mass-Prediction-Technical-Report.pdf#page=59) puts the equations beside the full 10 × 10 transition matrix for the example in 0.1.3. Read across a row to see how the starting values on the right contribute to one prediction on the left.

The [parameter guide](Parameters.md) links each named setting in the engine to its meaning, evidence, sensitivity table and a way to test it. Appendices E and F (pages 47–59) give the derivations and sensitivity tests. [Appendix G (pages 60–62)](Fat-Mass-Prediction-Technical-Report.pdf#page=60) shows how different assumptions can yield similar forecasts and checks whether the largest errors improve on both sides.

I accept scale readings from 20 to 250 kg inclusive as a first check for gross entry errors. [Page 58](Fat-Mass-Prediction-Technical-Report.pdf#page=58) explains how the other checks work and why widening this range left the development forecasts unchanged.

Both PDFs are drafts. The protocol has not been registered, and the external evaluation has not been run.

The [engine release](../../README.md#source-releases) includes a source ZIP and its checksum. Table 15 identifies the public engine source and the private research implementation used to produce the development results.

The results rest on records of individual participants of published studies. Those records and the scripts that analysed them are not part of this repository.

## Licence

Both documents are under [CC BY 4.0](LICENSE).
