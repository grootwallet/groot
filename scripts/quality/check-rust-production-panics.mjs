import { readFileSync, readdirSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const sourceRoot = fileURLToPath(new URL('../../src-tauri/src/', import.meta.url));

function rustFiles(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory()
      ? rustFiles(path)
      : entry.isFile() && path.endsWith('.rs')
        ? [path]
        : [];
  });
}

function codeOnly(source) {
  const visible = source.split('');
  const hide = (index) => {
    if (visible[index] !== '\n') visible[index] = ' ';
  };
  for (let index = 0; index < source.length;) {
    if (source.startsWith('//', index)) {
      while (index < source.length && source[index] !== '\n') hide(index++);
    } else if (source.startsWith('/*', index)) {
      let depth = 0;
      do {
        if (source.startsWith('/*', index)) {
          hide(index++);
          hide(index++);
          depth++;
        } else if (source.startsWith('*/', index)) {
          hide(index++);
          hide(index++);
          depth--;
        } else hide(index++);
      } while (depth && index < source.length);
    } else if (source[index] === 'r' && /^r#*"/.test(source.slice(index))) {
      const opening = /^r(#{0,255})"/.exec(source.slice(index))[0];
      const end = source.indexOf(`"${opening.slice(1, -1)}`, index + opening.length);
      const contentEnd = end < 0 ? source.length : end;
      for (let cursor = index + opening.length; cursor < contentEnd; cursor++) hide(cursor);
      index = end < 0 ? source.length : end + opening.length - 1;
    } else if (source[index] === '"') {
      index++;
      while (index < source.length && source[index] !== '"') {
        if (source[index] === '\\') hide(index++);
        if (index < source.length) hide(index++);
      }
      index++;
    } else index++;
  }
  return visible.join('');
}

export function productionPanics(files, read = (path) => readFileSync(path, 'utf8')) {
  const sources = new Map(files.map((path) => [path, read(path)]));
  const testFiles = new Set();
  for (const [path, source] of sources) {
    const code = codeOnly(source);
    for (const match of code.matchAll(
      /^[ \t]*#\[cfg\(test\)\]\r?\n(?:[ \t]*#\[path\s*=\s*"[^"]+"\]\r?\n)?[ \t]*mod (\w+);/gm
    )) {
      const declaration = source.slice(match.index, match.index + match[0].length);
      const stem = basename(path, '.rs');
      const defaultPath = ['lib', 'main', 'mod'].includes(stem)
        ? `${match[1]}.rs`
        : `${stem}/${match[1]}.rs`;
      const modulePath = /#\[path\s*=\s*"([^"]+)"\]/.exec(declaration)?.[1] ?? defaultPath;
      testFiles.add(resolve(dirname(path), modulePath));
    }
  }

  const findings = [];
  for (const [path, source] of sources) {
    if (testFiles.has(path)) continue;
    const code = codeOnly(source);
    const testBlocks = [];
    for (const match of code.matchAll(/^[ \t]*#\[cfg\(test\)\]\r?\n[ \t]*mod \w+\s*\{/gm)) {
      let depth = 0;
      let end = -1;
      for (let index = match.index + match[0].length - 1; index < code.length; index++) {
        if (code[index] === '{') depth++;
        if (code[index] === '}' && --depth === 0) {
          end = index + 1;
          break;
        }
      }
      if (end < 0) throw new Error(`Unclosed test module in ${path}`);
      testBlocks.push([match.index, end]);
    }
    for (const match of code.matchAll(/\bpanic\s*!/g)) {
      if (testBlocks.some(([start, end]) => match.index >= start && match.index < end)) continue;
      const line = source.slice(0, match.index).split('\n').length;
      findings.push(`${path}:${line}`);
    }
  }
  return findings;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const findings = productionPanics(rustFiles(sourceRoot)).map((path) =>
    relative(process.cwd(), path)
  );
  if (findings.length) {
    console.error(`Production panic! is forbidden:\n${findings.join('\n')}`);
    process.exitCode = 1;
  }
}
