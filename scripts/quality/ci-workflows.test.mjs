import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  realpathSync,
  renameSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { parseDocument } from 'yaml';
import { selectCiValidationScript } from './ci-validation-mode.mjs';
import {
  assertPatchedGlib,
  regressionCompilerArguments,
  selectCompiledGlib
} from './glib-variant-regression.mjs';
import {
  REQUIRED_BROWSER_SHARDS,
  assertBrowserShardPlan,
  assertCompleteShardInventory,
  parsePlaywrightList
} from './browser-shard-inventory.mjs';
import {
  INTERNAL_ATTESTATION_POLICY,
  assertApprovedAttestationResults,
  buildGhVerifyArguments,
  extractProtectedEnvironmentExtensions,
  requireSafeGhVersion
} from '../release/verify-internal-artifact-attestation.mjs';

const root = new URL('../../', import.meta.url);
function workflow(path) {
  const document = parseDocument(readFileSync(new URL(path, root), 'utf8'), {
    uniqueKeys: true,
    maxAliasCount: 0
  });
  assert.deepEqual(document.errors, [], `${path} must be valid YAML`);
  return document.toJS({ maxAliasCount: 0 });
}
const ci = workflow('.github/workflows/ci.yml');
const fuzz = workflow('.github/workflows/fuzz.yml');
const internal = workflow('.github/workflows/experimental-desktop.yml');
const crossPlatformBuilder = readFileSync(
  new URL('scripts/release/build-cross-platform-testnet4.mjs', root),
  'utf8'
);
const runs = (job) => job.steps.flatMap((step) => (step.run ? [step.run] : []));
const aggregate = ci.jobs.frontend;
const aggregateStep = aggregate.steps.find((step) => step.env?.CI_REQUIRED_RESULTS);
const aggregateCode = aggregateStep.run.match(/<<'NODE'\n([\s\S]*?)\nNODE\s*$/)?.[1];
assert.ok(aggregateCode, 'the required gate must have an executable result validator');
const lanes = ['frontend-checks', 'browser', 'rust', 'rust-audit', 'rust-coverage'];
const successful = () => Object.fromEntries(lanes.map((lane) => [lane, { result: 'success' }]));

function listBrowserTests(project, shard) {
  const args = ['exec', 'playwright', 'test', '--list', '--fully-parallel', `--project=${project}`];
  if (shard) args.push(`--shard=${shard.shard}/${shard.shards}`);
  const result = spawnSync(process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm', args, {
    cwd: fileURLToPath(root),
    encoding: 'utf8',
    env: { ...process.env, FORCE_COLOR: '0' }
  });
  assert.equal(result.status, 0, result.stderr || result.stdout);
  const inventory = parsePlaywrightList(result.stdout, project);
  assert.ok(inventory.length > 0, `${project} browser inventory must not be empty`);
  return inventory;
}

function derLength(length) {
  if (length < 0x80) return Buffer.from([length]);
  const bytes = [];
  for (let value = length; value > 0; value = Math.floor(value / 256)) bytes.unshift(value & 0xff);
  return Buffer.from([0x80 | bytes.length, ...bytes]);
}

function der(tag, content) {
  return Buffer.concat([Buffer.from([tag]), derLength(content.length), content]);
}

function attestationCertificate(
  environment = INTERNAL_ATTESTATION_POLICY.deploymentEnvironment,
  subject = INTERNAL_ATTESTATION_POLICY.tokenSubject,
  additions = []
) {
  const extension = (lastOidByte, value) =>
    der(
      0x30,
      Buffer.concat([
        der(0x06, Buffer.from([0x2b, 0x06, 0x01, 0x04, 0x01, 0x83, 0xbf, 0x30, 0x01, lastOidByte])),
        der(0x04, der(0x0c, Buffer.from(value, 'utf8')))
      ])
    );
  return der(
    0x30,
    der(0x30, Buffer.concat([extension(0x17, environment), extension(0x18, subject), ...additions]))
  );
}

function attestationResult(commit, rawCertificate = attestationCertificate(), overrides = {}) {
  return {
    attestation: {
      bundle: {
        verificationMaterial: { certificate: { rawBytes: rawCertificate.toString('base64') } }
      }
    },
    verificationResult: {
      signature: {
        certificate: {
          subjectAlternativeName: INTERNAL_ATTESTATION_POLICY.certificateIdentity,
          issuer: INTERNAL_ATTESTATION_POLICY.oidcIssuer,
          buildSignerDigest: commit,
          runnerEnvironment: 'github-hosted',
          sourceRepositoryURI: `https://github.com/${INTERNAL_ATTESTATION_POLICY.repository}`,
          sourceRepositoryDigest: commit,
          sourceRepositoryRef: INTERNAL_ATTESTATION_POLICY.sourceRef,
          sourceRepositoryIdentifier: INTERNAL_ATTESTATION_POLICY.repositoryId,
          sourceRepositoryOwnerIdentifier: INTERNAL_ATTESTATION_POLICY.repositoryOwnerId,
          buildConfigURI: INTERNAL_ATTESTATION_POLICY.certificateIdentity,
          buildConfigDigest: commit,
          ...overrides
        }
      }
    }
  };
}
function checkResults(results) {
  return spawnSync(process.execPath, ['--input-type=module', '-e', aggregateCode], {
    encoding: 'utf8',
    env: { ...process.env, CI_REQUIRED_RESULTS: JSON.stringify(results) }
  });
}

function ciValidationStep() {
  const steps = ci.jobs['frontend-checks'].steps.filter((step) =>
    step.run?.includes('node scripts/quality/ci-validation-mode.mjs')
  );
  assert.equal(steps.length, 1, 'CI must select one complete validation command');
  return steps[0];
}

test('CI preserves accepted ADR history against the event base', () => {
  const steps = ci.jobs['frontend-checks'].steps;
  const matches = steps.filter((step) =>
    step.run?.includes('node scripts/quality/check-adr-history.mjs')
  );
  assert.equal(matches.length, 1, 'one executable ADR history step is required');
  const step = matches[0];
  assert.equal(
    step.env?.BASE_SHA,
    "${{ github.event_name == 'pull_request' && github.event.pull_request.base.sha || github.event.before }}"
  );
  assert.equal(
    step.run.trim(),
    'git fetch --no-tags --depth=1 origin "$BASE_SHA"\n' +
      'node scripts/quality/check-adr-history.mjs --base "$BASE_SHA"'
  );
  assert.ok(steps.indexOf(step) < steps.indexOf(ciValidationStep()));
});

function checkCiValidationWorkflow({ eventName, ref, status = 0, selectorOutput }) {
  const directory = mkdtempSync(join(tmpdir(), 'groot-ci-context-'));
  const selected = join(directory, 'selected-script');
  try {
    const result = spawnSync(
      process.platform === 'win32' ? 'bash' : '/bin/bash',
      [
        '-e',
        '-c',
        `pnpm() {
          printf '%s\\n' "$@" >> "$GROOT_CI_TEST_SELECTED"
          return "$GROOT_CI_TEST_STATUS"
        }
        if [[ "$GROOT_CI_TEST_OVERRIDE_SELECTOR" == 1 ]]; then
          node() { printf '%s\\n' "$GROOT_CI_TEST_SELECTOR_OUTPUT"; }
        fi
        ${ciValidationStep().run}`
      ],
      {
        cwd: fileURLToPath(root),
        encoding: 'utf8',
        env: {
          ...process.env,
          GITHUB_EVENT_NAME: eventName ?? '',
          GITHUB_REF: ref ?? '',
          RUNNER_TEMP: directory.replaceAll('\\', '/'),
          GROOT_CI_TEST_SELECTED: selected.replaceAll('\\', '/'),
          GROOT_CI_TEST_STATUS: String(status),
          GROOT_CI_TEST_OVERRIDE_SELECTOR: selectorOutput === undefined ? '0' : '1',
          GROOT_CI_TEST_SELECTOR_OUTPUT: selectorOutput ?? ''
        }
      }
    );
    return {
      ...result,
      selectedScript: existsSync(selected) ? readFileSync(selected, 'utf8') : null
    };
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test('CI validation keeps main strict and recognizes only canonical pull-request merge refs', () => {
  assert.deepEqual(ci.on, { pull_request: null, push: { branches: ['main'] } });
  assert.equal(selectCiValidationScript('push', 'refs/heads/main'), 'validate:ci');
  for (const number of [1, 122, Number.MAX_SAFE_INTEGER]) {
    assert.equal(
      selectCiValidationScript('pull_request', `refs/pull/${number}/merge`),
      'validate:internal'
    );
  }
  for (const [eventName, ref] of [
    [undefined, undefined],
    ['', ''],
    ['pull_request_target', 'refs/pull/122/merge'],
    ['workflow_dispatch', 'refs/heads/main'],
    ['workflow_run', 'refs/heads/main'],
    ['push', 'refs/heads/codex/post-53-maintainability'],
    ['push', 'refs/pull/122/merge'],
    ['push', 'refs/tags/v5.3.0'],
    ['push', 'refs/heads/main\n'],
    ['pull_request', 'refs/heads/main'],
    ['pull_request', 'refs/pull/122/head'],
    ['pull_request', 'refs/pull/0/merge'],
    ['pull_request', 'refs/pull/01/merge'],
    ['pull_request', 'refs/pull/-1/merge'],
    ['pull_request', 'refs/pull/9007199254740992/merge'],
    ['pull_request', 'refs/pull/122/merge\n'],
    ['pull_request', ' refs/pull/122/merge'],
    ['pull_request', 'refs/pull/122/merge; exit 0'],
    ['pull_request', undefined],
    ['pull_request', null],
    ['pull_request', 122]
  ]) {
    assert.throws(
      () => selectCiValidationScript(eventName, ref),
      /Unsupported GitHub CI event\/ref context/
    );
  }
});

test('CI validation selector CLI emits only fixed scripts and rejects missing context or arguments', () => {
  const selector = fileURLToPath(new URL('scripts/quality/ci-validation-mode.mjs', root));
  for (const [eventName, ref, expected] of [
    ['push', 'refs/heads/main', 'validate:ci\n'],
    ['pull_request', 'refs/pull/122/merge', 'validate:internal\n']
  ]) {
    const result = spawnSync(process.execPath, [selector], {
      encoding: 'utf8',
      env: { ...process.env, GITHUB_EVENT_NAME: eventName, GITHUB_REF: ref }
    });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, expected);
  }
  for (const [args, eventName, ref] of [
    [[], '', ''],
    [['validate:internal'], 'push', 'refs/heads/main']
  ]) {
    const result = spawnSync(process.execPath, [selector, ...args], {
      encoding: 'utf8',
      env: { ...process.env, GITHUB_EVENT_NAME: eventName, GITHUB_REF: ref }
    });
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout, '');
  }
});

test('CI validation executes one complete selected pass and propagates its failure through tee', () => {
  for (const [eventName, ref, script] of [
    ['push', 'refs/heads/main', 'validate:ci'],
    ['pull_request', 'refs/pull/122/merge', 'validate:internal']
  ]) {
    for (const status of [0, 17]) {
      const result = checkCiValidationWorkflow({ eventName, ref, status });
      assert.equal(result.status, status, result.stderr);
      assert.equal(result.selectedScript, `${script}\n`);
    }
  }
});

test('CI validation rejects unsupported contexts and unexpected selector output before invoking pnpm', () => {
  for (const context of [
    { eventName: '', ref: '' },
    { eventName: 'pull_request_target', ref: 'refs/pull/122/merge' },
    { eventName: 'push', ref: 'refs/heads/feature' },
    { eventName: 'pull_request', ref: 'refs/pull/122/head' },
    ...['', 'validate:ci extra', 'validate:internal\nvalidate:ci', 'validate:ci; exit 0'].map(
      (selectorOutput) => ({ eventName: 'push', ref: 'refs/heads/main', selectorOutput })
    )
  ]) {
    const result = checkCiValidationWorkflow(context);
    assert.notEqual(result.status, 0);
    assert.equal(result.selectedScript, null);
  }
});

test('required acceptance gate succeeds only with the complete successful inventory', () => {
  assert.equal(aggregate.if, 'always()');
  assert.deepEqual(aggregate.needs, lanes);
  assert.equal(aggregateStep.env.CI_REQUIRED_RESULTS, '${{ toJSON(needs) }}');
  const result = checkResults(successful());
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Every required acceptance lane succeeded/);
});

test('required acceptance gate propagates failure, cancellation and skipped lanes', () => {
  for (const lane of lanes) {
    for (const status of ['failure', 'cancelled', 'skipped', 'pending', undefined]) {
      const results = successful();
      results[lane] = status === undefined ? {} : { result: status };
      const result = checkResults(results);
      assert.notEqual(result.status, 0, `${lane}: ${String(status)}`);
      assert.match(result.stderr, /did not succeed/);
    }
  }
});

test('required acceptance gate rejects missing, unexpected and malformed results', () => {
  for (const lane of lanes) {
    const results = successful();
    delete results[lane];
    assert.notEqual(checkResults(results).status, 0, `missing ${lane}`);
  }
  assert.notEqual(checkResults({ ...successful(), unreviewed: { result: 'success' } }).status, 0);
  for (const results of [null, [], {}, 'success']) {
    assert.notEqual(checkResults(results).status, 0);
  }
});

test('browser projects keep their complete case inventory and independent failure evidence', () => {
  const browser = ci.jobs.browser;
  assert.equal(browser.strategy['fail-fast'], false);
  const matrix = browser.strategy.matrix.include;
  assert.equal(assertBrowserShardPlan(matrix), 8);
  assert.deepEqual(matrix, [
    { project: 'desktop', browser: 'chromium', shard: 1, shards: 4 },
    { project: 'desktop', browser: 'chromium', shard: 2, shards: 4 },
    { project: 'desktop', browser: 'chromium', shard: 3, shards: 4 },
    { project: 'desktop', browser: 'chromium', shard: 4, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 1, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 2, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 3, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 4, shards: 4 }
  ]);
  const commands = runs(browser);
  const sync = 'pnpm exec svelte-kit sync';
  assert.ok(commands.includes(sync));
  assert.ok(commands.includes('pnpm exec playwright install --with-deps ${{ matrix.browser }}'));
  const acceptance = commands.find((command) => command.includes('pnpm test:acceptance'));
  assert.ok(acceptance);
  assert.ok(commands.indexOf(sync) < commands.indexOf(acceptance));
  assert.match(acceptance, /--global-timeout=1500000(?:[;\s]|$)/);
  assert.match(acceptance, /--fully-parallel(?:[;\s]|$)/);
  assert.match(acceptance, /--project=\$\{\{ matrix\.project \}\}/);
  assert.match(acceptance, /--shard=\$\{\{ matrix\.shard \}\}\/\$\{\{ matrix\.shards \}\}/);
  assert.match(acceptance, /--workers=1(?:[;\s]|$)/);
  assert.doesNotMatch(acceptance, /--(?:grep|pass-with-no-tests|retries)(?:[=\s]|$)/);
  const evidence = browser.steps.find((step) => step.uses?.startsWith('actions/upload-artifact@'));
  assert.equal(evidence.if, 'always()');
  assert.equal(
    evidence.with.name,
    'browser-${{ matrix.project }}-shard-${{ matrix.shard }}-of-${{ matrix.shards }}-${{ github.sha }}'
  );
  assert.match(evidence.with.path, /matrix\.project/);
  assert.match(evidence.with.path, /matrix\.shard/);
  assert.match(evidence.with.path, /matrix\.shards/);
  assert.match(evidence.with.path, /test-results\//);
});

test('browser shard lists cover each project exactly once', () => {
  const matrix = ci.jobs.browser.strategy.matrix.include;
  for (const project of Object.keys(REQUIRED_BROWSER_SHARDS)) {
    const rows = matrix.filter((row) => row.project === project);
    const fullInventory = listBrowserTests(project);
    const shardInventories = rows.map((row) => ({
      label: `${project}:${row.shard}/${row.shards}`,
      tests: listBrowserTests(project, row)
    }));
    assert.equal(
      assertCompleteShardInventory(fullInventory, shardInventories),
      fullInventory.length
    );
  }
});

test('browser shard validation rejects missing, overlapping and unexpected inventories', () => {
  const validMatrix = [
    { project: 'desktop', browser: 'chromium', shard: 1, shards: 4 },
    { project: 'desktop', browser: 'chromium', shard: 2, shards: 4 },
    { project: 'desktop', browser: 'chromium', shard: 3, shards: 4 },
    { project: 'desktop', browser: 'chromium', shard: 4, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 1, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 2, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 3, shards: 4 },
    { project: 'mobile', browser: 'webkit', shard: 4, shards: 4 }
  ];
  assert.throws(() => assertBrowserShardPlan(validMatrix.slice(1)), /missing/i);
  assert.throws(() => assertBrowserShardPlan([...validMatrix, validMatrix[0]]), /overlap/i);
  assert.throws(
    () =>
      assertBrowserShardPlan([
        ...validMatrix,
        { project: 'tablet', browser: 'webkit', shard: 1, shards: 1 }
      ]),
    /unexpected/i
  );

  const full = ['case-a', 'case-b', 'case-c'];
  assert.throws(
    () => assertCompleteShardInventory(full, [{ label: '1/2', tests: ['case-a'] }]),
    /missing/i
  );
  assert.throws(
    () =>
      assertCompleteShardInventory(full, [
        { label: '1/2', tests: ['case-a', 'case-b'] },
        { label: '2/2', tests: ['case-b', 'case-c'] }
      ]),
    /overlap/i
  );
  assert.throws(
    () =>
      assertCompleteShardInventory(full, [
        { label: '1/2', tests: ['case-a', 'case-b'] },
        { label: '2/2', tests: ['case-c', 'case-d'] }
      ]),
    /unexpected/i
  );
});

test('CI uses one full frontend coverage pass and keeps native obligations', () => {
  const frontend = ci.jobs['frontend-checks'];
  const commands = runs(frontend);
  const rustSetup = frontend.steps.find((step) => step.uses?.startsWith('dtolnay/rust-toolchain@'));
  assert.equal(rustSetup?.with.toolchain, '1.97.1');
  assert.ok(frontend.steps.indexOf(rustSetup) < frontend.steps.indexOf(ciValidationStep()));
  assert.equal(
    commands.filter((command) => command.includes('node scripts/quality/ci-validation-mode.mjs'))
      .length,
    1
  );
  assert.match(ciValidationStep().run, /set -eu/);
  assert.match(ciValidationStep().run, /case "\$ci_validation_script" in/);
  assert.equal((ciValidationStep().run.match(/time pnpm validate:ci;/g) ?? []).length, 1);
  assert.equal((ciValidationStep().run.match(/time pnpm validate:internal;/g) ?? []).length, 1);
  assert.doesNotMatch(ciValidationStep().run, /pnpm "\$ci_validation_script"/);
  assert.equal(
    commands.filter((command) => /pnpm test(?::coverage)?(?:\s|$)/.test(command)).length,
    0
  );
  assert.ok(commands.includes('pnpm test:sbom'));
  const sbom = frontend.steps.find((step) => step.run === 'pnpm test:sbom');
  assert.equal(
    sbom.if,
    "${{ !cancelled() && steps.dependencies.outcome == 'success' && steps.toolchain.outcome == 'success' }}"
  );
  assert.equal(
    frontend.steps.find((step) => step.id === 'dependencies')?.run,
    'pnpm install --frozen-lockfile'
  );
  assert.equal(rustSetup.id, 'toolchain');
  assert.ok(commands.includes('pnpm audit --prod --audit-level high'));
  const ordinaryRust = ci.jobs.rust;
  assert.deepEqual(ordinaryRust.strategy, {
    'fail-fast': false,
    matrix: { lane: ['test', 'checks'] }
  });
  for (const [command, lane] of [
    ['cargo fmt --check', 'checks'],
    ['cargo clippy --locked --all-targets --all-features -- -D warnings', 'checks'],
    [
      'cargo clippy --locked --lib --bins --all-features -- -D warnings -D clippy::unwrap_used',
      'checks'
    ],
    ['node ../scripts/quality/check-rust-production-panics.mjs', 'checks'],
    ['cargo test --locked --all-targets --all-features', 'test'],
    ['cargo test --locked --doc --all-features', 'test'],
    ['cargo doc --locked --no-deps --all-features', 'checks'],
    ['scripts/network/check-native-builds.sh', 'checks']
  ]) {
    const steps = ordinaryRust.steps.filter((step) => step.run?.includes(command));
    assert.equal(steps.length, 1, command);
    assert.equal(steps[0].if, `matrix.lane == '${lane}'`, command);
  }
  const native = runs(ordinaryRust).join('\n');
  const audit = ci.jobs['rust-audit'];
  assert.deepEqual(runs(audit), [
    'sudo apt-get update\nsudo apt-get install --no-install-recommends -y libglib2.0-dev\ncargo fetch --locked\nnode ../scripts/quality/glib-variant-regression.mjs\n',
    'cargo install cargo-audit --locked --version 0.22.2',
    'cargo audit --file Cargo.lock'
  ]);
  assert.equal(audit.defaults.run['working-directory'], 'src-tauri');
  assert.equal(audit.needs, undefined);
  assert.doesNotMatch(native, /cargo audit|cargo install cargo-audit/);
  assert.doesNotMatch(native, /cargo clean|scripts\/regtest\/test\.sh|check-rust-.*coverage\.sh/);
  const coverage = runs(ci.jobs['rust-coverage']).join('\n');
  assert.equal((coverage.match(/scripts\/quality\/check-rust-full-coverage\.sh/g) ?? []).length, 1);
  assert.match(coverage, /cargo install cargo-llvm-cov --locked --version 0\.8\.7/);
  assert.match(coverage, /sha256sum --check --strict/);
  assert.doesNotMatch(coverage, /cargo test|scripts\/regtest\/test\.sh|check-rust-coverage\.sh/);
  assert.equal(ci.jobs.rust.needs, undefined);
  assert.equal(ci.jobs['rust-coverage'].needs, undefined);
});

test('ordinary and instrumented caches cannot include workspace or packaged app binaries', () => {
  const native = ci.jobs.rust;
  const coverage = ci.jobs['rust-coverage'];
  assert.notEqual(native.env.CARGO_TARGET_DIR, coverage.env.CARGO_LLVM_COV_TARGET_DIR);
  assert.equal(native.env.CARGO_LLVM_COV_TARGET_DIR, undefined);
  assert.equal(coverage.env.CARGO_TARGET_DIR, undefined);
  const caches = [native, coverage].map((job) => {
    const [cache, ...duplicates] = job.steps.filter((step) =>
      step.uses?.startsWith('Swatinem/rust-cache@')
    );
    assert.ok(cache);
    assert.deepEqual(duplicates, []);
    return cache;
  });
  assert.equal(caches.length, 2);
  assert.notEqual(caches[0].with.key, caches[1].with.key);
  assert.equal(
    caches[0].with['save-if'],
    "${{ (github.ref == 'refs/heads/main' || (github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name == github.repository)) && matrix.lane == 'test' }}"
  );
  assert.deepEqual(caches.map((step) => step.with.workspaces).sort(), [
    'src-tauri -> target/coverage',
    'src-tauri -> target/normal'
  ]);
  for (const cache of [
    ...caches,
    ...internal.jobs.package.steps.filter((step) => step.uses?.startsWith('Swatinem/rust-cache@'))
  ]) {
    assert.equal(cache.with['cache-workspace-crates'], false);
    assert.equal(cache.with['cache-all-crates'] ?? false, false);
    assert.equal(cache.with['cache-directories'], undefined);
    assert.equal(cache.with['cache-on-failure'] ?? false, false);
    assert.equal(typeof cache.with['save-if'], 'string');
  }
});

test('dependency caches save only successful trusted main or same-repository PR results', () => {
  const base =
    "(github.ref == 'refs/heads/main' || (github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name == github.repository))";
  for (const [job, lane] of [
    [ci.jobs.rust, true],
    [ci.jobs['rust-coverage'], false],
    [fuzz.jobs.parsers, false]
  ]) {
    const cache = job.steps.find((step) => step.uses?.startsWith('Swatinem/rust-cache@'));
    const expression = '${{ ' + base + (lane ? " && matrix.lane == 'test'" : '') + ' }}';
    assert.equal(cache.with['save-if'], expression);
    // This reviewed action's post-if requires successful jobs unless explicitly
    // opted into failure caching. Status functions are invalid in with inputs.
    assert.equal(cache.uses, 'Swatinem/rust-cache@e18b497796c12c097a38f9edb9d0641fb99eee32');
    assert.equal(cache.with['cache-workspace-crates'], false);
    assert.equal(cache.with['cache-on-failure'] ?? false, false);
    // Evaluate only the exact allowlisted expression after the equality check.
    const allowed = Function('github', 'matrix', 'return ' + expression.slice(3, -2));
    for (const fixture of [
      {
        event: 'push',
        ref: 'refs/heads/main',
        source: 'grootwallet/groot',
        success: true,
        result: true
      },
      {
        event: 'pull_request',
        ref: 'refs/pull/124/merge',
        source: 'grootwallet/groot',
        success: true,
        result: true
      },
      {
        event: 'pull_request',
        ref: 'refs/pull/124/merge',
        source: 'fork/groot',
        success: true,
        result: false
      },
      {
        event: 'push',
        ref: 'refs/heads/other',
        source: 'grootwallet/groot',
        success: true,
        result: false
      },
      {
        event: 'pull_request',
        ref: 'refs/pull/124/merge',
        source: 'grootwallet/groot',
        success: false,
        result: false
      }
    ]) {
      const github = {
        event_name: fixture.event,
        ref: fixture.ref,
        repository: 'grootwallet/groot',
        event: { pull_request: { head: { repo: { full_name: fixture.source } } } }
      };
      assert.equal(fixture.success && allowed(github, { lane: 'test' }), fixture.result);
      if (lane) assert.equal(fixture.success && allowed(github, { lane: 'checks' }), false);
    }
  }
  assert.deepEqual(fuzz.permissions, { contents: 'read' });
  assert.equal(fuzz.on.pull_request_target, undefined);
  assert.ok(fuzz.on.pull_request.paths.includes('scripts/quality/fuzz-campaigns*.mjs'));
});

test('action inputs reject status functions that GitHub permits only in conditional contexts', () => {
  const check = (document) => {
    for (const job of Object.values(document.jobs))
      for (const step of job.steps ?? [])
        for (const value of Object.values(step.with ?? {}))
          if (typeof value === 'string')
            for (const expression of value.matchAll(/\$\{\{([\s\S]*?)\}\}/g))
              assert.doesNotMatch(expression[1], /\b(?:success|failure|cancelled|always)\s*\(/);
  };
  for (const document of [ci, fuzz, internal]) check(document);
  for (const status of ['success', 'failure', 'cancelled', 'always'])
    assert.throws(() =>
      check({ jobs: { fixture: { steps: [{ with: { 'save-if': '${{ ' + status + '() }}' } }] } } })
    );
  assert.doesNotThrow(() =>
    check({
      jobs: {
        fixture: {
          steps: [
            {
              with: {
                description: 'literal success()',
                'save-if': "${{ github.ref == 'refs/heads/main' }}"
              }
            }
          ]
        }
      }
    })
  );
});

test('fuzz dependency caches resolve external targets under the application workspace boundary', () => {
  const step = fuzz.jobs.parsers.steps.find((entry) => entry.id === 'parser-cache-paths');
  const code = step.run.match(/<<'NODE'\n([\s\S]*?)\nNODE\s*$/)?.[1];
  assert.ok(code);
  const directory = mkdtempSync(join(tmpdir(), 'groot-fuzz-cache-paths-'));
  try {
    const output = join(directory, 'outputs');
    // The macOS fuzz runner stores output beside the checkout. Simulate that
    // layout without depending on the Windows test host's temporary drive.
    const runnerTemp = resolve(fileURLToPath(root), '..', 'synthetic-runner-temp');
    const result = spawnSync(process.execPath, ['--input-type=module', '-e', code], {
      cwd: fileURLToPath(root),
      encoding: 'utf8',
      env: { ...process.env, GITHUB_OUTPUT: output, RUNNER_TEMP: runnerTemp }
    });
    assert.equal(result.status, 0, result.stderr);
    const lines = readFileSync(output, 'utf8').trim().split('\n');
    assert.equal(lines[0], 'workspaces<<GROOT_FUZZ_CACHE');
    assert.equal(lines.at(-1), 'GROOT_FUZZ_CACHE');
    assert.equal(lines.length, 4);
    for (const [index, line] of lines.slice(1, -1).entries()) {
      const [workspace, target] = line.split(' -> ');
      // The pinned action uses path.join and classifies only paths outside this
      // workspace root as dependencies. Keep Groot/vendor source inside it.
      assert.equal(workspace, 'src-tauri');
      assert.equal(
        join(resolve(workspace), target),
        join(runnerTemp, index ? 'groot-fuzz-target' : 'groot-fuzz-seed')
      );
    }
    assert.equal(
      fuzz.jobs.parsers.steps.find((entry) => entry.uses?.startsWith('Swatinem/rust-cache@')).with
        .workspaces,
      '${{ steps.parser-cache-paths.outputs.workspaces }}'
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test('Linux audits exercise the exact optimized GLib backport without rebuilding Groot', () => {
  const step = ci.jobs['rust-audit'].steps.find((entry) =>
    entry.run?.includes('glib-variant-regression.mjs')
  );
  assert.ok(step);
  assert.match(step.run, /libglib2\.0-dev/);
  const fetch = step.run.indexOf('cargo fetch --locked');
  assert.ok(fetch >= 0);
  assert.ok(fetch < step.run.indexOf('glib-variant-regression.mjs'));
  const evidence = ci.jobs['rust-audit'].steps.find(
    (entry) => entry.name === 'Retain optimized GLib evidence'
  );
  assert.equal(evidence.if, 'always()');
  assert.equal(evidence.uses, 'actions/upload-artifact@b7c566a772e6b6bfb58ed0dc250532a479d7789f');
  assert.equal(
    evidence.with.path,
    '/tmp/groot-glib-regression-*/cargo-artifacts.jsonl\n/tmp/groot-glib-regression-*/receipt.json\n'
  );
  assert.equal(evidence.with['retention-days'], 14);
  const fixture = {
    packages: [
      {
        name: 'glib',
        version: '0.18.5',
        source: null,
        manifest_path: fileURLToPath(new URL('src-tauri/vendor/glib/Cargo.toml', root)),
        id: 'reviewed-glib'
      }
    ],
    resolve: { nodes: [{ id: 'reviewed-glib' }] }
  };
  assert.equal(assertPatchedGlib(fixture), 'reviewed-glib');
  for (const patch of [
    { source: 'registry+https://github.com/rust-lang/crates.io-index' },
    { version: '0.18.4' }
  ])
    assert.throws(
      () => assertPatchedGlib({ ...fixture, packages: [{ ...fixture.packages[0], ...patch }] }),
      /reviewed local GLib/
    );
  assert.throws(
    () => assertPatchedGlib({ ...fixture, packages: [...fixture.packages, fixture.packages[0]] }),
    /reviewed local GLib/
  );
  assert.throws(() => selectCompiledGlib('', 'reviewed-glib', '/tmp'), /exactly one/);
  const source = readFileSync(new URL('scripts/quality/glib-variant-regression.mjs', root), 'utf8');
  assert.match(source, /'build',\s*'--locked',\s*'--release',\s*'--lib',\s*'-p',\s*'glib'/);
  assert.match(source, /'opt-level=3'/);
  assert.match(source, /timeout: 30_000/);
});

test('GLib selection accepts primary Cargo libraries and rejects ambiguous or foreign outputs', () => {
  const directory = realpathSync(mkdtempSync(join(tmpdir(), 'groot-glib-artifact-')));
  const outside = realpathSync(mkdtempSync(join(tmpdir(), 'groot-foreign-artifact-')));
  const packageId = 'path+file:///reviewed/src-tauri/vendor/glib#0.18.5';
  const message = (filenames, patch = {}) =>
    JSON.stringify({
      reason: 'compiler-artifact',
      package_id: packageId,
      target: { name: 'glib', kind: ['lib'] },
      filenames,
      ...patch
    });
  try {
    const primary = join(directory, 'libglib.rlib');
    const hashed = join(directory, 'libglib-0123456789abcdef.rlib');
    const foreign = join(outside, 'libglib.rlib');
    for (const path of [primary, hashed, foreign]) writeFileSync(path, 'fixture artifact');
    // Cargo 1.97 emits the primary --lib rlib without a hash and a hashed rmeta.
    assert.equal(
      selectCompiledGlib(
        message([primary, join(directory, 'libglib-0123456789abcdef.rmeta')]),
        packageId,
        directory
      ),
      primary
    );
    assert.equal(selectCompiledGlib(message([hashed]), packageId, directory), hashed);
    for (const patch of [
      { package_id: 'registry+https://github.com/rust-lang/crates.io-index#glib@0.18.5' },
      { target: { name: 'other', kind: ['lib'] } },
      { target: { name: 'glib', kind: ['bin'] } },
      { reason: 'build-finished' }
    ])
      assert.throws(
        () => selectCompiledGlib(message([primary], patch), packageId, directory),
        /exactly one/
      );
    for (const filenames of [
      [primary, hashed],
      [join(directory, 'libglib-0123456789abcdef.rmeta')],
      [join(directory, 'libother.rlib')]
    ])
      assert.throws(
        () => selectCompiledGlib(message(filenames), packageId, directory),
        /exactly one/
      );
    assert.throws(
      () => selectCompiledGlib(message([foreign]), packageId, directory),
      /isolated Cargo output/
    );
    const link = join(directory, 'libglib-feedface.rlib');
    symlinkSync(primary, link);
    assert.throws(
      () => selectCompiledGlib(message([link]), packageId, directory),
      /isolated Cargo output/
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(outside, { recursive: true, force: true });
  }
});

test('GLib compiler invocation links Cargo primary output with transitive and proc-macro dependencies', () => {
  const directory = realpathSync(mkdtempSync(join(tmpdir(), 'groot-glib-link-')));
  const outside = realpathSync(mkdtempSync(join(tmpdir(), 'groot-glib-link-outside-')));
  const run = (command, args) => {
    const result = spawnSync(command, args, { encoding: 'utf8', timeout: 30_000 });
    assert.equal(result.error, undefined);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout;
  };
  const write = (path, content) => {
    const full = join(directory, path);
    mkdirSync(join(full, '..'), { recursive: true });
    writeFileSync(full, content);
  };
  try {
    assert.match(run('rustc', ['--version']), /^rustc 1\.97\.1 /);
    write(
      'Cargo.toml',
      `[package]\nname = "glib"\nversion = "0.18.5"\nedition = "2021"\n[dependencies]\nprobe_dep = { path = "dep" }\nprobe_macro = { path = "macro" }\n[profile.release]\ncodegen-units = 1\nlto = "thin"\nstrip = "symbols"\n`
    );
    write(
      'src/lib.rs',
      'pub use probe_macro::zero; pub fn linked() -> u32 { probe_dep::value() + probe_macro::zero!() }\n'
    );
    write('dep/Cargo.toml', '[package]\nname = "probe_dep"\nversion = "0.0.0"\nedition = "2021"\n');
    write('dep/src/lib.rs', 'pub fn value() -> u32 { 42 }\n');
    write(
      'macro/Cargo.toml',
      '[package]\nname = "probe_macro"\nversion = "0.0.0"\nedition = "2021"\n[lib]\nproc-macro = true\n'
    );
    write(
      'macro/src/lib.rs',
      'use proc_macro::TokenStream; #[proc_macro] pub fn zero(_:TokenStream)->TokenStream { "0".parse().unwrap() }\n'
    );
    write(
      'fixture.rs',
      '#[test] fn transitive_link() { assert_eq!(glib::linked() + glib::zero!(),42); }\n'
    );
    const manifest = join(directory, 'Cargo.toml');
    const output = join(directory, 'output');
    run('cargo', ['generate-lockfile', '--offline', '--manifest-path', manifest]);
    const built = run('cargo', [
      'build',
      '--locked',
      '--offline',
      '--release',
      '--lib',
      '--manifest-path',
      manifest,
      '--target-dir',
      output,
      '--message-format=json'
    ]);
    const artifact = built
      .split('\n')
      .filter(Boolean)
      .map((line) => JSON.parse(line))
      .find((entry) => entry.reason === 'compiler-artifact' && entry.target?.name === 'glib');
    assert.ok(artifact);
    const library = selectCompiledGlib(built, artifact.package_id, output);
    assert.equal(library, join(output, 'release', 'libglib.rlib'));
    const executable = join(directory, 'regression');
    const args = regressionCompilerArguments(
      library,
      output,
      executable,
      join(directory, 'fixture.rs')
    );
    assert.ok(args.includes(`glib=${library}`));
    assert.ok(args.includes(`dependency=${join(output, 'release', 'deps')}`));
    for (const option of ['opt-level=3', 'debug-assertions=yes', 'overflow-checks=yes'])
      assert.ok(args.includes(option));
    const oldArgs = args.map((arg) =>
      arg === `dependency=${join(output, 'release', 'deps')}`
        ? `dependency=${join(output, 'release')}`
        : arg
    );
    const rejected = spawnSync('rustc', oldArgs, { encoding: 'utf8', timeout: 30_000 });
    assert.notEqual(rejected.status, 0);
    assert.match(rejected.stderr, /E0463|can't find crate/);
    run('rustc', args);
    assert.match(run(executable, ['--nocapture']), /1 passed; 0 failed/);
    const dependencies = join(output, 'release', 'deps');
    const retained = join(output, 'release', 'retained-deps');
    renameSync(dependencies, retained);
    for (const target of [retained, outside]) {
      symlinkSync(target, dependencies);
      assert.throws(
        () =>
          regressionCompilerArguments(library, output, executable, join(directory, 'fixture.rs')),
        /isolated Cargo output/
      );
      unlinkSync(dependencies);
    }
    writeFileSync(dependencies, 'not a directory');
    assert.throws(
      () => regressionCompilerArguments(library, output, executable, join(directory, 'fixture.rs')),
      /isolated Cargo output/
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(outside, { recursive: true, force: true });
  }
});

test('internal packages use structured release-stop validation and preserve Windows coverage', () => {
  assert.equal(internal.jobs.package.environment, 'internal-candidate-approval');
  assert.deepEqual(internal.jobs.package.env, {
    GROOT_INTERNAL_CANDIDATE_COMMIT: '${{ github.sha }}',
    GROOT_INTERNAL_APPROVAL_CONTEXT: 'protected-github-environment'
  });
  const steps = internal.jobs.package.steps;
  const checkout = steps.find((step) => step.uses?.startsWith('actions/checkout@'));
  assert.deepEqual(checkout.with, {
    clean: true,
    'fetch-depth': 1,
    'persist-credentials': false,
    ref: '${{ github.sha }}'
  });
  const protectedApproval = steps.find(
    (step) => step.name === 'Bind protected approval to the exact detached candidate'
  );
  assert.match(protectedApproval.run, /GROOT_INTERNAL_CANDIDATE_COMMIT/);
  assert.match(protectedApproval.run, /git symbolic-ref -q HEAD/);
  assert.match(protectedApproval.run, /git status --porcelain=v1 --untracked-files=all/);
  const linux = steps.find(
    (step) => step.if === "runner.os == 'Linux'" && step.run?.includes('validate:internal')
  );
  assert.ok(linux, 'Linux must run complete internal validation');
  assert.doesNotMatch(linux.run, /grep|set \+e|PIPESTATUS/);
  const windows = steps.find((step) => step.name === 'Run Windows-compatible validation');
  const windowsCommands = windows.run.split('\n').map((command) => command.trim());
  const internalGate = 'pnpm test:release-gate:internal';
  assert.equal(
    windowsCommands.filter((command) => command === internalGate).length,
    1,
    'Windows must run exactly one explicit internal release gate'
  );
  assert.equal(
    runs(internal.jobs.package)
      .join('\n')
      .split('\n')
      .filter((command) => command.trim() === internalGate).length,
    1,
    'the explicit Windows gate must not be duplicated elsewhere in the workflow'
  );
  assert.ok(windowsCommands.indexOf(internalGate) < windowsCommands.indexOf('pnpm build'));
  const portableRuntimeTest = 'node --test scripts/release/prepare-hwi-runtime.test.mjs';
  assert.equal(
    windowsCommands.filter((command) => command === portableRuntimeTest).length,
    1,
    'Windows must exercise native-separator runtime inventory and depth limits'
  );
  assert.ok(windowsCommands.indexOf(portableRuntimeTest) < windowsCommands.indexOf('pnpm build'));
  assert.match(windows.run, /pnpm test:coverage/);
  assert.doesNotMatch(windows.run, /pnpm test\s*(?:\n|$)/);
  assert.match(
    runs(internal.jobs.package).join('\n'),
    /cargo test --locked --all-targets --all-features/
  );
  const nativeLintStep = steps.find((step) => step.name === 'Validate Rust on the native host');
  assert.ok(nativeLintStep);
  assert.match(
    nativeLintStep.run,
    /cargo clippy --locked --all-targets --all-features -- -D warnings/
  );
  assert.match(
    nativeLintStep.run,
    /cargo clippy --locked --lib --bins --all-features -- -D warnings -D clippy::unwrap_used/
  );
  assert.match(
    nativeLintStep.run,
    /node \.\.\/scripts\/quality\/check-rust-production-panics\.mjs/
  );
  assert.equal(steps.filter((step) => step.uses?.startsWith('Swatinem/rust-cache@')).length, 1);
  const testnetConfig = JSON.parse(
    readFileSync(new URL('src-tauri/tauri.testnet4.conf.json', root), 'utf8')
  );
  assert.equal(testnetConfig.build.beforeBuildCommand, 'pnpm build:testnet4');
  assert.doesNotMatch(runs(internal.jobs.package).join('\n'), /pnpm build:testnet4/);
  const buildIndex = steps.findIndex(
    (step) => step.run?.trim() === 'node scripts/release/build-cross-platform-testnet4.mjs'
  );
  assert.ok(steps.indexOf(linux) < buildIndex && steps.indexOf(windows) < buildIndex);
  const attestationIndex = steps.findIndex(
    (step) => step.uses === 'actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6'
  );
  const packageUploadIndex = steps.findIndex(
    (step) =>
      step.uses?.startsWith('actions/upload-artifact@') && step.with?.name?.startsWith('groot-')
  );
  assert.ok(buildIndex < attestationIndex && attestationIndex < packageUploadIndex);
  for (const [os, script] of [
    ['Linux', 'smoke-linux-internal.sh'],
    ['Windows', 'smoke-windows-internal.ps1']
  ]) {
    const smokeIndex = steps.findIndex((step) => step.run?.includes(script));
    assert.ok(
      buildIndex < smokeIndex && smokeIndex < attestationIndex,
      `${os} must install and launch the candidate before attestation or upload`
    );
    assert.equal(steps[smokeIndex].if, `runner.os == '${os}'`);
    assert.match(steps[smokeIndex].run, /RUNNER_TEMP.*groot-\$\{\{ matrix\.platform \}\}/);
  }
  assert.equal(steps[attestationIndex].name, 'Attest protected candidate artifacts');
  assert.deepEqual(steps[attestationIndex].with, {
    'subject-path': '${{ runner.temp }}/groot-${{ matrix.platform }}/**/*'
  });
});

test('internal artifact verifier binds file, commit, workflow, hosted runner and Environment', () => {
  const commit = 'a'.repeat(40);
  assert.deepEqual(buildGhVerifyArguments('/tmp/groot.deb', commit), [
    'attestation',
    'verify',
    '/tmp/groot.deb',
    '--repo',
    'grootwallet/groot',
    '--cert-identity',
    INTERNAL_ATTESTATION_POLICY.certificateIdentity,
    '--cert-oidc-issuer',
    'https://token.actions.githubusercontent.com',
    '--source-digest',
    commit,
    '--source-ref',
    'refs/heads/codex/post-53-maintainability',
    '--signer-digest',
    commit,
    '--deny-self-hosted-runners',
    '--format',
    'json'
  ]);
  assert.equal(requireSafeGhVersion('gh version 2.102.0 (2026-10-01)\n'), '2.102.0');
  assert.throws(() => requireSafeGhVersion('gh version 2.101.0\n'), /2\.102\.0 or newer/);
  assert.throws(() => buildGhVerifyArguments('/tmp/groot.deb', 'a'.repeat(12)), /full/);

  // Use the format emitted by GitHub, independently of the verifier's policy.
  const emittedSubject =
    'repo:grootwallet@315751550/groot@1321708536:environment:internal-candidate-approval';
  const certificate = attestationCertificate('internal-candidate-approval', emittedSubject);
  const extensions = extractProtectedEnvironmentExtensions(certificate);
  assert.deepEqual(extensions, {
    deploymentEnvironment: 'internal-candidate-approval',
    tokenSubject: emittedSubject
  });
  assert.equal(
    assertApprovedAttestationResults(
      [attestationResult(commit, certificate), attestationResult(commit)],
      commit
    ),
    2
  );
});

test('internal artifact verifier rejects missing, duplicate and mismatched signed approval claims', () => {
  const commit = 'b'.repeat(40);
  const extension = (lastOidByte, value) =>
    der(
      0x30,
      Buffer.concat([
        der(0x06, Buffer.from([0x2b, 0x06, 0x01, 0x04, 0x01, 0x83, 0xbf, 0x30, 0x01, lastOidByte])),
        der(0x04, der(0x0c, Buffer.from(value, 'utf8')))
      ])
    );
  const duplicateEnvironment = attestationCertificate(undefined, undefined, [
    extension(0x17, 'internal-candidate-approval')
  ]);
  const missingEnvironment = der(
    0x30,
    der(0x30, extension(0x18, INTERNAL_ATTESTATION_POLICY.tokenSubject))
  );
  const wrongSubjects = [
    'repo:grootwallet/groot:environment:internal-candidate-approval',
    'repo:grootwallet@315751550/groot@1321708537:environment:internal-candidate-approval',
    'repo:grootwallet@315751551/groot@1321708536:environment:internal-candidate-approval',
    'repo:grootwallet@315751550/groot@1321708536:ref:refs/heads/codex/post-53-maintainability'
  ];
  for (const result of [
    attestationResult(
      commit,
      attestationCertificate('unreviewed', INTERNAL_ATTESTATION_POLICY.tokenSubject)
    ),
    ...wrongSubjects.map((subject) =>
      attestationResult(
        commit,
        attestationCertificate(INTERNAL_ATTESTATION_POLICY.deploymentEnvironment, subject)
      )
    ),
    attestationResult(commit, missingEnvironment),
    attestationResult(commit, duplicateEnvironment),
    attestationResult(commit, attestationCertificate(), {
      subjectAlternativeName:
        'https://github.com/grootwallet/groot/.github/workflows/unreviewed.yml'
    }),
    attestationResult(commit, attestationCertificate(), { runnerEnvironment: 'self-hosted' }),
    attestationResult(commit, attestationCertificate(), { sourceRepositoryDigest: 'c'.repeat(40) })
  ]) {
    assert.throws(
      () => assertApprovedAttestationResults([result], commit),
      /No attestation proves protected candidate approval/
    );
  }
  const truncated = attestationCertificate().subarray(0, -1);
  assert.throws(() => extractProtectedEnvironmentExtensions(truncated), /exceeds|Truncated/);
});

test('the shared cross-platform builder binds the accepted commit before staging and building', () => {
  const sourceIdentity = crossPlatformBuilder.indexOf('requireInternalCandidateSource(repoRoot)');
  const cargoMetadata = crossPlatformBuilder.indexOf("'metadata'");
  const internalGate = crossPlatformBuilder.indexOf(
    "execFileSync(process.execPath, [join(repoRoot, 'scripts/release/internal-release-gate.mjs')]"
  );
  const firstStageMutation = crossPlatformBuilder.indexOf('rmSync(stage');
  const packageBuild = crossPlatformBuilder.indexOf(
    "process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm'"
  );
  const firstSourceRecheck = crossPlatformBuilder.indexOf('assertSourceUnchanged();', packageBuild);
  const outputCreation = crossPlatformBuilder.indexOf('mkdirSync(outputRoot');
  const evidenceChecksums = crossPlatformBuilder.indexOf("join(outputRoot, 'SHA256SUMS')");
  const finalSourceRecheck = crossPlatformBuilder.lastIndexOf('assertSourceUnchanged();');
  assert.ok(sourceIdentity >= 0, 'the builder must bind the externally accepted source identity');
  assert.ok(cargoMetadata > sourceIdentity, 'source identity must precede Cargo metadata');
  assert.ok(internalGate > sourceIdentity, 'the internal gate must follow exact candidate binding');
  assert.ok(
    firstStageMutation > internalGate,
    'the internal gate must run before the first staging mutation'
  );
  assert.ok(packageBuild > firstStageMutation, 'the package build must follow staging');
  assert.ok(
    firstSourceRecheck > packageBuild && outputCreation > firstSourceRecheck,
    'source must be rechecked after compilation and before artifact output'
  );
  assert.ok(
    finalSourceRecheck > evidenceChecksums,
    'source must remain unchanged through final evidence generation'
  );
  assert.equal(
    (crossPlatformBuilder.match(/assertSourceUnchanged\(\);/g) ?? []).length,
    2,
    'the shared builder must recheck source after build and evidence generation'
  );
  assert.equal(
    (crossPlatformBuilder.match(/scripts\/release\/internal-release-gate\.mjs/g) ?? []).length,
    1
  );
  assert.match(crossPlatformBuilder, /assertInternalCandidateSource\(repoRoot, sourceIdentity\)/);
  assert.match(crossPlatformBuilder, /candidate_commit=\$\{sourceIdentity\.candidateCommit\}/);
  assert.match(crossPlatformBuilder, /source_tree=\$\{sourceIdentity\.sourceTree\}/);
  assert.match(crossPlatformBuilder, /'--',\s*'--locked'/);

  const packageSteps = internal.jobs.package.steps.filter(
    (step) => step.run?.trim() === 'node scripts/release/build-cross-platform-testnet4.mjs'
  );
  assert.equal(packageSteps.length, 1, 'both matrix hosts must use the protected shared builder');
  assert.equal(packageSteps[0].if, undefined);
  assert.deepEqual(
    internal.jobs.package.strategy.matrix.include.map(({ platform }) => platform),
    ['linux-x86_64', 'windows-x86_64']
  );
  const upload = internal.jobs.package.steps.find(
    (step) =>
      step.uses?.startsWith('actions/upload-artifact@') && step.with?.name?.startsWith('groot-')
  );
  assert.match(upload.with.name, /GROOT_INTERNAL_CANDIDATE_COMMIT/);
});

test('every acceptance job is bounded and keeps least-privilege permissions', () => {
  assert.deepEqual(ci.permissions, { contents: 'read' });
  assert.deepEqual(internal.permissions, {
    contents: 'read',
    'id-token': 'write',
    attestations: 'write'
  });
  for (const document of [ci, internal]) {
    assert.equal(document.concurrency['cancel-in-progress'], true);
    for (const job of Object.values(document.jobs)) {
      assert.ok(job['timeout-minutes'] > 0 && job['timeout-minutes'] <= 90);
      assert.notEqual(job['continue-on-error'], true);
    }
  }
});

test('timed evidence pipelines retain output and propagate a failing command', () => {
  const timedSteps = [...Object.values(ci.jobs), ...Object.values(internal.jobs)]
    .flatMap((job) => job.steps)
    .filter((step) => step.run?.includes('| tee '));
  assert.equal(timedSteps.length, 5);
  const pipelines = timedSteps.flatMap((step) => {
    assert.match(step.run, /set -o pipefail/);
    return step.run.split('\n').filter((line) => line.includes('| tee '));
  });
  assert.equal(pipelines.length, 6);
  for (const pipeline of pipelines) {
    assert.match(pipeline, /\{ time [^;]+; \} 2>&1 \| tee /);
    for (const status of [0, 17]) {
      const directory = mkdtempSync(join(tmpdir(), 'groot-ci-pipeline-'));
      try {
        const fixture = pipeline
          .replace(
            /\{ time [^;]+; \}/,
            `{ time sh -c 'printf \"injected operation\\n\"; exit ${status}'; }`
          )
          .replaceAll('${{ matrix.project }}', 'desktop')
          .replaceAll('${{ matrix.shard }}', '1')
          .replaceAll('${{ matrix.shards }}', '2');
        const result = spawnSync(
          process.platform === 'win32' ? 'bash' : '/bin/bash',
          ['-e', '-c', `set -o pipefail\n${fixture}`],
          {
            encoding: 'utf8',
            env: {
              ...process.env,
              LC_ALL: 'C',
              TIMEFORMAT: 'real %R',
              RUNNER_TEMP: directory.replaceAll('\\', '/')
            }
          }
        );
        assert.equal(result.status, status, result.stderr);
        const logs = readdirSync(directory);
        assert.equal(logs.length, 1);
        const log = readFileSync(join(directory, logs[0]), 'utf8');
        assert.match(log, /injected operation/);
        if (status === 0) assert.match(log, /real\s+\d/);
      } finally {
        rmSync(directory, { recursive: true, force: true });
      }
    }
  }
});
