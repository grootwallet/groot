import { expect, test, type Locator, type Page } from '@playwright/test';

type FixtureOptions = {
  network?: 'testnet4' | 'mainnet' | 'signet' | 'regtest';
  platform?: 'macos' | 'windows' | 'linux' | 'ios' | 'android' | 'browser';
  mobile?: boolean;
};

async function installNodeFixture(page: Page, options: FixtureOptions = {}) {
  const fixture = {
    network: options.network ?? 'testnet4',
    platform: options.platform ?? 'macos',
    mobile: options.mobile ?? false
  };
  await page.route('**/src/lib/wallet/index.ts', async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      body:
        (await response.text()) +
        `
import { applyRuntimeNetwork as setNodeFixtureNetwork } from '/src/lib/config.ts';
const nodeFixture = ${JSON.stringify(fixture)};
setNodeFixtureNetwork(nodeFixture.network);
walletService.runtimePlatform = async () => ({ ...nodeFixture, networkSwitching: false, version: '0.5.4-rc01', commit: 'synthetic' });
let savedNodeFixture = { backend: { type: 'local_core', url: 'http://127.0.0.1:49332' }, auth: 'user_pass', username: 'synthetic-saved-user', torProxy: null };
walletService.nodeConfig = async () => structuredClone(savedNodeFixture);
walletService.saveNodeConfig = (config, password, credential) => new Promise((resolve, reject) => {
  document.body.dataset.nodeCookieRequest = JSON.stringify({ config, passwordEmpty: password === '', credentialMatches: credential === 'synthetic-local-pin' });
  window.finishLocalNodeSave = (ok) => {
    if (!ok) { reject(Object.assign(new Error('Groot cannot read the local Testnet4 authentication cookie. Start Bitcoin Core with its standard Testnet4 data directory, or choose username and password for a custom node.'), { code: 'network_unavailable' })); return; }
    savedNodeFixture = structuredClone(config);
    resolve({ connected: true, blocks: 123, backend: structuredClone(config), pruned: true, pruneHeight: 100,
      initialBlockDownload: false, sizeOnDisk: 1234, blockFilterIndex: 'disabled' });
  };
});
`
    });
  });
  await page.goto('/settings');
  await page.getByRole('button', { name: /Bitcoin Core connection/ }).click();
  return page.getByRole('dialog', { name: 'Connect Bitcoin Core' });
}

async function checkModalGeometry(page: Page, dialog: Locator) {
  await dialog.evaluate(async (element) => {
    await Promise.all(element.getAnimations().map((animation) => animation.finished));
  });
  const geometry = await dialog.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const heading = element.querySelector('.modal-header')!;
    const header = heading.getBoundingClientRect();
    const body = element.querySelector('.modal-body')!.getBoundingClientRect();
    return {
      top: box.top,
      right: box.right,
      bottom: box.bottom,
      headerBottom: header.bottom,
      headerContentBottom: Math.max(
        ...[...heading.children].map((child) => child.getBoundingClientRect().bottom)
      ),
      bodyTop: body.top,
      overflowing: element.scrollWidth > element.clientWidth
    };
  });
  const viewport = page.viewportSize()!;
  expect(geometry.top).toBeGreaterThanOrEqual(0);
  expect(geometry.right).toBeLessThanOrEqual(viewport.width);
  expect(geometry.bottom).toBeLessThanOrEqual(viewport.height);
  expect(geometry.bodyTop).toBeGreaterThanOrEqual(geometry.headerBottom - 1);
  expect(geometry.bodyTop).toBeGreaterThanOrEqual(geometry.headerContentBottom - 1);
  expect(geometry.overflowing).toBe(false);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
}

for (const theme of ['light', 'dark']) {
  test(`${theme} desktop Mac Testnet4 connects automatically without renderer RPC secrets`, async ({
    page
  }, info) => {
    await page.addInitScript((value) => localStorage.setItem('groot-theme', value), theme);
    const dialog = await installNodeFixture(page);
    // A saved custom local route remains unchanged until the user chooses This Mac.
    await expect(dialog.locator('.modal-header p')).toHaveText(
      'Used for activity sync, fee estimates, and broadcast. Credentials are encrypted for this wallet.'
    );
    await expect(dialog.getByRole('combobox', { name: 'Authentication', exact: true })).toHaveValue(
      'user_pass'
    );
    await expect(dialog.getByLabel('RPC URL')).toHaveValue('http://127.0.0.1:49332');
    await expect(dialog.getByLabel('RPC username', { exact: true })).toHaveValue(
      'synthetic-saved-user'
    );
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
    await expect(dialog.getByRole('combobox', { name: 'Authentication', exact: true })).toHaveValue(
      'cookie'
    );
    await expect(dialog.locator('.modal-header p')).toHaveText(
      'Used for activity sync, fee estimates, and broadcast.'
    );
    await expect(dialog.getByLabel('RPC URL')).toHaveValue('http://127.0.0.1:48332');
    await expect(dialog.getByLabel('RPC URL')).toHaveJSProperty('readOnly', true);
    await expect(dialog.getByLabel('RPC username', { exact: true })).toHaveCount(0);
    await expect(dialog.getByLabel('RPC password', { exact: true })).toHaveCount(0);
    await expect(
      dialog.getByText('Automatic cookie authentication', { exact: true })
    ).toBeVisible();
    await expect(
      dialog.getByText(
        'Uses Bitcoin Core’s local login. No RPC username or password is needed. For a custom port or data folder, choose Username and password.',
        { exact: true }
      )
    ).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Save & test', exact: true })).toBeDisabled();
    await checkModalGeometry(page, dialog);
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).scrollIntoViewIfNeeded();
    await expect(dialog.getByRole('button', { name: 'This Mac', exact: true })).toBeInViewport();
    await page.screenshot({ path: info.outputPath(`local-testnet4-${theme}.png`) });
    await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
    await dialog.getByRole('button', { name: 'Save & test', exact: true }).click();
    await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
    await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toBeDisabled();
    await expect(
      dialog.getByRole('combobox', { name: 'Authentication', exact: true })
    ).toBeDisabled();
    const request = await page.locator('body').getAttribute('data-node-cookie-request');
    expect(JSON.parse(request!)).toEqual({
      config: {
        backend: { type: 'local_core', url: 'http://127.0.0.1:48332' },
        auth: 'cookie',
        username: null,
        torProxy: null
      },
      passwordEmpty: true,
      credentialMatches: true
    });
    await page.evaluate(() => (window as any).finishLocalNodeSave(true));
    await expect(dialog).toBeHidden();
    await expect(page.getByText('Node saved and verified', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: /Bitcoin Core connection/ }).click();
    await expect(dialog.getByRole('combobox', { name: 'Authentication', exact: true })).toHaveValue(
      'cookie'
    );
    await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
  });
}

test('local auth changes clear hidden secrets and preserve custom manual connection support', async ({
  page
}) => {
  const dialog = await installNodeFixture(page);
  await dialog.getByLabel('RPC password', { exact: true }).fill('synthetic-manual-secret');
  await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
  await dialog
    .getByRole('combobox', { name: 'Authentication', exact: true })
    .selectOption('cookie');
  await expect(dialog.getByLabel('RPC username', { exact: true })).toHaveCount(0);
  await expect(dialog.getByLabel('RPC password', { exact: true })).toHaveCount(0);
  await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
  await dialog
    .getByRole('combobox', { name: 'Authentication', exact: true })
    .selectOption('user_pass');
  await expect(dialog.getByLabel('RPC username', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('RPC password', { exact: true })).toHaveValue('');
  await expect(dialog.getByLabel('RPC URL')).toHaveJSProperty('readOnly', false);
  await dialog.getByLabel('RPC URL').fill('http://127.0.0.1:49332');
  await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
  await expect(dialog.getByLabel('RPC URL')).toHaveValue('http://127.0.0.1:48332');
  await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
  await dialog.getByRole('button', { name: 'Custom remote', exact: true }).click();
  await expect(dialog.getByLabel('RPC URL')).toHaveValue('https://');
  await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
});

test('missing local cookie stays inline and retries with a fresh wallet credential', async ({
  page
}) => {
  const dialog = await installNodeFixture(page);
  await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
  await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
  await dialog.getByRole('button', { name: 'Save & test', exact: true }).click();
  await page.evaluate(() => (window as any).finishLocalNodeSave(false));
  await expect(dialog.getByRole('alert')).toContainText(
    'Start Bitcoin Core with its standard Testnet4 data directory, or choose username and password for a custom node.'
  );
  await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
  await expect(dialog.getByRole('button', { name: 'Save & test', exact: true })).toBeDisabled();
  await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
  await dialog.getByRole('button', { name: 'Save & test', exact: true }).click();
  await page.evaluate(() => (window as any).finishLocalNodeSave(true));
  await expect(dialog).toBeHidden();
});

test('dismissed cookie save cannot publish into the next node attempt', async ({ page }) => {
  const dialog = await installNodeFixture(page);
  await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
  await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
  await dialog.getByRole('button', { name: 'Save & test', exact: true }).click();
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(dialog).toBeHidden();
  await page.getByRole('button', { name: /Bitcoin Core connection/ }).click();
  await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-next-pin');
  await page.evaluate(() => (window as any).finishLocalNodeSave(true));
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue(
    'synthetic-next-pin'
  );
  await expect(page.getByText('Node saved and verified', { exact: true })).toHaveCount(0);
});

for (const theme of ['light', 'dark']) {
  test(`${theme} short desktop node dialog keeps the header separate and actions reachable`, async ({
    page
  }) => {
    await page.setViewportSize({ width: 1180, height: 520 });
    await page.addInitScript((value) => localStorage.setItem('groot-theme', value), theme);
    const dialog = await installNodeFixture(page);
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
    await checkModalGeometry(page, dialog);
    const body = dialog.locator('.modal-body');
    expect(await body.evaluate((element) => getComputedStyle(element).overflowY)).toBe('auto');
    await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
    await dialog.getByRole('button', { name: 'Save & test', exact: true }).scrollIntoViewIfNeeded();
    await expect(dialog.getByRole('button', { name: 'Save & test', exact: true })).toBeInViewport();
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).scrollIntoViewIfNeeded();
    await expect(dialog.getByRole('button', { name: 'This Mac', exact: true })).toBeInViewport();
    await checkModalGeometry(page, dialog);
  });

  test(`${theme} desktop zoom keeps local node choices and save action reachable`, async ({
    page
  }, info) => {
    test.skip(info.project.name === 'mobile', 'App zoom is a desktop-only setting.');
    await page.setViewportSize({ width: 1180, height: 780 });
    await page.addInitScript((value) => {
      localStorage.setItem('groot-theme', value);
      localStorage.setItem('groot-ui-zoom', '1.4');
    }, theme);
    const dialog = await installNodeFixture(page);
    await expect.poll(() => page.evaluate(() => document.documentElement.style.zoom)).toBe('1.4');
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
    await checkModalGeometry(page, dialog);
    await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
    await dialog.getByRole('button', { name: 'Save & test', exact: true }).scrollIntoViewIfNeeded();
    await expect(dialog.getByRole('button', { name: 'Save & test', exact: true })).toBeInViewport();
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).scrollIntoViewIfNeeded();
    await expect(dialog.getByRole('button', { name: 'This Mac', exact: true })).toBeInViewport();
    await checkModalGeometry(page, dialog);
    await page.screenshot({ path: info.outputPath(`local-testnet4-zoom-${theme}.png`) });
  });

  test(`${theme} shared fixed viewport scanner stays contained at desktop zoom and mobile size`, async ({
    page
  }, info) => {
    await page.addInitScript(
      ({ theme, desktop }) => {
        localStorage.setItem('groot-theme', theme);
        if (desktop) localStorage.setItem('groot-ui-zoom', '1.4');
      },
      { theme, desktop: info.project.name === 'desktop' }
    );
    await page.goto('/send');
    if (info.project.name === 'desktop')
      await expect.poll(() => page.evaluate(() => document.documentElement.style.zoom)).toBe('1.4');
    await page.getByRole('button', { name: 'Scan Bitcoin payment QR' }).click();
    const dialog = page.getByRole('dialog', { name: 'Scan payment request' });
    await expect(dialog).toHaveClass(/modal-fixed-viewport/);
    await checkModalGeometry(page, dialog);
    await expect(dialog.getByRole('button', { name: 'Close', exact: true })).toBeInViewport();
    await expect(
      dialog.getByRole('button', { name: 'Allow camera', exact: true })
    ).toBeInViewport();
    expect(
      await dialog
        .locator('.modal-body')
        .evaluate((element) => element.scrollHeight <= element.clientHeight)
    ).toBe(true);
    await page.screenshot({ path: info.outputPath(`fixed-viewport-${theme}.png`) });
  });
}

for (const platform of ['windows', 'ios'] as const) {
  test(`${platform} Testnet4 does not offer Mac cookie authentication`, async ({ page }) => {
    const mobile = platform === 'ios' || platform === 'android';
    const dialog = await installNodeFixture(page, { platform, mobile });
    if (mobile)
      await expect(dialog.getByRole('button', { name: 'This Mac', exact: true })).toHaveCount(0);
    else await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
    await expect(
      dialog.getByRole('option', { name: 'Automatic (this Mac)', exact: true })
    ).toHaveCount(0);
    await expect(dialog.getByLabel('RPC username', { exact: true })).toBeVisible();
    await expect(dialog.getByLabel('RPC password', { exact: true })).toBeVisible();
  });
}

for (const network of ['mainnet'] as const) {
  test(`${network} on a Mac retains manual authentication`, async ({ page }) => {
    const dialog = await installNodeFixture(page, { network });
    await dialog.getByRole('button', { name: 'This Mac', exact: true }).click();
    await expect(dialog.getByRole('combobox', { name: 'Authentication', exact: true })).toHaveValue(
      'user_pass'
    );
    await expect(
      dialog.getByRole('option', { name: 'Automatic (this Mac)', exact: true })
    ).toHaveCount(0);
    await expect(dialog.getByLabel('RPC username', { exact: true })).toBeVisible();
    await dialog.getByLabel('RPC username', { exact: true }).fill('synthetic-manual-user');
    await dialog.getByLabel('RPC password', { exact: true }).fill('synthetic-manual-secret');
    await dialog.getByLabel('Wallet passphrase', { exact: true }).fill('synthetic-local-pin');
    await dialog.getByRole('button', { name: 'Groot managed', exact: true }).click();
    await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
    await dialog.getByRole('button', { name: 'Custom remote', exact: true }).click();
    await expect(dialog.getByLabel('RPC username', { exact: true })).toHaveValue('');
    await expect(dialog.getByLabel('RPC password', { exact: true })).toHaveValue('');
    await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
  });
}

test('Regtest cookie authentication keeps custom local RPC ports editable', async ({ page }) => {
  const dialog = await installNodeFixture(page, { network: 'regtest' });
  await dialog
    .getByRole('combobox', { name: 'Authentication', exact: true })
    .selectOption('cookie');
  await expect(dialog.getByLabel('RPC URL')).toHaveValue('http://127.0.0.1:49332');
  await expect(dialog.getByLabel('RPC URL')).toHaveJSProperty('readOnly', false);
  await dialog.getByLabel('RPC URL').fill('http://127.0.0.1:18444');
  await dialog
    .getByRole('combobox', { name: 'Authentication', exact: true })
    .selectOption('user_pass');
  await dialog
    .getByRole('combobox', { name: 'Authentication', exact: true })
    .selectOption('cookie');
  await expect(dialog.getByLabel('RPC URL')).toHaveValue('http://127.0.0.1:18444');
  await expect(dialog.getByLabel('RPC URL')).toHaveJSProperty('readOnly', false);
});
