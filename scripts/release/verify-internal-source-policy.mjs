#!/usr/bin/env node
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import {
  isSourceApprovalRequired,
  validateMainnetSourceSemantics,
  validatePinnedPolicySources,
  validatePinnedPolicySourceSnapshot
} from './verify-mainnet-source-policy.mjs';

// Exact reviewed 0.5.4 internal-candidate bytes that intentionally differ from
// the frozen public-release snapshot. Public/Mainnet pins remain unchanged.
// Current controls and immutable review history: docs/history.md.
// This internal map never authorizes a public/Mainnet release.
const internalTextOverrides = new Map([
  ['src/lib/wallet/tauri.ts', '09c9c520190be55f718560f952797b887cd1347f0715f2c2fa01ce20dc20b578'],
  [
    'src-tauri/src/wallet/error_translation.rs',
    'e917f105c83675ddb1b0e2b04f03e54b4e39b33c89a1c8b8f1622ae1b9f072e5'
  ],
  ['src-tauri/src/network.rs', '817f626a10ec1d40f89e4c30f5ed24d7567a779450921d046e94103a214bab35'],
  [
    'src/routes/receive/+page.svelte',
    'a3078315d471efd1b7362dcf9016b833cefcf75dac2d5ce34594463d7db9e2a8'
  ],
  [
    'src/routes/multisig/receive/+page.svelte',
    '383daa84ea10c0d3043ebf5409eefcf8eca07286bdabb3bfa09df183b1145c94'
  ],
  [
    'src/routes/welcome/+page.svelte',
    'ebc05850794164ed005d3abf35d9cb94baf99e2ae0da3958e39d000ce81a64d5'
  ],
  [
    'src/routes/unlock/+page.svelte',
    '17acadba38396a2a01b8551ef9e07a8f6529c7126ab7d7fd804e04a4aea6dcb8'
  ],
  [
    'src-tauri/src/wallet/activity.rs',
    '9ba605403d04b3cb8a9fc27b51d460b4d02b319d6cdb1d101d17d96e230cde95'
  ],
  ['package.json', '4c46cc7021c78a0995a8e4859653a045ecdc862cf62c8c28261ccbdbc0827b06'],
  ['src-tauri/Cargo.toml', 'bdcfc79af63d6394091657975dead49424f0834cadfcee3e27dd3e999ab357c1'],
  ['src-tauri/tauri.conf.json', 'dcfc61fef779c1a0df714a95c843b9dc42276381bbe066ef9a1c72266c38c56f'],
  ['src-tauri/src/lib.rs', '85d8b924f5ce4ab2ce0790cf114b677951c09069dacb377e17996732c0617713'],
  ['src-tauri/src/updates.rs', '8aae1d632077bd2bc92a0ee36be238e4a1dad563c36864ef670fca4d7034f0b8'],
  ['src/lib/config.ts', '1ebffa3adca16010cf2868ca1fbd2d3e5385b9e67927293e6683326d049f5f69'],
  ['src-tauri/build.rs', '2386657b635e5e6740db2f92f3079d37a408f84748f33fc1b637805484773eab'],
  [
    'src-tauri/src/build_network.rs',
    '6de7b54697a714120eab6b9884714b3c8f62708eed76938a219e032a1fc1e25d'
  ],
  [
    'src-tauri/src/process_lock.rs',
    'ad8e61d95bcabf072a66a44fe5efec66864d423419610fdd94ad5978e6c74676'
  ],
  ['src-tauri/src/hardware.rs', '6e2e76679ff522ec5237cdb1c12fa64a4529856bf8fd66a9bf2a88468bf86e65'],
  [
    'scripts/release/assert-public-release-authorized.mjs',
    '02c24afe01df8c03e3475f750cc4db96719b46237ec06c7b5469d7c71121cc9e'
  ],
  ['src-tauri/src/registry.rs', 'c94f4c70ea2f72fa74ef8350bb4f7751b24569d41eb6db7edee02af1dda84aa6'],
  [
    'src-tauri/src/secure_store.rs',
    'd694f758b83eff2b5686bd71cc8453c5404c4b9e296cb0ac7c6ea84f38ec04f6'
  ],
  ['src-tauri/src/proposal.rs', '20a1b4b60af932819948b48c5405c38289b2c2693f73fd4fb94f1b1da601e0a0'],
  ['src-tauri/src/wallet.rs', 'a59706b46b0a55948aae23adabcc001948e1d08a3cd789f8d0a8e868556ed704'],
  [
    'src-tauri/src/wallet/export_commands.rs',
    '81221e759733bf6f905f8386c420b0b587a9c815fbda2dec87a5a9402f3a5998'
  ],
  [
    'src-tauri/src/wallet/multisig_setup_commands.rs',
    '653ea8fdef9836460d4e9a97a61fff20b0c0af5641d15e87942bfb22a2fff057'
  ],
  [
    'src-tauri/src/wallet/hardware_commands.rs',
    '9f29242818fe5bee29ba64641c05b52bd5f5775270f6b2aad7020ca909ab212b'
  ],
  [
    'src-tauri/src/wallet/multisig_proposal_commands.rs',
    'fc06511f91a110cdbd624864fdf62d965037e3c121de59cc11e34f8f12ae6f6d'
  ],
  [
    'src-tauri/src/wallet/transaction_commands.rs',
    '0326ed737ca825b5c7d8a80636386d7a359533166049e777ea33e46f4adcae70'
  ],
  [
    'src-tauri/src/wallet/profile_commands.rs',
    '358edde72c78facda3b6fe0b0cb69f8b21a7a60fe97d57e1719edf026ddac19d'
  ],
  [
    'services/core-gateway/gateway.py',
    'f252127dc9f5cd61764bbae59b4e5e744e72393a149bf2e4036ab8a44daf122d'
  ],
  [
    'services/core-gateway/provision_client.py',
    'c2d64dc513902a57bde74452bd80c88ff18770ce1abbc93eb61e70187f257d6e'
  ],
  [
    'scripts/release/package-macos-ga.mjs',
    '3d6e3f05bb6e7f8aaaf405283ff4a189de5385be9abf36542892b820269c801f'
  ],
  [
    'scripts/release/check-mainnet-gate.sh',
    'ce6bfb1eb6d8ae5fae5109a835d92454fcffc6144f7e83220c86fa5c2ba5a4cd'
  ],
  [
    'scripts/release/release-version.mjs',
    '1919bbfde8b9700508c1c2986b72b077791842d8481953e5f254ab870baab317'
  ],
  [
    'scripts/release/create-macos-dmg.mjs',
    'd123326538470c2f82845d866b0d761faf026825b769b1e0d57aa96a30d335a3'
  ],
  [
    'scripts/release/verify-packaged-hwi.mjs',
    '676ca759ce10e614c4545d05c740863bece6833c3f9839cec337360952114a92'
  ],
  ['src/lib/release-notes.ts', '619a9397c1012603575d56e1055546c17415695488149c4456e4f08ef36a8260'],
  [
    'src/lib/components/AppShell.svelte',
    'b03ce6c36665cec4947e6871bc68c1965746998c170786535daf4f63296f8952'
  ],
  [
    'src/lib/wallet/live-sync.ts',
    '6dfb771e83c4a6db7dedfef3667ebe026f99ca41a4db1f0b650c14a9d003be15'
  ],
  ['src/routes/+page.svelte', '22c195efda75201c21cc5dfa6646355f46fb009cfd44a760cfdbd2d074fa29a0'],
  [
    'src/routes/settings/+page.svelte',
    '50c2d38154bbeb9d12fc9edea249d1d15be5c1d961116f15bf6a5dbb80916249'
  ],
  [
    'src/routes/multisig/new/+page.svelte',
    'fe1e846822601e9380ba660819867a6570093acdc166bd4232ca56e4bb348327'
  ],
  [
    'src/routes/multisig/recover/+page.svelte',
    '4b57c2b6bf4fc7efd2b486a6eb07354abf708e5f9d38a170a5e702a6e992ee8d'
  ],
  [
    'src/routes/multisig/backup/+page.svelte',
    '7004aa1efc147e4f855a304fb64c4aae1f830338e19dd67c907fb65b56daf0b5'
  ],
  [
    'scripts/release/build-mainnet-internal-rc.mjs',
    '4129e7e8324706b8722efec714dedc8fbb2615a07c37a54dc3217c7674d5da48'
  ],
  [
    'src-tauri/src/hardware/session.rs',
    'b7976ca6531a1aed04af1860c6165bb9019cf919ad512dbb34de3c46490dbd26'
  ],
  [
    'src-tauri/src/hardware/runtime.rs',
    '46ab6d08d0ecbf3b1c9f00f66f300e54ddaf463fc9eb40f02d3ac2ee05791fa8'
  ],
  [
    'scripts/hardware/session-bootstrap.py',
    '5970011a35a225c9282616fe24f8dba2d6eda1167ae6d3051f43626e5c230865'
  ],
  [
    'scripts/hardware/session-worker.py',
    '1fb216da411a977d7d9d35139f6052f586c951261b390b8b328413ef18e9bebd'
  ],
  [
    'scripts/release/prepare-hwi-runtime.mjs',
    '2beeecd21784c7450a9e2addc43608e1b569ce56f37d43e0819012f31309a0c9'
  ],
  [
    'scripts/release/generate-sbom.mjs',
    'f214ca93f66091df8cf91b6c27fc603b1b12cd3674b11896fcbce7b265c3ef94'
  ],
  ['src-tauri/src/multisig.rs', '7cea2d834722bdfa7833bec694c00e69fd3fe1889ad131dc72f854cc5b4a93fc'],
  [
    'src-tauri/src/wallet/payment_draft_commands.rs',
    '7836669edefb73921c85f30879d5437d4de3f44181f1de4222907694b481f806'
  ],
  [
    'src/lib/wallet/contracts/port.ts',
    'f865f25bc3b83156087652957a0860d8faa020e74f40cbb8470f53b674b5f681'
  ]
]);

export function verifyInternalSourcePolicy(read, readBytes) {
  validatePinnedPolicySourceSnapshot(read, readBytes, internalTextOverrides);
  let pending = false;
  try {
    validatePinnedPolicySources(read, readBytes);
  } catch (error) {
    if (!isSourceApprovalRequired(error)) throw error;
    pending = true;
  }
  if (!pending)
    throw new Error('Internal candidate must retain the expected frozen source-approval stop');
  validateMainnetSourceSemantics(read);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const root = fileURLToPath(new URL('../../', import.meta.url));
    verifyInternalSourcePolicy(
      (path) => readFileSync(resolve(root, path), 'utf8'),
      (path) => readFileSync(resolve(root, path))
    );
    console.log(
      'Focused internal policy snapshot and semantics passed; exact-commit acceptance is external and frozen public source approval remains pending.'
    );
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
