import { strict as assert } from 'node:assert';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, realpathSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { validateBuildScriptSource } from './verify-mainnet-source-policy.mjs';

function verifySharedNetworkBuild() {
  const directory = realpathSync(mkdtempSync(join(tmpdir(), 'groot-network-build-')));
  try {
    const source = readFileSync(resolve('src-tauri/build.rs'), 'utf8');
    validateBuildScriptSource(source);
    assert.equal((source.match(/configure_build_network\(\);/g) ?? []).length, 2);
    const executable = join(directory, process.platform === 'win32' ? 'network.exe' : 'network');
    // With app-runtime disabled the actual build script is std-only: no Tauri,
    // release identity or hardware hook is linked into this fixture.
    execFileSync('rustc', ['--edition=2021', resolve('src-tauri/build.rs'), '-o', executable]);
    for (const selected of [undefined, 'regtest', 'signet', 'testnet4', 'mainnet', 'multi']) {
      const env = { ...process.env };
      delete env.GROOT_BUILD_NETWORK;
      if (selected !== undefined) env.GROOT_BUILD_NETWORK = selected;
      const result = spawnSync(executable, [], { env, encoding: 'utf8' });
      assert.equal(result.status, 0, result.stderr);
      assert.deepEqual(
        result.stdout
          .split(/\r?\n/)
          .filter((line) => line.startsWith('cargo:rustc-cfg=groot_network=')),
        [`cargo:rustc-cfg=groot_network="${selected ?? 'regtest'}"`]
      );
    }
    for (const selected of ['', 'Mainnet', 'testnet', 'mainnet\ninjected']) {
      const result = spawnSync(executable, [], {
        env: { ...process.env, GROOT_BUILD_NETWORK: selected },
        encoding: 'utf8'
      });
      assert.notEqual(result.status, 0);
      assert.match(result.stderr, /GROOT_BUILD_NETWORK must be exactly/);
      assert.doesNotMatch(result.stdout, /cargo:rustc-cfg=groot_network=/);
    }
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test('source watcher enumerates the same repository paths from the native crate', () => {
  verifySharedNetworkBuild();
  const directory = realpathSync(mkdtempSync(join(tmpdir(), 'groot-source-watch-')));
  try {
    // Compile the actual std-only functions, not a JavaScript copy of their rules.
    const source = readFileSync(resolve('src-tauri/build.rs'), 'utf8');
    const functionSource = (name) => {
      const start = source.indexOf(`fn ${name}(`);
      assert.ok(start >= 0, `Missing ${name}`);
      const end = source.indexOf('\n}', start) + 2;
      assert.ok(end > start, `Missing closing body for ${name}`);
      return source.slice(start, end);
    };
    const harness = join(directory, 'watcher.rs');
    const executable = join(directory, process.platform === 'win32' ? 'watcher.exe' : 'watcher');
    writeFileSync(
      harness,
      `${functionSource('git_output')}\n${functionSource('watch_repository_sources')}\nfn main() { watch_repository_sources(); }\n`
    );
    execFileSync('rustc', [
      '--edition=2021',
      '--crate-name',
      'source_watch_fixture',
      harness,
      '-o',
      executable
    ]);
    const root = join(directory, 'repository with spaces');
    mkdirSync(root);
    execFileSync('git', ['init', '--quiet', root]);
    const watcherRoot = execFileSync('git', ['-C', root, 'rev-parse', '--show-toplevel'], {
      encoding: 'utf8'
    }).trim();
    const tracked = [
      'src-tauri/Cargo.toml',
      'src-tauri/build.rs',
      'src/routes/+page.svelte',
      'docs/file with spaces.md',
      '.gitignore'
    ];
    for (const path of tracked) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), path === '.gitignore' ? 'ignored.tmp\n' : 'synthetic\n');
    }
    execFileSync('git', ['-C', root, 'add', '--', ...tracked]);
    writeFileSync(join(root, 'src', 'untracked.txt'), 'synthetic\n');
    writeFileSync(join(root, 'ignored.tmp'), 'synthetic\n');
    const observe = (cwd) =>
      new Set(execFileSync(executable, [], { cwd, encoding: 'utf8' }).trimEnd().split('\n'));
    const rootPaths = observe(root);
    const nativePaths = observe(join(root, 'src-tauri'));
    assert.deepEqual(nativePaths, rootPaths);
    for (const path of [...tracked, 'src/untracked.txt']) {
      assert.ok(
        nativePaths.has(`cargo:rerun-if-changed=${watcherRoot}/${path}`),
        `Missing ${path}`
      );
    }
    for (const path of ['Cargo.toml', 'build.rs', 'ignored.tmp']) {
      assert.ok(
        !nativePaths.has(`cargo:rerun-if-changed=${watcherRoot}/${path}`),
        `Unexpected ${path}`
      );
    }
    // Parent-directory watches are deliberately retained, including recursive
    // Cargo observation of ignored children; only individual enumeration excludes them.
    assert.ok(nativePaths.has(`cargo:rerun-if-changed=${watcherRoot}/src-tauri`));
    assert.ok(nativePaths.has(`cargo:rerun-if-changed=${watcherRoot}/src`));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
