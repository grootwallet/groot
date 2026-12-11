import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import test from 'node:test';
import {
  assertHeadlessGraph,
  campaignArguments,
  campaignDeadline,
  FUZZ_TARGETS
} from './fuzz-campaigns.mjs';

const graph = () => ({
  packages: [
    { id: 'groot', name: 'groot' },
    { id: 'fuzzer', name: 'libfuzzer-sys' }
  ],
  resolve: {
    nodes: [
      { id: 'groot', features: [] },
      { id: 'fuzzer', features: [] }
    ]
  }
});

test('the parser graph rejects app-runtime, GUI/HWI dependencies, and missing resolution', () => {
  assert.doesNotThrow(() => assertHeadlessGraph(graph()));
  const enabled = graph();
  enabled.resolve.nodes[0].features.push('app-runtime');
  assert.throws(() => assertHeadlessGraph(enabled), /without app-runtime/);
  for (const name of [
    'tauri',
    'tauri-build',
    'tauri-plugin-dialog',
    'wry',
    'gtk',
    'glib',
    'glib-sys',
    'gio-sys',
    'gobject-sys',
    'webkit2gtk',
    'hidapi',
    'nusb',
    'serialport',
    'objc2-app-kit'
  ]) {
    const invalid = graph();
    invalid.packages.push({ id: 'forbidden', name });
    invalid.resolve.nodes.push({ id: 'forbidden', features: [] });
    assert.throws(() => assertHeadlessGraph(invalid), /Application dependencies/);
  }
  assert.throws(() => assertHeadlessGraph({ packages: [], resolve: null }), /graph is missing/);
});

test('all three campaigns retain the complete reviewed parser bounds', () => {
  assert.deepEqual(FUZZ_TARGETS, {
    psbt_roundtrip: 1_048_577,
    ur_composition: 4_195_329,
    pairing_records: 524_353
  });
  for (const [name, length] of Object.entries(FUZZ_TARGETS))
    assert.deepEqual(campaignArguments(name), [
      '-max_total_time=90',
      '-timeout=2',
      '-rss_limit_mb=512',
      `-max_len=${length}`
    ]);
  assert.throws(() => campaignArguments('unknown'), /Unknown/);
  assert.equal(campaignDeadline(campaignArguments('psbt_roundtrip')), 150_000);
  assert.equal(
    campaignDeadline(campaignArguments('ur_composition', ['-max_total_time=7200'])),
    7_260_000
  );
  for (const override of ['0', '-1', 'NaN', 'Infinity', '2147001'])
    assert.throws(
      () => campaignDeadline(campaignArguments('psbt_roundtrip', [`-max_total_time=${override}`])),
      /positive bounded duration/
    );
});

function executable(path, body) {
  writeFileSync(path, '#!' + process.execPath + '\n' + body, { mode: 0o700 });
}

function fixture(options = {}) {
  const directory = mkdtempSync(join(tmpdir(), 'groot-fuzz-campaign-fixture-'));
  const repository = join(directory, 'repository'),
    tools = join(directory, 'tools');
  const cache = join(directory, 'cache'),
    corpus = join(directory, 'corpus'),
    evidence = join(directory, 'evidence');
  for (const path of [join(repository, 'scripts/quality'), tools, cache, corpus, evidence])
    mkdirSync(path, { recursive: true });
  const script = join(repository, 'scripts/quality/fuzz-campaigns.mjs');
  copyFileSync(resolve('scripts/quality/fuzz-campaigns.mjs'), script);
  writeFileSync(join(repository, 'source.txt'), 'synthetic frozen source\n');
  for (const name of Object.keys(FUZZ_TARGETS)) {
    mkdirSync(join(corpus, name));
    if (name !== options.emptyCorpus)
      writeFileSync(join(corpus, name, 'seed'), 'synthetic public seed');
  }
  for (const args of [
    ['init', '--quiet'],
    ['add', '.'],
    [
      '-c',
      'user.name=Synthetic',
      '-c',
      'user.email=synthetic@example.invalid',
      'commit',
      '--quiet',
      '-m',
      'synthetic fixture'
    ]
  ]) {
    const r = spawnSync('git', args, { cwd: repository, encoding: 'utf8' });
    assert.equal(r.status, 0, r.stderr);
  }
  const buildCalls = join(directory, 'build-calls.jsonl');
  executable(
    join(tools, 'cargo-fuzz'),
    `
const fs = require('node:fs'), path = require('node:path');
if(process.argv[2] === '--version') { console.log('cargo-fuzz 0.13.2'); process.exit(0); }
const args = process.argv.slice(2);
fs.appendFileSync(${JSON.stringify(buildCalls)}, JSON.stringify({args, rustflags:process.env.RUSTFLAGS})+'\\n');
if(${JSON.stringify(options.mutateSource ?? false)}) fs.appendFileSync('source.txt', 'changed');
const root = path.join(process.env.GROOT_FUZZ_TARGET_DIR, 'synthetic-host', 'release'); fs.mkdirSync(root,{recursive:true});
for(const name of ${JSON.stringify(Object.keys(FUZZ_TARGETS))}) {
 const code = "#!${process.execPath}\\n" + "const fs=require('node:fs');fs.writeFileSync("+JSON.stringify(path.join(${JSON.stringify(directory)},name+'-args.json'))+",JSON.stringify({args:process.argv.slice(2),asan:process.env.ASAN_OPTIONS}));" +
  (name === ${JSON.stringify(options.failTarget ?? '')} ? "console.error('synthetic campaign failure');process.exit(17);" :
   name === ${JSON.stringify(options.sanitizerError ?? '')} ? "console.log('ERROR: AddressSanitizer: synthetic fixture');console.log('Done 123 runs in 1 second(s)');" :
   name === ${JSON.stringify(options.crashArtifact ?? '')} ? "fs.writeFileSync(process.argv.find(a=>a.startsWith('-artifact_prefix=')).split('=')[1]+'crash-synthetic','public fixture');console.log('Done 123 runs in 1 second(s)');" :
   "console.log('Done 123 runs in 1 second(s)');");
 fs.writeFileSync(path.join(root,name),code,{mode:0o700});
}
`
  );
  executable(
    join(tools, 'rustup'),
    `
const args=process.argv.slice(2);
if(args.includes('metadata')) {
 if(!args.includes('--locked') || !args.includes('--offline')) process.exit(19);
 console.log(${JSON.stringify(JSON.stringify(graph()))});
} else if(args.includes('rustc')) console.log('host: synthetic-host'); else process.exit(18);
`
  );
  executable(join(tools, 'nm'), options.noAsan ? '' : "console.log(' U ___asan_init');");
  const env = {
    ...process.env,
    PATH: tools + ':' + dirname(process.execPath) + ':' + process.env.PATH,
    GROOT_FUZZ_TARGET_DIR: cache,
    GROOT_FUZZ_CORPUS_DIR: corpus,
    GROOT_FUZZ_EVIDENCE_DIR: evidence
  };
  return {
    directory,
    repository,
    script,
    buildCalls,
    evidence,
    env,
    run: (extra = []) =>
      spawnSync(process.execPath, [script, 'all', ...extra], {
        cwd: repository,
        env,
        encoding: 'utf8',
        timeout: 15_000
      })
  };
}

test('one headless sanitized build runs every target directly and retains source/binary evidence', () => {
  const f = fixture();
  try {
    const result = f.run();
    assert.equal(result.status, 0, result.stderr + result.stdout);
    const calls = readFileSync(f.buildCalls, 'utf8').trim().split('\n').map(JSON.parse);
    assert.equal(calls.length, 1);
    assert.equal(calls[0].args[0], 'build');
    for (const option of ['--no-cfg-fuzzing', '--release', '--debug-assertions', '--sanitizer'])
      assert.ok(calls[0].args.includes(option));
    assert.ok(calls[0].args.includes('address'));
    assert.ok(!calls[0].args.includes('--bin'));
    assert.match(calls[0].rustflags, /-Coverflow-checks=yes/);
    const receipt = JSON.parse(readFileSync(join(f.evidence, 'receipt.json'), 'utf8'));
    assert.equal(receipt.success, true);
    assert.equal(receipt.asanOptions, 'detect_odr_violation=0');
    assert.equal(receipt.dependencyPackages, 2);
    assert.match(receipt.dependencyGraphSha256, /^[0-9a-f]{64}$/);
    assert.match(receipt.source.digest, /^[0-9a-f]{64}$/);
    assert.deepEqual(receipt.campaigns.map((c) => c.name).sort(), Object.keys(FUZZ_TARGETS).sort());
    for (const campaign of receipt.campaigns) {
      assert.equal(campaign.code, 0);
      assert.match(campaign.sha256, /^[0-9a-f]{64}$/);
      assert.equal(campaign.sanitizerVerified, true);
      assert.deepEqual(campaign.completed, ['123', '1']);
      assert.equal(campaign.seeds.length, 1);
      assert.match(campaign.seeds[0].sha256, /^[0-9a-f]{64}$/);
      const recorded = JSON.parse(
        readFileSync(join(f.directory, campaign.name + '-args.json'), 'utf8')
      );
      for (const arg of campaignArguments(campaign.name)) assert.ok(recorded.args.includes(arg));
      assert.equal(recorded.asan, 'detect_odr_violation=0');
    }
  } finally {
    rmSync(f.directory, { recursive: true, force: true });
  }
});

for (const options of [
  { mutateSource: true },
  { noAsan: true },
  { failTarget: 'psbt_roundtrip' },
  { emptyCorpus: 'psbt_roundtrip' },
  { sanitizerError: 'psbt_roundtrip' },
  { crashArtifact: 'psbt_roundtrip' }
]) {
  test(`rejects source drift, missing sanitizer and failed target: ${JSON.stringify(options)}`, () => {
    const f = fixture(options);
    try {
      const result = f.run();
      assert.notEqual(result.status, 0, result.stdout);
      assert.match(result.stderr, /Source changed|AddressSanitizer|campaigns failed/);
      if (options.mutateSource || options.noAsan)
        assert.equal(existsSync(join(f.directory, 'psbt_roundtrip-args.json')), false);
      if (options.failTarget)
        assert.equal(
          JSON.parse(readFileSync(join(f.evidence, 'receipt.json'), 'utf8')).success,
          false
        );
    } finally {
      rmSync(f.directory, { recursive: true, force: true });
    }
  });
}

test('CI cannot override a reviewed target budget with program arguments', () => {
  const f = fixture();
  try {
    const result = f.run(['-timeout=1000']);
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /exact reviewed budgets/);
    assert.equal(existsSync(f.buildCalls), false);
  } finally {
    rmSync(f.directory, { recursive: true, force: true });
  }
});
