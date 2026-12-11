import assert from 'node:assert/strict';
import test from 'node:test';
import { inspectSource, productionSource } from './check-source-boundaries.mjs';

const route = 'src/routes/pay/+page.svelte';
const script = (body) => `<script lang="ts">\n${body}\n</script>\n<main>Wallet</main>`;

test('routes can use the wallet service and public formatting helpers', () => {
  assert.deepEqual(
    inspectSource(
      route,
      script("import { walletService } from '$lib/wallet'; import { shortSats } from '$lib/data';")
    ),
    []
  );
  assert.deepEqual(
    inspectSource(
      'src/lib/wallet/index.ts',
      "import { DummyWalletAdapter } from './dummy'; import { TauriWalletAdapter } from './tauri';"
    ),
    []
  );
});

test('direct adapter imports fail through aliases, relative paths and dynamic import', () => {
  for (const statement of [
    "import { DummyWalletAdapter } from '$lib/wallet/dummy';",
    "import { DummyWalletAdapter } from '/src/lib/wallet/dummy.ts';",
    "import { DummyWalletAdapter } from '$lib/wallet/dummy/../dummy';",
    "import { TauriWalletAdapter } from '../../lib/wallet/tauri';",
    "const adapter = await import('$lib/wallet/dummy');",
    'const adapter = await import(`$lib/wallet/${name}`);'
  ]) {
    assert.notDeepEqual(inspectSource(route, script(statement)), []);
  }
  assert.match(
    inspectSource('src/lib/helper.ts', "export { TauriWalletAdapter } from './wallet/tauri';").join(
      ' '
    ),
    /composition root/
  );
  assert.match(
    inspectSource('src/lib/wallet/index.ts', "export { DummyWalletAdapter } from './dummy';").join(
      ' '
    ),
    /composition root/
  );
});

test('UI cannot import wallet fixtures or network APIs', () => {
  for (const statement of [
    "import { wallet } from '$lib/data';",
    "import * as fixtures from '$lib/data';",
    "import { prototypeCredential } from '$lib/wallet/dummy-state';",
    "await window.fetch('/api');",
    "await globalThis['fetch']('/api');",
    "await globalThis['fet' + 'ch']('/api');",
    'await globalThis[`fetch`](`/api`);',
    "const go = globalThis.fetch; go('/api');",
    "new WebSocket('wss://example.invalid');",
    "navigator.sendBeacon('/api', 'payload');",
    'navigator[`sendBeacon`](`/api`, `payload`);',
    "window.navigator.sendBeacon('/api', 'payload');",
    "globalThis.navigator['sendBeacon']('/api', 'payload');",
    "self['navigator'].sendBeacon('/api', 'payload');",
    "window['navigator']['sendBeacon']('/api', 'payload');",
    "window['navi' + 'gator']['send' + 'Beacon']('/api', 'payload');"
  ]) {
    assert.notDeepEqual(inspectSource(route, script(statement)), []);
  }
  assert.deepEqual(
    inspectSource(route, script("const example = 'fetch()'; // import '$lib/wallet/dummy'")),
    []
  );
  assert.deepEqual(inspectSource(route, script('const ui = { fetch: false };')), []);
  assert.deepEqual(inspectSource(route, script('const connected = window.navigator.onLine;')), []);
  assert.deepEqual(
    inspectSource(route, script('function use(fetch: () => void) { fetch(); }')),
    []
  );
  assert.deepEqual(inspectSource(route, script('const fetch = () => 1; fetch();')), []);
  assert.deepEqual(
    inspectSource(route, script('const cache = { fetch() {} }; cache.fetch();')),
    []
  );
  assert.match(
    inspectSource('src/lib/helper.ts', "export const load = () => fetch('/api');").join(' '),
    /network requests/
  );
  assert.match(
    inspectSource(
      'src/lib/helper.ts',
      "export { prototypeCredential } from './wallet/dummy-state';"
    ).join(' '),
    /wallet fixtures/
  );
});

test('all production JavaScript and TypeScript module forms are scanned', () => {
  for (const extension of ['ts', 'mts', 'cts', 'js', 'mjs', 'cjs', 'svelte']) {
    assert.equal(productionSource(`src/lib/wallet/reader.${extension}`), true);
  }
  for (const path of [
    'src/lib/wallet/reader.test.ts',
    'src/lib/wallet/reader.spec.mjs',
    'src/lib/wallet/reader.d.mts',
    'src/lib/__tests__/reader.js'
  ]) {
    assert.equal(productionSource(path), false);
  }
});

test('Tauri imports stay in approved adapters', () => {
  assert.match(
    inspectSource('src/lib/helper.ts', "import { invoke } from '@tauri-apps/api/core';").join(' '),
    /native wallet adapter/
  );
  assert.match(
    inspectSource(
      'src/lib/helper.ts',
      "import { writeText } from '@tauri-apps/plugin-clipboard-manager';"
    ).join(' '),
    /approved adapter/
  );
  assert.deepEqual(
    inspectSource('src/lib/wallet/tauri.ts', "import { invoke } from '@tauri-apps/api/core';"),
    []
  );
  assert.match(
    inspectSource('src/lib/helper.ts', 'const api = await import(`@tauri-apps/api/core`);').join(
      ' '
    ),
    /native wallet adapter/
  );
  assert.match(
    inspectSource('src/lib/helper.ts', "import api = require('@tauri-apps/api/core');").join(' '),
    /native wallet adapter/
  );
  assert.deepEqual(
    inspectSource(
      'src/lib/clipboard.ts',
      "import { writeText } from '@tauri-apps/plugin-clipboard-manager';"
    ),
    []
  );
});

test('Svelte markup expressions cannot bypass the network boundary', () => {
  assert.match(
    inspectSource(route, '<button onclick={() => globalThis["fetch"]("/api")}>Go</button>').join(
      ' '
    ),
    /network requests/
  );
  assert.deepEqual(inspectSource(route, '<p>fetch() is a code example</p>'), []);
  assert.match(
    inspectSource(route, '{#if globalThis.fetch("/api")}Ready{/if}').join(' '),
    /network requests/
  );
  assert.match(
    inspectSource(route, '{@const result = fetch("/api")}<p>{result}</p>').join(' '),
    /network requests/
  );
});
