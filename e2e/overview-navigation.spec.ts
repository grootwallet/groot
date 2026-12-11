import { expect, test } from '@playwright/test';

test('Overview paints committed data without waiting for pairing or checking the node', async ({
  page
}) => {
  await page.goto('/activity');
  await expect(page.getByRole('heading', { name: 'Activity', exact: true })).toBeVisible();

  const reads = () =>
    page.evaluate(() => (window as Window & { overviewReads?: object }).overviewReads);

  await page.evaluate(async () => {
    const path = '/src/lib/wallet/index.ts';
    const { walletService } = await import(path);
    const calls = { pairings: 0, nodeSetup: 0, nodeTests: 0, syncs: 0 };
    Object.assign(window, { overviewReads: calls });
    walletService.pendingMobilePairings = () => {
      calls.pairings += 1;
      return new Promise((resolve) => {
        Object.assign(window, { finishOverviewPairings: () => resolve([]) });
      });
    };
    const networkSetupSources = walletService.networkSetupSources.bind(walletService);
    walletService.networkSetupSources = () => {
      calls.nodeSetup += 1;
      return networkSetupSources();
    };
    const testNodeConnection = walletService.testNodeConnection.bind(walletService);
    walletService.testNodeConnection = () => {
      calls.nodeTests += 1;
      return testNodeConnection();
    };
    const sync = walletService.sync.bind(walletService);
    walletService.sync = (...args: Parameters<typeof sync>) => {
      calls.syncs += 1;
      return sync(...args);
    };
  });

  await page.getByRole('link', { name: 'Overview', exact: true }).click();
  await expect.poll(reads).toEqual({ pairings: 1, nodeSetup: 0, nodeTests: 0, syncs: 0 });
  await expect(page.getByText('Total balance', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Checking node…' })).toHaveCount(0);

  await page.evaluate(() => {
    (window as Window & { finishOverviewPairings: () => void }).finishOverviewPairings();
  });
});

for (const reveal of [false, true]) {
  for (const succeeds of [true, false]) {
    test(`pending Overview backup ${reveal ? 'reveal' : 'verification'} ${succeeds ? 'completion' : 'failure'} cannot reopen or clear a later attempt`, async ({
      page
    }) => {
      await page.goto('/?fixture-unverified-backup=1');
      await page.evaluate(async (reveal) => {
        const path = '/src/lib/wallet/index.ts';
        const { walletService } = await import(path);
        const state = { calls: 0, finish: async (_ok: boolean, _verified = false) => {} };
        Object.assign(window, { overviewBackup: state });
        const request = () => {
          ++state.calls;
          let resolve!: (value: boolean) => void;
          let reject!: (error: Error) => void;
          const pending = new Promise<boolean>((yes, no) => {
            resolve = yes;
            reject = no;
          });
          state.finish = async (ok, verified = false) => {
            if (ok) resolve(verified);
            else reject(new Error('obsolete Overview backup failure'));
            await pending.catch(() => {});
          };
          return pending;
        };
        walletService.revealAndVerifyBackup = request;
        walletService.verifyBackup = request;
      }, reveal);
      const open = page
        .getByRole('region', { name: 'Recovery backup status' })
        .getByRole('button', { name: 'Verify now', exact: true });
      const dialog = page.getByRole('dialog', { name: 'Verify recovery backup' });
      await open.click();
      await dialog
        .getByLabel('Wallet passphrase', { exact: true })
        .fill('synthetic-first-credential');
      await dialog
        .getByRole('button', {
          name: reveal ? 'View recovery words first' : 'Continue',
          exact: true
        })
        .click();
      await expect.poll(() => page.evaluate(() => (window as any).overviewBackup.calls)).toBe(1);
      await expect(dialog.getByLabel('Wallet passphrase', { exact: true })).toHaveValue('');
      await dialog.getByRole('button', { name: 'Close', exact: true }).click();
      await expect(dialog).toBeHidden();
      await open.click();
      await expect(dialog).toBeHidden();
      expect(await page.evaluate(() => (window as any).overviewBackup.calls)).toBe(1);
      await page.evaluate((ok) => (window as any).overviewBackup.finish(ok), succeeds);
      await open.click();
      await expect(dialog).toBeVisible();
      const credential = dialog.getByLabel('Wallet passphrase', { exact: true });
      await expect(credential).toHaveValue('');
      await credential.fill('synthetic-new-credential');
      await expect(credential).toHaveValue('synthetic-new-credential');
      await expect(page.getByText('obsolete Overview backup failure', { exact: true })).toHaveCount(
        0
      );
      await expect(page.getByText('Backup still unverified', { exact: true })).toHaveCount(0);
      await dialog.getByRole('button', { name: 'Continue', exact: true }).click();
      await expect.poll(() => page.evaluate(() => (window as any).overviewBackup.calls)).toBe(2);
      await page.evaluate(() => (window as any).overviewBackup.finish(true, true));
      await expect(dialog).toBeHidden();
      await expect(page.getByRole('region', { name: 'Recovery backup status' })).toHaveCount(0);
      await expect(page.getByText('Recovery backup verified', { exact: true })).toBeVisible();
    });
  }
}
