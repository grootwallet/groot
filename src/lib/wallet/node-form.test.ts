import { describe, expect, it } from 'vitest';
import {
  localNodeConfig,
  localRpcUrl,
  nodeFormConfig,
  supportsLocalCookie,
  isManagedNodeConfig,
  isRetiredNodeConfig
} from './node-form';
describe('node connection form defaults (native validation remains authoritative)', () => {
  it.each([
    ['regtest', 18443, 'cookie'],
    ['signet', 38332, 'user_pass'],
    ['testnet4', 48332, 'user_pass'],
    ['mainnet', 8332, 'user_pass']
  ] as const)('keeps %s defaults isolated', (network, port, auth) => {
    expect(localRpcUrl(network)).toBe(`http://127.0.0.1:${port}`);
    expect(localNodeConfig(network).auth).toBe(auth);
  });
  it('creates independent forms with no retained endpoint username or credentials', () => {
    const previous = nodeFormConfig('remote_core', 'testnet4');
    previous.username = 'synthetic';
    previous.backend.url = 'https://node.invalid';
    expect(nodeFormConfig('remote_core', 'testnet4')).toEqual({
      backend: { type: 'remote_core', url: 'https://' },
      auth: 'user_pass',
      username: '',
      torProxy: null
    });
    expect(nodeFormConfig('local_core', 'testnet4').torProxy).toBeNull();
  });
  it('offers Testnet4 automatic authentication only on a known desktop Mac', () => {
    const mac = { platform: 'macos' as const, mobile: false };
    expect(supportsLocalCookie('testnet4', mac)).toBe(true);
    expect(nodeFormConfig('local_core', 'testnet4', mac)).toEqual({
      backend: { type: 'local_core', url: 'http://127.0.0.1:48332' },
      auth: 'cookie',
      username: null,
      torProxy: null
    });
    for (const platform of ['linux', 'windows', 'ios', 'android', 'browser'] as const) {
      expect(supportsLocalCookie('testnet4', { platform, mobile: false })).toBe(false);
      expect(localNodeConfig('testnet4', { platform, mobile: false }).auth).toBe('user_pass');
    }
    expect(supportsLocalCookie('testnet4')).toBe(false);
    expect(supportsLocalCookie('testnet4', { ...mac, mobile: true })).toBe(false);
    expect(supportsLocalCookie('mainnet', mac)).toBe(false);
    expect(supportsLocalCookie('signet', mac)).toBe(false);
    expect(nodeFormConfig('remote_core', 'testnet4', mac).auth).toBe('user_pass');
  });
  it('does not offer local cookies on a mobile runtime', () => {
    expect(supportsLocalCookie('regtest', { platform: 'ios', mobile: true })).toBe(false);
  });
  it('recognizes only the complete managed presentation tuple', () => {
    const config = {
      backend: { type: 'remote_core' as const, url: 'https://bitcoin-rpc.usegroot.com/' },
      auth: 'user_pass' as const,
      username: 'groot-' + 'a'.repeat(24),
      torProxy: null
    };
    expect(isManagedNodeConfig(config, 'mainnet')).toBe(true);
    for (const invalid of [
      { ...config, backend: { ...config.backend, url: 'https://node.invalid' } },
      { ...config, username: 'groot-short' },
      { ...config, torProxy: '127.0.0.1:9050' }
    ])
      expect(isManagedNodeConfig(invalid, 'mainnet')).toBe(false);
    expect(isManagedNodeConfig(config, 'testnet4')).toBe(false);
  });
});

it('recognizes retired saved routes without modifying them', () => {
  const config = {
    backend: { type: 'remote_core' as const, url: 'http://' + 'a'.repeat(56) + '.onion:8332' },
    auth: 'user_pass' as const,
    username: 'synthetic-client',
    torProxy: '127.0.0.1:9050'
  };
  const before = structuredClone(config);
  expect(isRetiredNodeConfig(config)).toBe(true);
  expect(config).toEqual(before);
  expect(isRetiredNodeConfig({ ...config, torProxy: null })).toBe(true);
  expect(isRetiredNodeConfig(nodeFormConfig('remote_core', 'testnet4'))).toBe(false);
});
