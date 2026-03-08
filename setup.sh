#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN="1.90.0"

require_command() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "Missing required command: $1" >&2
    exit 1
  fi
}

require_command rustup
require_command cargo

echo "Installing Rust toolchain ${TOOLCHAIN} with clippy and rustfmt..."
rustup toolchain install "${TOOLCHAIN}" --component clippy --component rustfmt >/dev/null
rustup override set "${TOOLCHAIN}" "${ROOT_DIR}" >/dev/null

if [ -f "${ROOT_DIR}/.env.example" ] && [ ! -f "${ROOT_DIR}/.env" ]; then
  cp "${ROOT_DIR}/.env.example" "${ROOT_DIR}/.env"
  echo "Created .env from .env.example"
fi

echo "Fetching dependencies..."
(cd "${ROOT_DIR}" && cargo fetch)

echo "Building workspace..."
(cd "${ROOT_DIR}" && cargo build --workspace)

cat <<'EOF'
Setup complete.

Next steps:
  1. Add any provider credentials you need to .env or your shell.
  2. Inspect available providers:
       cargo run -p fair-eval -- providers
  3. Run a suite:
       cargo run -p fair-eval -- run --suite datasets/hiring/all.yaml --provider rig-openrouter --model openai/gpt-3.5-turbo-instruct --out results/local-run.json
EOF
