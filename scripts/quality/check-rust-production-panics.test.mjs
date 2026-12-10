import assert from 'node:assert/strict';
import { test } from 'node:test';
import { productionPanics } from './check-rust-production-panics.mjs';

test('rejects production panics before and after an inline test module', () => {
  const path = '/tmp/wallet.rs';
  const source =
    'fn before() { panic!("unsafe"); }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn case() { panic!("test"); }\n}\nfn after() { panic!("unsafe"); }\n';
  assert.deepEqual(
    productionPanics([path], () => source),
    [`${path}:1`, `${path}:7`]
  );
});

test('excludes only test files reached by cfg(test) module declarations', () => {
  const parent = '/tmp/wallet.rs';
  const tests = '/tmp/wallet/tests.rs';
  const unguarded = '/tmp/unguarded/tests.rs';
  const sources = new Map([
    [parent, '#[cfg(test)]\nmod tests;\n'],
    [tests, 'fn test() { panic!("test"); }\n'],
    [unguarded, 'fn production() { panic!("unsafe"); }\n']
  ]);
  assert.deepEqual(
    productionPanics([...sources.keys()], (path) => sources.get(path)),
    [`${unguarded}:1`]
  );
});

test('recognizes explicit test module paths', () => {
  const parent = '/tmp/wallet.rs';
  const tests = '/tmp/wallet/other/tests.rs';
  const sources = new Map([
    [parent, '#[cfg(test)]\n#[path = "wallet/other/tests.rs"]\nmod equivalence_tests;\n'],
    [tests, 'fn test() { panic!("test"); }\n']
  ]);
  assert.deepEqual(
    productionPanics([...sources.keys()], (path) => sources.get(path)),
    []
  );
});

test('resolves test modules beside lib.rs, main.rs, and mod.rs', () => {
  for (const stem of ['lib', 'main', 'mod']) {
    const parent = `/tmp/${stem}.rs`;
    const tests = '/tmp/tests.rs';
    const sources = new Map([
      [parent, '#[cfg(test)]\nmod tests;\n'],
      [tests, 'fn test() { panic!("test"); }\n']
    ]);
    assert.deepEqual(
      productionPanics([...sources.keys()], (path) => sources.get(path)),
      []
    );
  }
});

test('ignores comments and string literals while checking code after a test module', () => {
  const path = '/tmp/wallet.rs';
  const source = [
    '// panic!("comment")',
    '/* outer /* panic!("nested comment") */ still comment */',
    'const EXAMPLE: &str = "panic!(\\"quoted\\")";',
    'const RAW: &str = r#"panic!("raw")"#;',
    '#[cfg(test)]',
    'mod tests {',
    '    const BRACE: &str = r#"}"#;',
    '    fn test() { panic!("test"); }',
    '}',
    'fn production() { panic!("unsafe"); }'
  ].join('\n');
  assert.deepEqual(
    productionPanics([path], () => source),
    [`${path}:10`]
  );
});
