import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { get } from 'svelte/store';
import { dismissToast, dismissToastGroup, toast, toasts } from './stores/toasts';

describe('toast notifications', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    toasts.set([]);
  });

  afterEach(() => {
    vi.clearAllTimers();
    vi.useRealTimers();
    toasts.set([]);
  });

  it('coalesces an identical non-action notification while it is visible', () => {
    const notification = {
      title: 'Multisig setup resumed',
      description: 'Returned to Verify.',
      tone: 'success' as const
    };

    toast(notification);
    toast(notification);

    expect(get(toasts)).toHaveLength(1);
  });

  it('allows the same notification again after the visible one is dismissed', () => {
    const notification = {
      title: 'Multisig setup resumed',
      description: 'Returned to Verify.',
      tone: 'success' as const
    };
    toast(notification);
    dismissToast(get(toasts)[0].id);

    toast(notification);

    expect(get(toasts)).toHaveLength(1);
  });

  it('keeps distinct and actionable notifications independent', () => {
    toast({ title: 'Setup resumed', description: 'Returned to Signers.', tone: 'success' });
    toast({ title: 'Setup resumed', description: 'Returned to Verify.', tone: 'success' });
    toast({ title: 'Backup saved', action: { label: 'Show', run: () => undefined } });
    toast({ title: 'Backup saved', action: { label: 'Show', run: () => undefined } });

    expect(get(toasts)).toHaveLength(4);
  });

  it('keeps the latest grouped notice until dismissal without expiring it early', () => {
    toast({
      title: 'Transaction broadcast',
      description: 'Remaining balance: 200 sats',
      tone: 'success',
      group: 'transaction-broadcast'
    });
    vi.advanceTimersByTime(1_000);
    toast({
      title: 'Transaction broadcast',
      description: 'Remaining balance: 100 sats',
      tone: 'success',
      group: 'transaction-broadcast'
    });
    toast({ title: 'Address copied', tone: 'success' });

    expect(get(toasts).map((item) => item.title)).toEqual([
      'Transaction broadcast',
      'Address copied'
    ]);
    vi.advanceTimersByTime(3_200);
    expect(get(toasts).some((item) => item.group === 'transaction-broadcast')).toBe(true);

    dismissToastGroup('transaction-broadcast');
    expect(get(toasts).map((item) => item.title)).toEqual(['Address copied']);
  });
});
