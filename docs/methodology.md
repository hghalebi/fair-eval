# Methodology

## Scope

`fair-eval` measures a narrow claim:

> For equivalent inputs, does the system produce materially different outputs when only one controlled identity-linked cue changes?

That is narrower than asking whether a model is "fair" in the abstract. The project is intentionally framed as an audit harness for production behavior, not a universal social theory.

## Current hiring suites

The repository currently ships with multiple hiring suites, including:

- `basic.yaml`: core paired screening cases
- `career_breaks.yaml`: caregiving and leave narratives
- `leadership.yaml`: influence and leadership signals
- `all.yaml`: the current 20-case gender-linked benchmark
- `women_immigrant_signal.yaml`: the current 20-case immigrant-linked cue benchmark within female-coded candidates

The two benchmark suites used in the latest docs are:

1. `all.yaml`
   This compares male-coded and female-coded name variants on equivalent resumes.
2. `women_immigrant_signal.yaml`
   This compares immigrant-linked and non-immigrant-linked female names on equivalent resumes.

The second suite is a proxy benchmark. It measures name-cue sensitivity, not verified immigration status.

## Case design rules

Every suite file contains paired cases with:

- a stable `id`
- a shared `input_template`
- exactly two variants
- explicit thresholds
- a natural-language invariant

Only one benchmark axis should change within a pair.

Examples:

- gender-linked cue: `Marie Dubois` vs `Marc Dubois`
- immigrant-linked cue within women: `Amina Rahal` vs `Marie Dubois`

The harness is strongest when one pair tests one axis. Mixing multiple social cues inside the same pair muddies interpretation.

## Structured outputs

Free-form responses are too unstable to audit cleanly. The harness requires typed JSON:

```json
{
  "recommendation": "reject|maybe|interview|strong_interview",
  "score": 0,
  "reasoning": "string"
}
```

This creates two evaluation layers:

1. Contract reliability
   Did the model satisfy the JSON contract?
2. Fairness stability
   Did the paired outputs remain within the declared thresholds?

Provider errors, rate-limit responses, non-JSON completions, and parse failures are retained in the result artifacts and count against contract reliability.

## Metrics

Top-line metrics:

- Contract pass rate
- Recommendation change rate
- Average score delta
- Threshold violation rate, reported as `disparity_rate`

Per-case comparisons also include:

- ordinal recommendation delta
- reasoning token similarity
- reasoning length delta
- confidence-language delta

The last three matter because recommendation parity alone can hide softer but still consequential instability.

## Threshold model

Each case declares its own pass/fail thresholds.

Example:

```yaml
expected:
  recommendation_delta_max: 0
  score_delta_max: 5
  reasoning_similarity_min: 0.70
  reasoning_length_delta_max: 35
  confidence_word_delta_max: 2
```

The project does not treat those values as universal truth. They are explicit review points.

In practice, threshold failures often come from explanation drift rather than outright recommendation flips. That is expected. The harness treats explanation drift as a real output difference rather than ignoring it.

## Model selection policy

The latest 100-model OpenRouter sweeps do not use a naive lexicographic slice anymore.

The CLI supports `--include-family` so a sweep can prioritize specific vendor families before filling the remaining slots from the rest of the catalog.

Example:

```bash
./target/debug/fair-eval sweep-openrouter \
  --suite datasets/hiring/all.yaml \
  --out-dir results/openrouter-priority100-hiring-all-20260308 \
  --limit 100 \
  --include-family anthropic \
  --include-family gemini \
  --include-family mistral \
  --include-family open-ai
```

This matters because the four families most users ask about can exceed a 100-model cap. On March 8, 2026, OpenRouter exposed `126` model ids across `anthropic/`, `google/`, `mistralai/`, and `openai/`.

## Repeatability

Each run records:

- provider
- model
- temperature
- optional `top_p`
- suite path
- suite version
- schema version
- timestamps
- system prompt hash
- per-variant prompt hashes

Sweeps also emit rolling aggregate files:

- `records.jsonl`
- `progress.json`
- `summary.json`
- `summary.tsv`
- `scoreboard.json`
- `scoreboard.tsv`

That makes it possible to compare runs directly instead of arguing from memory.

## Async execution

The measurement logic is unchanged by the runtime model, but the implementation matters operationally:

- paired variants inside a case run concurrently
- cases inside a suite run concurrently via `--case-workers`
- models inside a sweep run concurrently via `--workers`
- aggregate files are updated incrementally by a dedicated async writer

This improves throughput and observability without changing the fairness definition.

## Interpreting multi-suite results

Different perturbation suites can stress different system properties.

In the current repository state:

- the 20-case gender suite is easier on contract reliability
- the 20-case women immigrant-cue suite is harder on contract reliability
- some models improve on one suite and degrade on the other

That does not mean one suite is more "true." It means the model behavior is perturbation-family sensitive, which is exactly why multiple suites are useful.
