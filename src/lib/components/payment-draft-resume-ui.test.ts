import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const singleSend = readFileSync(new URL('../../routes/send/+page.svelte', import.meta.url), 'utf8');
const multisigSend = readFileSync(
  new URL('../../routes/multisig/send/+page.svelte', import.meta.url),
  'utf8'
);
const overview = readFileSync(new URL('../../routes/+page.svelte', import.meta.url), 'utf8');

describe('unfinished payment resume UI', () => {
  it.each([
    ['single-key', singleSend],
    ['multisig', multisigSend]
  ])('saves, restores, and clears the %s payment draft at the proposal boundary', (_, source) => {
    expect(source).toContain('await walletService.paymentDraft(draftWalletId)');
    expect(source).toContain('labels: [...submissionLabels]');
    expect(source).toContain('selectedCoins: [...selectedCoins]');
    expect(source).toContain('const result = await saveCurrentDraft(2);');
    expect(source).toContain('const result = await sendOperations.saveDraft({');
    expect(source).toMatch(/if \(result\?\.status === 'ready'\) hasPaymentDraft = true/);
    expect(source).toContain('await walletService.clearPaymentDraft(draftWalletId)');
    expect(source).toContain('confirmDiscardPaymentDraft');
    expect(source).toContain("'Discard this payment draft?'");
    expect(source).not.toContain("title={translate($locale, 'Only the draft will be removed.')}");
    expect(source).not.toContain("<dt>{translate($locale, 'Saved fields')}</dt>");
    expect(source).toContain('suppressDraftSave = true');
    const teardown = source.slice(source.indexOf('onDestroy(() => {'));
    expect(
      teardown.indexOf('if (!suppressDraftSave && !savingDraft) void saveCurrentDraft();')
    ).toBeGreaterThan(0);
    expect(teardown.indexOf('void saveCurrentDraft();')).toBeLessThan(
      teardown.indexOf('sendOperations.dispose();')
    );
    const discard = source.slice(
      source.indexOf('async function confirmDiscardPaymentDraft()'),
      source.indexOf('async function prepare()')
    );
    expect(discard.indexOf('suppressDraftSave = true')).toBeLessThan(
      discard.indexOf('await sendOperations.discardDraft(draftWalletId)')
    );
    expect(discard).toContain('if (!result) return;');
    expect(source).toContain('loading={savingDraft}');
    expect(source).toContain('<fieldset disabled={savingDraft}');
  });

  it('loads the restart-safe draft and offers separate overview resume and discard actions', () => {
    expect(overview).toContain('walletService.paymentDraft(profile.id)');
    expect(overview).toContain('activeDraft = activeProposal ? null : draft');
    expect(overview).toContain("'Payment draft in progress'");
    expect(overview).toContain("'Recipient and labels saved'");
    expect(overview).toContain("activeDraft.kind === 'multisig' ? '/multisig/send' : '/send'");
    expect(overview).toContain('confirmDiscardPaymentDraft');
    expect(overview).toContain("'Discard this payment draft?'");
    expect(overview).toContain('await walletService.clearPaymentDraft(walletId)');
    expect(overview).not.toContain("title={translate($locale, 'Only the draft will be removed.')}");
    expect(overview).not.toContain("<dt>{translate($locale, 'Saved fields')}</dt>");
  });
});
