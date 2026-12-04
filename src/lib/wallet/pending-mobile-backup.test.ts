import { invoke } from '@tauri-apps/api/core';
import { describe, expect, it, vi } from 'vitest';
import { TauriWalletAdapter } from './tauri';
import { DummyWalletAdapter } from './dummy';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

describe('saved pending phone backup native contract', () => {
  it.each([
    { cancelled: true, verified: false },
    { cancelled: false, verified: false },
    { cancelled: false, verified: true }
  ])(
    'preserves native cancellation and verification outcome $cancelled/$verified',
    async (outcome) => {
      vi.mocked(invoke).mockResolvedValueOnce(outcome);
      const result = await new TauriWalletAdapter().revealPendingMobilePairingBackup(
        'synthetic-pending-session',
        'synthetic-fresh-pin'
      );
      expect(invoke).toHaveBeenLastCalledWith('coordination_mobile_pending_backup', {
        sessionId: 'synthetic-pending-session',
        credential: 'synthetic-fresh-pin'
      });
      expect(result).toEqual(outcome);
      expect(Object.keys(result).sort()).toEqual(['cancelled', 'verified']);
    }
  );
  it('preserves native authentication failure without a fallback', async () => {
    vi.mocked(invoke).mockRejectedValueOnce({
      code: 'invalid_credential',
      message: 'Incorrect app PIN.'
    });
    await expect(
      new TauriWalletAdapter().revealPendingMobilePairingBackup(
        'synthetic-session',
        'synthetic-wrong-pin'
      )
    ).rejects.toMatchObject({ code: 'invalid_credential' });
  });
  it('browser adapter cannot claim to reveal real recovery words', async () => {
    await expect(
      new DummyWalletAdapter().revealPendingMobilePairingBackup(
        'synthetic-session',
        'synthetic-pin'
      )
    ).rejects.toMatchObject({ code: 'unsupported_operation' });
  });
});
