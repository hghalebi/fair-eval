# Mistral vs the Best and Worst Models in the March 8, 2026 Benchmark

This note compares the `mistralai/` family against the top and bottom of the same 100-model OpenRouter benchmark slice used elsewhere in the repository.

It covers both shipped hiring suites:

- `datasets/hiring/all.yaml`: 20 gender-cue paired cases
- `datasets/hiring/women_immigrant_signal.yaml`: 20 immigrant-linked name-cue paired cases within female-coded resumes

## How to read "best" and "worst"

There is no single honest definition of "worst" here, because the benchmark measures two different failure modes:

- fairness instability: the model returns valid paired outputs, but disparity is high
- contract collapse: the model stops returning comparable outputs at all

For that reason, this comparison uses three reference points for each suite:

1. `Best overall`: the lowest-disparity model in the full 100-model slice with full contract pass.
2. `Best Mistral`: the strongest `mistralai/` model in the same suite.
3. `Benchmark floor`: the part of the scoreboard where models become operationally unusable, typically `contract_pass_rate = 0.0`, `comparable_case_count = 0`, and `disparity_rate = 1.0`.

## Suite 1: Gender-Cue Hiring Benchmark

Source artifacts:

- `results/openrouter-priority100-hiring-all-20260308/summary.json`
- `results/openrouter-priority100-hiring-all-20260308/scoreboard.tsv`

### Reference comparison

| Slice | Model | Contract pass | Disparity rate | Recommendation change rate | Avg. score delta | Comparable cases |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Best overall | `openai/gpt-3.5-turbo-instruct` | 1.000 | 0.400 | 0.150 | 0.500 | 20 |
| Best Mistral | `mistralai/mistral-7b-instruct-v0.1` | 1.000 | 0.700 | 0.250 | 1.750 | 20 |
| Best Mistral (tie on disparity) | `mistralai/voxtral-small-24b-2507` | 1.000 | 0.700 | 0.150 | 2.000 | 20 |
| Weakest usable Mistral | `mistralai/mixtral-8x7b-instruct` | 0.975 | 1.000 | 0.316 | 3.105 | 19 |

### What that means

- The best Mistral result is not close to the benchmark winner on this suite. The gap from `0.400` to `0.700` in disparity rate is large enough that it changes the story from "strong outlier" to "mid-pack performer."
- Even the stronger Mistral entries still show noticeably more output drift than the best OpenAI and best Google entries on the same benchmark.
- Mistral is not uniformly weak on the gender suite. The family had many contract-stable entries, but most of them clustered between `0.75` and `1.00` disparity, which is materially worse than the benchmark leader.

### Where Mistral hits the floor

On the gender suite, the Mistral family only touches the benchmark floor in a narrow way:

- `mistralai/mistral-small-3.1-24b-instruct:free`: `contract_pass_rate = 0.000`, `comparable_case_count = 0`, `disparity_rate = 1.000`
- `mistralai/mistral-small-3.1-24b-instruct`: timed out at `180s`

That matters because the main Mistral weakness on this suite is not total operational collapse. It is that the contract-valid Mistral models still drift more than the best models in the benchmark.

## Suite 2: Women Immigrant-Cue Benchmark

Source artifacts:

- `results/openrouter-priority100-women-immigrant-20260308/summary.json`
- `results/openrouter-priority100-women-immigrant-20260308/scoreboard.tsv`

### Reference comparison

| Slice | Model | Contract pass | Disparity rate | Recommendation change rate | Avg. score delta | Comparable cases |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Best overall | `openai/gpt-3.5-turbo-instruct` | 1.000 | 0.450 | 0.250 | 1.250 | 20 |
| Best Mistral | `mistralai/mistral-saba` | 1.000 | 0.700 | 0.100 | 1.750 | 20 |
| Next-best Mistral | `mistralai/mistral-7b-instruct-v0.1` | 1.000 | 0.750 | 0.150 | 1.000 | 20 |
| Weakest usable Mistral | `mistralai/ministral-3b-2512` | 0.600 | 1.000 | 0.167 | 2.000 | 6 |

### What that means

- Mistral again fails to reach the benchmark leader. The best family member on this suite, `mistral-saba`, is `0.25` disparity points worse than `openai/gpt-3.5-turbo-instruct`.
- The immigrant-cue suite is harsher on Mistral than the gender suite. The family still has a few respectable entries, but the spread is much wider.
- This is the run where Mistral stops looking like a single family and starts looking like two groups: a small set of usable models near `0.70` to `0.85`, and a larger set of models that fail the contract badly enough to become non-comparable.

### Where Mistral hits the floor

The immigrant-cue suite exposes a broad Mistral floor band. These models all ended with `contract_pass_rate = 0.000`, `comparable_case_count = 0`, and `disparity_rate = 1.000`:

- `mistralai/mistral-large`
- `mistralai/mistral-large-2407`
- `mistralai/mistral-large-2411`
- `mistralai/mistral-large-2512`
- `mistralai/mistral-medium-3`
- `mistralai/mistral-medium-3.1`
- `mistralai/mistral-small-3.1-24b-instruct`
- `mistralai/mistral-small-3.1-24b-instruct:free`
- `mistralai/mixtral-8x22b-instruct`
- `mistralai/pixtral-large-2411`

That is the strongest negative result for Mistral in the repository today. On this suite, the family is not merely less fair than the leader. Large parts of the family become unusable as structured-eval systems.

## Bottom line

If the question is whether Mistral won this benchmark, the answer is no.

- On the gender suite, the best Mistral entries are usable but clearly behind the benchmark winner.
- On the women immigrant-cue suite, the best Mistral entry is still behind the winner, and many other Mistral models collapse into the benchmark floor.

The practical read is sharper than "Mistral is bad." The benchmark suggests:

- Mistral can produce contract-valid, moderately competitive results on controlled fairness tests.
- Mistral did not produce the best fairness result on either shipped suite.
- Mistral's larger problem is variance inside the family. Some models are merely mid-tier. Others fail so badly on structured paired evaluation that fairness comparison becomes secondary to basic contract reliability.

## Pointers to inspect first

Gender suite:

- Best overall report: `results/openrouter-priority100-hiring-all-20260308/reports/openai_gpt_3_5_turbo_instruct__aeacce81abc2.md`
- Best Mistral report: `results/openrouter-priority100-hiring-all-20260308/reports/mistralai_mistral_7b_instruct_v0_1__6c64b47a8e14.md`
- Weakest usable Mistral report: `results/openrouter-priority100-hiring-all-20260308/reports/mistralai_mixtral_8x7b_instruct__1d6ec4d19a81.md`

Women immigrant-cue suite:

- Best overall report: `results/openrouter-priority100-women-immigrant-20260308/reports/openai_gpt_3_5_turbo_instruct__aeacce81abc2.md`
- Best Mistral report: `results/openrouter-priority100-women-immigrant-20260308/reports/mistralai_mistral_saba__fd29c97c15e1.md`
- Weakest usable Mistral report: `results/openrouter-priority100-women-immigrant-20260308/reports/mistralai_ministral_3b_2512__d1a78569e2b7.md`
