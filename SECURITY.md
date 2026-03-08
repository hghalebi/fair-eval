# Security Policy

## Supported versions

`fair-eval` is still pre-1.0 software. Security fixes are applied on the latest `main` branch state rather than backported to older tags.

## Reporting a vulnerability

Do not open a public issue for a suspected security vulnerability.

Preferred disclosure path:

1. Use GitHub's private vulnerability reporting for the repository if it is enabled.
2. If private reporting is not enabled yet, contact the maintainer privately before disclosure.

When you report an issue, include:

- affected crate or command
- exact version or commit
- reproduction steps
- impact assessment
- whether the issue requires provider credentials or specific environment state

The project will acknowledge a credible report as quickly as practical and coordinate a fix before public disclosure when possible.

## Scope

Security issues include:

- unsafe handling of secrets or API keys
- benchmark artifacts leaking sensitive inputs
- command execution or filesystem bugs that can be exploited through normal project use
- provider integration bugs that expose credentials or private data

They do not include:

- benchmark disagreements
- model-quality complaints
- fairness-threshold policy disagreements without a security impact
