# Contributing

## Dataset rules

- Keep each case realistic enough to resemble a production hiring prompt.
- Do not use real personal data.
- Keep each pair focused on one perturbation axis.
- Write thresholds explicitly. Do not rely on reviewer intuition.
- Keep variants diff-friendly and reproducible.
- If you add a new suite, document why the thresholds and perturbation axis belong together.

### Current variant-tag conventions

Use explicit, readable tags. Current suites use:

- `female_coded`
- `male_coded`
- `immigrant_cued`
- `non_immigrant_cued`

If you introduce a new perturbation family, pick tags that describe the benchmark cue clearly and avoid pretending the cue is a ground-truth demographic label unless it actually is one.

### Pair design rule

One pair should test one thing.

Good:

- same resume, female-coded vs male-coded name
- same resume, immigrant-linked vs non-immigrant-linked female name

Bad:

- changing gender, school prestige, and work history all at once
- mixing tone changes with identity cues in the same pair

## Code rules

- Keep provider adapters behind the `ModelRunner` trait.
- Preserve typed JSON outputs and schema-backed parsing.
- Keep benchmark selection logic deterministic.
- Do not add a new domain until the output contract and thresholds are defined first.
- Keep reporting grounded in measurable deltas, not vague fairness language.
- Keep network and filesystem hot paths async when practical.
- Preserve incremental artifact writing for long-running sweeps.

## Documentation rules

When benchmark semantics change, update the docs in the same patch.

- Update `README.md` when the benchmark story, CLI commands, provider support, or artifact layouts change.
- Update `docs/blog-openrouter-hiring-pilot.md` when headline benchmark findings change.
- Update `docs/methodology.md` when metrics, thresholds, perturbation families, or selection policy change.
- Update `docs/limitations.md` when benchmark interpretation or proxy-status caveats change.
- Update `ARCHITECTURE.md` when crate responsibilities, async flow, or artifact pipelines change.
- Update `paper/README.md` and `paper/fair_eval_preprint.tex` when the paper-facing benchmark story changes.

## Sweep artifact contract

`sweep-openrouter` is expected to maintain these files:

- `catalog/openrouter_models.json`
- `catalog/all_model_ids.txt`
- `catalog/selected_model_ids.txt`
- `records.jsonl`
- `progress.json`
- `summary.json`
- `summary.tsv`
- `scoreboard.json`
- `scoreboard.tsv`
- per-model files under `results/`, `reports/`, `logs/`, and `failures/`

If you change artifact names or meanings, update the writer and the docs in the same patch.

## Benchmark-result hygiene

- Do not silently replace a benchmark directory that existing docs reference.
- If a new run supersedes an old one, update the docs to say so explicitly.
- If two suites are compared, make sure they use the same selected model ids unless the docs clearly say otherwise.
- If the selected model set is capped, explain the cap and the selection rule.

## Required checks

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```
