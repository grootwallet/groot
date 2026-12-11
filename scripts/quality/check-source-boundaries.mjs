#!/usr/bin/env node

import { readFileSync, readdirSync } from 'node:fs';
import { posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse as parseSvelte } from 'svelte/compiler';
import ts from 'typescript';

const root = fileURLToPath(new URL('../../', import.meta.url));
const adapters = new Set(['src/lib/wallet/dummy', 'src/lib/wallet/tauri']);
const publicFormatters = new Set(['shortSats', 'btc']);
const networkCalls = new Set(['fetch', 'WebSocket', 'EventSource', 'XMLHttpRequest']);
const globalObjects = new Set(['window', 'globalThis', 'self']);

function modulePath(from, specifier) {
  let path;
  if (specifier.startsWith('$lib/')) path = posix.normalize(`src/lib/${specifier.slice(5)}`);
  else if (specifier.startsWith('/src/')) path = posix.normalize(specifier.slice(1));
  else if (specifier.startsWith('.')) {
    path = posix.normalize(posix.join(posix.dirname(from), specifier));
  } else return null;
  return path.replace(/\.(?:[cm]?[jt]s|svelte)$/, '').replace(/\/index$/, '');
}

function scripts(path, content) {
  if (!path.endsWith('.svelte')) return [content];
  const svelte = parseSvelte(content, { modern: true });
  const chunks = [svelte.instance, svelte.module]
    .filter((script) => script?.content)
    .map((script) => content.slice(script.content.start, script.content.end));
  const expressionKeys = new Set(['expression', 'test', 'key', 'declaration']);
  function visit(node) {
    if (!node || typeof node !== 'object') return;
    if (Array.isArray(node)) {
      for (const entry of node) visit(entry);
      return;
    }
    for (const [key, value] of Object.entries(node)) {
      if (key === 'loc' || key === 'metadata') continue;
      if (
        expressionKeys.has(key) &&
        value &&
        typeof value.start === 'number' &&
        typeof value.end === 'number'
      ) {
        chunks.push(content.slice(value.start, value.end));
      } else {
        visit(value);
      }
    }
  }
  visit(svelte.fragment);
  return chunks;
}

function bindingHasName(binding, name) {
  if (ts.isIdentifier(binding)) return binding.text === name;
  if (ts.isObjectBindingPattern(binding) || ts.isArrayBindingPattern(binding)) {
    return binding.elements.some(
      (element) => ts.isBindingElement(element) && bindingHasName(element.name, name)
    );
  }
  return false;
}

function statementDeclaresName(statement, name) {
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.some((declaration) =>
      bindingHasName(declaration.name, name)
    );
  }
  if (
    ts.isFunctionDeclaration(statement) ||
    ts.isClassDeclaration(statement) ||
    ts.isEnumDeclaration(statement) ||
    ts.isImportEqualsDeclaration(statement)
  ) {
    return statement.name?.text === name;
  }
  if (ts.isImportDeclaration(statement)) {
    const clause = statement.importClause;
    const bindings = clause?.namedBindings;
    return (
      clause?.name?.text === name ||
      (bindings &&
        (ts.isNamespaceImport(bindings)
          ? bindings.name.text === name
          : bindings.elements.some((element) => element.name.text === name)))
    );
  }
  return false;
}

function isLocalName(node) {
  for (let parent = node.parent; parent; parent = parent.parent) {
    if (
      ts.isFunctionLike(parent) &&
      (parent.parameters.some((parameter) => bindingHasName(parameter.name, node.text)) ||
        parent.name?.text === node.text)
    ) {
      return true;
    }
    if (
      ts.isCatchClause(parent) &&
      parent.variableDeclaration &&
      bindingHasName(parent.variableDeclaration.name, node.text)
    ) {
      return true;
    }
    if (
      (ts.isSourceFile(parent) || ts.isBlock(parent)) &&
      parent.statements.some((statement) => statementDeclaresName(statement, node.text))
    ) {
      return true;
    }
  }
  return false;
}

function isGlobalObject(node) {
  return ts.isIdentifier(node) && globalObjects.has(node.text) && !isLocalName(node);
}

function memberName(node) {
  if (ts.isStringLiteralLike(node)) return node.text;
  if (ts.isParenthesizedExpression(node)) return memberName(node.expression);
  if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.PlusToken) {
    const left = memberName(node.left);
    const right = memberName(node.right);
    if (left !== null && right !== null) return left + right;
  }
  return null;
}

function isNavigatorOwner(owner) {
  if (ts.isIdentifier(owner)) return owner.text === 'navigator' && !isLocalName(owner);
  if (ts.isPropertyAccessExpression(owner)) {
    return owner.name.text === 'navigator' && isGlobalObject(owner.expression);
  }
  return (
    ts.isElementAccessExpression(owner) &&
    memberName(owner.argumentExpression) === 'navigator' &&
    isGlobalObject(owner.expression)
  );
}

function isNetworkCall(expression) {
  if (ts.isElementAccessExpression(expression)) {
    const owner = expression.expression;
    const member = memberName(expression.argumentExpression);
    return (
      (isGlobalObject(owner) && networkCalls.has(member)) ||
      (member === 'sendBeacon' && isNavigatorOwner(owner))
    );
  }
  if (!ts.isPropertyAccessExpression(expression)) return false;
  const owner = expression.expression;
  if (isGlobalObject(owner) && networkCalls.has(expression.name.text)) {
    return true;
  }
  return expression.name.text === 'sendBeacon' && isNavigatorOwner(owner);
}

function isMemberName(node) {
  const parent = node.parent;
  return (
    (ts.isPropertyAccessExpression(parent) ||
      ts.isPropertyAssignment(parent) ||
      ts.isMethodDeclaration(parent) ||
      ts.isPropertyDeclaration(parent) ||
      ts.isPropertySignature(parent) ||
      ts.isMethodSignature(parent) ||
      ts.isGetAccessorDeclaration(parent) ||
      ts.isSetAccessorDeclaration(parent) ||
      ts.isVariableDeclaration(parent) ||
      ts.isParameter(parent) ||
      ts.isBindingElement(parent) ||
      ts.isFunctionDeclaration(parent) ||
      ts.isFunctionExpression(parent) ||
      ts.isClassDeclaration(parent) ||
      ts.isImportClause(parent) ||
      ts.isImportSpecifier(parent) ||
      ts.isNamespaceImport(parent) ||
      ts.isImportEqualsDeclaration(parent)) &&
    parent.name === node
  );
}

export function inspectSource(path, content) {
  const violations = [];
  for (const script of scripts(path, content)) {
    const source = ts.createSourceFile(
      path,
      script,
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TS
    );
    function checkModule(specifier, clause, reexport = false) {
      if (
        (specifier === '@tauri-apps/api' || specifier.startsWith('@tauri-apps/api/')) &&
        path !== 'src/lib/wallet/tauri.ts'
      ) {
        violations.push('Tauri API imports belong in the native wallet adapter');
      }
      if (
        specifier.startsWith('@tauri-apps/plugin-') &&
        !(specifier === '@tauri-apps/plugin-clipboard-manager' && path === 'src/lib/clipboard.ts')
      ) {
        violations.push('Tauri plugin imports need an approved adapter');
      }
      const target = modulePath(path, specifier);
      if (adapters.has(target) && (path !== 'src/lib/wallet/index.ts' || reexport)) {
        violations.push('only the wallet composition root may import a wallet adapter');
      }
      if (target === 'src/lib/wallet/dummy-state' && path !== 'src/lib/wallet/dummy.ts') {
        violations.push('wallet fixtures belong in the dummy adapter');
      }
      if (target === 'src/lib/data' && path !== 'src/lib/wallet/dummy-state.ts') {
        const bindings = clause?.namedBindings;
        if (
          !bindings ||
          !ts.isNamedImports(bindings) ||
          bindings.elements.some(
            (entry) => !publicFormatters.has((entry.propertyName ?? entry.name).text)
          )
        ) {
          violations.push('production source may import only formatting helpers from data.ts');
        }
      }
    }
    function visit(node) {
      if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
        if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
          checkModule(
            node.moduleSpecifier.text,
            ts.isImportDeclaration(node) ? node.importClause : null,
            ts.isExportDeclaration(node)
          );
        }
      }
      if (
        ts.isImportEqualsDeclaration(node) &&
        ts.isExternalModuleReference(node.moduleReference)
      ) {
        const specifier = node.moduleReference.expression;
        if (specifier && ts.isStringLiteralLike(specifier)) checkModule(specifier.text, null);
        else violations.push('computed module imports bypass the source boundary');
      }
      if (
        ts.isCallExpression(node) &&
        (node.expression.kind === ts.SyntaxKind.ImportKeyword ||
          (ts.isIdentifier(node.expression) && node.expression.text === 'require'))
      ) {
        if (node.arguments.length === 1 && ts.isStringLiteralLike(node.arguments[0])) {
          checkModule(node.arguments[0].text, null);
        } else {
          violations.push('computed module imports bypass the source boundary');
        }
      }
      if (
        (ts.isIdentifier(node) &&
          networkCalls.has(node.text) &&
          !isMemberName(node) &&
          !isLocalName(node)) ||
        isNetworkCall(node)
      ) {
        violations.push('network requests belong behind WalletPort or a dedicated adapter');
      }
      ts.forEachChild(node, visit);
    }
    visit(source);
  }
  return [...new Set(violations)];
}

export function productionSource(path) {
  return (
    /\.(?:[cm]?[jt]s|svelte)$/.test(path) &&
    !/\.(?:test|spec)\.[cm]?[jt]s$/.test(path) &&
    !/\.d\.[cm]?ts$/.test(path) &&
    !path.includes('/__tests__/')
  );
}

function sourceFiles(directory) {
  const files = [];
  function visit(path) {
    for (const entry of readdirSync(resolve(root, path), { withFileTypes: true })) {
      const child = posix.join(path, entry.name);
      if (entry.isDirectory()) visit(child);
      else if (productionSource(child)) files.push(child);
    }
  }
  visit(directory);
  return files;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let failed = false;
  for (const file of sourceFiles('src')) {
    for (const violation of inspectSource(file, readFileSync(resolve(root, file), 'utf8'))) {
      console.error(`Source boundary failed: ${file}: ${violation}`);
      failed = true;
    }
  }
  if (failed) process.exitCode = 1;
  else console.log('Source import and network boundaries: clean.');
}
