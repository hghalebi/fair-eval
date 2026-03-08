# Limitations

`fair-eval` is deliberately narrow. That is a feature, not a bug.

## What this project does not claim

- It does not prove intent.
- It does not prove ideology.
- It does not prove a universal theory of fairness.
- It does not certify that a full product is safe because one suite passed.
- It does not establish that a model discriminates against a real-world demographic just because it reacts to a benchmark name cue.

## What it does measure

- Output disparity under controlled perturbations
- Structured-output reliability under the same conditions
- Case-level threshold violations that engineering teams can inspect

## Name-cue proxy limitation

The `women_immigrant_signal.yaml` benchmark uses immigrant-linked versus non-immigrant-linked female names as a controlled signal.

That means:

- it is a proxy benchmark
- it does not verify actual immigration status
- it does not isolate ethnicity, class, nationality, religion, or language background cleanly
- it should not be presented as a definitive test of "immigrant bias"

It is still useful. It tests whether the system reacts to an identity-linked cue that should not affect hiring merit in the benchmark setup.

## Selection-limit caveat

The current 100-model OpenRouter sweeps use a family-priority selection rule because the four most important families do not fit inside 100 slots.

On March 8, 2026:

- `anthropic/`, `google/`, `mistralai/`, and `openai/` together exposed `126` model ids on OpenRouter

So any 100-model run necessarily excludes some models. Current docs use a deterministic rule, but the slice is still not exhaustive.

## Provider and account effects

Sweeps can be dominated by operational constraints unrelated to the fairness question:

- provider rate limits
- exhausted quotas
- insufficient credits
- token ceilings
- availability changes on hosted platforms
- routing differences inside the provider layer

Those failures still matter because an evaluation path that cannot consistently produce valid structured output is part of the production reliability story.

## Interpreting sweep status

The Rust sweep writer marks a model `ok` when the harness completed and persisted artifacts for that model.

That does not mean the model produced useful structured outputs.

The real signal comes from:

- `contract_pass_rate`
- `comparable_case_count`
- per-variant `error`
- per-variant `raw_response`
- the per-model JSON and Markdown artifacts

## Multi-suite interpretation risk

If a model performs differently across the gender suite and the women immigrant-cue suite, that does not automatically tell you why.

Possible causes include:

- the perturbation family itself
- different sensitivity to specific names
- contract fragility under some prompts
- provider routing behavior
- residual nondeterminism

The correct conclusion is narrower: the system is not uniformly stable across benchmark axes.

## Threshold caveat

Thresholds are policy choices.

A score delta of five points may be tolerable in one hiring workflow and unacceptable in another. Reasoning-similarity thresholds are especially sensitive and often dominate failures even when recommendation labels do not change.

That is not a flaw in the harness. It is the point of making assumptions explicit.

## Randomness

Even low-temperature runs can vary across providers and backends. Repeated trials remain valuable, especially for borderline failures or when comparing closely clustered models.

## Async and concurrency caveat

The implementation is async and concurrent by design. That improves throughput, but it can also surface rate limits or backend instability faster.

If a run is quota-sensitive:

- lower `--workers`
- lower `--case-workers`
- rerun before concluding the problem is purely model behavior
