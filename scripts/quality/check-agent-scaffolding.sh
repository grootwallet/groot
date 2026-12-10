#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."

fail() {
  echo "Agent scaffolding failed: $1" >&2
  exit 1
}

for guide in \
  AGENTS.md \
  docs/product-spec.md \
  docs/architecture.md \
  docs/flows.md \
  docs/design-system.md \
  docs/engineering-standards.md \
  docs/implementation-status.md \
  docs/bip-support.md \
  docs/agent-harness.md \
  .github/workflows/ci.yml; do
  [[ -f "${guide}" ]] || fail "missing ${guide}"
done

require_text() {
  local file="$1"
  local text="$2"
  grep -Fq -- "${text}" "${file}" || fail "${file} must include: ${text}"
}

require_text .github/workflows/ci.yml 'pnpm validate'
require_text .github/workflows/ci.yml 'pnpm test:sbom'
require_text .github/workflows/ci.yml 'pnpm test:acceptance'
require_text .github/workflows/ci.yml 'cargo clippy --locked --all-targets --all-features -- -D warnings'
require_text .github/workflows/ci.yml 'cargo clippy --locked --lib --bins --all-features -- -D warnings -D clippy::unwrap_used'
require_text .github/workflows/ci.yml 'node ../scripts/quality/check-rust-production-panics.mjs'
require_text .github/workflows/experimental-desktop.yml 'cargo clippy --locked --lib --bins --all-features -- -D warnings -D clippy::unwrap_used'
require_text .github/workflows/experimental-desktop.yml 'node ../scripts/quality/check-rust-production-panics.mjs'
require_text .github/workflows/ci.yml 'cargo test --locked --all-targets --all-features'
require_text .github/workflows/ci.yml 'cargo test --locked --doc --all-features'
node --test scripts/quality/check-adr-history.test.mjs
node --test scripts/quality/check-rust-production-panics.test.mjs

node <<'NODE'
import { readFileSync } from 'node:fs';
import { validationGroups } from './scripts/quality/validate.mjs';

const packageJson = JSON.parse(readFileSync('package.json', 'utf8'));
const requiredScripts = [
  'format',
  'format:check',
  'check',
  'test',
  'test:acceptance',
  'test:boundaries',
  'test:agent-scaffolding',
  'test:secret-surfaces',
  'test:coverage',
  'test:coverage:rust',
  'test:integration:regtest',
  'test:sbom',
  'test:full',
  'validate'
];

for (const script of requiredScripts) {
  if (!packageJson.scripts?.[script]) {
    console.error(`Agent scaffolding failed: package.json is missing ${script}`);
    process.exit(1);
  }
}

if (packageJson.engines?.node !== '24.19.0' || packageJson.engines?.pnpm !== '11.13.1') {
  console.error('Agent scaffolding failed: documented Node/pnpm pins drifted');
  process.exit(1);
}

if (!validationGroups(packageJson.scripts, 'standard').flat().includes('test:agent-scaffolding')) {
  console.error('Agent scaffolding failed: validate does not run the scaffolding gate');
  process.exit(1);
}

if (!validationGroups(packageJson.scripts, 'standard').flat().includes('test:boundaries')) {
  console.error('Agent scaffolding failed: validate does not run the source boundary gate');
  process.exit(1);
}

if (!validationGroups(packageJson.scripts, 'standard').flat().includes('test:secret-surfaces')) {
  console.error('Agent scaffolding failed: validate does not run the secret-surface gate');
  process.exit(1);
}

if (readFileSync('.node-version', 'utf8').trim() !== '24.19.0') {
  console.error('Agent scaffolding failed: .node-version drifted');
  process.exit(1);
}

if (!readFileSync('rust-toolchain.toml', 'utf8').includes('channel = "1.97.1"')) {
  console.error('Agent scaffolding failed: rust-toolchain.toml drifted');
  process.exit(1);
}
NODE

echo "Agent scaffolding: complete and internally consistent."
