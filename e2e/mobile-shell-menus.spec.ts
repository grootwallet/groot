import { expect, test, type Page } from '@playwright/test';

async function expectContainedWalletMenu(page: Page) {
  const menu = page.getByRole('menu', { name: 'Wallets' });
  await expect(menu).toBeVisible();
  const viewport = page.viewportSize();
  const bounds = await menu.boundingBox();
  const add = menu.getByRole('menuitem', { name: /Add wallet/ });
  await add.scrollIntoViewIfNeeded();
  const addBounds = await add.boundingBox();
  expect(viewport && bounds && addBounds).toBeTruthy();
  expect(bounds!.y).toBeGreaterThanOrEqual(0);
  expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(viewport!.height);
  expect(addBounds!.y + addBounds!.height).toBeLessThanOrEqual(viewport!.height);
  await expect(menu).toHaveCSS('overflow-y', 'auto');
  await expect(menu.getByRole('menuitemradio')).toHaveCount(2);
  const selected = menu.getByRole('menuitemradio', { checked: true });
  await expect(selected).toHaveCount(1);
  const selectedBounds = await selected.boundingBox();
  expect(selectedBounds).toBeTruthy();
  expect(selectedBounds!.x).toBeGreaterThanOrEqual(bounds!.x);
  expect(selectedBounds!.x + selectedBounds!.width).toBeLessThanOrEqual(bounds!.x + bounds!.width);
  expect(await selected.evaluate((element) => getComputedStyle(element).backgroundColor)).not.toBe(
    'rgba(0, 0, 0, 0)'
  );
  return menu;
}

test('short native-mobile shell keeps wallet choices and navigation targets contained', async ({
  page
}, info) => {
  test.skip(info.project.name !== 'mobile', 'mobile-only shell containment');
  for (const height of [750, 844]) {
    await page.setViewportSize({ width: 390, height });
    await page.goto('/?fixture-native-mobile=1');
    await expect(page.getByRole('heading', { name: 'Overview', exact: true })).toBeVisible();

    const navigation = page.locator('.mobile-nav');
    const selectedNavigation = navigation.getByRole('link', { name: 'Overview', exact: true });
    const navigationBounds = await navigation.boundingBox();
    const selectedNavigationBounds = await selectedNavigation.boundingBox();
    expect(navigationBounds && selectedNavigationBounds).toBeTruthy();
    expect(navigationBounds!.x).toBeGreaterThanOrEqual(0);
    expect(navigationBounds!.y + navigationBounds!.height).toBeLessThanOrEqual(height);
    expect(selectedNavigationBounds!.width).toBeGreaterThanOrEqual(44);
    expect(selectedNavigationBounds!.height).toBeGreaterThanOrEqual(44);
    expect(selectedNavigationBounds!.y).toBeGreaterThanOrEqual(navigationBounds!.y);
    expect(selectedNavigationBounds!.y + selectedNavigationBounds!.height).toBeLessThanOrEqual(
      navigationBounds!.y + navigationBounds!.height
    );
    expect(
      await selectedNavigation.evaluate(
        (element) => getComputedStyle(element, '::before').backgroundColor
      )
    ).not.toBe('rgba(0, 0, 0, 0)');

    await page.getByRole('button', { name: 'Switch wallet' }).click();
    const dialog = await expectContainedWalletMenu(page);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true
    );
    await dialog.screenshot({
      animations: 'disabled',
      path: info.outputPath(`wallet-selector-${height}.png`)
    });
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name: 'Switch wallet' })).toBeFocused();
    await expect(dialog).toBeHidden();
  }
});

test('Coins uses a concise empty selection with wallet actions on Overview', async ({
  page
}, info) => {
  test.skip(info.project.name !== 'mobile', 'mobile-only quick actions');
  await page.setViewportSize({ width: 390, height: 750 });

  await page.goto('/coins?fixture-native-mobile=1&fixture-empty-wallet=1');
  await expect(page.getByRole('heading', { name: 'No coins yet' })).toBeVisible();
  await expect(page.locator('.coin-selection-empty')).toHaveText('No coins selected');
  await expect(page.locator('.coin-selection-count')).toHaveCount(0);
  await expect(
    page.getByText('Automatic selection remains the default', { exact: true })
  ).toHaveCount(0);
  await expect(page.locator('.mobile-actions')).toHaveCount(0);

  await page.goto('/coins?fixture-native-mobile=1');
  await expect(page.locator('.coin-list .coin-row').first()).toBeVisible();
  await expect(page.locator('.mobile-actions')).toHaveCount(0);
  await expect(page.locator('.mobile-nav').getByRole('link', { name: 'Overview' })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
