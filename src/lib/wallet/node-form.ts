import type { CoreNodeConfig, RuntimePlatform } from './contracts';
import type { SupportedNetwork as Network } from '$lib/config';

export type NodeFormMode = 'managed' | 'local_core' | 'remote_core';
export function localRpcUrl(network: Network): string {
  const ports = { regtest: 18443, signet: 38332, testnet4: 48332, mainnet: 8332 };
  return `http://127.0.0.1:${ports[network]}`;
}
export function supportsLocalCookie(
  network: Network,
  runtime?: Pick<RuntimePlatform, 'platform' | 'mobile'> | null
): boolean {
  if (runtime?.mobile) return false;
  return network === 'regtest' || (network === 'testnet4' && runtime?.platform === 'macos');
}
export function localNodeConfig(
  network: Network,
  runtime?: Pick<RuntimePlatform, 'platform' | 'mobile'> | null
): CoreNodeConfig {
  return {
    backend: { type: 'local_core', url: localRpcUrl(network) },
    auth: supportsLocalCookie(network, runtime) ? 'cookie' : 'user_pass',
    username: null,
    torProxy: null
  };
}
export function isManagedNodeConfig(config: CoreNodeConfig, network: Network): boolean {
  return (
    network === 'mainnet' &&
    config.backend.type === 'remote_core' &&
    config.backend.url === 'https://bitcoin-rpc.usegroot.com/' &&
    config.auth === 'user_pass' &&
    /^groot-[0-9a-f]{24}$/.test(config.username ?? '') &&
    !config.torProxy
  );
}
export function nodeFormConfig(
  mode: Exclude<NodeFormMode, 'managed'>,
  network: Network,
  runtime?: Pick<RuntimePlatform, 'platform' | 'mobile'> | null
): CoreNodeConfig {
  if (mode === 'local_core') return localNodeConfig(network, runtime);
  return {
    backend: {
      type: 'remote_core',
      url: 'https://'
    },
    auth: 'user_pass',
    username: '',
    torProxy: null
  };
}

// Retired saved routes stay readable; this does not choose a replacement route.
export function isRetiredNodeConfig(config: CoreNodeConfig): boolean {
  if (config.torProxy != null) return true;
  try {
    return new URL(config.backend.url).hostname.replace(/\.+$/, '').endsWith('.onion');
  } catch {
    return false;
  }
}
