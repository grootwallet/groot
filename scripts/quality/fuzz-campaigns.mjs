import { createHash } from 'node:crypto';
import { spawn, spawnSync } from 'node:child_process';
import {
  closeSync,
  lstatSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  realpathSync,
  writeFileSync
} from 'node:fs';
import { isAbsolute, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

export const FUZZ_TARGETS = Object.freeze({
  psbt_roundtrip: 1_048_577,
  ur_composition: 4_195_329,
  pairing_records: 524_353
});
export const PINNED_NIGHTLY = 'nightly-2026-10-22';
export const PINNED_CARGO_FUZZ = 'cargo-fuzz 0.13.2';

function captured(command, args, options = {}) {
  const result = spawnSync(command, args, {
    encoding: 'utf8',
    maxBuffer: 32 * 1024 * 1024,
    ...options
  });
  if (result.error || result.status !== 0)
    throw new Error(
      `${command} failed: ${result.error?.message ?? result.stderr ?? result.status}`
    );
  return result.stdout;
}

export function assertHeadlessGraph(metadata) {
  const packages = new Map(metadata.packages.map((entry) => [entry.id, entry.name]));
  if (!metadata.resolve?.nodes?.length) throw new Error('The headless dependency graph is missing');
  const groot = metadata.resolve.nodes.find((entry) => packages.get(entry.id) === 'groot');
  if (!groot || groot.features.includes('app-runtime'))
    throw new Error('Fuzzing must use the production parsers without app-runtime');
  const forbidden = metadata.resolve.nodes
    .map((entry) => packages.get(entry.id))
    .filter((name) =>
      /^(?:tauri(?:-|$)|wry$|(?:gtk|glib|gio|gobject|gdk|pango|cairo)(?:-|$)|webkit|hidapi$|nusb$|serialport$|objc2-app-kit$|objc2-web-kit$)/.test(
        name
      )
    );
  if (forbidden.length)
    throw new Error(`Application dependencies entered the parser graph: ${forbidden.join(', ')}`);
}

export function campaignArguments(target, extra = []) {
  if (!Object.hasOwn(FUZZ_TARGETS, target)) throw new Error('Unknown parser target');
  return [
    '-max_total_time=90',
    '-timeout=2',
    '-rss_limit_mb=512',
    `-max_len=${FUZZ_TARGETS[target]}`,
    ...extra
  ];
}

export function campaignDeadline(args) {
  const seconds = Number(
    args
      .filter((argument) => argument.startsWith('-max_total_time='))
      .at(-1)
      ?.split('=')[1]
  );
  if (!Number.isSafeInteger(seconds) || seconds <= 0 || seconds > 2_147_000)
    throw new Error('A parser campaign requires a positive bounded duration');
  return (seconds + 60) * 1000;
}

function sourceIdentity(root) {
  const paths = captured('git', ['ls-files', '--cached', '--others', '--exclude-standard', '-z'], {
    cwd: root
  })
    .split('\0')
    .filter(Boolean)
    .sort();
  const files = paths.map((path) => {
    if (/[\r\n]/.test(path)) throw new Error('Source paths must not contain line breaks');
    const absolute = join(root, path);
    let info;
    try {
      info = lstatSync(absolute);
    } catch (error) {
      if (error.code === 'ENOENT') return [path, 'missing'];
      throw error;
    }
    if (!info.isFile() || info.isSymbolicLink())
      throw new Error('Fuzz source must contain ordinary files');
    return [path, createHash('sha256').update(readFileSync(absolute)).digest('hex')];
  });
  return {
    commit: captured('git', ['rev-parse', 'HEAD'], { cwd: root }).trim(),
    status: captured('git', ['status', '--porcelain', '--untracked-files=all'], { cwd: root }),
    digest: createHash('sha256').update(JSON.stringify(files)).digest('hex')
  };
}

function externalDirectory(path, root) {
  if (!path || !isAbsolute(path)) throw new Error('Fuzz output directories must be absolute');
  mkdirSync(path, { recursive: true });
  const actual = realpathSync(path);
  if (actual === root || !relative(root, actual).startsWith(`..${sep}`))
    throw new Error('Fuzz output directories must stay outside the repository');
  return actual;
}

function binaryIdentity(path, cache) {
  const info = lstatSync(path),
    actual = realpathSync(path);
  if (!info.isFile() || info.isSymbolicLink() || !actual.startsWith(cache + sep))
    throw new Error('Fuzz binary must be an ordinary file inside its build cache');
  // macOS uses imported ASan symbols; Linux may link the runtime statically.
  const symbols = captured('nm', ['-g', actual]);
  if (!/__asan_(?:init|report|load|store)/.test(symbols))
    throw new Error('Fuzz binary has no AddressSanitizer references');
  return { path: actual, sha256: createHash('sha256').update(readFileSync(actual)).digest('hex') };
}

function corpusIdentity(directory) {
  const files = [];
  const visit = (path) => {
    for (const name of readdirSync(path).sort()) {
      const absolute = join(path, name),
        info = lstatSync(absolute);
      if (info.isSymbolicLink()) throw new Error('Fuzz corpus must not contain symlinks');
      if (info.isDirectory()) visit(absolute);
      else if (info.isFile())
        files.push({
          path: relative(directory, absolute),
          sha256: createHash('sha256').update(readFileSync(absolute)).digest('hex')
        });
      else throw new Error('Fuzz corpus must contain ordinary files');
    }
  };
  visit(directory);
  if (!files.length) throw new Error('A parser campaign must retain its seed corpus');
  return files;
}

export async function runCampaigns(target, extra = []) {
  const root = realpathSync(fileURLToPath(new URL('../../', import.meta.url)));
  const selected = target === 'all' ? Object.keys(FUZZ_TARGETS) : [target];
  if (selected.some((name) => !Object.hasOwn(FUZZ_TARGETS, name)))
    throw new Error('Unknown parser target');
  if (target === 'all' && extra.length)
    throw new Error('CI campaigns retain their exact reviewed budgets');
  const env = {
    ...process.env,
    RUSTUP_TOOLCHAIN: PINNED_NIGHTLY,
    RUSTFLAGS: `${process.env.RUSTFLAGS ?? ''} -Coverflow-checks=yes`
  };
  if (captured('cargo-fuzz', ['--version'], { env }).trim() !== PINNED_CARGO_FUZZ)
    throw new Error('The reviewed cargo-fuzz version is required');
  const cache = externalDirectory(env.GROOT_FUZZ_TARGET_DIR, root);
  const corpus = externalDirectory(env.GROOT_FUZZ_CORPUS_DIR, root);
  const evidence = externalDirectory(
    env.GROOT_FUZZ_EVIDENCE_DIR ?? join(cache, 'campaign-evidence'),
    root
  );
  const initial = sourceIdentity(root);
  const metadata = JSON.parse(
    captured(
      'rustup',
      [
        'run',
        PINNED_NIGHTLY,
        'cargo',
        'metadata',
        '--locked',
        '--offline',
        '--format-version=1',
        '--manifest-path',
        join(root, 'fuzz/Cargo.toml')
      ],
      { cwd: root, env }
    )
  );
  assertHeadlessGraph(metadata);
  const host = captured('rustup', ['run', PINNED_NIGHTLY, 'rustc', '-vV'], { env }).match(
    /^host: ([a-z0-9_-]+)$/m
  )?.[1];
  if (!host) throw new Error('The pinned compiler host is missing');
  const build = [
    'build',
    '--fuzz-dir',
    'fuzz',
    '--no-cfg-fuzzing',
    '--release',
    '--debug-assertions',
    '--sanitizer',
    'address',
    '--target',
    host,
    '--target-dir',
    cache
  ];
  console.log(`Compile all production parser targets once: ${build.join(' ')}`);
  const compiled = spawnSync('cargo-fuzz', build, { cwd: root, env, stdio: 'inherit' });
  if (compiled.error || compiled.status !== 0)
    throw new Error('The instrumented parser build failed');
  if (JSON.stringify(initial) !== JSON.stringify(sourceIdentity(root)))
    throw new Error('Source changed during the parser build');
  const receipt = {
    source: initial,
    host,
    nightly: PINNED_NIGHTLY,
    cargoFuzz: PINNED_CARGO_FUZZ,
    noCfgFuzzing: true,
    sanitizer: 'address',
    debugAssertions: true,
    overflowChecks: true,
    rustflags: env.RUSTFLAGS,
    asanOptions: [env.ASAN_OPTIONS, 'detect_odr_violation=0'].filter(Boolean).join(':'),
    dependencyGraphSha256: createHash('sha256').update(JSON.stringify(metadata)).digest('hex'),
    dependencyPackages: metadata.resolve.nodes.length,
    build,
    campaigns: []
  };
  const children = new Set();
  const stop = () => {
    for (const child of children) child.kill('SIGTERM');
  };
  let interrupted = false;
  const interrupt = () => {
    interrupted = true;
    stop();
  };
  process.once('SIGINT', interrupt);
  process.once('SIGTERM', interrupt);
  try {
    const settled = await Promise.allSettled(
      selected.map(async (name) => {
        const executable = binaryIdentity(join(cache, host, 'release', name), cache);
        const targetCorpus = externalDirectory(join(corpus, name), root);
        const seeds = corpusIdentity(targetCorpus);
        const artifacts = externalDirectory(join(evidence, name, 'artifacts'), root);
        if (readdirSync(artifacts).length)
          throw new Error('Use an empty parser crash-artifact directory for each campaign');
        const log = join(evidence, `${name}.log`),
          fd = openSync(log, 'w', 0o600);
        const args = [
          `-artifact_prefix=${artifacts}${sep}`,
          ...campaignArguments(name, extra),
          targetCorpus
        ];
        const deadlineMilliseconds = campaignDeadline(args);
        const started = new Date();
        const status = await new Promise((resolveRun, rejectRun) => {
          const child = spawn(executable.path, args, {
            cwd: root,
            env: {
              ...env,
              ASAN_OPTIONS: receipt.asanOptions
            },
            stdio: ['ignore', fd, fd]
          });
          children.add(child);
          let closed = false;
          const release = () => {
            if (!closed) {
              closed = true;
              closeSync(fd);
            }
          };
          // The same 90-second engine budget remains; bound owned-process cleanup too.
          const deadline = setTimeout(() => {
            child.kill('SIGTERM');
          }, deadlineMilliseconds);
          const hardDeadline = setTimeout(() => {
            child.kill('SIGKILL');
          }, deadlineMilliseconds + 5_000);
          child.once('error', (error) => {
            children.delete(child);
            release();
            clearTimeout(deadline);
            clearTimeout(hardDeadline);
            stop();
            rejectRun(error);
          });
          child.once('close', (code, signal) => {
            children.delete(child);
            release();
            clearTimeout(deadline);
            clearTimeout(hardDeadline);
            if (code !== 0) stop();
            resolveRun({ code, signal });
          });
        });
        const finished = new Date(),
          output = readFileSync(log, 'utf8');
        process.stdout.write(`\n=== ${name} ===\n${output}`);
        receipt.campaigns.push({
          name,
          ...executable,
          args,
          seeds,
          startedAt: started.toISOString(),
          finishedAt: finished.toISOString(),
          elapsedSeconds: (finished - started) / 1000,
          ...status,
          sanitizerVerified: true,
          completed: output.match(/Done ([1-9][0-9]*) runs in ([0-9]+) second\(s\)/)?.slice(1),
          log
        });
        if (
          status.code !== 0 ||
          !/Done [1-9][0-9]* runs in [0-9]+ second\(s\)/.test(output) ||
          /ERROR: (?:AddressSanitizer|libFuzzer)|runtime error:|SUMMARY: AddressSanitizer/.test(
            output
          ) ||
          readdirSync(artifacts).length
        )
          throw new Error(`Parser campaign failed or did not execute: ${name}`);
        if (binaryIdentity(executable.path, cache).sha256 !== executable.sha256)
          throw new Error('The instrumented binary changed during its campaign');
      })
    );
    if (JSON.stringify(initial) !== JSON.stringify(sourceIdentity(root)))
      throw new Error('Source changed during the parser campaigns');
    const failed = settled.filter((result) => result.status === 'rejected');
    receipt.failures = failed.map((result) => result.reason.message);
    receipt.success = failed.length === 0 && !interrupted;
    writeFileSync(join(evidence, 'receipt.json'), JSON.stringify(receipt, null, 2) + '\n', {
      mode: 0o600
    });
    if (!receipt.success)
      throw new AggregateError(
        failed.map((result) => result.reason),
        'Parser campaigns failed'
      );
  } finally {
    stop();
    process.removeListener('SIGINT', interrupt);
    process.removeListener('SIGTERM', interrupt);
  }
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  runCampaigns(process.argv[2], process.argv.slice(3)).catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
