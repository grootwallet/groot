import { expect, test } from '@playwright/test';

const address = 'bcrt1qreceiver0000000000000000000000000000000';

test('multisig prototype preview preserves the selected software draft without draft access', async ({
  page
}) => {
  await page.goto('/multisig');
  await expect(page.getByRole('link', { name: 'Send', exact: true })).toBeVisible();
  await page.evaluate(async () => {
    const { walletService, isPrototypeWallet } = await import('/src/lib/wallet/index.ts');
    if (!isPrototypeWallet)
      throw new Error('This compatibility control requires the browser prototype');
    const registry = await walletService.profiles();
    const walletId = registry.selectedWalletId!;
    if (registry.wallets.find((profile) => profile.id === walletId)?.kind !== 'single_key')
      throw new Error('The compatibility control must keep the software wallet selected');
    const originalRead = walletService.paymentDraft.bind(walletService);
    const originalSave = walletService.savePaymentDraft.bind(walletService);
    const originalClear = walletService.clearPaymentDraft.bind(walletService);
    await originalSave({
      walletId,
      kind: 'single_key',
      address: 'synthetic-protected-software-recipient',
      labels: ['Synthetic protected software draft'],
      amount: '7000',
      stage: 2,
      selectedCoins: [],
      automaticStrategy: 'balanced',
      speed: 'custom',
      customFee: '7'
    });
    const before = JSON.stringify(await originalRead(walletId));
    const calls = { read: 0, save: 0, clear: 0 };
    walletService.paymentDraft = (...args) => {
      ++calls.read;
      return originalRead(...args);
    };
    walletService.savePaymentDraft = (...args) => {
      ++calls.save;
      return originalSave(...args);
    };
    walletService.clearPaymentDraft = (...args) => {
      ++calls.clear;
      return originalClear(...args);
    };
    Object.assign(window, {
      prototypeDraftObservation: async () => ({
        before,
        after: JSON.stringify(await originalRead(walletId)),
        selectedWalletId: (await walletService.profiles()).selectedWalletId,
        expectedWalletId: walletId,
        calls: { ...calls }
      })
    });
  });
  await page.getByRole('link', { name: 'Send', exact: true }).click();
  await page.getByLabel('Bitcoin address').fill(address);
  await page.getByLabel('Payment label').fill('Synthetic ephemeral multisig preview');
  await page.getByRole('button', { name: 'Continue to amount', exact: true }).click();
  await expect(page.getByLabel('Amount', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Discard draft', exact: true })).toHaveCount(0);
  await page.getByLabel('Amount', { exact: true }).fill('5000');
  const inspect = () => page.evaluate(() => (window as any).prototypeDraftObservation());
  const live = await inspect();
  expect(live.after).toBe(live.before);
  expect(live.selectedWalletId).toBe(live.expectedWalletId);
  expect(live.calls).toEqual({ read: 0, save: 0, clear: 0 });
  if (test.info().project.name === 'mobile') {
    await page.locator('.mobile-nav').getByRole('link', { name: 'Settings', exact: true }).click();
  } else {
    await page
      .getByRole('complementary')
      .getByRole('link', { name: 'Settings', exact: true })
      .click();
  }
  await expect(page).toHaveURL(/\/settings$/);
  const afterTeardown = await inspect();
  expect(afterTeardown.after).toBe(afterTeardown.before);
  expect(afterTeardown.calls).toEqual({ read: 0, save: 0, clear: 0 });
});

for (const multisig of [false, true]) {
  test(`${multisig ? 'multisig' : 'software'} saved payment opens without new fee or coin reads`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig/send?fixture-selected-multisig=1' : '/send');
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic saved payment');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await page.getByLabel('Amount', { exact: true }).fill('8000');
    await page.getByRole('button', { name: 'Review payment' }).click();
    await expect(page.getByText('Network fee', { exact: true })).toBeVisible();
    await page.getByRole('link', { name: 'Overview', exact: true }).click();
    const resume = page.getByRole('link', { name: /Resume payment, Synthetic saved payment/ });
    await expect(resume).toBeVisible();

    await page.evaluate(async (isMultisig) => {
      const path = '/src/lib/wallet/index.ts';
      const { walletService } = await import(path);
      const calls = { fees: 0, coins: 0 };
      Object.assign(window, { sendResumeCalls: calls });
      walletService.estimateFees = () => {
        calls.fees += 1;
        return new Promise(() => undefined);
      };
      const method = isMultisig ? 'multisigSnapshot' : 'snapshot';
      const original = walletService[method].bind(walletService);
      walletService[method] = () => {
        calls.coins += 1;
        return original();
      };
    }, multisig);

    await resume.click();
    await expect(page.getByText('Network fee', { exact: true })).toBeVisible();
    await expect(page.getByLabel('Bitcoin address')).toHaveCount(0);
    expect(
      await page.evaluate(
        () =>
          (window as Window & { sendResumeCalls?: { fees: number; coins: number } }).sendResumeCalls
      )
    ).toEqual({ fees: 0, coins: 0 });

    if (!multisig) {
      await page.evaluate(async () => {
        const path = '/src/lib/wallet/index.ts';
        const { walletService } = await import(path);
        walletService.estimateFees = async () => ({ economy: 1, standard: 2, priority: 5 });
      });
      await page.getByRole('button', { name: 'Continue to sign' }).click();
      await page.getByLabel('Wallet passphrase', { exact: true }).fill('prototype-passphrase');
      await page.getByRole('button', { name: /Sign & broadcast/ }).click();
      await expect(page.getByRole('heading', { name: 'Payment sent' })).toBeVisible();
      await page.getByRole('button', { name: 'Make another payment' }).click();
      await expect(page).toHaveURL(/\/send$/);
      await page.getByLabel('Bitcoin address').fill(address);
      await page.getByLabel('Payment label').fill('Synthetic second payment');
      await page.getByRole('button', { name: 'Continue to amount' }).click();
      await page.getByLabel('Amount', { exact: true }).fill('9000');
      await expect(page.getByRole('button', { name: /^Standard/ })).toContainText('2 sat/vB');
      await expect(page.getByRole('button', { name: 'Review payment' })).toBeEnabled();
    }
  });

  for (const rate of [7, 0]) {
    test(`${multisig ? 'multisig' : 'software'} compose opens during fee lookup and keeps entered rate ${rate}`, async ({
      page
    }) => {
      await page.goto(multisig ? '/multisig?fixture-selected-multisig=1' : '/');
      const send = page.getByRole('link', { name: 'Send', exact: true });
      await expect(send).toBeVisible();
      await page.evaluate(async () => {
        const path = '/src/lib/wallet/index.ts';
        const { walletService } = await import(path);
        walletService.estimateFees = () =>
          new Promise((resolve) => {
            Object.assign(window, {
              finishSendFees: () =>
                resolve({ economy: 1, standard: 2, priority: 5, source: 'Regtest policy' })
            });
          });
      });

      await send.click();
      await page.getByLabel('Bitcoin address').fill(address);
      await page.getByLabel('Payment label').fill('Synthetic new payment');
      await page.getByRole('button', { name: 'Continue to amount' }).click();
      await page.getByLabel('Amount', { exact: true }).fill('8000');
      const standard = page.getByRole('button', { name: /^Standard/ });
      await expect(standard).toContainText('Loading…');
      await expect(standard).toBeDisabled();
      const customRate = page.getByRole('textbox', { name: 'Custom fee rate' });
      await customRate.fill(String(rate));

      await page.evaluate(() =>
        (window as Window & { finishSendFees: () => void }).finishSendFees()
      );
      await expect(standard).toBeEnabled();
      await expect(customRate).toHaveValue(String(rate));
      const review = page.getByRole('button', { name: 'Review payment' });
      if (rate > 0) {
        await expect(page.locator('.fee-source .formatted-amount strong')).toHaveText(
          multisig ? '1,540' : '987'
        );
        await expect(review).toBeEnabled();
      } else {
        await expect(review).toBeDisabled();
      }
    });
  }

  test(`${multisig ? 'multisig' : 'software'} draft save shows loading, preserves failed intent, and retries`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig/send?fixture-selected-multisig=1' : '/send');
    await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      const save = walletService.savePaymentDraft.bind(walletService);
      let first = true;
      walletService.savePaymentDraft = (draft) => {
        if (!first) return save(draft);
        first = false;
        return new Promise((_, reject) => {
          Object.assign(window, {
            failDraftSave: () => reject(new Error('Synthetic draft write failure'))
          });
        });
      };
    });
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic retry intent');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByRole('button', { name: 'Saving payment draft…' })).toBeDisabled();
    await expect(page.getByLabel('Bitcoin address')).toBeDisabled();
    await expect(page.getByLabel('Payment label')).toBeDisabled();
    await expect(page.getByLabel('Amount', { exact: true })).toHaveCount(0);
    await page.evaluate(() => (window as any).failDraftSave());
    await expect(page.getByRole('alert')).toContainText('Synthetic draft write failure');
    await expect(page.getByText('Could not save payment draft', { exact: true })).toHaveCount(2);
    await expect(page.getByLabel('Bitcoin address')).toHaveValue(address);
    await expect(page.getByRole('button', { name: 'Continue to amount' })).toBeEnabled();
    await page.getByRole('alert').scrollIntoViewIfNeeded();
    for (const theme of ['light', 'dark']) {
      await page.evaluate((value) => (document.documentElement.dataset.theme = value), theme);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)
      ).toBe(true);
      await page.screenshot({
        path: test.info().outputPath(`draft-save-error-${theme}.png`),
        animations: 'disabled'
      });
    }
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByLabel('Amount', { exact: true })).toBeVisible();
    await page.getByLabel('Amount', { exact: true }).fill('8000');
    await page.getByRole('button', { name: 'Review payment' }).click();
    await expect(page.getByText('Network fee', { exact: true })).toBeVisible();
    await expect(page.getByRole('main')).toContainText('Synthetic retry intent');
  });

  test(`${multisig ? 'multisig' : 'software'} draft discard supports keep, inline failure, and retry`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig/send?fixture-selected-multisig=1' : '/send');
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic discard retry');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByLabel('Amount', { exact: true })).toBeVisible();
    await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      const clear = walletService.clearPaymentDraft.bind(walletService);
      let first = true;
      Object.assign(window, { draftClearCalls: 0 });
      walletService.clearPaymentDraft = async (walletId) => {
        (window as any).draftClearCalls++;
        if (first) {
          first = false;
          throw new Error('Synthetic draft discard failure');
        }
        await clear(walletId);
      };
    });
    const discard = page
      .getByRole('main')
      .getByRole('button', { name: 'Discard draft', exact: true });
    await discard.click();
    const dialog = page.getByRole('dialog', { name: 'Discard this payment draft?' });
    await dialog.getByRole('button', { name: 'Keep draft' }).click();
    await expect(dialog).not.toBeVisible();
    expect(await page.evaluate(() => (window as any).draftClearCalls)).toBe(0);
    await discard.click();
    await dialog.getByRole('button', { name: 'Discard draft' }).click();
    await expect(dialog.getByRole('alert')).toContainText('Synthetic draft discard failure');
    await expect(page.getByText('Could not discard payment draft', { exact: true })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Discard draft' })).toBeEnabled();
    await dialog.getByRole('button', { name: 'Discard draft' }).click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.locator('.active-draft-callout')).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).draftClearCalls)).toBe(2);
  });

  test(`${multisig ? 'multisig' : 'software'} leaving a pending discard never resaves it or redirects a later route`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig?fixture-selected-multisig=1' : '/');
    await page.getByRole('link', { name: 'Send', exact: true }).click();
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic pending discard');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByLabel('Amount', { exact: true })).toBeVisible();
    await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      const clear = walletService.clearPaymentDraft.bind(walletService);
      const save = walletService.savePaymentDraft.bind(walletService);
      Object.assign(window, { teardownDraftSaves: 0 });
      walletService.savePaymentDraft = (draft) => {
        (window as any).teardownDraftSaves++;
        return save(draft);
      };
      walletService.clearPaymentDraft = async (walletId) => {
        await clear(walletId);
        await new Promise<void>((resolve) =>
          Object.assign(window, { finishDraftDiscard: resolve })
        );
      };
    });
    await page.getByRole('button', { name: 'Discard draft', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Discard this payment draft?' });
    await dialog.getByRole('button', { name: 'Discard draft' }).click();
    await expect(dialog.getByRole('button', { name: 'Discarding draft…' })).toBeDisabled();
    await expect
      .poll(() => page.evaluate(() => typeof (window as any).finishDraftDiscard))
      .toBe('function');
    await page.goBack();
    await expect(dialog).not.toBeVisible();
    await page.getByRole('link', { name: 'Settings', exact: true }).click();
    await page.evaluate(() => (window as any).finishDraftDiscard());
    await expect(page).toHaveURL(/\/settings$/);
    await expect(page.getByText('Payment draft discarded', { exact: true })).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).teardownDraftSaves)).toBe(0);
    expect(
      await page.evaluate(async () => {
        const { walletService } = await import('/src/lib/wallet/index.ts');
        return walletService.paymentDraft((await walletService.session()).profile.id);
      })
    ).toBeNull();
  });

  test(`${multisig ? 'multisig' : 'software'} late draft failure stays with its abandoned wallet`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig/send?fixture-selected-multisig=1' : '/send');
    await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      walletService.savePaymentDraft = () =>
        new Promise((_, reject) => {
          Object.assign(window, {
            failAbandonedDraft: () => reject(new Error('Synthetic abandoned draft failure'))
          });
        });
    });
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic abandoned intent');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByRole('button', { name: 'Saving payment draft…' })).toBeDisabled();
    const otherWallet = multisig ? 'Everyday wallet' : 'Family wallet';
    if ((page.viewportSize()?.width ?? 1180) <= 760) {
      await page.getByRole('link', { name: 'Settings', exact: true }).click();
      await page
        .locator('.mobile-wallet-manager')
        .getByRole('button', { name: otherWallet, exact: true })
        .click();
    } else {
      await page
        .getByRole('complementary')
        .getByRole('button', { name: new RegExp(otherWallet) })
        .click();
    }
    await expect
      .poll(() =>
        page.evaluate(async () => {
          const { walletService } = await import('/src/lib/wallet/index.ts');
          return (await walletService.session()).profile.name;
        })
      )
      .toBe(otherWallet);
    await expect(page).toHaveURL(/\/unlock$/);
    await expect(page.getByRole('heading', { name: otherWallet, exact: true })).toBeVisible();
    const destination = page.url();
    await page.evaluate(() => (window as any).failAbandonedDraft());
    await expect(page).toHaveURL(destination);
    await expect(page.getByText('Synthetic abandoned draft failure', { exact: true })).toHaveCount(
      0
    );
    await expect(page.getByText('Could not save payment draft', { exact: true })).toHaveCount(0);
  });

  test(`${multisig ? 'multisig' : 'software'} Overview discards its explicit draft target with failure and retry`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig/send?fixture-selected-multisig=1' : '/send');
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic overview discard');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByLabel('Amount', { exact: true })).toBeVisible();
    await page.getByRole('link', { name: 'Overview', exact: true }).click();
    const draft = page.locator('.active-draft-callout');
    await expect(draft).toContainText('Synthetic overview discard');
    await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      const clear = walletService.clearPaymentDraft.bind(walletService);
      const expected = (await walletService.session()).profile.id;
      Object.assign(window, { overviewDiscardTargets: [], expectedDraftTarget: expected });
      let first = true;
      walletService.clearPaymentDraft = async (walletId) => {
        (window as any).overviewDiscardTargets.push(walletId);
        if (first) {
          first = false;
          throw new Error('Synthetic overview discard failure');
        }
        await clear(walletId);
      };
    });
    await draft.getByRole('button', { name: 'Discard draft' }).click();
    const dialog = page.getByRole('dialog', { name: 'Discard this payment draft?' });
    await dialog.getByRole('button', { name: 'Discard draft' }).click();
    await expect(dialog.getByRole('alert')).toContainText('Synthetic overview discard failure');
    await expect(page.getByText('Could not discard payment draft', { exact: true })).toBeVisible();
    await dialog.getByRole('button', { name: 'Discard draft' }).click();
    await expect(draft).toHaveCount(0);
    const targets = await page.evaluate(() => ({
      actual: (window as any).overviewDiscardTargets,
      expected: (window as any).expectedDraftTarget
    }));
    expect(targets.actual).toEqual([targets.expected, targets.expected]);
  });

  test(`${multisig ? 'multisig' : 'software'} an old queued clear cannot delete the newly selected wallet draft`, async ({
    page
  }) => {
    await page.goto(multisig ? '/multisig?fixture-selected-multisig=1' : '/');
    await page.getByRole('link', { name: 'Send', exact: true }).click();
    await page.getByLabel('Bitcoin address').fill(address);
    await page.getByLabel('Payment label').fill('Synthetic old wallet draft');
    await page.getByRole('button', { name: 'Continue to amount' }).click();
    await expect(page.getByLabel('Amount', { exact: true })).toBeVisible();
    await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      const clear = walletService.clearPaymentDraft.bind(walletService);
      walletService.clearPaymentDraft = (walletId) =>
        new Promise((resolve, reject) => {
          Object.assign(window, {
            oldDraftTarget: walletId,
            finishQueuedDraftClear: async () => {
              try {
                await clear(walletId);
                resolve();
                return 'accepted';
              } catch (cause) {
                reject(cause);
                return (cause as { code: string }).code;
              }
            }
          });
        });
    });
    await page.getByRole('button', { name: 'Discard draft', exact: true }).click();
    await page
      .getByRole('dialog', { name: 'Discard this payment draft?' })
      .getByRole('button', { name: 'Discard draft' })
      .click();
    await expect
      .poll(() => page.evaluate(() => typeof (window as any).finishQueuedDraftClear))
      .toBe('function');
    await page.goBack();
    const otherWallet = multisig ? 'Everyday wallet' : 'Family wallet';
    if ((page.viewportSize()?.width ?? 1180) <= 760) {
      await page.getByRole('link', { name: 'Settings', exact: true }).click();
      await page
        .locator('.mobile-wallet-manager')
        .getByRole('button', { name: otherWallet, exact: true })
        .click();
    } else {
      await page
        .getByRole('complementary')
        .getByRole('button', { name: new RegExp(otherWallet) })
        .click();
    }
    await expect(page).toHaveURL(/\/unlock$/);
    await page
      .getByLabel(multisig ? 'Wallet passphrase' : 'App PIN', { exact: true })
      .fill('prototype-passphrase');
    await page.getByRole('button', { name: 'Unlock wallet', exact: true }).click();
    await expect(page).not.toHaveURL(/\/unlock$/);
    const observed = await page.evaluate(async () => {
      const { walletService } = await import('/src/lib/wallet/index.ts');
      const profile = (await walletService.session()).profile;
      const common = {
        walletId: profile.id,
        address: 'synthetic-recipient',
        labels: ['Synthetic protected other-wallet draft'],
        amount: '',
        stage: 2 as const,
        selectedCoins: [],
        automaticStrategy: 'balanced' as const
      };
      await walletService.savePaymentDraft(
        profile.kind === 'multisig'
          ? { ...common, kind: 'multisig', selectedRate: 7 }
          : { ...common, kind: 'single_key', speed: 'custom', customFee: '7' }
      );
      const result = await (window as any).finishQueuedDraftClear();
      return {
        target: (window as any).oldDraftTarget,
        selected: profile.id,
        result,
        draft: await walletService.paymentDraft(profile.id)
      };
    });
    expect(observed.target).not.toBe(observed.selected);
    expect(observed.result).toBe('wallet_selection_changed');
    expect(observed.draft?.labels).toEqual(['Synthetic protected other-wallet draft']);
    await expect(page.getByText('Payment draft discarded', { exact: true })).toHaveCount(0);
  });
}
