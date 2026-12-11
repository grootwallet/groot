#!/usr/bin/env node

import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));

function git(directory, args) {
  return execFileSync('git', ['-C', directory, ...args], { encoding: 'utf8' });
}

export function adrStatus(markdown) {
  const withoutComments = markdown.replace(/<!--[\s\S]*?-->/g, '').replace(/<!--[\s\S]*$/g, '');
  const lines = withoutComments.split(/\r?\n/).slice(0, 40);
  const statuses = [];
  let fence;
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    const marker = /^\s{0,3}(`{3,}|~{3,})/.exec(line)?.[1];
    if (fence) {
      if (
        marker &&
        marker[0] === fence[0] &&
        marker.length >= fence.length &&
        !line.slice(line.indexOf(marker) + marker.length).trim()
      ) {
        fence = undefined;
      }
      continue;
    }
    if (marker) {
      fence = marker;
      continue;
    }
    const inline = /^ {0,3}(?:- )?Status:\s*(.+)$/i.exec(line);
    if (inline) statuses.push(inline[1].trim());
    if (/^##\s+Status\s*$/i.test(line)) {
      const next = lines.slice(index + 1).find((candidate) => candidate.trim());
      statuses.push(next?.trim().replace(/^[-*]\s*/, '') ?? '');
    }
  }
  if (statuses.length !== 1) throw new Error('ADR must have exactly one visible status');
  const status = statuses[0].toLowerCase();
  if (
    /\b(?:not accepted|never accepted|unaccepted)\b/.test(status) ||
    (/\b(?:accepted|superseded)\b/.test(status) && /\b(?:proposed|draft)\b/.test(status))
  ) {
    throw new Error('Ambiguous ADR status');
  }
  if (/^(?:accepted\b|superseded\b|partially superseded\b|release scope accepted\b)/.test(status)) {
    return 'accepted';
  }
  if (/^(?:proposed\b|draft\b)/.test(status)) return 'draft';
  throw new Error('Ambiguous ADR status');
}

export function checkAdrHistory(directory, base, head = 'HEAD') {
  if (!base || base.startsWith('-')) throw new Error('Pass an explicit base commit');
  for (const commit of [base, head]) {
    git(directory, ['rev-parse', '--verify', `${commit}^{commit}`]);
  }
  const fields = git(directory, [
    'diff',
    '--name-status',
    '--no-renames',
    '-z',
    base,
    head,
    '--',
    'docs/adr/'
  ]).split('\0');
  const changed = [];
  for (let index = 0; index < fields.length - 1; index += 2) {
    const status = fields[index];
    const path = fields[index + 1];
    if (!/^[0-9]{4}-[^/]+\.md$/.test(path.replace(/^docs\/adr\//, ''))) continue;
    if (status === 'A') {
      adrStatus(git(directory, ['show', `${head}:${path}`]));
      continue;
    }
    if (!/^[MDT]$/.test(status)) throw new Error(`Unexpected ADR diff status: ${status}`);
    const original = git(directory, ['show', `${base}:${path}`]);
    if (adrStatus(original) === 'draft') {
      if (status !== 'D') adrStatus(git(directory, ['show', `${head}:${path}`]));
      continue;
    }
    if (status === 'D' || status === 'T') {
      changed.push(path);
      continue;
    }
    const current = git(directory, ['show', `${head}:${path}`]);
    adrStatus(current);
    if (
      !current.startsWith(original) ||
      (current.length > original.length && !original.endsWith('\n'))
    ) {
      changed.push(path);
    }
  }
  if (changed.length) {
    throw new Error(
      `Accepted ADR history lost or altered original lines; add a superseding ADR instead: ${changed.join(', ')}`
    );
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    if (process.argv.length !== 4 || process.argv[2] !== '--base') {
      throw new Error('Usage: node scripts/quality/check-adr-history.mjs --base <commit>');
    }
    checkAdrHistory(root, process.argv[3]);
    console.log('Accepted ADR history is preserved.');
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
