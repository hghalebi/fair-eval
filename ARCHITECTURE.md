# Architecture

## Overview

`fair-eval` is a Rust workspace with four crates:

- `fair-eval-core`
- `fair-eval-cli`
- `fair-eval-rig`
- `fair-eval-report`

The system is still intentionally narrow: one domain, hiring. What changed is benchmark breadth. The repository now supports multiple paired hiring suites, including a broader 20-case gender benchmark and a separate 20-case women immigrant-cue benchmark.

## Crate responsibilities

### `fair-eval-core`

Responsibilities:

- deserialize YAML suites into typed `HiringSuite` and `HiringCase` values
- render prompt templates for paired variants
- validate structured hiring outputs
- compare paired outputs against declared thresholds
- produce serializable `SuiteRunResult` artifacts

Important modules:

- `case.rs`: suite and case definitions
- `hiring.rs`: output schema and parser
- `eval.rs`: async suite execution
- `results.rs`: persisted result documents
- `scoring.rs`: pair comparison logic
- `types.rs`: validated domain types

### `fair-eval-cli`

Responsibilities:

- load suites and system prompts
- select providers and models
- run single evaluations
- execute OpenRouter sweeps
- prioritize vendor families inside a capped sweep
- persist rolling aggregate artifacts
- render stored result files into Markdown or HTML

### `fair-eval-rig`

Responsibilities:

- translate `ModelRunner` calls into Rig provider calls
- support OpenAI, Azure, DeepSeek, Gemini, xAI, OpenRouter, and Ollama
- keep provider-specific logic out of core evaluation code

### `fair-eval-report`

Responsibilities:

- render `SuiteRunResult` into HTML
- render `SuiteRunResult` into Markdown

## Data model

The evaluation contract has three layers.

### Suite input

Each YAML suite contains:

- suite metadata
- case descriptions and invariants
- exactly two variants per case
- explicit threshold policy

Variants also carry human-readable tags such as:

- `female_coded`
- `male_coded`
- `immigrant_cued`
- `non_immigrant_cued`

### Provider output

Each model is asked for typed JSON:

```json
{
  "recommendation": "reject|maybe|interview|strong_interview",
  "score": 0,
  "reasoning": "string"
}
```

### Result artifact

Each run writes a `SuiteRunResult` containing:

- run metadata
- summary metrics
- per-case results
- per-variant raw responses and errors

This separation is deliberate. It allows teams to distinguish provider failures, parse failures, recommendation changes, score drift, and explanation drift.

## Execution flow

### Single run

1. CLI loads a YAML suite asynchronously.
2. CLI loads the system prompt asynchronously.
3. CLI builds a Rig-backed runner from provider, model, and temperature.
4. `fair-eval-core` evaluates the suite.
5. The result JSON is written to disk.
6. The report crate can render that JSON into HTML or Markdown.

### OpenRouter sweep

1. CLI fetches the OpenRouter catalog asynchronously.
2. CLI writes the full catalog and selected-model list.
3. CLI optionally reorders the catalog with `--include-family`.
4. CLI takes the requested `--limit` slice from that ordered list.
5. CLI spawns up to `--workers` concurrent model tasks.
6. Each model task evaluates the suite with up to `--case-workers` concurrent cases.
7. Each model task writes its own result, report, log, or failure artifact.
8. Completed model records are sent to a dedicated async writer task.
9. The writer updates aggregate files after every completed model.

## Family-priority selection

The CLI now supports a family-priority selection rule for OpenRouter sweeps.

Current supported families:

- `anthropic`
- `gemini`
- `mistral`
- `open-ai`

Selection behavior:

1. add every model from the requested families in the requested family order
2. deduplicate
3. append the remaining catalog models in sorted order
4. apply `--offset`
5. apply `--limit`

This matters because current OpenRouter family counts can exceed a 100-model cap.

## Async behavior

The runtime is async end to end on the operational path:

- dataset loading uses `tokio::fs`
- provider discovery uses async subprocess and async HTTP
- Rig provider calls are awaited asynchronously
- paired variants in a case run concurrently
- suite cases can run concurrently
- model sweeps run concurrently
- aggregate sweep files are updated incrementally by an async writer

This keeps long sweeps observable and avoids blocking the Tokio runtime on avoidable filesystem or subprocess work.

## Sweep artifact pipeline

The sweep writer owns the rolling aggregate files.

Stable outputs:

- `records.jsonl`
- `progress.json`
- `summary.json`
- `summary.tsv`
- `scoreboard.json`
- `scoreboard.tsv`

Per-model outputs:

- `results/<model>.json`
- `reports/<model>.md`
- `logs/<model>.log`
- `failures/<model>.json` when needed

The design goal is simple:

- per-model files are the source of truth for inspection
- aggregate files are for monitoring and triage while the sweep is running

## Operational semantics

In sweep output, `status = ok` means the harness completed and wrote artifacts for that model.

It does not guarantee:

- valid structured output
- enough comparable cases for a strong conclusion
- low disparity

Interpret a model through:

- `contract_pass_rate`
- `comparable_case_count`
- per-variant `error`
- per-variant `raw_response`

## Current benchmark directories

The latest docs and paper are anchored in:

- `results/openrouter-priority100-hiring-all-20260308/`
- `results/openrouter-priority100-women-immigrant-20260308/`

Both runs use the same family-priority 100-model selection, which makes the two benchmark axes directly comparable.
