import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync, mkdirSync, renameSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { adrStatus, checkAdrHistory } from './check-adr-history.mjs';

function git(directory, ...args) {
  return execFileSync('git', ['-C', directory, ...args], { encoding: 'utf8' }).trim();
}

function fixture(run) {
  const directory = mkdtempSync(join(tmpdir(), 'groot-adr-history-'));
  try {
    git(directory, 'init', '-q');
    git(directory, 'config', 'user.email', 'fixture@example.invalid');
    git(directory, 'config', 'user.name', 'Fixture');
    mkdirSync(join(directory, 'docs', 'adr'), { recursive: true });
    writeFileSync(
      join(directory, 'docs', 'adr', '0001-accepted.md'),
      '# ADR 0001\n\n- Status: accepted\n'
    );
    writeFileSync(
      join(directory, 'docs', 'adr', '0002-draft.md'),
      '# ADR 0002\n\n- Status: proposed\n'
    );
    git(directory, 'add', '.');
    git(directory, 'commit', '-qm', 'seed');
    const base = git(directory, 'rev-parse', 'HEAD');
    run(directory, base);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test('recognizes accepted, superseded, and draft status forms', () => {
  for (const status of [
    '- Status: accepted for implementation',
    'Status: Accepted.',
    'Status: partially superseded by ADR 0042',
    '## Status\n\nAccepted. Supersedes ADR 0012',
    '- Status: release scope accepted by the owner'
  ]) {
    assert.equal(adrStatus(`# Decision\n\n${status}\n`), 'accepted');
  }
  for (const status of ['- Status: proposed', 'Status: draft', '## Status\n\nProposed']) {
    assert.equal(adrStatus(`# Decision\n\n${status}\n`), 'draft');
  }
});

test('missing, ambiguous, commented, and fenced statuses fail closed', () => {
  for (const markdown of [
    '# ADR 0001\n',
    '# ADR 0001\n\n- Status: not accepted\n',
    '# ADR 0001\n\n- Status: accepted but still proposed\n',
    '# ADR 0001\n\n- Status: accepted\n- Status: proposed\n',
    '# ADR 0001\n\n<!--\n- Status: accepted\n-->\n',
    '# ADR 0001\n\n```md\n- Status: accepted\n```\n',
    '# ADR 0001\n\n```md\n```not a closing fence\n- Status: accepted\n```\n',
    '# ADR 0001\n\n    - Status: accepted\n'
  ]) {
    assert.throws(() => adrStatus(markdown), /ADR status|visible status/);
  }
});

test('allows new ADRs and edits to unaccepted drafts', () => {
  fixture((directory, base) => {
    writeFileSync(
      join(directory, 'docs', 'adr', '0002-draft.md'),
      '# ADR 0002\n\n- Status: proposed\n\nRevised.\n'
    );
    writeFileSync(
      join(directory, 'docs', 'adr', '0003-new.md'),
      '# ADR 0003\n\n- Status: accepted\n'
    );
    git(directory, 'add', '.');
    git(directory, 'commit', '-qm', 'draft and new decision');
    assert.doesNotThrow(() => checkAdrHistory(directory, base));
  });
});

test('allows a supersession note appended after accepted history', () => {
  fixture((directory, base) => {
    writeFileSync(
      join(directory, 'docs', 'adr', '0001-accepted.md'),
      '# ADR 0001\n\n- Status: accepted\n\nA new supersession note.\n'
    );
    git(directory, 'add', '-A');
    git(directory, 'commit', '-qm', 'add supersession note');
    assert.doesNotThrow(() => checkAdrHistory(directory, base));
  });
});

test('rejects altered, deleted, reordered, and renamed accepted history', () => {
  for (const change of ['edit', 'insert', 'delete', 'rename']) {
    fixture((directory, base) => {
      const original = join(directory, 'docs', 'adr', '0001-accepted.md');
      if (change === 'edit') writeFileSync(original, '# ADR 0001\n\n- Status: proposed\n');
      if (change === 'insert') {
        writeFileSync(original, '# ADR 0001\n\nAdded in the middle.\n\n- Status: accepted\n');
      }
      if (change === 'delete') rmSync(original);
      if (change === 'rename')
        renameSync(original, join(directory, 'docs', 'adr', '0004-renamed.md'));
      git(directory, 'add', '-A');
      git(directory, 'commit', '-qm', change);
      assert.throws(() => checkAdrHistory(directory, base), /Accepted ADR history lost/);
    });
  }
});
