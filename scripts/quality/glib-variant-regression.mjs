import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { lstatSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = realpathSync(fileURLToPath(new URL('../../', import.meta.url)));
const manifest = join(root, 'src-tauri/vendor/glib/Cargo.toml');
const source = join(root, 'src-tauri/vendor/glib/src/variant_iter.rs');
const digest = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

export function assertPatchedGlib(metadata) {
  const copies = metadata.packages.filter((entry) => entry.name === 'glib');
  if (
    copies.length !== 1 ||
    copies[0].version !== '0.18.5' ||
    copies[0].source !== null ||
    realpathSync(copies[0].manifest_path) !== manifest ||
    !metadata.resolve?.nodes.some((entry) => entry.id === copies[0].id)
  )
    throw new Error('The Linux graph must resolve exactly the reviewed local GLib backport');
  return copies[0].id;
}

export function selectCompiledGlib(output, packageId, cache) {
  const candidates = output
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line))
    .filter(
      (entry) =>
        entry.reason === 'compiler-artifact' &&
        entry.package_id === packageId &&
        entry.target?.name === 'glib' &&
        entry.target.kind.includes('lib')
    )
    .flatMap((entry) =>
      entry.filenames.filter((path) => /[/\\]libglib(?:-[a-f0-9]+)?\.rlib$/.test(path))
    );
  if (candidates.length !== 1) throw new Error('Cargo must emit exactly one patched GLib library');
  const path = realpathSync(candidates[0]);
  if (
    !lstatSync(candidates[0]).isFile() ||
    lstatSync(candidates[0]).isSymbolicLink() ||
    relative(cache, path).startsWith(`..${sep}`)
  )
    throw new Error('The patched library must stay in its isolated Cargo output');
  return path;
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 32 * 1024 * 1024,
    ...options
  });
  if (result.stderr) process.stderr.write(result.stderr);
  if (result.error || result.status !== 0)
    throw new Error(`${command} failed: ${result.error?.message ?? result.status}`);
  return result.stdout;
}

export function regressionCompilerArguments(library, output, executable, fixture) {
  const path = join(output, 'release', 'deps');
  const dependencies = realpathSync(path);
  if (!lstatSync(path).isDirectory() || lstatSync(path).isSymbolicLink() || dependencies !== path)
    throw new Error('GLib dependencies must stay in the isolated Cargo output');
  return [
    '--edition=2021',
    '--test',
    fixture,
    '-C',
    'opt-level=3',
    '-C',
    'debug-assertions=yes',
    '-C',
    'overflow-checks=yes',
    '--extern',
    `glib=${library}`,
    '-L',
    `dependency=${dependencies}`,
    '-o',
    executable
  ];
}

export function regression() {
  if (process.platform !== 'linux') throw new Error('The native GLib regression requires Linux');
  const output = realpathSync(mkdtempSync(join(tmpdir(), 'groot-glib-regression-')));
  const before = digest(source);
  const metadata = JSON.parse(
    run('cargo', ['metadata', '--locked', '--offline', '--format-version=1'], {
      cwd: join(root, 'src-tauri')
    })
  );
  const packageId = assertPatchedGlib(metadata);
  const buildArguments = [
    'build',
    '--locked',
    '--release',
    '--lib',
    '-p',
    'glib',
    '--manifest-path',
    join(root, 'src-tauri/Cargo.toml'),
    '--target-dir',
    output,
    '--message-format=json'
  ];
  const built = run('cargo', buildArguments);
  writeFileSync(join(output, 'cargo-artifacts.jsonl'), built);
  const library = selectCompiledGlib(built, packageId, output);
  const executable = join(output, 'variant-iter-regression');
  const compilerArguments = regressionCompilerArguments(
    library,
    output,
    executable,
    join(root, 'scripts/quality/fixtures/glib-variant-iter-regression.rs')
  );
  run('rustc', compilerArguments);
  const result = run(executable, ['--nocapture'], { timeout: 30_000 });
  process.stdout.write(result);
  if (digest(source) !== before) throw new Error('The GLib backport changed during validation');
  const receipt = {
    packageId,
    manifest,
    sourceSha256: before,
    library,
    librarySha256: digest(library),
    buildArguments,
    compilerArguments,
    optimized: true,
    debugAssertions: true,
    overflowChecks: true,
    success: true
  };
  writeFileSync(join(output, 'receipt.json'), JSON.stringify(receipt, null, 2) + '\n');
  console.log(`GLib optimized regression evidence: ${output}`);
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    regression();
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
