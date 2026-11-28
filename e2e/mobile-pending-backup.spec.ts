import { expect, test } from '@playwright/test';

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => sessionStorage.setItem('fixture-pending-mobile-pairing', '1'));
  await page.goto('/mobile/pair?fixture-native-mobile=1&fixture-unverified-backup=1');
  await expect(page.getByText('Phone key saved', { exact: true })).toBeVisible();
});

test('saved phone backup uses a fresh PIN and preserves pending state on error, native cancellation and completion', async ({
  page
}) => {
  await page.evaluate(async () => {
    const path = '/src/lib/wallet/index.ts';
    const { walletService, WalletError } = await import(path);
    const before = await walletService.profiles();
    Object.assign(window, { backupProfilesBefore: before, pendingBackupCalls: 0 });
    const outcomes = [
      { cancelled: true, verified: false },
      { cancelled: false, verified: false },
      { cancelled: false, verified: true }
    ];
    walletService.revealPendingMobilePairingBackup = async (sessionId, credential) => {
      (window as any).pendingBackupCalls++;
      if (sessionId !== 'synthetic-pairing') throw new Error('Wrong pending session');
      if (credential !== 'synthetic-fresh-pin')
        throw new WalletError('invalid_credential', 'Incorrect app PIN.');
      return outcomes.shift()!;
    };
  });
  const backup = page.getByRole('region', { name: 'Saved phone backup' });
  const pin = backup.getByLabel('App PIN for saved phone backup', { exact: true });
  const show = backup.getByRole('button', { name: 'Show saved phone recovery words', exact: true });
  await page.getByLabel('Local app PIN', { exact: true }).fill('separate-resume-pin');
  await expect(pin).toHaveValue('');
  await expect(show).toBeDisabled();
  await pin.fill('synthetic-wrong-pin');
  await show.click();
  await expect(backup.getByRole('alert')).toContainText('Incorrect app PIN.');
  await expect(pin).toHaveValue('');
  for (const message of [
    'Backup closed. Your saved phone setup is unchanged.',
    'Recovery words were shown only in the native window. Your saved phone setup is unchanged.',
    'Recovery backup checked in the native window. Your saved phone setup is unchanged.'
  ]) {
    await pin.fill('synthetic-fresh-pin');
    await show.click();
    await expect(pin).toHaveValue('');
    await expect(backup.getByRole('status')).toHaveText(message);
    await expect(page.getByText('Phone key saved', { exact: true })).toBeVisible();
    expect(
      await page.evaluate(async () => {
        const path = '/src/lib/wallet/index.ts';
        const { walletService } = await import(path);
        return {
          profiles: await walletService.profiles(),
          pending: await walletService.pendingMobilePairings()
        };
      })
    ).toEqual({
      profiles: await page.evaluate(() => (window as any).backupProfilesBefore),
      pending: [{ sessionId: 'synthetic-pairing' }]
    });
  }
  expect(await page.evaluate(() => (window as any).pendingBackupCalls)).toBe(4);
});

for (const success of [true, false]) {
  test(`late pending backup ${success ? 'completion' : 'failure'} stays off a departed page`, async ({
    page
  }) => {
    await page.evaluate(async () => {
      const path = '/src/lib/wallet/index.ts';
      const { walletService } = await import(path);
      walletService.revealPendingMobilePairingBackup = () =>
        new Promise((resolve, reject) => {
          Object.assign(window, {
            finishPendingBackup: (ok: boolean) =>
              ok
                ? resolve({ cancelled: false, verified: false })
                : reject(new Error('obsolete pending-backup failure'))
          });
        });
    });
    const backup = page.getByRole('region', { name: 'Saved phone backup' });
    const pin = backup.getByLabel('App PIN for saved phone backup', { exact: true });
    await pin.fill('synthetic-fresh-pin');
    await backup
      .getByRole('button', { name: 'Show saved phone recovery words', exact: true })
      .click();
    await expect(pin).toHaveValue('');
    await expect(pin).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Cancel pending pairing' })).toBeDisabled();
    await expect
      .poll(() => page.evaluate(() => typeof (window as any).finishPendingBackup))
      .toBe('function');
    await page.getByRole('link', { name: 'Back to wallet', exact: true }).click();
    await expect(page).not.toHaveURL(/mobile\/pair/);
    await page.evaluate((ok) => (window as any).finishPendingBackup(ok), success);
    await expect(page.getByText('obsolete pending-backup failure', { exact: true })).toHaveCount(0);
    await expect(page.locator('.toast').filter({ hasText: 'Saved phone backup' })).toHaveCount(0);
  });
}

test('background clears the fresh backup PIN and keeps the staged pairing available', async ({
  page
}) => {
  const pin = page.getByLabel('App PIN for saved phone backup', { exact: true });
  await pin.fill('partially-entered-backup-pin');
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'hidden' });
    document.dispatchEvent(new Event('visibilitychange'));
    Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'visible' });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await expect(page).toHaveURL(/mobile\/pair/);
  await expect(page.getByText('Phone key saved', { exact: true })).toBeVisible();
  await expect(pin).toHaveValue('');
  await expect(
    page.getByRole('button', { name: 'Show saved phone recovery words', exact: true })
  ).toBeDisabled();
});
