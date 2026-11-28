import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const profileCommands =
  readFileSync(
    new URL('../../../src-tauri/src/wallet/profile_commands.rs', import.meta.url),
    'utf8'
  ) +
  '\n' +
  readFileSync(
    new URL('../../../src-tauri/src/wallet/recovery_commands.rs', import.meta.url),
    'utf8'
  );
const multisigCommands = readFileSync(
  new URL('../../../src-tauri/src/wallet/multisig_setup_commands.rs', import.meta.url),
  'utf8'
);
const multisigProposalCommands = readFileSync(
  new URL('../../../src-tauri/src/wallet/multisig_proposal_commands.rs', import.meta.url),
  'utf8'
);
const transactionCommands = readFileSync(
  new URL('../../../src-tauri/src/wallet/transaction_commands.rs', import.meta.url),
  'utf8'
);
const hardwareCommands = readFileSync(
  new URL('../../../src-tauri/src/wallet/hardware_commands.rs', import.meta.url),
  'utf8'
);
const walletCore =
  readFileSync(new URL('../../../src-tauri/src/wallet.rs', import.meta.url), 'utf8') +
  '\n' +
  readFileSync(new URL('../../../src-tauri/src/wallet/profiles.rs', import.meta.url), 'utf8') +
  '\n' +
  readFileSync(
    new URL('../../../src-tauri/src/wallet/notification_delivery.rs', import.meta.url),
    'utf8'
  );
const coordinationCommands = readFileSync(
  new URL('../../../src-tauri/src/wallet/coordination_commands.rs', import.meta.url),
  'utf8'
);

function commandSource(source: string, command: string): string {
  const start = source.indexOf(`pub async fn ${command}(`);
  expect(start, `${command} must remain an asynchronous native command`).toBeGreaterThan(-1);
  const nextCommand = source.indexOf('#[tauri::command]', start);
  return source.slice(start, nextCommand === -1 ? source.length : nextCommand);
}

function synchronousCommandSource(source: string, command: string): string {
  const start = source.indexOf(`pub fn ${command}`);
  expect(start, `${command} must remain a native command`).toBeGreaterThan(-1);
  const nextCommand = source.indexOf('#[tauri::command]', start);
  return source.slice(start, nextCommand === -1 ? source.length : nextCommand);
}

describe('native command scheduling', () => {
  it.each([
    profileCommands,
    multisigCommands,
    multisigProposalCommands,
    transactionCommands,
    hardwareCommands,
    walletCore,
    coordinationCommands
  ])('keeps every serialized command off the main thread, including cancellation', (source) => {
    const commands = source.split('#[tauri::command]').slice(1);
    for (const command of commands) {
      const body = command.slice(0, command.indexOf('\n}') + 2);
      if (!body.includes('operation_guard(')) continue;
      expect(body).toMatch(/pub async fn /);
      expect(body.indexOf('tauri::async_runtime::spawn_blocking')).toBeGreaterThan(-1);
      expect(body.indexOf('operation_guard(')).toBeGreaterThan(
        body.indexOf('tauri::async_runtime::spawn_blocking')
      );
    }
  });

  it('lists only public setup availability independently of the selected wallet lock', () => {
    const source = synchronousCommandSource(profileCommands, 'network_setup_sources');
    expect(source).not.toContain('require_unlocked');
    expect(source).toContain('unlocked.is_unlocked(profile.id)');
    expect(source).toContain('session.config == config');
    // Mobile source eligibility is protected by the same per-profile unlock;
    // locked availability still exposes no source settings or credentials.
    expect(source.indexOf('unlocked.is_unlocked(profile.id)')).toBeLessThan(
      source.indexOf('read_sync_source_for')
    );
    expect(source).toContain('ensure_sync_source_supported_on_platform');
    const dto = profileCommands.slice(
      profileCommands.indexOf('pub struct NetworkSetupSource'),
      profileCommands.indexOf('pub struct SoftwareWalletCreation')
    );
    expect(dto).not.toContain('sync_source');
    expect(dto).not.toContain('password');
    expect(profileCommands).toContain(
      'authorize_wallet_session(state, source, false, registry.inactivity_timeout_minutes)?'
    );
  });

  it('does not serialize remote fee reads with wallet operations', () => {
    const source = commandSource(profileCommands, 'fees_estimate');
    const client = source.indexOf('let (config, client, expected_auth) = {');
    const remote = source.indexOf('let result = estimate_core_fees');
    const publish = source.indexOf('let estimates = result?');
    expect(client).toBeGreaterThan(-1);
    expect(remote).toBeGreaterThan(client);
    expect(publish).toBeGreaterThan(remote);
    expect(source.slice(client, remote)).toMatch(
      /operation_guard\([\s\S]*configured_rpc_client\([\s\S]*\n\s*\};/
    );
    expect(source.slice(remote, publish)).toContain('operation_guard(&state)?');
    expect(source.slice(remote, publish)).toContain(
      'require_wallet_read_context(&app, &state, wallet_id, Some(session_id))?'
    );
    expect(source.slice(remote, publish)).toContain('auth_identity()? != expected_auth');
  });

  it('reads standard saved proposals from the last committed wallet during refresh', () => {
    for (const [command, source] of [
      ['tx_proposals', transactionCommands],
      ['multisig_proposals', multisigProposalCommands],
      ['external_signer_proposals', hardwareCommands]
    ]) {
      expect(commandSource(source, command)).toContain('with_selected_proposal_db(');
    }
    const helper = walletCore.slice(
      walletCore.indexOf('async fn with_selected_proposal_db'),
      walletCore.indexOf('fn validate_read_wallet')
    );
    expect(helper).toContain('tauri::async_runtime::spawn_blocking');
    expect(helper).toContain('foreground_persisted_read_guard(&state, wallet_id)?');
    expect(helper).toContain('open_selected_db_for_persisted_read(&app, multisig)?');
    expect(helper).toMatch(/recovery_template\.is_some\(\)[\s\S]*drop\(persisted\.take\(\)\)/);
    expect(helper.slice(helper.indexOf('let result = read('))).toContain(
      'require_wallet_read_context(&app, &state, wallet_id, Some(session_id))?'
    );
  });

  it.each(['multisig_create', 'multisig_recovery_create'])(
    '%s rejects duplicates before any protected network copy',
    (command) => {
      const source = commandSource(multisigProposalCommands, command);
      const duplicateCheck = source.indexOf('find_exact_descriptor_profile(');
      expect(duplicateCheck).toBeGreaterThan(-1);
      expect(duplicateCheck).toBeLessThan(source.indexOf('prepare_profile_directory('));
      expect(source).toContain('require_requested_network_setup(');
    }
  );
  it.each(['node_config', 'wallet_sync_source'])(
    '%s exposes only saved non-secret network configuration while locked',
    (command) => {
      const source = synchronousCommandSource(profileCommands, command);
      expect(source).not.toContain('require_unlocked');
      expect(source).toMatch(/read_(node_config|sync_source)\(&app\)/);
    }
  );

  it.each([
    ['multisig_acknowledge_coldcard_policy', walletCore],
    ['wallet_reset_regtest', walletCore],
    ['wallet_inactivity_timeout_save', profileCommands],
    ['wallet_cancel_onboarding', profileCommands],
    ['address_discard', profileCommands],
    ['wallet_sync_source_save', profileCommands],
    ['multisig_setup_draft', multisigCommands],
    ['multisig_setup_draft_save', multisigCommands],
    ['multisig_setup_draft_discard', multisigCommands],
    ['multisig_signer_rename', multisigCommands],
    ['multisig_export', multisigCommands],
    ['multisig_export_bsms', multisigCommands],
    ['multisig_recover_bsms', multisigCommands],
    ['multisig_recovery_drill', multisigCommands],
    ['multisig_recovery_drill_status', multisigCommands],
    ['multisig_recover', multisigCommands],
    ['multisig_address_claim_observed', multisigCommands],
    ['multisig_address_discard', multisigCommands],
    ['multisig_policy_renewal_prepare', multisigProposalCommands],
    ['multisig_delayed_spend_prepare', multisigProposalCommands],
    ['multisig_proposal_import', multisigProposalCommands],
    ['multisig_proposal_discard_signature', multisigProposalCommands],
    ['multisig_proposal_cancel', multisigProposalCommands],
    ['tx_proposal_cancel', transactionCommands],
    ['external_signer_create', hardwareCommands],
    ['external_signer_export_descriptor', hardwareCommands],
    ['external_signer_proposal_import', hardwareCommands],
    ['external_signer_proposal_discard_signature', hardwareCommands],
    ['external_signer_proposal_cancel', hardwareCommands],
    ...[
      'fees_estimate',
      'wallet_generate_mnemonic',
      'wallet_create',
      'wallet_recover',
      'wallet_verify_backup',
      'wallet_reveal_and_verify_backup'
    ].map((name) => [name, profileCommands]),
    ['wallet_lock', profileCommands],
    ['wallet_rename', profileCommands],
    ['wallet_select', profileCommands],
    ['address_create', profileCommands],
    ['wallet_sync', profileCommands],
    ['recovery_scan_status', profileCommands],
    ['recovery_scan_settings', profileCommands],
    ['recovery_scan_settings_save', profileCommands],
    ['wallet_full_rescan_cancel', profileCommands],
    ['coin_set_frozen', profileCommands],
    ['multisig_coin_set_frozen', profileCommands],
    ['wallet_full_rescan', profileCommands],
    ['wallet_notifications', profileCommands],
    ['wallet_notifications_ack', profileCommands],
    ['multisig_sync', multisigCommands],
    ['multisig_address_create', multisigCommands],
    ['tx_prepare', transactionCommands],
    ['tx_acceleration_prepare', transactionCommands],
    ['multisig_acceleration_prepare', transactionCommands],
    ['tx_max_spend', transactionCommands],
    ['coin_selection_preview', walletCore],
    ['multisig_coin_selection_preview', walletCore],
    ['rbf_acceleration_quote', transactionCommands],
    ['cpfp_acceleration_quote', transactionCommands],
    ['external_signer_wallet', hardwareCommands],
    ['tx_sign_and_broadcast', transactionCommands],
    ['multisig_proposal_broadcast', multisigProposalCommands],
    ['external_signer_proposal_broadcast', hardwareCommands],
    ['hardware_health_checks', hardwareCommands],
    ['multisig_signer_policy_verifications', hardwareCommands],
    ['multisig_create', multisigProposalCommands],
    ['multisig_recovery_create', multisigProposalCommands],
    ['network_setup_adopt', profileCommands],
    ['mainnet_core_admit', profileCommands],
    ['node_config_save', profileCommands],
    ['node_connection_test', profileCommands]
  ])('%s keeps blocking disk and RPC work off the native UI thread', (command, source) => {
    expect(commandSource(source, command)).toContain('tauri::async_runtime::spawn_blocking');
  });

  it.each([
    ['tx_sign_and_broadcast', transactionCommands],
    ['external_signer_proposal_broadcast', hardwareCommands],
    ['multisig_proposal_broadcast', multisigProposalCommands]
  ])('%s preserves the accepted outcome around all subsequent persistence', (command, source) => {
    const body = commandSource(source, command);
    const broadcast = body.indexOf('let txid = broadcast_transaction(');
    const accepted = body.indexOf('Ok(accepted_broadcast_result(txid, || {');
    expect(broadcast).toBeGreaterThan(-1);
    expect(accepted).toBeGreaterThan(broadcast);
    expect(body.slice(broadcast, accepted)).not.toContain('db.transaction()');
    expect(body).not.toContain('Ok(BroadcastResultDto {');
  });

  it.each([
    ['multisig_acknowledge_coldcard_policy', walletCore],
    ['wallet_reset_regtest', walletCore],
    ['wallet_inactivity_timeout_save', profileCommands],
    ['address_discard', profileCommands],
    ['wallet_sync_source_save', profileCommands],
    ['multisig_signer_rename', multisigCommands],
    ['multisig_export', multisigCommands],
    ['multisig_export_bsms', multisigCommands],
    ['multisig_recover_bsms', multisigCommands],
    ['multisig_recovery_drill', multisigCommands],
    ['multisig_recovery_drill_status', multisigCommands],
    ['multisig_recover', multisigCommands],
    ['multisig_address_claim_observed', multisigCommands],
    ['multisig_address_discard', multisigCommands],
    ['multisig_policy_renewal_prepare', multisigProposalCommands],
    ['multisig_delayed_spend_prepare', multisigProposalCommands],
    ['multisig_proposal_import', multisigProposalCommands],
    ['multisig_proposal_discard_signature', multisigProposalCommands],
    ['multisig_proposal_cancel', multisigProposalCommands],
    ['tx_proposal_cancel', transactionCommands],
    ['external_signer_create', hardwareCommands],
    ['external_signer_export_descriptor', hardwareCommands],
    ['external_signer_proposal_import', hardwareCommands],
    ['external_signer_proposal_discard_signature', hardwareCommands],
    ['external_signer_proposal_cancel', hardwareCommands]
  ])('%s rejects selection changes before queued wallet work', (name, source) => {
    const command = commandSource(source, name);
    const captured = command.indexOf(
      'let expected_wallet_id = load_registry(&app)?.selected_wallet_id;'
    );
    const worker = command.indexOf('tauri::async_runtime::spawn_blocking');
    const lock = command.indexOf('operation_guard(&state)?');
    const checked = command.indexOf(
      'load_registry(&app)?.selected_wallet_id != expected_wallet_id'
    );
    expect(captured).toBeGreaterThan(-1);
    expect(captured).toBeLessThan(worker);
    expect(checked).toBeGreaterThan(lock);
    expect(command).toContain('"wallet_selection_changed"');
    const authorization = command.indexOf('require_unlocked(');
    if (authorization !== -1) expect(checked).toBeLessThan(authorization);
  });

  it('wallet locking cancels automatic sync before waiting for the wallet-operation lock', () => {
    const source = commandSource(profileCommands, 'wallet_lock');
    const cancel = source.indexOf('foreground_sync_read_gate(&state, profile.id, true)?');
    expect(cancel).toBeGreaterThan(-1);
    expect(cancel).toBeLessThan(source.indexOf('operation_guard(&state)?'));
  });

  it.each(['wallet_notifications', 'wallet_notifications_ack'])(
    '%s binds identity before opening the database',
    (command) => {
      const source = commandSource(profileCommands, command);
      expect(source).toContain('wallet_id: Uuid');
      expect(source.indexOf('require_wallet_read_context')).toBeGreaterThan(
        source.indexOf('operation_guard(&state)?')
      );
      expect(source.indexOf('require_wallet_read_context')).toBeLessThan(
        source.indexOf('open_multisig_db')
      );
      if (command.endsWith('_ack')) expect(source).toContain('Some(session_id)');
    }
  );

  it('wallet unlock guards validate the initiating context while holding the operation lock', () => {
    const start = walletCore.indexOf('fn wallet_unlock_operation_guard');
    expect(start).toBeGreaterThan(-1);
    const guard = walletCore.slice(start, walletCore.indexOf('\n}', start) + 2);
    expect(guard).toMatch(
      /let guard = operation_guard\(state\)\?;[\s\S]*validate_wallet_command_context\(expected, current\(\)\?\)\?;[\s\S]*Ok\(guard\)/
    );
  });

  it.each([
    ['node_config_save', ['verify_selected_credential(', 'candidate_rpc_client(']],
    [
      'network_setup_adopt',
      [
        'verify_selected_credential(',
        'read_node_config_for(',
        'read_sync_source_for(',
        'candidate_rpc_client('
      ]
    ]
  ] as const)(
    '%s cancels sync and rechecks its initiating context before sensitive work and writes',
    (command, sensitiveWork) => {
      const source = commandSource(profileCommands, command);
      const position = (marker: string, from = 0) => {
        const index = source.indexOf(marker, from);
        expect(index, `${command} must retain ${marker}`).toBeGreaterThan(-1);
        return index;
      };
      const capture = position('let context = capture_unlocked_wallet_command_context(&app)?;');
      const worker = position('tauri::async_runtime::spawn_blocking');
      const cancel = position('cancel_foreground_sync(&state)?');
      const guard = position('wallet_unlock_operation_guard(&state, context, || {');
      const checked = position(
        'recheck_unlocked_wallet_command_context(&app, &state, context)',
        guard
      );
      const guardEnd = position('})?;', checked);
      expect(capture).toBeLessThan(worker);
      expect(worker).toBeLessThan(cancel);
      expect(cancel).toBeLessThan(guard);
      expect(guard).toBeLessThan(checked);
      expect(guardEnd).toBeLessThan(position('require_unlocked(&app, &state)?;'));
      for (const operation of sensitiveWork) expect(guardEnd).toBeLessThan(position(operation));

      const healthCheck = position('let status = checked_node_status(');
      const validate = position('validate_wallet_command_context(', guardEnd);
      const rechecked = position(
        'recheck_unlocked_wallet_command_context(&app, &state, context)?',
        validate
      );
      const validationEnd = position(')?;', rechecked);
      expect(guardEnd).toBeLessThan(healthCheck);
      expect(healthCheck).toBeLessThan(validate);
      expect(validate).toBeLessThan(rechecked);
      for (const write of [
        'secure_store::store(',
        'write_private_json(',
        'local_core_auth::save_cookie_config('
      ])
        expect(validationEnd).toBeLessThan(position(write));
    }
  );

  it('wallet switching cancels automatic sync before waiting for the wallet-operation lock', () => {
    const source = commandSource(profileCommands, 'wallet_select');
    expect(source.indexOf('cancel_foreground_sync(&state)?')).toBeGreaterThan(-1);
    expect(source.indexOf('cancel_foreground_sync(&state)?')).toBeLessThan(
      source.indexOf('operation_guard(&state)?')
    );
  });

  it('keeps the Core network scan outside the short SQLite write transaction', () => {
    const start = walletCore.indexOf('fn sync_wallet_with_core(');
    const end = walletCore.indexOf('fn recovery_scan_error(', start);
    const source = walletCore.slice(start, end);
    expect(source.indexOf('emitter.mempool()')).toBeGreaterThan(-1);
    expect(source.indexOf('emitter.mempool()')).toBeLessThan(source.indexOf('db.transaction()'));
  });

  it('authenticates a full rescan under the operation lock but scans after that scope ends', () => {
    const source = commandSource(profileCommands, 'wallet_full_rescan');
    const guard = source.indexOf('let _operation = operation_guard(&state)?');
    const scan = source.indexOf('full_rescan_loaded_wallet(');
    const setupScopeEnd = source.lastIndexOf('};', scan);
    expect(guard).toBeGreaterThan(-1);
    expect(setupScopeEnd).toBeGreaterThan(guard);
    expect(scan).toBeGreaterThan(setupScopeEnd);
  });

  it('keeps remote birthday validation off the native UI thread and cancels ordinary sync first', () => {
    const source = commandSource(profileCommands, 'recovery_scan_settings_save');
    expect(source.indexOf('spawn_blocking(move ||')).toBeGreaterThan(-1);
    expect(source.indexOf('cancel_foreground_sync(&state)?')).toBeLessThan(
      source.indexOf('operation_guard(&state)?')
    );
    expect(source.indexOf('checked_block_height(&rpc_client(')).toBeGreaterThan(-1);
  });
});

it('blocks retired activity discovery before recovery settings or a Core rescan can mutate or connect', () => {
  for (const name of ['recovery_scan_settings_save', 'wallet_full_rescan']) {
    const source = commandSource(profileCommands, name);
    const gate = source.search(/read_sync_source\(&app\)\?\s*\.validate\(network\(\)\)/);
    expect(gate).toBeGreaterThan(-1);
    expect(gate).toBeLessThan(source.indexOf('open_db('));
    if (name === 'wallet_full_rescan') expect(gate).toBeLessThan(source.indexOf('rpc_client('));
  }
});
