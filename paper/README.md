# Preprint Draft

This directory contains the current arXiv-style preprint draft for `fair-eval`.

The manuscript is now aligned with the expanded March 8, 2026 benchmark state:

- one 20-case gender-linked hiring suite
- one 20-case women immigrant-cue hiring suite
- two OpenRouter sweeps over the same family-priority 100-model slice

Primary artifact directories:

- `results/openrouter-priority100-hiring-all-20260308/`
- `results/openrouter-priority100-women-immigrant-20260308/`

Source files:

- `fair_eval_preprint.tex`
- `references.bib`

Compiled artifact:

- `fair_eval_preprint.pdf`

## Compile

If `tectonic` is available:

```bash
tectonic --keep-logs --keep-intermediates fair_eval_preprint.tex
```

If a traditional TeX toolchain is available:

```bash
latexmk -pdf fair_eval_preprint.tex
```

## Scope of the draft

The manuscript is written as a restrained systems paper, not a grand social claim.

It reports:

- the Rust-native harness design
- the family-priority 100-model OpenRouter selection rule
- side-by-side results for the gender suite and the women immigrant-cue suite
- the distinction between contract reliability and fairness stability

Important: the women immigrant-cue suite is described as a proxy benchmark based on name cues. It should not be presented as a direct test of verified immigration status.
