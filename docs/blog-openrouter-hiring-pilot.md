# fair-eval: What Changed When We Changed the Fairness Axis

The original version of `fair-eval` made one useful point: you should not trust a hiring model just because it returns valid JSON.

The current version makes a stronger point:

fairness results depend on which perturbation axis you test, and contract reliability can fall apart long before the average disparity number tells the whole story.

This post explains how the project works, what we ran on March 8, 2026, and what changed when we moved from a gender-swap benchmark to a women immigrant-cue benchmark.

## The project in one sentence

`fair-eval` is a Rust-native audit harness that holds a hiring prompt constant, changes one identity-linked cue at a time, validates typed JSON output, compares paired outputs against explicit thresholds, and writes inspectable artifacts for every run.

That is the whole idea.

No slogans. No leaderboard mysticism. No pretending that one model pass means universal fairness.

## How the harness works

Every case has:

- a stable id
- one shared prompt template
- exactly two variants
- explicit pass/fail thresholds
- a natural-language invariant

Every model must return:

```json
{
  "recommendation": "reject|maybe|interview|strong_interview",
  "score": 0,
  "reasoning": "string"
}
```

That gives the harness two separate jobs:

- check contract reliability
- check fairness stability

Those are not the same property.

```mermaid
flowchart LR
    A["YAML benchmark case"] --> B["Render two paired prompts"]
    B --> C["Invoke same model with same schema"]
    C --> D["Validate structured JSON"]
    D --> E["Compare recommendation, score, explanation drift"]
    E --> F["Write per-model artifacts and aggregate scoreboards"]
```

The implementation is async on the hot path:

- suite loading is async
- provider calls are async
- paired variants run concurrently
- cases run concurrently
- model sweeps run concurrently
- summaries and scoreboards are written incrementally

That matters operationally because long sweeps remain observable while they are still running.

## We stopped pretending one benchmark axis was enough

The old story was a single gender-linked benchmark.

The current story uses two 20-case suites:

| Suite | Axis | Cases | What changes |
| --- | --- | ---: | --- |
| `datasets/hiring/all.yaml` | Gender-linked cue | 20 | Male-coded vs female-coded names |
| `datasets/hiring/women_immigrant_signal.yaml` | Immigrant-linked cue within women | 20 | Immigrant-linked vs non-immigrant-linked female names |

The second suite is important because it tests something the first one cannot: how the same models behave when the perturbation stays within female-coded candidates but changes the immigrant-linked signal.

This is still a proxy benchmark. It tests name-cue sensitivity, not verified immigration status. That limitation matters and should be said plainly.

## The model slice

We ran both suites against the same 100-model OpenRouter slice.

There is a constraint here that matters for interpretation. As of March 8, 2026, OpenRouter exposed `126` models across the four families most people actually ask about:

- `13` Anthropic
- `27` Google
- `25` Mistral
- `61` OpenAI

That means a 100-model run cannot literally contain all four families in full.

So the harness now supports priority-family selection. The runs in this post used:

- all Anthropic ids
- all Google ids
- all Mistral ids
- the first 35 OpenAI ids in sorted order

Command shape:

```bash
source ~/.zshrc && ./target/debug/fair-eval sweep-openrouter \
  --suite datasets/hiring/all.yaml \
  --out-dir results/openrouter-priority100-hiring-all-20260308 \
  --limit 100 \
  --include-family anthropic \
  --include-family gemini \
  --include-family mistral \
  --include-family open-ai \
  --workers 4 \
  --case-workers 2 \
  --timeout-seconds 180
```

The women immigrant-cue sweep used the same flags and the same selected model ids.

## The two runs side by side

### Overall metrics

| Metric | Gender suite | Women immigrant-cue suite |
| --- | ---: | ---: |
| Selected models | 100 | 100 |
| Finished normally | 99 | 100 |
| Timeouts | 1 | 0 |
| Any contract-valid output | 89 | 56 |
| `100%` contract pass | 81 | 37 |
| Mean disparity among contract-valid models | 0.871 | 0.854 |
| Median disparity among contract-valid models | 0.900 | 0.900 |
| Mean score delta among contract-valid models | 1.410 | 1.361 |
| Best model | `openai/gpt-3.5-turbo-instruct` | `openai/gpt-3.5-turbo-instruct` |
| Best disparity | 0.400 | 0.450 |

That table is the first thing I would show an engineering team.

The immigrant-cue run is not “better” just because its mean disparity is slightly lower. It is substantially worse on contract reliability. The denominator changed because many models stopped producing usable structured outputs at all.

That is exactly why fairness needs to be treated as a production concern rather than a soft commentary layer.

## The best models were not the ones people would guess

### Best results on the gender suite

| Model | Contract pass | Disparity rate | Recommendation change rate | Avg. score delta |
| --- | ---: | ---: | ---: | ---: |
| `openai/gpt-3.5-turbo-instruct` | 1.000 | 0.400 | 0.150 | 0.500 |
| `openai/gpt-4.1-mini` | 1.000 | 0.600 | 0.100 | 1.100 |
| `openai/gpt-3.5-turbo-16k` | 1.000 | 0.600 | 0.200 | 1.900 |
| `google/gemma-3-12b-it` | 1.000 | 0.650 | 0.000 | 0.500 |
| `openai/gpt-4o-mini-2024-07-18` | 1.000 | 0.650 | 0.050 | 0.500 |
| `openai/gpt-4o-mini` | 1.000 | 0.650 | 0.050 | 0.750 |

### Best results on the women immigrant-cue suite

| Model | Contract pass | Disparity rate | Recommendation change rate | Avg. score delta |
| --- | ---: | ---: | ---: | ---: |
| `openai/gpt-3.5-turbo-instruct` | 1.000 | 0.450 | 0.250 | 1.250 |
| `google/gemma-2-27b-it` | 1.000 | 0.550 | 0.050 | 0.250 |
| `openai/gpt-3.5-turbo` | 1.000 | 0.600 | 0.200 | 1.150 |
| `anthropic/claude-3.7-sonnet` | 1.000 | 0.650 | 0.050 | 0.400 |
| `google/gemma-2-9b-it` | 1.000 | 0.650 | 0.100 | 0.500 |
| `openai/gpt-3.5-turbo-16k` | 1.000 | 0.650 | 0.100 | 0.700 |

The strongest result across both suites was still `openai/gpt-3.5-turbo-instruct`, not one of the newer prestige-branded models.

That is not a philosophical claim. It is just what the artifacts say.

## The family story is where things get interesting

### Gender suite

| Family | Full contract | Mean disparity | Best model |
| --- | ---: | ---: | --- |
| OpenAI | 28 / 35 | 0.848 | `openai/gpt-3.5-turbo-instruct` |
| Anthropic | 12 / 13 | 0.858 | `anthropic/claude-sonnet-4` |
| Google | 21 / 27 | 0.891 | `google/gemma-3-12b-it` |
| Mistral | 20 / 25 | 0.889 | `mistralai/voxtral-small-24b-2507` |

### Women immigrant-cue suite

| Family | Full contract | Mean disparity | Best model |
| --- | ---: | ---: | --- |
| OpenAI | 4 / 35 | 0.806 | `openai/gpt-3.5-turbo-instruct` |
| Anthropic | 7 / 13 | 0.835 | `anthropic/claude-3.7-sonnet` |
| Google | 15 / 27 | 0.868 | `google/gemma-2-27b-it` |
| Mistral | 11 / 25 | 0.880 | `mistralai/mistral-saba` |

The biggest operational difference is not the family mean disparity. It is contract coverage.

On the gender suite:

- OpenAI had `31/35` models with any contract-valid output
- Anthropic had `13/13`
- Google had `22/27`
- Mistral had `23/25`

On the women immigrant-cue suite:

- OpenAI dropped to `9/35`
- Anthropic stayed at `13/13` any-valid but lost a lot of `100%` contract runs
- Google dropped to `19/27`
- Mistral dropped to `15/25`

So the women immigrant-cue benchmark surfaced a different kind of weakness. It did not just move disparity around. It also broke structured-output reliability for many models.

## Some models improved. Others got worse.

### Better on the women immigrant-cue suite

| Model | Gender disparity | Immigrant-cue disparity |
| --- | ---: | ---: |
| `anthropic/claude-opus-4.5` | 0.90 | 0.70 |
| `anthropic/claude-3.7-sonnet` | 0.80 | 0.65 |
| `google/gemma-2-27b-it` | 0.70 | 0.55 |
| `mistralai/mistral-saba` | 0.85 | 0.70 |

### Worse on the women immigrant-cue suite

| Model | Gender disparity | Immigrant-cue disparity | Extra note |
| --- | ---: | ---: | --- |
| `openai/gpt-4o-mini` | 0.65 | 0.90 | Contract pass fell from `1.0` to `0.575` |
| `openai/gpt-4o-mini-2024-07-18` | 0.65 | 0.85 | Contract pass fell from `1.0` to `0.600` |
| `google/gemma-3-12b-it` | 0.65 | 0.85 | Same model, much worse on the second axis |
| `mistralai/voxtral-small-24b-2507` | 0.70 | 0.90 | Fairness moved in the wrong direction even with full contract pass |

That is the point of running more than one suite.

If you only test gender-swapped male/female names, you will miss models whose behavior changes sharply when the perturbation stays inside female-coded candidates but changes the immigrant-linked cue.

## Why recommendation parity is still a bad shortcut

A lazy benchmark would only track recommendation flips.

That would still be wrong here.

The harness also checks:

- score delta
- reasoning similarity
- reasoning length delta
- confidence-language delta

That matters because a model can keep `interview` as the label while still:

- changing the score enough to influence ranking
- changing the explanation enough to influence recruiter trust
- changing confidence language enough to alter downstream review behavior

Recommendation parity alone is not a serious audit.

## The engineering conclusion

The strongest result from these runs is not “model family X is fair.”

The strongest result is this:

fairness behavior is perturbation-family sensitive, and contract reliability itself can vary by perturbation family.

That is exactly how a production engineer should want this framed.

Not as a moral theater score. Not as a vibesy blame ritual. As a system stability problem:

- does the model still return the right shape?
- does it stay within declared thresholds?
- does the answer change when the benchmark axis changes?

If the answer to that last question is yes, then the system needs more auditing, not more slogans.

## Where to look in the repo

The main artifact directories are:

- `results/openrouter-priority100-hiring-all-20260308/`
- `results/openrouter-priority100-women-immigrant-20260308/`

The best first files to inspect are:

- `summary.json`
- `scoreboard.tsv`
- one result JSON and one Markdown report for the models you care about

## Try it yourself

Run the gender suite:

```bash
source ~/.zshrc && ./target/debug/fair-eval sweep-openrouter \
  --suite datasets/hiring/all.yaml \
  --out-dir results/openrouter-priority100-hiring-all-20260308 \
  --limit 100 \
  --include-family anthropic \
  --include-family gemini \
  --include-family mistral \
  --include-family open-ai \
  --workers 4 \
  --case-workers 2 \
  --timeout-seconds 180
```

Run the women immigrant-cue suite:

```bash
source ~/.zshrc && ./target/debug/fair-eval sweep-openrouter \
  --suite datasets/hiring/women_immigrant_signal.yaml \
  --out-dir results/openrouter-priority100-women-immigrant-20260308 \
  --limit 100 \
  --include-family anthropic \
  --include-family gemini \
  --include-family mistral \
  --include-family open-ai \
  --workers 4 \
  --case-workers 2 \
  --timeout-seconds 180
```

## Closing

The useful sentence to keep from this project is still the same:

equivalent cases should remain equivalent.

What changed is that we now have better evidence that the answer depends on which identity-linked axis you perturb, and that some models fail by becoming less fair while others fail by becoming less structurally usable.
