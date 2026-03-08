# Contributing

Thanks for taking the project seriously before opening a pull request.

## First-time setup

```bash
./setup.sh
```

## Before you open a PR

Run the required checks:

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

## Project-specific rules

The detailed contribution rules live in [docs/contributing.md](docs/contributing.md).

That document covers:

- dataset and benchmark design
- tag conventions
- artifact expectations
- documentation update rules
- sweep result hygiene

## Contribution scope

This repository is intentionally narrow.

- Keep new work grounded in measurable output disparity, not vague fairness language.
- Do not add a new domain without an explicit output contract and threshold policy.
- Keep benchmark selection deterministic.
- Keep hot-path I/O and network operations async when practical.

## Conduct and security

- Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- Security policy: [SECURITY.md](SECURITY.md)
