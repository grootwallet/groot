import { expect, test } from '@playwright/test';

test.describe('native mobile Overview', () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== 'mobile', 'Mobile-only presentation checks');
  });

  test('keeps locked wallet data and quick actions hidden', async ({ page }) => {
    await page.goto('/?fixture-native-mobile=1&fixture-locked-wallet-switch=1');
    await expect(page).toHaveURL(/\/unlock/);
    await expect(page.locator('.balance-card')).toHaveCount(0);
    await expect(page.locator('.mobile-actions')).toHaveCount(0);
  });

  test('shows an unverified zero balance and one sync setup action', async ({ page }) => {
    await page.goto(
      '/?fixture-native-mobile=1&fixture-initial-history-required=1&fixture-empty-wallet=1'
    );

    await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
    await expect(page.getByText('Set up wallet sync', { exact: true })).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'Set up sync' })).toBeVisible();
    const balance = page.locator('.balance-card');
    await expect(balance.getByLabel('Unverified balance')).toBeVisible();
    await expect(balance.getByLabel('Unverified balance')).toContainText(/^\s*0\s*sats/);
    await expect(balance.getByText('Never synced', { exact: true })).toBeVisible();
    await expect(page.getByText('Wallet history not verified', { exact: true })).toBeVisible();

    const actions = page.locator('.mobile-actions');
    await expect(actions.getByRole('link', { name: 'Receive', exact: true })).toBeVisible();
    await expect(actions.getByRole('button', { name: 'Send', exact: true })).toBeDisabled();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true
    );

    await page.screenshot({
      path: test.info().outputPath('overview-sync-setup.png'),
      animations: 'disabled'
    });
    await balance.getByRole('button', { name: 'Hide wallet amounts' }).click();
    await expect(balance.getByText('••••••', { exact: true })).toBeVisible();
    await expect(balance.getByText('0', { exact: true })).toHaveCount(0);
    await page.getByRole('link', { name: 'Configure sync' }).click();
    await expect(page).toHaveURL(/\/settings#network-services$/);
  });

  test('keeps a nonzero unverified snapshot out of the balance card', async ({ page }) => {
    await page.goto('/?fixture-native-mobile=1&fixture-initial-history-required=1');

    await expect(page.getByText('Set up wallet sync', { exact: true })).toBeVisible();
    const balance = page.locator('.balance-card');
    await expect(balance.getByLabel('Unverified balance')).toContainText(/^\s*0\s*sats/);
    await expect(balance.getByLabel('Unverified balance')).toContainText('Never synced');
    await expect(balance).not.toContainText('2,481,240');
    await expect(
      page.locator('.mobile-actions').getByRole('button', { name: 'Send' })
    ).toBeDisabled();
  });

  test('keeps Receive and disables Send for a verified empty wallet', async ({ page }) => {
    await page.goto('/?fixture-native-mobile=1&fixture-empty-wallet=1');

    const balance = page.locator('.balance-card');
    await expect(balance).toBeVisible();
    await expect(balance.getByText('Total balance', { exact: true })).toBeVisible();
    await expect(balance.getByRole('button', { name: 'Show balance in BTC' })).toHaveText(
      /^\s*0\s*sats\s*$/
    );
    await expect(balance.getByText('0 sats pending')).toBeVisible();
    await expect(balance).not.toContainText('125,000');
    await expect(page.getByText('No transactions yet', { exact: true })).toBeVisible();

    const actions = page.locator('.mobile-actions');
    await expect(actions.getByRole('link', { name: 'Receive', exact: true })).toBeVisible();
    await expect(actions.getByRole('button', { name: 'Send', exact: true })).toBeDisabled();
    await page.screenshot({
      path: test.info().outputPath('overview-known-zero.png'),
      animations: 'disabled'
    });
  });

  test('keeps shared-wallet actions reachable without offering a local receive request', async ({
    page
  }) => {
    await page.setViewportSize({ width: 390, height: 750 });
    await page.goto('/?fixture-native-mobile=1&fixture-selected-multisig=1');

    await expect(page.getByText('Receive on desktop', { exact: true })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Receive', exact: true })).toHaveCount(0);
    await expect(page.getByRole('link', { name: 'Send', exact: true })).toHaveCount(0);

    const trigger = page.getByRole('button', { name: 'More wallet actions' });
    await expect(trigger).toHaveAttribute('aria-haspopup', 'menu');
    await trigger.click();
    const dialog = page.getByRole('menu', { name: 'More wallet actions' });
    await expect(dialog).toBeVisible();
    const lastAction = dialog.getByRole('menuitem', { name: /Export & verify/ });
    expect((await dialog.boundingBox())!.height).toBeLessThan(page.viewportSize()!.height * 0.6);
    await lastAction.scrollIntoViewIfNeeded();
    await expect(lastAction).toBeVisible();
    const bounds = await lastAction.boundingBox();
    expect(bounds).toBeTruthy();
    expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(page.viewportSize()!.height);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true
    );
    await page.screenshot({
      path: test.info().outputPath('overview-funded-actions.png'),
      animations: 'disabled'
    });
  });
});
