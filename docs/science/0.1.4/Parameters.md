# Where the model parameters come from

Revised 30 December 2026 · [Technical report](Fat-Mass-Prediction-Technical-Report.pdf) · [Source declarations](https://github.com/eskorzon/bs-engine/blob/fd6a88c9bda2e2d9b0159d3b565970b74e238394/src/values.rs)

This guide covers the public numerical settings of 0.1.3 and 0.1.4. The sensitivity tests change **0.1.4**. Table 22 gives the published values. [Appendix E](Fat-Mass-Prediction-Technical-Report.pdf#page=47) examines temporary weight, model drift and observation error. [Appendix F](Fat-Mass-Prediction-Technical-Report.pdf#page=51) covers starting conditions, energy, training, phase changes and computation. Tables 27–36 contain 167 alternatives to the same reference. Several are deliberately large departures. No value was selected by minimizing error in these tables.

The forecast is of **fat mass at a withheld visit**, conditional on the available weight history. Error is predicted minus measured fat mass, divided by visit weight and multiplied by 100. The 638 development visits in 353 people from 11 studies each had one new weigh-in after the most recent visible scan. They cannot establish the value of a particular day-to-day response for a dense diary.

## What I would change and why

I use energy balance to keep the accounting consistent. It cannot tell me the proportions of fat and lean tissue or how much of a sudden change in weight is temporary. I make assumptions at those steps. [Appendix G, pages 60–62](Fat-Mass-Prediction-Technical-Report.pdf#page=60) shows how two such assumptions can offset each other.

| What fixes the value? | Example from the equations | What would justify a change? |
|---|---|---|
| Definition or arithmetic | At a lean share of 0.25, 0.75 × 9,400 kcal/kg + 0.25 × 1,800 kcal/kg = 7,500 kcal/kg. | Changing an input changes the result. I would never fit the result independently. |
| External measurement | Resting expenditure slopes and repeat-scan variation. | Independent measurements under conditions closer to the intended population. |
| Applying a finding in a different setting | I apply the slope of a cross-sectional composition curve to change within a person. I approximate food-related mass changes with total calories. | Repeated scans through a controlled change in weight or diet composition. |
| A working assumption | I assign a 2% probability to the wider scale error. I use a 28-day half-life for both protection during restriction and recovery afterwards. | Repeat weighing with independent checks of errors for the first. Several measured stages of restriction and recovery for the second. |
| A choice informed by development outcomes | I carried forward the full reset at recorded phase changes after comparing variants in the diet study. | A fresh forecast comparison with prescriptions recorded in advance. |
| Numerical approximation | Integration and mixture limits. | More accurate calculations under the same model, checked against the reference. |

I would estimate measurement noise separately and carry its uncertainty forward. Before adding an effect I would specify **when two people, or two periods in one person, should differ**. For instance, to test a deficit effect, compare lifters at similar fat mass and training exposure with different prescribed deficits. Compare first at matched elapsed times, then at matched amounts lost. Leave the measurement model fixed throughout.

## How to read a setting

A **mean** describes the starting or expected level. A **standard deviation (SD)** describes how far the model allows the actual value to depart from that level. A larger SD lets the filter assign more of a discrepancy to that explanation. It can change both the median and the width of a forecast. A **half-life** is the time until half the expected deviation remains. A **time constant** is the time until 1/e, about 37%, remains. The long-run SD of a persistent process differs from the SD of the random change added each day.

For example, the slow temporary component has a long-run SD of 0.340 kg. With no new inputs a 1 kg deviation has an expected value of 0.905 kg a day later. The new random deviation that day has SD 0.145 kg. These numbers follow from the one-day carry and the variance calculation in Equation 7. The choice of a 0.340 kg long-run SD is an assumption.

## Energy, tissue and food

| Source name | What the value represents and why | What could change it |
|---|---|---|
| `TEF`, `NET` | The 10% allowance for processing food follows the mixed-diet approximation in [Hall et al., supplement pp. 3–4](https://www.niddk.nih.gov/-/media/Files/BWP/Hall_Lancet_Web_Appendix.pdf#page=3). The remaining 90% follows by subtraction. | Test meals of measured composition using calorimetry. Table 30 holds the maintenance intake prior fixed when changing this fraction. |
| `FAT_KCAL`, `LEAN_KCAL` | Rounded storage densities of 9,400 and 1,800 kcal/kg for fat and hydrated lean. Water contributes mass. The density of a mixture is the sum of each density times its mass fraction. | Compare substantial tissue change with independent energy measurements and standardized hydration. Table 30. |
| `SHARE` | The original 25% lean assumption extends a common weight-loss approximation to lasting changes in both directions. [Heymsfield et al.](https://pubmed.ncbi.nlm.nih.gov/24447775/) discuss its limitations. | Table 32 tests 25% with protection retained. The paper’s simple 75% benchmark applies directly to scale change. |
| `FORBES`, `FORBES_FLOOR` | The 10.3873 kg coefficient is the historical rounding of 10.4 kg in [Forbes’s cross-sectional relation](https://pubmed.ncbi.nlm.nih.gov/17367567/). The 0.454 kg floor keeps extreme estimated fat values away from a singularity. | Test longitudinal slopes over several initial fat levels. The coefficient also enters the conversion of the block’s water effect. The floor is a numerical safeguard. Table 32. |
| `FAT_COST`, `LEAN_COST` | I add the [sedentary activity allowance in Hall et al.](https://www.niddk.nih.gov/-/media/Files/BWP/Hall_Lancet_Web_Appendix.pdf#page=4) to each resting cost. For fat, (13 + 30) kJ/(kg·day) ÷ 4.184 kJ/kcal ≈ 10.277 kcal/(kg·day). For lean, (92 + 30) kJ/(kg·day) ÷ 4.184 kJ/kcal ≈ 29.159 kcal/(kg·day). [Appendix E, p. 48](Fat-Mass-Prediction-Technical-Report.pdf#page=48) explains the small rounding difference in the model. | Repeat expenditure measurements at fixed activity and different body compositions. Tables 27 and 30. |
| `intake_walk()`, `EXPENDITURE_WALK` | Earlier choices of 12.8 and 24.5 kcal/day per square root day implied roughly 70 and 130 kcal/day SD after 30 and 28 days. The intake variance also includes 500²/56, replacing occasional shifts with a continuous walk. Only their combined variance enters. | Intake and expenditure can offset one another. Independent measured intake and expenditure are needed to apportion the drift. Table 27. |
| `DEPARTURE_SD` | A 300 kcal/day SD for actual consumption around usual intake. With ordinary logging SD 150 it gives 80% weight to real daily variation when the usual level is known. | Paired weighed and reported food, including missing days. These SDs have little direct support from the ten forecasts with logged calories. Tables 27–28. |

## Transient mass and adjustment to lean change

| Source name | Meaning and origin | Evidence needed |
|---|---|---|
| `FOOD_WEIGHT`, `FOOD_WEIGHT_RATE` | H follows intake relative to initial maintenance, with 1.134 kg per 1,000 kcal/day and a two-day return time. Hall’s carbohydrate and sodium equations motivated the approximation. H combines several processes, with no separate energy stock. | Vary calories, carbohydrates and sodium independently at stable exercise. Compare intake and net balance as drivers. Tables 27, 30. |
| `SLOW_RATE`, `SLOW_SD` | S carries unexplained changes with a ten-day time constant and 0.340 kg long-run SD. [Early weight-loss kinetics](https://onlinelibrary.wiley.com/doi/full/10.1111/j.1467-789X.2010.00767.x) motivated a roughly one-week half-life. A quarter of a presumed 1.36 kg transient set the SD. Neither is a direct estimate of a water compartment. | Compare held-out sequences over multiple lags at stable training. Tables 27, 31, 35. |
| `DAILY_CARRY`, `DAILY_SD` | Z captures short-lived weight variation distinct from scale error. Its daily carry of 0.30 and 0.318 kg SD were starting guesses in an earlier estimator. | Repeated same-morning readings separate instrument scatter from adjacent-day variation. Figure 14 and Tables 27, 31, 35. |
| `PACE_HALF_LIFE`, `PACE_SD` | Background lean adjustment g has a four-week half-life and 0.0907 kg/week SD. That width was chosen to accommodate little or appreciable lean gain during a modest bulk. | Estimate within-person persistence and between-person spread with repeated scans over multiple phases. Tables 27, 31, 35. |
| `BULK_PACE` | A post hoc 0.0612 kg/week target in 0.1.3. It allowed additional lean gain during a marked surplus. The revised target is zero. | A planned gain study with prior training and independently verified intake. Tables 32, 34 distinguish being in a bulk from crossing into one. |

## What is assumed at the first morning?

| Source name | Meaning and origin | How to investigate |
|---|---|---|
| `PRIOR_FAT`, `PRIOR_MASS` | Wide starting distributions. Fat is 13.61 ± 18.14 kg. The mass prior combines earlier independent estimates for non-mineral tissue and bone. Its second entry is **variance**, unlike the SD in the fat pair. I chose wide distributions to allow an early scan and weigh-in to move the starting estimates substantially. These are starting assumptions. | Delay or mask the initial scan and examine small and large bodies separately. Tables 30–31. |
| `PRIOR_EXPENDITURE` | Non-food expenditure of 2,520 ± 720 kcal/day comes from 90% of 2,800 ± 800. Starting intake and expenditure share an uncertain level. | Independent expenditure and complete food observations through entry. Tables 30–31. |
| `PRIOR_BALANCE`, `PRIOR_BALANCE_SD` | A separate 0 ± 525 kcal/day starting balance allows both directions before an effective phase transition. | Diaries beginning at different known stages of a cut or surplus. Tables 30–31. |
| `PRIOR_FOOD_WEIGHT`, `PRIOR_FOOD_WEIGHT_SD` | H starts at 0 ± 1.134 kg, a broad allowance comparable to the assumed effect of a sustained 1,000 kcal/day intake difference. Its exact width lacks independent calibration. | Compare a stable lead-in with starting mid-diet. A one-SD shift in the mean can reverse the model comparison. Tables 27, 29–30. |
| `PRIOR_SLOW`, `PRIOR_SLOW_SD`, `PRIOR_DAILY`, `PRIOR_DAILY_SD`, `PRIOR_PACE`, `PRIOR_PACE_SD` | S, Z and g start at zero with the marginal SDs of the stationary processes. Their initial values and uncertainties are independently specified. | Vary prior means, initial widths and ongoing noise separately. Tables 30, 31 and 35. |

## Phases and measurements

| Source name | Meaning and origin | How to investigate |
|---|---|---|
| `ENTER_CUT`, `ENTER_MAINTENANCE`, `ENTER_BULK` | Means ± SDs of −500 ± 500, 0 ± 525 and 0 ± 250 kcal/day on entry. Rough weekly paces supplied the widths. The neutral bulk centre is an exploratory choice. An intention can differ from actual balance. | Record the intended change and actual intake on both sides, independent of later weight. Only three development visits crossed into a bulk. Tables 32, 34. |
| `RESET`, `RESET_REVISED` | Probability of resetting, then fraction of the old balance retained upon reset. The earlier pair (0.75, 0.25) allowed partial continuity. The revised pair (1, 0) was selected in development. A documented cut onset at diary entry creates a preceding maintenance mark and a cut mark on day one. | Test marks prospectively, including missed or delayed changes. The day-one convention does not apply to a cut already underway. Tables 32, 34. |
| `SCALE` | I allow an ordinary error with SD 0.0907 kg and a wider error with SD 0.648 kg. I assume a 2% prior probability of the wider error for each reading. The wider SD follows from matching the variance of a previous Student t model after choosing that probability. The source stores ordinary variance (kg²), added variance (kg²) and probability. | Calibrated loads, replicate readings and an audit of actual outliers. Equation 9 and Table 28. |
| `FOOD` | The same triplet encodes SDs 150 and 900 kcal with 5% broad probability. Sixfold spread and the mixing probability were provisional. Symmetric scatter cannot capture persistent underreporting. | Compare weighed intake with logs, including omissions. Two participants contributed the calorie observations in this analysis. Table 28. |
| `SCAN_CONTROLLED`, `SCAN_ORDINARY` | Variances corresponding to 0.227 and 0.454 kg SD. [Slater et al., Table 3](https://researchonline.ljmu.ac.uk/id/eprint/19018/8/Norway%20Manuscript%20040922%20IJSNEM%20-%20Track%20Changes.pdf#page=20) support the first. The second is an indirect comparison involving a change threshold divided by 2.77. | Repeated scans with matched people, equipment and preparation. Tables 28 and 36. |
| `SCAN_DISCORDANT`, `SCAN_DISCORDANT_SD` | A 4% prior probability adds variance equivalent to a 1.497 kg SD. Equipment faults motivate an occasional large error. Neither exact number was measured. | Adjudicated repeats and instrument maintenance records. Separate persistent offsets from isolated errors. Table 28. |

## Training and recovery

| Source name | Meaning and origin | How to investigate |
|---|---|---|
| `BLOCK_TRAINED`, `BLOCK_BEGINNER` | Nominal fat-equivalent sizes of 0.848 and 1.719 kg. [Appendix B](Fat-Mass-Prediction-Technical-Report.pdf#page=44) describes calibration from 14 trials in trained participants and eight in beginners. | Measure a genuine workload change from prior training and compare within-person responses at repeated visits. [Tables 33–34](Fat-Mass-Prediction-Technical-Report.pdf#page=55). |
| `BLOCK_WATER_SHARE` | One third of the correction is assigned to temporary weight. This working hypothesis allows a reversible component. The other two thirds set the nominal lean target. Water in kg is the transient share times the size, divided by the initial fat share of a lasting mass change. | Collect standardized scans and independent fluid measurements before, during and after exercise changes. Table 33. |
| `BLOCK_LEAN_HALF_LIFE`, `BLOCK_WATER_RISE_DAYS`, `BLOCK_WATER_DRAIN_DAYS` | The 28-day half-life and ten-day time constants reuse existing timescales. Each governs a separate mean trajectory. | Test the first weeks of a block and early recovery. Table 35 separates them from the background processes. |
| `BLOCK_LEAN_SD`, `BLOCK_PACE_SD` | I use an SD of 0.68 kg to allow individual variation in the extra lean response at onset. Trial means cannot estimate that spread. I multiply the SD by seven days per week and the background decay rate per day to express it in kg/week. | Estimate heterogeneity after accounting for repeat-scan error. Apply the prior variance only once per block. Tables 33–34. |
| `BLOCK_PACE_TRAINED`, `BLOCK_PACE_BEGINNER`, `BLOCK_RESOLUTION` | Derived initial rates equal seven times the growth rate times the lean target at the published settings. I retain a rounding step of about 0.45 mg for mass and 0.45 mg/week for the rate to reproduce the development forecasts. The exact step is in the source. | Arithmetic and compatibility checks. Table 36. |
| `CUT_HALF_LIFE`, `RECOVERY_HALF_LIFE`, `LEAN_HALF_LIFE` | The first two are independently set to 28 days. The third is a compatibility name for the cut value. Protection during restriction and recovery after it shared a timescale by assumption. | Compare serial standardized scans at different restriction rates and after different recovery durations. Three post-contest forecasts are inadequate for identifying the recovery law. Tables 33–34. |
| `FADE_HALF_LIFE` | The 245 days approximate the decline of an observed total lean advantage in older men. That decline may already include water. Applying it only to lasting lean is uncertain. | Study complete cessation separately from reduced activity, measuring early fluid changes. Tables 33–34. |

### Varying one process without inadvertently varying another

These are compilation settings for research copies. The published model identities and default forecasts stay fixed. In [the training calculation](https://github.com/eskorzon/bs-engine/blob/fd6a88c9bda2e2d9b0159d3b565970b74e238394/src/training.rs), a nominal daily water trajectory W contributes W(t+1) − u W(t) to the state that carries ordinary slow fluctuations at daily retention u. This ensures an unexpected residual still decays at u. Similarly, the filter adds the prescribed lean rate for today minus yesterday’s prescribed rate times the background retention. It keeps the posterior deviation from that prescribed rate. See [Table 35 and its derivation](Fat-Mass-Prediction-Technical-Report.pdf#page=57).

Changing growth leaves the random background process alone. Changing the background half-life requires converting the intended nominal gain to the corresponding input rate. That conversion preserves the target, apart from historic rounding. The onset uncertainty still enters the same background state. The model makes no claim to identify a separate random training effect from two scans.

## Computation and display

| Source name | Purpose and test |
|---|---|
| `RESET_MEMORY` | After 14 days reset histories are pooled to bound computational cost. With certain transitions, the age does not distinguish alternatives. Check the cap separately under uncertain marks. |
| `SCAN_ERROR_MEMORY`, `FOOD_ERROR_MEMORY`, `ERROR_MEMORY` | Retain the most recent two scan and two food error labels to let later evidence distinguish them. The last name preserves access to the original common value. Scale alternatives merge after each update. Test against longer retention on conflicting measurements. |
| `SERIES_TERMS` | The one-day matrix series uses 32 terms. The published checks compare 16 and 48. Table 36 also checks quantile bisection and error-label memory. |
| `PERCENTILES`, `DENOMINATOR_SDS` | The 15.865th, 50th and 84.135th percentiles summarize a daily percentage. Each denominator mean must exceed eight SDs to limit the probability of a nonpositive denominator. The central 95% must fit within 0–100%. These presentation criteria do not remove scan forecasts. |

[Page 58](Fat-Mass-Prediction-Technical-Report.pdf#page=58) specifies the numerical checks, diary admission rules, fast and missing-data codes, and daily display gate. I accept scale readings from **20 to 250 kg inclusive** after unit conversion. I skip an out-of-range reading and keep other valid entries that day. This check catches gross errors without limiting estimated body weight. I chose the limits for input screening. I would test them against verified mistakes, genuine abrupt changes and missing days. Using the same readings for every method keeps the comparison paired.

## Interpreting a sensitivity result

Of the 167 earlier alternatives, four reduced both counts of large errors in the 638 rolling forecasts. None of those four did so again with only baseline composition visible. [Table 39](Fat-Mass-Prediction-Technical-Report.pdf#page=62) shows the number and severity of the misses. Tables 37–38 examine five parameter pairs, with four joint changes per pair. I did not use these comparisons to select settings.

Each comparison retains the other inputs and changes the stated assumption. A small average error change can coexist with large shifts for particular people, compensating errors in opposite directions or very few opportunities for a setting to matter. Check forecast movement, both tails, coverage and width alongside the number of exposed visits. All results are descriptive development analyses. A revised physiological rule would require independent evidence and a new evaluation.
