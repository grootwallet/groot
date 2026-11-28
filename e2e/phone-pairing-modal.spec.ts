import { expect, test } from '@playwright/test';

test('new desktop phone enrollment is unavailable while other signer imports remain', async ({
  page
}, testInfo) => {
  await page.goto('/multisig/new');
  const configure = page.getByRole('button', { name: 'Continue', exact: true });
  const name = page.getByLabel('Wallet name');
  await configure.or(name).first().waitFor();
  if (await configure.isVisible()) await configure.click();
  await name.fill('Synthetic desktop setup');
  await page.getByRole('button', { name: 'Continue to signers' }).click();
  await page.getByRole('button', { name: 'Add a signer' }).click();
  const picker = page.getByRole('dialog', { name: 'Add a signer' });
  await expect(picker.getByRole('button', { name: 'Add a Groot phone' })).toHaveCount(0);
  await expect(picker.getByRole('button', { name: /Connect hardware device/ })).toBeVisible();
  await expect(picker.getByRole('button', { name: /Enter public key/ })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({
    path: testInfo.outputPath('desktop-pairing-deferred.png'),
    fullPage: true
  });
});

test('a saved phone setup remains visible and cannot create an incomplete wallet', async ({
  page
}, testInfo) => {
  await page.route('**/src/lib/wallet/index.ts', async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      body:
        (await response.text()) +
        `
let legacyPhoneDraft;
walletService.multisigSetupDraft = async () => {
  if (!legacyPhoneDraft) {
    const wallet = await walletService.multisigWallet();
    legacyPhoneDraft = { version: 1, stage: 'backup', templateKind: 'standard',
      standardRecipe: 'two_of_three', customCosignerCount: 3, name: 'Saved phone setup', threshold: 2,
      cosigners: wallet.cosigners.map((signer, index) => ({ ...signer, deviceType: index === 0 ? 'groot-mobile' : signer.deviceType })),
      descriptorSaved: true, coldcardRegistered: true, policyVerificationDeferred: true,
      policyVerifications: [], updatedAt: 1 };
  }
  return structuredClone(legacyPhoneDraft);
};
walletService.saveMultisigSetupDraft = async (draft) => { legacyPhoneDraft = structuredClone(draft); return structuredClone(draft); };
walletService.createMultisig = async () => { document.body.dataset.unexpectedPhoneCreation = '1'; throw new Error('Unexpected incomplete wallet creation'); };
`
    });
  });
  await page.goto('/multisig/new');
  await expect(
    page.getByText(
      'Your saved phone setup is kept. New phone pairing is paused in this desktop release.',
      { exact: true }
    )
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Create wallet', exact: true })).toBeDisabled();
  await expect(page.locator('body')).not.toHaveAttribute('data-unexpected-phone-creation');
  const saved = await page.evaluate(async () => {
    const path = '/src/lib/wallet/index.ts';
    const { walletService } = await import(path);
    return await walletService.multisigSetupDraft();
  });
  await expect(page.getByLabel('App PIN', { exact: true })).toBeDisabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('saved-phone-draft.png'), fullPage: true });
  expect(saved?.name).toBe('Saved phone setup');
  expect(saved?.cosigners.some((signer) => signer.deviceType === 'groot-mobile')).toBe(true);
});

test('fresh phone pairing route shows deferral without creating or discarding keys', async ({
  page
}, testInfo) => {
  await page.goto('/mobile/pair');
  await expect(
    page.getByRole('heading', { name: 'Finish existing pairing', exact: true })
  ).toBeVisible();
  await expect(
    page.getByText(
      'New phone pairing is paused in this desktop release. Existing phone-signer wallets remain available.',
      { exact: true }
    )
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Allow camera', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Create phone key', exact: true })).toHaveCount(0);
  await expect(
    page.getByRole('button', { name: 'Cancel pending pairing', exact: true })
  ).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('phone-route-deferred.png'), fullPage: true });
});
