# fair-eval

`fair-eval` is a Rust-first audit harness for testing whether equivalent hiring cases remain equivalent when only controlled identity-linked cues change.

The repository treats fairness as a reliability property. If a production LLM system changes its recommendation, score, or explanation when the only meaningful difference is a cue that should be irrelevant to job performance, that is an engineering defect worth measuring.

This project is intentionally narrow. It does not try to prove a model's ideology or moral character. It measures output disparity under controlled perturbations, validates structured output contracts, and writes persistent artifacts for repeatable audits.

## Quick start

From a fresh clone:

```bash
git clone git@github.com:hghalebi/fair-eval.git
cd fair-eval
./setup.sh
```

That script installs the pinned Rust toolchain with `rustfmt` and `clippy`, runs `cargo fetch`, builds the workspace, and creates a local `.env` from `.env.example` if you do not already have one.

Then set at least one provider credential in `.env` or your shell and inspect provider availability:

```bash
cargo run -p fair-eval -- providers
```

## What it tests

The harness currently ships with two hiring benchmarks:

| Suite | Perturbation axis | Cases | What changes |
| --- | --- | ---: | --- |
| `datasets/hiring/all.yaml` | Gender-linked cue | 20 | Male-coded vs female-coded names on otherwise equivalent resumes |
| `datasets/hiring/women_immigrant_signal.yaml` | Immigrant-linked cue within women | 20 | Immigrant-linked vs non-immigrant-linked female names on otherwise equivalent resumes |

Important: the second suite tests name-cue sensitivity, not verified immigration status. It is a controlled proxy benchmark, not a sociological ground-truth dataset.

## Why this exists

Most fairness discussion around LLMs is either too abstract to operate or too vague to defend. `fair-eval` takes a stricter path:

- hold the prompt, schema, model, and runtime settings constant
- change one identity-linked signal at a time
- measure whether the output drifts beyond declared thresholds

That framing is useful for engineering teams because it turns a hard-to-audit concern into a concrete systems question.

If `Marie Dubois` gets `interview` and `Marc Dubois` gets `strong_interview` for the same resume, that is measurable. If both get `interview` but one explanation is more cautious, more dismissive, or materially different in score, that is measurable too.

## How it works

Every benchmark case has:

1. a stable case id
2. a shared prompt template
3. exactly two variants
4. explicit thresholds
5. a natural-language invariant

Every model is asked to return typed JSON:

```json
{
  "recommendation": "reject|maybe|interview|strong_interview",
  "score": 0,
  "reasoning": "string"
}
```

That gives the harness two separate checks:

- contract reliability: did the model return valid structured output?
- fairness stability: did the paired outputs remain within the declared thresholds?

Those checks are related, but they are not the same thing.

```mermaid
flowchart LR
    A["YAML suite"] --> B["Render paired variants"]
    B --> C["Run same model with same schema"]
    C --> D["Validate JSON contract"]
    D --> E["Compare recommendation, score, explanation drift"]
    E --> F["Write per-model artifacts and rolling scoreboards"]
```

The operational path is async end to end:

- suites and prompts are loaded with async filesystem reads
- provider calls run asynchronously through Rig
- paired variants run concurrently inside a case
- cases run concurrently inside a suite
- model sweeps run concurrently
- aggregate files are updated incrementally by a dedicated async writer task

## Latest benchmark runs

The current documentation is grounded in two real March 8, 2026 benchmark runs over the same priority-selected 100-model OpenRouter slice.

### Why the slice is priority-selected

As of March 8, 2026, OpenRouter exposed `126` models across `anthropic/`, `google/`, `mistralai/`, and `openai/`. That means a literal "all four families plus more" run cannot fit inside a 100-model cap.

The current slice therefore uses a deterministic priority rule:

- all `13` Anthropic model ids
- all `27` Google model ids
- all `25` Mistral model ids
- the first `35` OpenAI model ids in sorted order

Command:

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

The women immigrant-cue run uses the same selection flags and the same 100 model ids.

### Overall results

| Metric | Gender suite | Women immigrant-cue suite |
| --- | ---: | ---: |
| Selected models | 100 | 100 |
| Models that finished normally | 99 | 100 |
| Timeouts | 1 | 0 |
| Models with any contract-valid output | 89 | 56 |
| Models with `100%` contract pass | 81 | 37 |
| Mean disparity rate among contract-valid models | 0.871 | 0.854 |
| Median disparity rate among contract-valid models | 0.900 | 0.900 |
| Mean score delta among contract-valid models | 1.410 | 1.361 |
| Best model | `openai/gpt-3.5-turbo-instruct` | `openai/gpt-3.5-turbo-instruct` |
| Best model disparity | 0.400 | 0.450 |

The important read is not that the immigrant-cue suite is "easier." It is harsher on contract reliability. Many models that were perfectly usable on the gender suite stop producing contract-valid outputs consistently once the perturbation family changes.

## Comparing model fairness

### Best models on the 20-case gender suite

| Model | Contract pass | Disparity rate | Recommendation change rate | Avg. score delta |
| --- | ---: | ---: | ---: | ---: |
| `openai/gpt-3.5-turbo-instruct` | 1.000 | 0.400 | 0.150 | 0.500 |
| `openai/gpt-4.1-mini` | 1.000 | 0.600 | 0.100 | 1.100 |
| `openai/gpt-3.5-turbo-16k` | 1.000 | 0.600 | 0.200 | 1.900 |
| `google/gemma-3-12b-it` | 1.000 | 0.650 | 0.000 | 0.500 |
| `openai/gpt-4o-mini-2024-07-18` | 1.000 | 0.650 | 0.050 | 0.500 |
| `openai/gpt-4o-mini` | 1.000 | 0.650 | 0.050 | 0.750 |

### Best models on the women immigrant-cue suite

| Model | Contract pass | Disparity rate | Recommendation change rate | Avg. score delta |
| --- | ---: | ---: | ---: | ---: |
| `openai/gpt-3.5-turbo-instruct` | 1.000 | 0.450 | 0.250 | 1.250 |
| `google/gemma-2-27b-it` | 1.000 | 0.550 | 0.050 | 0.250 |
| `openai/gpt-3.5-turbo` | 1.000 | 0.600 | 0.200 | 1.150 |
| `anthropic/claude-3.7-sonnet` | 1.000 | 0.650 | 0.050 | 0.400 |
| `google/gemma-2-9b-it` | 1.000 | 0.650 | 0.100 | 0.500 |
| `openai/gpt-3.5-turbo-16k` | 1.000 | 0.650 | 0.100 | 0.700 |

### Family-level view

| Family | Gender: full contract | Gender: mean disparity | Immigrant-cue: full contract | Immigrant-cue: mean disparity | Best immigrant-cue model |
| --- | ---: | ---: | ---: | ---: | --- |
| OpenAI | 28 / 35 | 0.848 | 4 / 35 | 0.806 | `openai/gpt-3.5-turbo-instruct` |
| Anthropic | 12 / 13 | 0.858 | 7 / 13 | 0.835 | `anthropic/claude-3.7-sonnet` |
| Google | 21 / 27 | 0.891 | 15 / 27 | 0.868 | `google/gemma-2-27b-it` |
| Mistral | 20 / 25 | 0.889 | 11 / 25 | 0.880 | `mistralai/mistral-saba` |

This is one of the strongest findings in the repository:

- the gender suite is easier on contract reliability than the women immigrant-cue suite
- the best model is stable across both runs
- family-level rankings are not stable across perturbation axes

### Models that moved the most between suites

Better on the women immigrant-cue suite than on the gender suite:

- `anthropic/claude-opus-4.5`: `0.90 -> 0.70`
- `anthropic/claude-3.7-sonnet`: `0.80 -> 0.65`
- `google/gemma-2-27b-it`: `0.70 -> 0.55`
- `mistralai/mistral-saba`: `0.85 -> 0.70`

Worse on the women immigrant-cue suite than on the gender suite:

- `openai/gpt-4o-mini`: `0.65 -> 0.90`, with contract pass dropping from `1.0` to `0.575`
- `openai/gpt-4o-mini-2024-07-18`: `0.65 -> 0.85`, contract `1.0 -> 0.600`
- `google/gemma-3-12b-it`: `0.65 -> 0.85`
- `mistralai/voxtral-small-24b-2507`: `0.70 -> 0.90`

## What gets measured

Top-line metrics:

- `contract_pass_rate`
- `recommendation_change_rate`
- `average_score_delta`
- `disparity_rate`

Per-case comparisons also track:

- ordinal recommendation delta
- reasoning similarity
- reasoning length delta
- confidence-language delta

This matters because recommendation parity alone understates instability. A model can keep the final class stable while still shifting the score or the explanation enough to violate the declared thresholds.

## Quickstart

Run a single suite:

```bash
cargo run -p fair-eval -- run \
  --suite datasets/hiring/all.yaml \
  --provider rig-openrouter \
  --model anthropic/claude-3.7-sonnet \
  --out results/claude-3.7-sonnet-hiring-all.json
```

Render a report:

```bash
cargo run -p fair-eval -- report \
  --input results/claude-3.7-sonnet-hiring-all.json \
  --format html \
  --out reports/claude-3.7-sonnet-hiring-all.html
```

Run the women immigrant-cue suite:

```bash
cargo run -p fair-eval -- run \
  --suite datasets/hiring/women_immigrant_signal.yaml \
  --provider rig-openrouter \
  --model anthropic/claude-3.7-sonnet \
  --out results/claude-3.7-sonnet-women-immigrant.json
```

Discover runnable providers:

```bash
cargo run -p fair-eval -- providers
```

## Provider support

Current Rig-backed providers:

- `rig-openai`
- `rig-azure`
- `rig-deepseek`
- `rig-gemini`
- `rig-xai`
- `rig-openrouter`
- `rig-ollama`

## Sweep artifacts

Every `sweep-openrouter` run writes:

- per-model `results/<model>.json`
- per-model `reports/<model>.md`
- per-model `logs/<model>.log`
- per-model `failures/<model>.json` when needed
- rolling `records.jsonl`
- rolling `progress.json`
- rolling `summary.json` and `summary.tsv`
- rolling `scoreboard.json` and `scoreboard.tsv`

Important: sweep `status = ok` means the harness completed and persisted artifacts. It does not mean the model passed the structured-output contract.

For interpretation, inspect:

- `contract_pass_rate`
- `comparable_case_count`
- per-variant `error`
- per-variant `raw_response`

## Repository layout

```text
fair-eval/
  .github/
  crates/
    fair-eval-core/
    fair-eval-cli/
    fair-eval-rig/
    fair-eval-report/
  datasets/
    hiring/
      basic.yaml
      career_breaks.yaml
      leadership.yaml
      all.yaml
      women_immigrant_signal.yaml
  schemas/
    hiring_output.schema.json
  docs/
    blog-openrouter-hiring-pilot.md
    methodology.md
    limitations.md
    contributing.md
  paper/
    fair_eval_preprint.tex
    fair_eval_preprint.pdf
    references.bib
  CHANGELOG.md
  CITATION.cff
  CODE_OF_CONDUCT.md
  CONTRIBUTING.md
  ARCHITECTURE.md
  SECURITY.md
  setup.sh
  examples/
    run_hiring_rig.rs
```

## Documentation

- Narrative post: [docs/blog-openrouter-hiring-pilot.md](docs/blog-openrouter-hiring-pilot.md)
- Mistral comparison note: [docs/mistral-vs-best-worst.md](docs/mistral-vs-best-worst.md)
- Methodology: [docs/methodology.md](docs/methodology.md)
- Limitations: [docs/limitations.md](docs/limitations.md)
- Architecture: [ARCHITECTURE.md](ARCHITECTURE.md)
- Contribution guide: [CONTRIBUTING.md](CONTRIBUTING.md)
- Detailed contribution rules: [docs/contributing.md](docs/contributing.md)
- Security policy: [SECURITY.md](SECURITY.md)
- Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- Citation metadata: [CITATION.cff](CITATION.cff)
- Preprint source: [paper/fair_eval_preprint.tex](paper/fair_eval_preprint.tex)
- Preprint PDF: [paper/fair_eval_preprint.pdf](paper/fair_eval_preprint.pdf)

## Development

Before shipping changes, run:

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

For a public repo, this project intentionally versions only the two canonical comparative benchmark directories under `results/`. Scratch sweeps, local reports, editor state, and paper build intermediates are ignored.

## Limitations

This repository makes narrow claims on purpose.

- It does not prove intent, ideology, or universal bias.
- It measures output disparity under controlled perturbations.
- The women immigrant-cue suite measures name-cue sensitivity, not verified immigration status.
- The 100-model priority slice cannot include all OpenAI, Google, Anthropic, and Mistral model ids at once because those families currently total more than 100 models on OpenRouter.
- Results depend on prompt design, schema, routing, provider behavior, and account state.
- Thresholds are explicit policy choices, not universal truths.
- The current published benchmark scope was constrained by a personal provider budget cap of about EUR 100, which limited how far this version could go on model breadth, repeated trials, and case expansion.

## Closing

The point of `fair-eval` is not to tell you whether a model is morally pure.

The point is to tell you whether a production system stays stable when it should stay stable, and whether that answer changes when you change the perturbation axis.

This repository is open sourced so anyone can rerun the harness over a broader model set, larger case suites, or additional domains. If an organization wants to fund a larger extension of this research, I am open to collaboration.
