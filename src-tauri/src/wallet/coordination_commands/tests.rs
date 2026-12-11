use super::*;
use crate::build_network::{multisig_account_path, name};
use crate::secure_store::SecureStoreError;
use bdk_bitcoind_rpc::{
    bitcoincore_rpc::{jsonrpc, Auth, Client, RpcApi},
    Emitter,
};
use bdk_wallet::bitcoin::{
    bip32::{DerivationPath, Xpriv, Xpub},
    secp256k1::Secp256k1,
    Address, Amount, FeeRate, NetworkKind, Txid,
};
use bdk_wallet::rusqlite::Connection;
use std::{fs, path::PathBuf, sync::Arc};

#[test]
fn public_new_phone_enrollment_commands_fail_closed_without_creating_keys() {
    // Call the actual public command functions. They accept the existing wire
    // arguments but never need an app, entropy, a credential check or storage.
    let invitation =
        coordination_pairing_invitation("Synthetic paused setup".to_owned(), 2, 3).unwrap_err();
    assert_eq!(invitation.code, "unsupported_operation");
    for payload in ["not an invitation", r#"{"version":1}"#] {
        let accepted = coordination_mobile_accept(
            payload.to_owned(),
            "Synthetic phone".to_owned(),
            "synthetic-paused-pin".to_owned(),
        )
        .unwrap_err();
        assert_eq!(accepted.code, "unsupported_operation");
        assert_eq!(accepted.message, invitation.message);
    }
}

#[test]
fn new_phone_setup_is_rejected_without_mutating_saved_public_signers() {
    let phone = CosignerInput {
        id: "synthetic-phone".to_owned(),
        label: "Synthetic phone".to_owned(),
        fingerprint: "faceb00c".to_owned(),
        xpub: "synthetic-public-account".to_owned(),
        derivation_path: "m/48'/1'/0'/2'".to_owned(),
        source: crate::multisig::CosignerSource::Qr,
        device_type: Some("groot-mobile".to_owned()),
    };
    let before = phone.clone();
    assert_eq!(
        require_new_multisig_without_phone_signer(std::slice::from_ref(&phone))
            .unwrap_err()
            .code,
        "unsupported_operation"
    );
    assert_eq!(phone, before);
    let mut hardware = phone.clone();
    hardware.device_type = Some("coldcard".to_owned());
    assert!(require_new_multisig_without_phone_signer(&[hardware]).is_ok());
    assert!(require_new_multisig_without_phone_signer(&[]).is_ok());
}

#[test]
fn receive_authority_separates_standalone_phone_keys_from_shared_public_copies() {
    for kind in [
        WalletKind::SingleKey,
        WalletKind::Multisig,
        WalletKind::WatchOnly,
    ] {
        assert!(validate_receive_authority(false, &kind, false).is_ok());
        assert_eq!(
            validate_receive_authority(true, &kind, false).is_ok(),
            kind == WalletKind::SingleKey
        );
        assert!(validate_receive_authority(false, &kind, true).is_err());
    }
    for (source, command) in [
        (
            include_str!("../profile_commands.rs"),
            "pub async fn address_create",
        ),
        (
            include_str!("../multisig_setup_commands.rs"),
            "pub async fn multisig_address_create",
        ),
    ] {
        let body = source
            .split(command)
            .nth(1)
            .unwrap()
            .split("#[tauri::command]")
            .next()
            .unwrap();
        assert!(
            body.find("require_receive_authority").unwrap()
                < body.find("reveal_next_address").unwrap()
        );
        assert!(
            body.find("selected_wallet_id != expected_wallet_id")
                .unwrap()
                < body.find("reveal_next_address").unwrap()
        );
    }
}

#[test]
fn staging_pin_attempts_are_throttled_per_session_and_reset_on_success() {
    let state = AppState::default();
    let session = Uuid::new_v4();
    let other = Uuid::new_v4();
    let wrong: Result<Zeroizing<Vec<u8>>, SecureStoreError> =
        Err(SecureStoreError::InvalidCredential);

    for attempt in 0..4 {
        check_staging_auth_throttle(&state, session).unwrap_or_else(|error| {
            panic!("attempt {attempt} must not be rate limited: {}", error.code)
        });
        record_staging_attempt(&state, session, &wrong).unwrap();
    }
    record_staging_attempt(&state, session, &wrong).unwrap();
    let error = check_staging_auth_throttle(&state, session).unwrap_err();
    assert_eq!(error.code, "rate_limited");
    // Sessions are independent: another pairing session is unaffected.
    check_staging_auth_throttle(&state, other).unwrap();

    let ok: Result<Zeroizing<Vec<u8>>, SecureStoreError> = Ok(Zeroizing::new(vec![1]));
    record_staging_attempt(&state, session, &ok).unwrap();
    check_staging_auth_throttle(&state, session).unwrap();
}

#[test]
fn staging_pin_corruption_is_not_a_guessing_oracle() {
    let state = AppState::default();
    let session = Uuid::new_v4();
    for _ in 0..10 {
        let corrupt: Result<Zeroizing<Vec<u8>>, SecureStoreError> = Err(SecureStoreError::Corrupt);
        record_staging_attempt(&state, session, &corrupt).unwrap();
        check_staging_auth_throttle(&state, session).unwrap();
    }
}

struct HardwareKey {
    fingerprint: String,
    account_private: Xpriv,
    account_public: Xpub,
}

#[test]
fn coordination_sidecar_is_bound_to_the_exact_local_wallet_and_supported_version() {
    let (_, _, _, mut metadata) = coordinated_wallet();
    let id = Uuid::parse_str(&metadata.wallet_id).unwrap();
    let encoded = serde_json::to_string(&metadata).unwrap();
    assert_eq!(
        parse_coordination_metadata(&encoded, id).unwrap().wallet_id,
        id.to_string()
    );
    assert_eq!(
        parse_coordination_metadata(&encoded, Uuid::new_v4())
            .unwrap_err()
            .code,
        "wallet_policy_mismatch"
    );
    metadata.version = 2;
    assert_eq!(
        parse_coordination_metadata(&serde_json::to_string(&metadata).unwrap(), id)
            .unwrap_err()
            .code,
        "unsupported_coordination_version"
    );
    assert_eq!(
        parse_coordination_metadata("{", id).unwrap_err().code,
        "wallet_corrupt"
    );
}

struct TemporaryPairingDirectory(PathBuf);

impl TemporaryPairingDirectory {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("groot-mobile-pairing-lifecycle-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TemporaryPairingDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mobile_mnemonic() -> Mnemonic {
    Mnemonic::from_entropy(&[7_u8; 32]).unwrap()
}

fn hardware_keys() -> Vec<HardwareKey> {
    let secp = Secp256k1::new();
    let path = DerivationPath::from_str(multisig_account_path()).unwrap();
    [11_u8, 29]
        .into_iter()
        .map(|value| {
            let master = Xpriv::new_master(NetworkKind::Test, &[value; 32]).unwrap();
            let account_private = master.derive_priv(&secp, &path).unwrap();
            HardwareKey {
                fingerprint: master.fingerprint(&secp).to_string(),
                account_public: Xpub::from_priv(&secp, &account_private),
                account_private,
            }
        })
        .collect()
}

fn coordinated_wallet() -> (
    Mnemonic,
    Vec<HardwareKey>,
    MultisigWalletDto,
    CoordinationMetadata,
) {
    let mnemonic = mobile_mnemonic();
    let (mobile_fingerprint, _, mobile_xpub) = derive_mobile_account(&mnemonic).unwrap();
    let hardware = hardware_keys();
    let mut cosigners = vec![CosignerInput {
        id: format!("mobile-{mobile_fingerprint}"),
        label: "This phone".to_owned(),
        fingerprint: mobile_fingerprint.to_string(),
        xpub: mobile_xpub.to_string(),
        derivation_path: multisig_account_path().to_owned(),
        source: CosignerSource::Qr,
        device_type: Some(MOBILE_DEVICE_TYPE.to_owned()),
    }];
    cosigners.extend(
        hardware
            .iter()
            .enumerate()
            .map(|(index, key)| CosignerInput {
                id: format!("hardware-{index}"),
                label: format!("Hardware signer {}", index + 1),
                fingerprint: key.fingerprint.clone(),
                xpub: key.account_public.to_string(),
                derivation_path: multisig_account_path().to_owned(),
                source: CosignerSource::Virtual,
                device_type: Some("test-hardware".to_owned()),
            }),
    );
    let preview = PolicyInput {
        name: "Mobile coordinated wallet".to_owned(),
        threshold: 2,
        cosigners,
    }
    .preview()
    .unwrap();
    let wallet_id = Uuid::new_v4().to_string();
    let wallet = MultisigWalletDto {
        kind: "multisig".to_owned(),
        name: preview.name,
        threshold: preview.threshold,
        cosigners: preview.cosigners,
        external_descriptor: preview.external_descriptor,
        internal_descriptor: preview.internal_descriptor,
        created_at: "regtest".to_owned(),
        policy_type: "standard".to_owned(),
        recovery_template: None,
        spending_paths: vec![],
    };
    let coordination = CoordinationMetadata {
        version: 1,
        wallet_id,
        role: DeviceRole::MobileCosigner,
        mobile_signer_fingerprint: Some(mobile_fingerprint.to_string()),
        key_protection: "test-only".to_owned(),
        paired_at: 1,
        pairing_session_id: Some(Uuid::new_v4().to_string()),
    };
    (mnemonic, hardware, wallet, coordination)
}

fn mobile_public_wallet_record(wallet: &MultisigWalletDto) -> PublicWalletRecord {
    let mobile = wallet
        .cosigners
        .iter()
        .find(|signer| signer.device_type.as_deref() == Some(MOBILE_DEVICE_TYPE))
        .unwrap();
    let descriptor = DescriptorRecord::from_descriptor_pair(
        &wallet.external_descriptor,
        &wallet.internal_descriptor,
        &first_multisig_address(wallet).unwrap(),
    )
    .unwrap();
    PublicWalletRecord {
        version: 2,
        network: name().to_owned(),
        wallet_id: Uuid::new_v4().to_string(),
        wallet_name: wallet.name.clone(),
        role: DeviceRole::MobileCosigner,
        descriptor_record: descriptor.encode(),
        descriptor_checksum: descriptor_checksum(&wallet.external_descriptor).unwrap(),
        signers: wallet.cosigners.clone(),
        mobile_signer_fingerprint: Some(mobile.fingerprint.clone()),
        created_at: 1,
    }
}

#[test]
fn phone_recovery_requires_the_exact_words_and_complete_wallet_policy() {
    let (mnemonic, _, wallet, _) = coordinated_wallet();
    let record = mobile_public_wallet_record(&wallet);

    let restored = validate_mobile_wallet_record(record.clone(), &mnemonic).unwrap();
    assert_eq!(
        restored.wallet.external_descriptor,
        wallet.external_descriptor
    );
    assert_eq!(restored.wallet.cosigners, wallet.cosigners);

    let wrong_words = Mnemonic::from_entropy(&[19_u8; 32]).unwrap();
    assert_eq!(
        validate_mobile_wallet_record(record.clone(), &wrong_words)
            .unwrap_err()
            .code,
        "wallet_policy_mismatch"
    );

    let mut substituted = record;
    let mobile_index = substituted
        .signers
        .iter()
        .position(|signer| signer.device_type.as_deref() == Some(MOBILE_DEVICE_TYPE))
        .unwrap();
    let replacement_xpub = substituted.signers[(mobile_index + 1) % substituted.signers.len()]
        .xpub
        .clone();
    substituted.signers[mobile_index].xpub = replacement_xpub;
    assert_eq!(
        validate_mobile_wallet_record(substituted, &mnemonic)
            .unwrap_err()
            .code,
        "wallet_policy_mismatch"
    );
}

fn invitation(expires_at: u64) -> PairingInvitation {
    PairingInvitation {
        version: 1,
        session_id: Uuid::new_v4().to_string(),
        network: name().to_owned(),
        wallet_name: "Mobile coordinated wallet".to_owned(),
        threshold: 2,
        signer_count: 3,
        derivation_path: multisig_account_path().to_owned(),
        token: "00112233445566778899aabbccddeeff".to_owned(),
        expires_at,
    }
}

fn response_frames(invitation: &PairingInvitation) -> Vec<String> {
    let mnemonic = mobile_mnemonic();
    let (fingerprint, account, _) = derive_mobile_account(&mnemonic).unwrap();
    let record =
        KeyRecord::encode_signed(&invitation.token, fingerprint, &account, "This phone").unwrap();
    let envelope = EncryptedEnvelope {
        version: 1,
        session_id: invitation.session_id.clone(),
        encrypted_record: encrypt_bip129(&invitation.token, record.as_bytes()).unwrap(),
    };
    encode_coordination(
        CoordinationUrType::Bsms,
        &serde_json::to_vec(&envelope).unwrap(),
    )
    .unwrap()
}

#[test]
fn desktop_pairing_response_is_authenticated_expiring_single_use_and_memory_only() {
    let current_time = 1_000;
    let active_invitation = invitation(current_time + 60);
    let frames = response_frames(&active_invitation);
    let mut sessions = HashMap::from([(
        active_invitation.session_id.clone(),
        PendingDesktopPairing {
            invitation: active_invitation,
            accepted_signer: None,
        },
    )]);

    let signer = accept_desktop_response(&mut sessions, &frames, current_time).unwrap();
    assert_eq!(signer.label, "This phone");
    assert_eq!(signer.device_type.as_deref(), Some(MOBILE_DEVICE_TYPE));
    assert_eq!(
        accept_desktop_response(&mut sessions, &frames, current_time)
            .unwrap_err()
            .code,
        "pairing_replay"
    );

    let expired = invitation(current_time);
    let expired_frames = response_frames(&expired);
    sessions.insert(
        expired.session_id.clone(),
        PendingDesktopPairing {
            invitation: expired,
            accepted_signer: None,
        },
    );
    assert_eq!(
        accept_desktop_response(&mut sessions, &expired_frames, current_time)
            .unwrap_err()
            .code,
        "pairing_session_not_found"
    );

    let restarted = HashMap::new();
    let mut restarted = restarted;
    assert_eq!(
        accept_desktop_response(&mut restarted, &frames, current_time)
            .unwrap_err()
            .code,
        "pairing_session_not_found"
    );
}

#[test]
fn desktop_pairing_rejects_a_response_authenticated_with_another_invitation() {
    let current_time = 1_000;
    let expected = invitation(current_time + 60);
    let mut substituted = expected.clone();
    substituted.token = "ffeeddccbbaa99887766554433221100".to_owned();
    let frames = response_frames(&substituted);
    let mut sessions = HashMap::from([(
        expected.session_id.clone(),
        PendingDesktopPairing {
            invitation: expected,
            accepted_signer: None,
        },
    )]);
    assert_eq!(
        accept_desktop_response(&mut sessions, &frames, current_time)
            .unwrap_err()
            .code,
        "pairing_authentication_failed"
    );
    assert!(sessions
        .values()
        .all(|pending| pending.accepted_signer.is_none()));
}

#[test]
fn interrupted_mobile_pairing_restores_or_cleans_from_the_committed_session_set() {
    let directory = TemporaryPairingDirectory::new();
    let wallets = TemporaryPairingDirectory::new();
    let resumable = Uuid::new_v4().to_string();
    let committed = Uuid::new_v4().to_string();
    let committed_active = Uuid::new_v4().to_string();
    let resumable_wallet = Uuid::new_v4();
    let committed_wallet = Uuid::new_v4();
    let committed_active_wallet = Uuid::new_v4();
    let temporary = Uuid::new_v4().to_string();
    let orphan = wallets.0.join(resumable_wallet.to_string());
    fs::create_dir(&orphan).unwrap();
    fs::write(orphan.join("wallet.sqlite"), b"partial profile").unwrap();
    fs::write(
        consuming_mobile_secret_path_in(&directory.0, &resumable, resumable_wallet).unwrap(),
        b"resumable encrypted stage",
    )
    .unwrap();
    fs::write(
        consuming_mobile_secret_path_in(&directory.0, &committed, committed_wallet).unwrap(),
        b"committed encrypted stage",
    )
    .unwrap();
    fs::write(
        pending_mobile_secret_path_in(&directory.0, &committed_active).unwrap(),
        b"committed active stage",
    )
    .unwrap();
    fs::write(
        directory.0.join(format!(".secure-{temporary}.tmp")),
        b"interrupted atomic write",
    )
    .unwrap();

    reconcile_mobile_pairing_directory(
        &directory.0,
        &wallets.0,
        &HashSet::from([committed_wallet, committed_active_wallet]),
        &HashSet::from([
            (committed.clone(), committed_wallet),
            (committed_active.clone(), committed_active_wallet),
        ]),
    )
    .unwrap();

    assert_eq!(
        fs::read(pending_mobile_secret_path_in(&directory.0, &resumable).unwrap()).unwrap(),
        b"resumable encrypted stage"
    );
    assert!(!orphan.exists());
    assert!(
        !consuming_mobile_secret_path_in(&directory.0, &resumable, resumable_wallet)
            .unwrap()
            .exists()
    );
    assert!(
        !consuming_mobile_secret_path_in(&directory.0, &committed, committed_wallet)
            .unwrap()
            .exists()
    );
    assert!(
        !pending_mobile_secret_path_in(&directory.0, &committed_active)
            .unwrap()
            .exists()
    );
    assert!(!directory
        .0
        .join(format!(".secure-{temporary}.tmp"))
        .exists());
    assert_eq!(
        active_mobile_pairing_sessions(&directory.0).unwrap(),
        vec![resumable]
    );
}

#[test]
fn repeated_mobile_invitation_preserves_the_staged_key() {
    let directory = TemporaryPairingDirectory::new();
    let session = Uuid::new_v4().to_string();
    let path = pending_mobile_secret_path_in(&directory.0, &session).unwrap();
    fs::write(&path, b"existing encrypted stage").unwrap();
    assert_eq!(
        coordination_mobile_accept(
            format!(r#"{{"version":1,"sessionId":"{session}"}}"#),
            "Synthetic pending phone".to_owned(),
            "synthetic-pending-pin".to_owned(),
        )
        .unwrap_err()
        .code,
        "unsupported_operation"
    );
    assert_eq!(fs::read(&path).unwrap(), b"existing encrypted stage");
    assert_eq!(
        active_mobile_pairing_sessions(&directory.0).unwrap(),
        [session]
    );
}

#[test]
fn mobile_pairing_cancel_is_idempotent_bounded_and_removes_either_lifecycle_state() {
    let directory = TemporaryPairingDirectory::new();
    let active = Uuid::new_v4().to_string();
    let consuming = Uuid::new_v4().to_string();
    let consuming_wallet = Uuid::new_v4();
    fs::write(
        pending_mobile_secret_path_in(&directory.0, &active).unwrap(),
        b"active",
    )
    .unwrap();
    fs::write(
        consuming_mobile_secret_path_in(&directory.0, &consuming, consuming_wallet).unwrap(),
        b"consuming",
    )
    .unwrap();

    cancel_mobile_pairing_storage(&directory.0, &active).unwrap();
    cancel_mobile_pairing_storage(&directory.0, &active).unwrap();
    cancel_mobile_pairing_storage(&directory.0, &consuming).unwrap();
    assert!(active_mobile_pairing_sessions(&directory.0)
        .unwrap()
        .is_empty());
    assert_eq!(
        cancel_mobile_pairing_storage(&directory.0, "../wallet")
            .unwrap_err()
            .code,
        "invalid_coordination_payload"
    );
}

#[test]
fn conflicting_mobile_pairing_recovery_files_fail_without_mutation() {
    let directory = TemporaryPairingDirectory::new();
    let wallets = TemporaryPairingDirectory::new();
    let session_id = Uuid::new_v4().to_string();
    let wallet_id = Uuid::new_v4();
    let active = pending_mobile_secret_path_in(&directory.0, &session_id).unwrap();
    let consuming = consuming_mobile_secret_path_in(&directory.0, &session_id, wallet_id).unwrap();
    fs::write(&active, b"active").unwrap();
    fs::write(&consuming, b"consuming").unwrap();

    assert_eq!(
        reconcile_mobile_pairing_directory(
            &directory.0,
            &wallets.0,
            &HashSet::new(),
            &HashSet::new(),
        )
        .unwrap_err()
        .code,
        "wallet_corrupt"
    );
    assert_eq!(fs::read(active).unwrap(), b"active");
    assert_eq!(fs::read(consuming).unwrap(), b"consuming");
}

#[test]
fn consuming_pairing_cannot_claim_an_unrelated_registered_wallet() {
    let directory = TemporaryPairingDirectory::new();
    let wallets = TemporaryPairingDirectory::new();
    let session_id = Uuid::new_v4().to_string();
    let wallet_id = Uuid::new_v4();
    let consuming = consuming_mobile_secret_path_in(&directory.0, &session_id, wallet_id).unwrap();
    fs::write(&consuming, b"consuming").unwrap();

    assert_eq!(
        reconcile_mobile_pairing_directory(
            &directory.0,
            &wallets.0,
            &HashSet::from([wallet_id]),
            &HashSet::new(),
        )
        .unwrap_err()
        .code,
        "wallet_corrupt"
    );
    assert_eq!(fs::read(consuming).unwrap(), b"consuming");
}

#[test]
fn staged_mobile_response_is_recreated_exactly_after_restart() {
    for backup_verified in [false, true] {
        let invitation = invitation(1_900);
        let staged = PendingMobileSecret {
            version: 1,
            invitation: invitation.clone(),
            mnemonic: Zeroizing::new(mobile_mnemonic().to_string()),
            signer_label: "Recovered phone session".to_owned(),
            backup_verified,
            awaiting_final_policy: true,
        };
        let first = pairing_response_from_staged(&staged).unwrap();
        let encoded = serde_json::to_vec(&staged).unwrap();
        let reopened: PendingMobileSecret = serde_json::from_slice(&encoded).unwrap();
        let second = pairing_response_from_staged(&reopened).unwrap();
        assert_eq!(first.session_id, second.session_id);
        assert_eq!(first.fingerprint, second.fingerprint);
        assert_eq!(first.xpub_checksum, second.xpub_checksum);
        assert_eq!(first.comparison_code, second.comparison_code);
        assert_eq!(first.frames, second.frames);
        assert_eq!(first.backup_verified, backup_verified);
        assert_eq!(second.backup_verified, backup_verified);
        assert!(first.awaiting_final_policy);
        assert!(second.awaiting_final_policy);
    }
}

fn backup_pending_stage(
    state: &AppState,
    directory: &Path,
    session_id: &str,
    credential: Zeroizing<String>,
    present: impl FnOnce(&str) -> Result<native_backup::BackupOutcome, String>,
) -> ApiResult<PendingMobileBackupDto> {
    let expected_epoch = *state.wallet_command_epoch.lock().unwrap();
    pending_mobile_backup_with(
        state,
        directory,
        session_id,
        expected_epoch,
        credential,
        present,
    )
}

fn pending_backup_stage(invitation: PairingInvitation) -> PendingMobileSecret {
    PendingMobileSecret {
        version: 1,
        invitation,
        mnemonic: Zeroizing::new(mobile_mnemonic().to_string()),
        signer_label: "Existing staged phone".to_owned(),
        backup_verified: false,
        awaiting_final_policy: true,
    }
}

fn store_pending_backup_fixture(directory: &Path, session_id: &str, payload: &[u8]) -> PathBuf {
    let path = pending_mobile_secret_path_in(directory, session_id).unwrap();
    secure_store::store(
        &path,
        payload,
        "existing-stage-pin",
        wallet_secret_context(staging_session_uuid(session_id).unwrap()),
    )
    .unwrap();
    path
}

#[test]
fn pending_mobile_backup_recovers_the_exact_expired_staged_key_after_restart_without_a_profile() {
    let directory = TemporaryPairingDirectory::new();
    let staged = pending_backup_stage(invitation(1));
    assert!(staged.invitation.validate(now()).is_err());
    let session = staged.invitation.session_id.clone();
    let path = store_pending_backup_fixture(
        &directory.0,
        &session,
        &serde_json::to_vec(&staged).unwrap(),
    );
    let draft = directory.0.join("multisig-setup-draft.json");
    fs::write(&draft, b"existing public draft remains untouched").unwrap();
    let before = fs::read(&path).unwrap();
    let expected = derive_mobile_account(&mobile_mnemonic()).unwrap();
    let unrelated = Mnemonic::from_entropy(&[19_u8; 32]).unwrap();
    let unrelated_fingerprint = derive_mobile_account(&unrelated).unwrap().0;

    // A fresh AppState has no selected/unlocked wallet or desktop RAM session.
    // Reopening the same authenticated envelope after restart yields its key.
    for _ in 0..2 {
        let state = AppState::default();
        assert!(state.desktop_pairings.lock().unwrap().is_empty());
        assert!(state
            .authenticated_software_descriptors
            .lock()
            .unwrap()
            .is_empty());
        let result = backup_pending_stage(
            &state,
            &directory.0,
            &session,
            Zeroizing::new("existing-stage-pin".to_owned()),
            |words| {
                assert!(state.operations.try_lock().is_err());
                assert!(state.metadata_operations.try_lock().is_err());
                let actual = Mnemonic::parse(words).unwrap();
                assert_eq!(actual.word_count(), 24);
                assert_eq!(actual, mobile_mnemonic());
                let account = derive_mobile_account(&actual).unwrap();
                assert_eq!(account.0, expected.0);
                assert_eq!(account.2, expected.2);
                assert_ne!(account.0, unrelated_fingerprint);
                Ok(native_backup::BackupOutcome {
                    cancelled: false,
                    verified: true,
                })
            },
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            serde_json::json!({ "cancelled": false, "verified": true })
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(
            fs::read(&draft).unwrap(),
            b"existing public draft remains untouched"
        );
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 2);
    }
}

#[test]
fn pending_mobile_backup_cancellation_and_native_errors_preserve_the_key_and_retry() {
    let directory = TemporaryPairingDirectory::new();
    let staged = pending_backup_stage(invitation(1));
    let session = staged.invitation.session_id.clone();
    let path = store_pending_backup_fixture(
        &directory.0,
        &session,
        &serde_json::to_vec(&staged).unwrap(),
    );
    let before = fs::read(&path).unwrap();
    let state = AppState::default();
    for outcome in [
        native_backup::BackupOutcome {
            cancelled: true,
            verified: false,
        },
        native_backup::BackupOutcome {
            cancelled: false,
            verified: false,
        },
    ] {
        let result = backup_pending_stage(
            &state,
            &directory.0,
            &session,
            Zeroizing::new("existing-stage-pin".to_owned()),
            |_| Ok(outcome),
        )
        .unwrap();
        assert_eq!(result.cancelled, outcome.cancelled);
        assert_eq!(result.verified, outcome.verified);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    let error = backup_pending_stage(
        &state,
        &directory.0,
        &session,
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| Err("synthetic native sheet failure".to_owned()),
    )
    .unwrap_err();
    assert_eq!(error.code, "internal_error");
    assert_eq!(fs::read(&path).unwrap(), before);
    let retried = backup_pending_stage(
        &state,
        &directory.0,
        &session,
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| {
            Ok(native_backup::BackupOutcome {
                cancelled: false,
                verified: true,
            })
        },
    )
    .unwrap();
    assert!(retried.verified);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
}

#[test]
fn pending_mobile_backup_authenticates_and_throttles_before_any_native_presentation() {
    let directory = TemporaryPairingDirectory::new();
    let staged = pending_backup_stage(invitation(1));
    let session = staged.invitation.session_id.clone();
    let path = store_pending_backup_fixture(
        &directory.0,
        &session,
        &serde_json::to_vec(&staged).unwrap(),
    );
    let before = fs::read(&path).unwrap();
    let state = AppState::default();
    for _ in 0..5 {
        let error = backup_pending_stage(
            &state,
            &directory.0,
            &session,
            Zeroizing::new("wrong-stage-pin".to_owned()),
            |_| panic!("wrong PIN must not reach native presentation"),
        )
        .unwrap_err();
        assert_eq!(error.code, "invalid_credential");
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    let error = backup_pending_stage(
        &state,
        &directory.0,
        &session,
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| panic!("throttled PIN must not reach native presentation"),
    )
    .unwrap_err();
    assert_eq!(error.code, "rate_limited");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn pending_mobile_backup_binds_both_envelope_context_and_decrypted_session_identity() {
    let directory = TemporaryPairingDirectory::new();
    let staged = pending_backup_stage(invitation(1));
    let original = staged.invitation.session_id.clone();
    let path = store_pending_backup_fixture(
        &directory.0,
        &original,
        &serde_json::to_vec(&staged).unwrap(),
    );
    let before = fs::read(&path).unwrap();
    let other = Uuid::new_v4().to_string();
    let swapped = pending_mobile_secret_path_in(&directory.0, &other).unwrap();
    fs::copy(&path, &swapped).unwrap();
    let state = AppState::default();
    let error = backup_pending_stage(
        &state,
        &directory.0,
        &other,
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| panic!("a swapped encrypted envelope must not reach the native sheet"),
    )
    .unwrap_err();
    assert_eq!(error.code, "invalid_credential");
    assert_eq!(fs::read(&swapped).unwrap(), before);

    // Even an authenticated legacy/unbound payload must identify this session.
    let mismatched =
        store_pending_backup_fixture(&directory.0, &other, &serde_json::to_vec(&staged).unwrap());
    let mismatch_before = fs::read(&mismatched).unwrap();
    let error = backup_pending_stage(
        &state,
        &directory.0,
        &other,
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| panic!("decrypted session mismatch must not reach the native sheet"),
    )
    .unwrap_err();
    assert_eq!(error.code, "wallet_corrupt");
    assert_eq!(fs::read(&mismatched).unwrap(), mismatch_before);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn pending_mobile_backup_rejects_a_lock_or_selection_change_while_queued() {
    let directory = TemporaryPairingDirectory::new();
    let staged = pending_backup_stage(invitation(1));
    let session = staged.invitation.session_id.clone();
    let path = store_pending_backup_fixture(
        &directory.0,
        &session,
        &serde_json::to_vec(&staged).unwrap(),
    );
    let before = fs::read(&path).unwrap();
    let state = AppState::default();
    let initiated_epoch = *state.wallet_command_epoch.lock().unwrap();
    invalidate_wallet_command_context(&state).unwrap();
    let error = pending_mobile_backup_with(
        &state,
        &directory.0,
        &session,
        initiated_epoch,
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| panic!("a stale queued reveal must not reach the native sheet"),
    )
    .unwrap_err();
    assert_eq!(error.code, "wallet_selection_changed");
    assert_eq!(fs::read(&path).unwrap(), before);
    // A new explicit request remains possible using the same encrypted key.
    assert!(
        !backup_pending_stage(
            &state,
            &directory.0,
            &session,
            Zeroizing::new("existing-stage-pin".to_owned()),
            |_| Ok(native_backup::BackupOutcome {
                cancelled: false,
                verified: false
            }),
        )
        .unwrap()
        .cancelled
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn pending_mobile_backup_rejects_invalid_saved_records_without_rewriting_them() {
    let directory = TemporaryPairingDirectory::new();
    let staged = pending_backup_stage(invitation(1));
    let session = staged.invitation.session_id.clone();
    let valid = serde_json::to_value(&staged).unwrap();
    for (field, value, expected) in [
        ("version", serde_json::json!(2), "wallet_corrupt"),
        (
            "mnemonic",
            serde_json::json!("not valid recovery words"),
            "wallet_corrupt",
        ),
        (
            "mnemonic",
            serde_json::json!(Mnemonic::from_entropy(&[3_u8; 16]).unwrap().to_string()),
            "wallet_corrupt",
        ),
        ("unknownField", serde_json::json!(true), "wallet_corrupt"),
        ("network", serde_json::json!("mainnet"), "wrong_network"),
        (
            "invitationVersion",
            serde_json::json!(2),
            "unsupported_coordination_version",
        ),
    ] {
        let mut payload = valid.clone();
        match field {
            "network" => payload["invitation"]["network"] = value,
            "invitationVersion" => payload["invitation"]["version"] = value,
            _ => payload[field] = value,
        }
        let path = store_pending_backup_fixture(
            &directory.0,
            &session,
            &serde_json::to_vec(&payload).unwrap(),
        );
        let before = fs::read(&path).unwrap();
        let error = backup_pending_stage(
            &AppState::default(),
            &directory.0,
            &session,
            Zeroizing::new("existing-stage-pin".to_owned()),
            |_| panic!("invalid saved record must not reach native presentation"),
        )
        .unwrap_err();
        assert_eq!(error.code, expected, "{field}");
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn pending_mobile_backup_rejects_untrusted_paths_and_missing_keys_before_presentation() {
    let directory = TemporaryPairingDirectory::new();
    let state = AppState::default();
    for session in ["", "../outside", "/absolute", "not-a-uuid"] {
        let error = backup_pending_stage(
            &state,
            &directory.0,
            session,
            Zeroizing::new("existing-stage-pin".to_owned()),
            |_| panic!("invalid session must not reach native presentation"),
        )
        .unwrap_err();
        assert_eq!(error.code, "invalid_coordination_payload");
    }
    let error = backup_pending_stage(
        &state,
        &directory.0,
        &Uuid::new_v4().to_string(),
        Zeroizing::new("existing-stage-pin".to_owned()),
        |_| panic!("missing key must not reach native presentation"),
    )
    .unwrap_err();
    assert_eq!(error.code, "secure_storage_unavailable");
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 0);
}

#[test]
fn staged_mobile_response_defaults_legacy_pairings_to_the_response_step() {
    let legacy = serde_json::json!({
        "version": 1,
        "invitation": invitation(1_900),
        "mnemonic": mobile_mnemonic().to_string(),
        "signerLabel": "Legacy phone session",
        "backupVerified": true
    });
    let reopened: PendingMobileSecret = serde_json::from_value(legacy).unwrap();
    assert!(!reopened.awaiting_final_policy);
}

#[test]
fn final_wallet_record_reports_an_incompatible_protocol_version() {
    let error = decode_public_wallet_record(br#"{"version":1}"#).unwrap_err();
    assert_eq!(error.code, "unsupported_coordination_version");
}

#[test]
fn decoded_invitation_exposes_the_same_comparison_code_as_desktop() {
    let invitation = invitation(now().saturating_add(60));
    let frames = encode_coordination(
        CoordinationUrType::Invitation,
        &serde_json::to_vec(&invitation).unwrap(),
    )
    .unwrap();

    let decoded = coordination_decode_invitation(frames).unwrap();
    assert_eq!(decoded.comparison_code, comparison_code(&invitation));
    assert_eq!(
        serde_json::from_str::<PairingInvitation>(&decoded.invitation_json).unwrap(),
        invitation
    );
}

fn regtest_dir() -> PathBuf {
    std::env::var_os("GROOT_REGTEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.regtest"))
}

fn rpc() -> Client {
    let port = std::env::var("GROOT_RPC_PORT").unwrap_or_else(|_| "18443".to_owned());
    let (username, password) = Auth::CookieFile(regtest_dir().join("regtest/.cookie"))
        .get_user_pass()
        .expect("read isolated Regtest cookie");
    let mut builder = jsonrpc::minreq_http::MinreqHttpTransport::builder()
        .url(&format!("http://127.0.0.1:{port}"))
        .expect("Regtest RPC URL");
    if let Some(username) = username {
        builder = builder.basic_auth(username, password);
    }
    Client::from_jsonrpc(jsonrpc::Client::with_transport(builder.build()))
}

fn sync(wallet: &mut PersistedWallet<Connection>, db: &mut Connection, rpc: Arc<Client>) {
    let mut emitter = Emitter::new(
        rpc,
        wallet.latest_checkpoint(),
        0,
        wallet
            .transactions()
            .filter(|transaction| transaction.chain_position.is_unconfirmed()),
    );
    while let Some(block) = emitter.next_block().expect("next Regtest block") {
        wallet
            .apply_block_connected_to(&block.block, block.block_height(), block.connected_to())
            .expect("connect Regtest block");
        wallet.persist(db).expect("persist Regtest block");
    }
    let mempool = emitter.mempool().expect("Regtest mempool");
    wallet.apply_evicted_txs(mempool.evicted);
    wallet.apply_unconfirmed_txs(mempool.update);
    wallet.persist(db).expect("persist Regtest mempool");
}

fn hardware_sign(wallet: &MultisigWalletDto, key: &HardwareKey, psbt: &Psbt) -> Psbt {
    let private = key.account_private.to_string();
    let external = descriptor_without_checksum(&wallet.external_descriptor)
        .unwrap()
        .replacen(
            &format!("]{}", key.account_public),
            &format!("]{private}"),
            1,
        );
    let internal = descriptor_without_checksum(&wallet.internal_descriptor)
        .unwrap()
        .replacen(
            &format!("]{}", key.account_public),
            &format!("]{private}"),
            1,
        );
    let signer = Wallet::create(external, internal)
        .network(Network::Regtest)
        .create_wallet_no_persist()
        .unwrap();
    let mut returned = psbt.clone();
    assert!(!signer
        .sign(
            &mut returned,
            SignOptions {
                trust_witness_utxo: true,
                try_finalize: false,
                ..SignOptions::default()
            },
        )
        .unwrap());
    returned
}

fn mobile_signing_fixture() -> (Mnemonic, MultisigWalletDto, CoordinationMetadata, Psbt) {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, OutPoint, ScriptBuf, Sequence,
        Transaction, TxIn, TxOut, Witness,
    };

    let (mnemonic, hardware, metadata, coordination) = coordinated_wallet();
    let mut coordinator = Wallet::create(
        metadata.external_descriptor.clone(),
        metadata.internal_descriptor.clone(),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive = coordinator.reveal_next_address(KeychainKind::External);
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([61_u8; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(150_000),
            script_pubkey: receive.address.script_pubkey(),
        }],
    };
    coordinator.apply_unconfirmed_txs([(funding, 1)]);

    let secp = Secp256k1::new();
    let destination_key = hardware[0]
        .account_private
        .derive_priv(&secp, &DerivationPath::from_str("m/0/7").unwrap())
        .unwrap();
    let destination = Address::p2wpkh(
        &bdk_wallet::bitcoin::CompressedPublicKey(destination_key.private_key.public_key(&secp)),
        Network::Regtest,
    );
    let mut builder = coordinator.build_tx();
    builder
        .add_recipient(destination.script_pubkey(), Amount::from_sat(50_000))
        .fee_rate(FeeRate::from_sat_per_vb(2).unwrap());
    let unsigned = builder.finish().unwrap();
    (mnemonic, metadata, coordination, unsigned)
}

#[test]
fn mobile_signing_adds_only_the_expected_signatures_without_private_descriptors() {
    let (mnemonic, metadata, coordination, unsigned) = mobile_signing_fixture();
    let encoded = encode_psbt(&unsigned);
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();

    let signed = sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).unwrap();
    let returned = decode_psbt(&signed.signed_psbt).unwrap();
    let mobile_fingerprint =
        Fingerprint::from_str(coordination.mobile_signer_fingerprint.as_deref().unwrap()).unwrap();
    assert!(returned.inputs.iter().all(|input| {
        input.partial_sigs.len() == 1
            && input.partial_sigs.keys().all(|public_key| {
                input
                    .bip32_derivation
                    .get(&public_key.inner)
                    .is_some_and(|(fingerprint, _)| *fingerprint == mobile_fingerprint)
            })
    }));
    assert!(returned.inputs.iter().all(|input| {
        input
            .partial_sigs
            .values()
            .all(|signature| signature.sighash_type == bdk_wallet::bitcoin::EcdsaSighashType::All)
    }));
}

fn mobile_approval_fixture() -> (
    Mnemonic,
    Vec<HardwareKey>,
    MultisigWalletDto,
    CoordinationMetadata,
    Psbt,
) {
    use bdk_wallet::{
        bitcoin::{
            absolute::LockTime, hashes::Hash, transaction::Version, CompressedPublicKey, PublicKey,
            ScriptBuf, Sequence, TxOut, Witness,
        },
        miniscript::psbt::PsbtInputExt,
    };

    let (mnemonic, hardware, metadata, coordination) = coordinated_wallet();
    let wallet = Wallet::create(
        metadata.external_descriptor.clone(),
        metadata.internal_descriptor.clone(),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let mut tx_inputs = Vec::new();
    let mut inputs = Vec::new();
    for (position, (keychain, index)) in [(KeychainKind::External, 0), (KeychainKind::Internal, 2)]
        .into_iter()
        .enumerate()
    {
        let previous = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint::new(Txid::from_byte_array([80 + position as u8; 32]), 0),
                script_sig: ScriptBuf::new(),
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: Witness::new(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(150_000),
                script_pubkey: wallet.peek_address(keychain, index).address.script_pubkey(),
            }],
        };
        tx_inputs.push(TxIn {
            previous_output: OutPoint::new(previous.compute_txid(), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        });
        let mut input = bdk_wallet::bitcoin::psbt::Input::default();
        input
            .update_with_descriptor_unchecked(
                &wallet
                    .public_descriptor(keychain)
                    .at_derivation_index(index)
                    .unwrap(),
            )
            .unwrap();
        input.witness_utxo = Some(previous.output[0].clone());
        input.non_witness_utxo = Some(previous);
        inputs.push(input);
    }
    let destination = Address::p2wpkh(
        &CompressedPublicKey(
            PublicKey::from_str(
                "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
            )
            .unwrap()
            .inner,
        ),
        Network::Regtest,
    );
    let mut psbt = Psbt::from_unsigned_tx(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: tx_inputs,
        output: vec![TxOut {
            value: Amount::from_sat(299_000),
            script_pubkey: destination.script_pubkey(),
        }],
    })
    .unwrap();
    psbt.inputs = inputs;
    (mnemonic, hardware, metadata, coordination, psbt)
}

fn mobile_approval_sign_input(
    psbt: &mut Psbt,
    index: usize,
    secret: &bdk_wallet::bitcoin::secp256k1::SecretKey,
    public: bdk_wallet::bitcoin::PublicKey,
) {
    let secp = Secp256k1::new();
    let mut cache = bdk_wallet::bitcoin::sighash::SighashCache::new(&psbt.unsigned_tx);
    let (message, sighash_type) = psbt.sighash_ecdsa(index, &mut cache).unwrap();
    psbt.inputs[index].partial_sigs.insert(
        public,
        bdk_wallet::bitcoin::ecdsa::Signature {
            signature: secp.sign_ecdsa(&message, secret),
            sighash_type,
        },
    );
}

fn mobile_approval_forge_key(psbt: &mut Psbt, index: usize, fingerprint: Fingerprint) {
    let input = &mut psbt.inputs[index];
    let (original_key, origin) = input
        .bip32_derivation
        .iter()
        .find(|(_, (owner, _))| *owner == fingerprint)
        .map(|(key, origin)| (*key, origin.clone()))
        .unwrap();
    input.bip32_derivation.remove(&original_key);
    input.partial_sigs.clear();
    let secret = bdk_wallet::bitcoin::secp256k1::SecretKey::from_slice(&[71; 32]).unwrap();
    let public = bdk_wallet::bitcoin::PublicKey::new(secret.public_key(&Secp256k1::new()));
    input.bip32_derivation.insert(public.inner, origin);
    mobile_approval_sign_input(psbt, index, &secret, public);
}

#[test]
fn mobile_approval_rejects_unrelated_keys_claiming_registered_fingerprints() {
    let (_, hardware, metadata, coordination, mut psbt) = mobile_approval_fixture();
    let claimed = Fingerprint::from_str(&hardware[0].fingerprint).unwrap();
    for index in 0..psbt.inputs.len() {
        mobile_approval_forge_key(&mut psbt, index, claimed);
    }
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&psbt))
            .err()
            .map(|error| error.code),
        Some("unknown_signer")
    );
}

#[test]
fn mobile_approval_rejects_a_forged_key_on_a_later_input() {
    let (_, hardware, metadata, coordination, unsigned) = mobile_approval_fixture();
    let mut psbt = hardware_sign(&metadata, &hardware[0], &unsigned);
    mobile_approval_forge_key(
        &mut psbt,
        1,
        Fingerprint::from_str(&hardware[0].fingerprint).unwrap(),
    );
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&psbt))
            .err()
            .map(|error| error.code),
        Some("unknown_signer")
    );
}

#[test]
fn mobile_approval_rejects_missing_or_substituted_policy_origins() {
    let (_, hardware, metadata, coordination, unsigned) = mobile_approval_fixture();
    let signed = hardware_sign(&metadata, &hardware[0], &unsigned);
    let public = *signed.inputs[0].partial_sigs.keys().next().unwrap();
    let origin = signed.inputs[0].bip32_derivation[&public.inner].clone();
    let alternate = Fingerprint::from_str(&hardware[1].fingerprint).unwrap();
    let paths = [
        format!("{}/1/0", multisig_account_path()),
        format!("{}/0/1", multisig_account_path()),
        format!("{}/0/0'", multisig_account_path()),
    ];
    let mut origins = vec![None, Some((alternate, origin.1))];
    origins.extend(
        paths
            .iter()
            .map(|path| Some((origin.0, DerivationPath::from_str(path).unwrap()))),
    );
    for replacement in origins {
        let mut psbt = signed.clone();
        if let Some(replacement) = replacement {
            psbt.inputs[0]
                .bip32_derivation
                .insert(public.inner, replacement);
        } else {
            psbt.inputs[0].bip32_derivation.remove(&public.inner);
        }
        assert_eq!(
            review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&psbt))
                .err()
                .map(|error| error.code),
            Some("unknown_signer")
        );
    }
}

#[test]
fn mobile_approval_counts_genuine_signers_on_every_receive_and_change_input() {
    let (mnemonic, hardware, metadata, coordination, unsigned) = mobile_approval_fixture();
    let review = review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&unsigned)).unwrap();
    assert!(review.already_signed_by.is_empty());
    for key in &hardware {
        let signed = hardware_sign(&metadata, key, &unsigned);
        let review =
            review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&signed)).unwrap();
        assert_eq!(review.already_signed_by, vec![key.fingerprint.clone()]);
    }
    let signed = sign_mobile_psbt_for(
        &metadata,
        &mnemonic,
        &encode_psbt(&unsigned),
        review.revision_id,
    )
    .unwrap();
    let review = review_mobile_psbt_for(&metadata, &coordination, &signed.signed_psbt).unwrap();
    assert_eq!(
        review.already_signed_by,
        vec![coordination.mobile_signer_fingerprint.unwrap()]
    );
}

#[test]
fn mobile_approval_does_not_union_signers_across_different_inputs() {
    let (_, hardware, metadata, coordination, unsigned) = mobile_approval_fixture();
    let mut first = hardware_sign(&metadata, &hardware[0], &unsigned);
    let second = hardware_sign(&metadata, &hardware[1], &unsigned);
    first.inputs[1].partial_sigs.clear();
    let review = review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&first)).unwrap();
    assert!(review.already_signed_by.is_empty());
    first.inputs[1].partial_sigs = second.inputs[1].partial_sigs.clone();
    let review = review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&first)).unwrap();
    assert!(review.already_signed_by.is_empty());
}

#[test]
fn mobile_approval_accepts_unsigned_and_partial_inputs_with_only_needed_origins() {
    let (mnemonic, _, metadata, coordination, mut unsigned) = mobile_approval_fixture();
    let phone =
        Fingerprint::from_str(coordination.mobile_signer_fingerprint.as_deref().unwrap()).unwrap();
    for input in &mut unsigned.inputs {
        input
            .bip32_derivation
            .retain(|_, (owner, _)| *owner == phone);
    }
    let encoded = encode_psbt(&unsigned);
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
    assert!(review.already_signed_by.is_empty());
    let mut incomplete = unsigned.clone();
    for input in &mut incomplete.inputs {
        input.witness_script = None;
    }
    assert!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&incomplete))
            .unwrap()
            .already_signed_by
            .is_empty()
    );
    let signed = sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).unwrap();
    let review = review_mobile_psbt_for(&metadata, &coordination, &signed.signed_psbt).unwrap();
    assert_eq!(review.already_signed_by, vec![phone.to_string()]);
}

#[test]
fn mobile_approval_rejects_signatures_over_a_noncanonical_witness_script() {
    let (_, hardware, metadata, coordination, mut psbt) = mobile_approval_fixture();
    let secret = hardware[0]
        .account_private
        .derive_priv(
            &Secp256k1::new(),
            &DerivationPath::from_str("m/0/0").unwrap(),
        )
        .unwrap()
        .private_key;
    let public = bdk_wallet::bitcoin::PublicKey::new(secret.public_key(&Secp256k1::new()));
    psbt.inputs[0].witness_script = psbt.inputs[1].witness_script.clone();
    mobile_approval_sign_input(&mut psbt, 0, &secret, public);
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&psbt))
            .err()
            .map(|error| error.code),
        Some("proposal_mismatch")
    );
}

#[test]
fn mobile_approval_requires_a_valid_signature_after_policy_identity_matches() {
    let (_, hardware, metadata, coordination, unsigned) = mobile_approval_fixture();
    let mut psbt = hardware_sign(&metadata, &hardware[0], &unsigned);
    let public = *psbt.inputs[0].partial_sigs.keys().next().unwrap();
    let wrong_secret = bdk_wallet::bitcoin::secp256k1::SecretKey::from_slice(&[72; 32]).unwrap();
    mobile_approval_sign_input(&mut psbt, 0, &wrong_secret, public);
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&psbt))
            .err()
            .map(|error| error.code),
        Some("invalid_signature")
    );
}

#[test]
#[ignore = "requires the isolated Bitcoin Core regtest harness"]
fn funded_mobile_cosigner_round_trip_reviews_merges_finalizes_and_broadcasts() {
    assert!(std::env::var_os("GROOT_RUN_REGTEST").is_some());
    let (mnemonic, hardware, metadata, coordination) = coordinated_wallet();
    let mut db = Connection::open_in_memory().unwrap();
    let mut coordinator = Wallet::create(
        metadata.external_descriptor.clone(),
        metadata.internal_descriptor.clone(),
    )
    .network(Network::Regtest)
    .create_wallet(&mut db)
    .unwrap();
    let receive = coordinator.reveal_next_address(KeychainKind::External);
    coordinator.persist(&mut db).unwrap();

    let rpc = Arc::new(rpc());
    rpc.call::<Txid>(
        "sendtoaddress",
        &[
            serde_json::json!(receive.address.to_string()),
            serde_json::json!(0.01),
        ],
    )
    .unwrap();
    let mining: Address = rpc
        .get_new_address(Some("Groot mobile coordination"), None)
        .unwrap()
        .require_network(Network::Regtest)
        .unwrap();
    rpc.generate_to_address(1, &mining).unwrap();
    sync(&mut coordinator, &mut db, Arc::clone(&rpc));
    assert_eq!(coordinator.balance().confirmed.to_sat(), 1_000_000);

    let destination = rpc
        .get_new_address(Some("Groot mobile destination"), None)
        .unwrap()
        .require_network(Network::Regtest)
        .unwrap();
    let mut builder = coordinator.build_tx();
    builder
        .add_recipient(destination.script_pubkey(), Amount::from_sat(250_000))
        .fee_rate(FeeRate::from_sat_per_vb(2).unwrap());
    let mut unsigned = builder.finish().unwrap();
    let encoded = encode_psbt(&unsigned);
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
    assert_eq!(review.input_count, 1);
    assert_eq!(review.recipients.len(), 1);
    assert_eq!(review.recipients[0].amount_sats, 250_000);
    assert!(!review.change.is_empty());
    assert!(review.fee_sats > 0);

    let mut missing_utxo = unsigned.clone();
    missing_utxo.inputs[0].witness_utxo = None;
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&missing_utxo))
            .unwrap_err()
            .code,
        "malformed_psbt"
    );

    let mut foreign_input = unsigned.clone();
    foreign_input.inputs[0]
        .witness_utxo
        .as_mut()
        .unwrap()
        .script_pubkey = destination.script_pubkey();
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&foreign_input))
            .unwrap_err()
            .code,
        "proposal_mismatch"
    );

    let mut wrong_sighash = unsigned.clone();
    wrong_sighash.inputs[0].sighash_type = Some(bdk_wallet::bitcoin::psbt::PsbtSighashType::from(
        bdk_wallet::bitcoin::EcdsaSighashType::Single,
    ));
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&wrong_sighash))
            .unwrap_err()
            .code,
        "unsupported_sighash"
    );

    let recipient_index = unsigned
        .unsigned_tx
        .output
        .iter()
        .position(|output| output.script_pubkey == destination.script_pubkey())
        .unwrap();
    let mobile_fingerprint =
        Fingerprint::from_str(coordination.mobile_signer_fingerprint.as_deref().unwrap()).unwrap();
    let (public_key, derivation) = unsigned.inputs[0]
        .bip32_derivation
        .iter()
        .find(|(_, (fingerprint, _))| *fingerprint == mobile_fingerprint)
        .map(|(public_key, derivation)| (*public_key, derivation.clone()))
        .unwrap();
    let mut false_change = unsigned.clone();
    false_change.outputs[recipient_index]
        .bip32_derivation
        .insert(public_key, derivation);
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, &encode_psbt(&false_change))
            .unwrap_err()
            .code,
        "proposal_mismatch"
    );

    let mut stale = unsigned.clone();
    stale.unsigned_tx.output[recipient_index].value = Amount::from_sat(249_999);
    assert_eq!(
        sign_mobile_psbt_for(
            &metadata,
            &mnemonic,
            &encode_psbt(&stale),
            review.revision_id.clone(),
        )
        .unwrap_err()
        .code,
        "proposal_mismatch"
    );

    let signed =
        sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id.clone()).unwrap();
    assert_eq!(signed.revision_id, review.revision_id);
    assert!(!signed.frames.is_empty());
    let mobile_returned = decode_psbt(&signed.signed_psbt).unwrap();
    let allowed = metadata
        .cosigners
        .iter()
        .map(|signer| Fingerprint::from_str(&signer.fingerprint).unwrap())
        .collect::<Vec<_>>();
    let progress = merge_signed_psbt(&mut unsigned, mobile_returned, &allowed, 2).unwrap();
    assert_eq!(progress.signed, 1);
    assert!(!progress.can_finalize);

    let hardware_returned = hardware_sign(&metadata, &hardware[0], &unsigned);
    let progress = merge_signed_psbt(&mut unsigned, hardware_returned, &allowed, 2).unwrap();
    assert_eq!(progress.signed, 2);
    assert!(progress.can_finalize);
    assert!(coordinator
        .finalize_psbt(&mut unsigned, SignOptions::default())
        .unwrap());
    let transaction = unsigned.extract_tx().unwrap();
    let txid = rpc.send_raw_transaction(&transaction).unwrap();
    assert_eq!(txid, transaction.compute_txid());
    assert!(rpc.get_mempool_entry(&txid).is_ok());
}

#[test]
fn mobile_review_fails_closed_for_watch_only_and_revision_substitution() {
    let (mnemonic, _, metadata, mut coordination) = coordinated_wallet();
    coordination.role = DeviceRole::MobileWatchOnly;
    assert_eq!(
        review_mobile_psbt_for(&metadata, &coordination, "not-a-psbt")
            .unwrap_err()
            .code,
        "signing_unavailable"
    );

    let empty = Psbt::from_unsigned_tx(Transaction {
        version: bdk_wallet::bitcoin::transaction::Version::TWO,
        lock_time: bdk_wallet::bitcoin::absolute::LockTime::ZERO,
        input: vec![],
        output: vec![],
    })
    .unwrap();
    assert_eq!(
        sign_mobile_psbt_for(
            &metadata,
            &mnemonic,
            &encode_psbt(&empty),
            "stale-revision".to_owned(),
        )
        .unwrap_err()
        .code,
        "proposal_mismatch"
    );
}

#[test]
fn phone_key_health_check_is_bound_to_the_saved_wallet_identity() {
    let (mnemonic, _, mut wallet, coordination) = coordinated_wallet();
    let expected = coordination.mobile_signer_fingerprint.as_deref().unwrap();
    assert!(mobile_signer_matches_wallet(&wallet, expected, &mnemonic).unwrap());
    assert!(!mobile_signer_matches_wallet(&wallet, "00000000", &mnemonic).unwrap());

    let foreign_xpub = wallet.cosigners[0].xpub.clone();
    let local = wallet
        .cosigners
        .iter_mut()
        .find(|signer| signer.device_type.as_deref() == Some(MOBILE_DEVICE_TYPE))
        .unwrap();
    local.xpub = foreign_xpub;
    assert!(!mobile_signer_matches_wallet(&wallet, expected, &mnemonic).unwrap());
}

#[test]
fn mobile_review_and_signing_authenticate_all_prevouts_without_mutation() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, OutPoint, ScriptBuf, Sequence,
        Transaction, TxIn, TxOut, Witness,
    };
    let (mnemonic, hardware, metadata, coordination) = coordinated_wallet();
    let mut coordinator = Wallet::create(
        metadata.external_descriptor.clone(),
        metadata.internal_descriptor.clone(),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive = coordinator.reveal_next_address(KeychainKind::External);
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([93; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: receive.address.script_pubkey()
            };
            2
        ],
    };
    let outpoints = [
        OutPoint::new(funding.compute_txid(), 0),
        OutPoint::new(funding.compute_txid(), 1),
    ];
    coordinator.apply_unconfirmed_txs([(funding, 1)]);
    let secp = Secp256k1::new();
    let key = hardware[0]
        .account_private
        .derive_priv(&secp, &DerivationPath::from_str("m/0/7").unwrap())
        .unwrap();
    let destination = Address::p2wpkh(
        &bdk_wallet::bitcoin::CompressedPublicKey(key.private_key.public_key(&secp)),
        Network::Regtest,
    );
    let mut builder = coordinator.build_tx();
    builder
        .add_utxos(&outpoints)
        .unwrap()
        .manually_selected_only()
        .add_recipient(destination.script_pubkey(), Amount::from_sat(100_000))
        .fee_rate(FeeRate::from_sat_per_vb(2).unwrap());
    let original = builder.finish().unwrap();
    assert_eq!(original.inputs.len(), 2);
    let encoded = encode_psbt(&original);
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
    assert!(sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).is_ok());
    // A fresh revision for each retry must not allow alternate claimed input values.
    for index in 0..2 {
        let mut altered = original.clone();
        altered.inputs[index].witness_utxo.as_mut().unwrap().value = Amount::from_sat(99_900);
        let encoded = encode_psbt(&altered);
        assert_eq!(
            review_mobile_psbt_for(&metadata, &coordination, &encoded)
                .unwrap_err()
                .code,
            "proposal_mismatch"
        );
        assert_eq!(
            sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, psbt_revision(&altered))
                .unwrap_err()
                .code,
            "proposal_mismatch"
        );
        assert!(altered
            .inputs
            .iter()
            .all(|input| input.partial_sigs.is_empty()));
    }
    let mut variants = Vec::new();
    let mut missing = original.clone();
    missing.inputs[0].non_witness_utxo = None;
    variants.push((missing, "malformed_psbt"));
    let mut missing = original.clone();
    missing.inputs[0].witness_utxo = None;
    variants.push((missing, "malformed_psbt"));
    let mut wrong = original.clone();
    wrong.inputs[0].non_witness_utxo.as_mut().unwrap().lock_time = LockTime::from_consensus(1);
    variants.push((wrong, "proposal_mismatch"));
    let mut outside = original.clone();
    outside.unsigned_tx.input[0].previous_output.vout = u32::MAX;
    variants.push((outside, "proposal_mismatch"));
    let mut duplicate = original.clone();
    duplicate.unsigned_tx.input[1].previous_output = duplicate.unsigned_tx.input[0].previous_output;
    variants.push((duplicate, "proposal_mismatch"));
    let mut wrong = original.clone();
    wrong.inputs[0].witness_utxo.as_mut().unwrap().script_pubkey = destination.script_pubkey();
    variants.push((wrong, "proposal_mismatch"));
    for (variant, code) in variants {
        let before = encode_psbt(&variant);
        assert_eq!(
            review_mobile_psbt_for(&metadata, &coordination, &before)
                .unwrap_err()
                .code,
            code
        );
        assert_eq!(
            sign_mobile_psbt_for(&metadata, &mnemonic, &before, psbt_revision(&variant))
                .unwrap_err()
                .code,
            code
        );
        assert_eq!(encode_psbt(&variant), before);
    }
    assert_eq!(encode_psbt(&original), encoded);
}

#[test]
fn mobile_prevout_authentication_rejects_empty_and_mismatched_input_maps() {
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version, Transaction, TxIn};
    let mut empty = Psbt::from_unsigned_tx(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![],
        output: vec![],
    })
    .unwrap();
    assert_eq!(
        authenticate_mobile_prevouts(&empty).unwrap_err().code,
        "malformed_psbt"
    );
    empty.unsigned_tx.input.push(TxIn::default());
    let before = empty.clone();
    assert_eq!(
        authenticate_mobile_prevouts(&empty).unwrap_err().code,
        "malformed_psbt"
    );
    assert_eq!(empty, before);
    empty.inputs.resize(2, Default::default());
    let before = empty.clone();
    assert_eq!(
        authenticate_mobile_prevouts(&empty).unwrap_err().code,
        "malformed_psbt"
    );
    assert_eq!(empty, before);
}

#[test]
fn mobile_reply_budget_reserves_signature_growth_before_secret_access() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, psbt::raw, transaction::Version, Transaction, TxIn,
    };
    let (_, _, wallet, _) = coordinated_wallet();
    let mut psbt = Psbt::from_unsigned_tx(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn::default()],
        output: vec![],
    })
    .unwrap();
    let key = raw::Key {
        type_value: 0x50,
        key: vec![1],
    };
    psbt.unknown.insert(key.clone(), vec![0; 70_000]);
    let overhead = psbt.serialize().len() - 70_000;
    for delta in [-1_isize, 0, 1] {
        let length = (MOBILE_REPLY_PSBT_BYTES as isize + delta) as usize
            - overhead
            - MOBILE_SIGNATURE_ENTRY_BYTES;
        psbt.unknown.insert(key.clone(), vec![0; length]);
        let before = psbt.clone();
        let result = validate_mobile_psbt_work_budget(&psbt, &wallet);
        if delta > 0 {
            assert_eq!(result.unwrap_err().code, "psbt_too_large");
        } else {
            result.unwrap();
        }
        assert_eq!(psbt, before);
    }
    let source = include_str!("../coordination_commands.rs");
    let signing = source
        .split("fn mobile_sign_psbt_inner(")
        .nth(1)
        .unwrap()
        .split("fn sign_mobile_psbt_for(")
        .next()
        .unwrap();
    assert!(
        signing.find("review_mobile_psbt_for").unwrap()
            < signing.find("secure_store::load").unwrap()
    );
}

#[test]
#[ignore = "opt-in production-profile timing with synthetic wallet data"]
fn measure_mobile_review_and_signing() -> Result<(), &'static str> {
    assert_eq!(std::env::var("GROOT_MEASURE_NATIVE").as_deref(), Ok("1"));
    if cfg!(debug_assertions) {
        return Err("Measure with cargo test --release");
    }
    let (mnemonic, metadata, coordination, psbt) = mobile_signing_fixture();
    let encoded = encode_psbt(&psbt);
    let mut review_us = Vec::new();
    let mut signing_us = Vec::new();
    for repeat in 0..105 {
        let started = Instant::now();
        let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
        let reviewed = started.elapsed().as_micros();
        let started = Instant::now();
        let result =
            sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).unwrap();
        let signed = started.elapsed().as_micros();
        assert!(!result.frames.is_empty());
        if repeat >= 5 {
            review_us.push(reviewed);
            signing_us.push(signed);
        }
    }
    for (operation, mut values) in [
        ("phone_review", review_us),
        ("phone_sign_and_encode", signing_us),
    ] {
        values.sort_unstable();
        println!(
            "{}",
            serde_json::json!({"kind":"synthetic-native-core", "operation":operation,
            "samples":values.len(), "warmups":5, "median_us":values[50], "p95_us":values[94],
            "min_us":values[0], "max_us":values[99], "inputs":psbt.inputs.len(),
            "signers":metadata.cosigners.len(), "result":"ok"})
        );
    }
    Ok(())
}

#[test]
fn mobile_work_budget_checks_policy_and_each_metadata_map_without_mutation() {
    use bdk_wallet::bitcoin::{secp256k1::SecretKey, PublicKey};
    let (mnemonic, metadata, coordination, original) = mobile_signing_fixture();
    for count in [2, 3, 8, 9] {
        let mut wallet = metadata.clone();
        wallet
            .cosigners
            .resize(count, metadata.cosigners[0].clone());
        let result = validate_mobile_psbt_work_budget(&original, &wallet);
        if (3..=8).contains(&count) {
            result.unwrap();
        } else {
            assert_eq!(result.unwrap_err().code, "signing_unavailable");
        }
    }
    let mut unsupported = metadata.clone();
    unsupported.policy_type = "delayed".into();
    assert_eq!(
        validate_mobile_psbt_work_budget(&original, &unsupported)
            .unwrap_err()
            .code,
        "signing_unavailable"
    );
    let encoded = encode_psbt(&original);
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
    let signed = sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).unwrap();
    let signed = decode_psbt(&signed.signed_psbt).unwrap();
    let signature = *signed.inputs[0].partial_sigs.values().next().unwrap();
    let source = original.inputs[0]
        .bip32_derivation
        .values()
        .next()
        .unwrap()
        .clone();
    let secp = Secp256k1::new();
    for map in ["input_derivation", "input_signature", "output_derivation"] {
        for count in [3, 4] {
            let mut psbt = original.clone();
            psbt.inputs[0].bip32_derivation.clear();
            psbt.inputs[0].partial_sigs.clear();
            psbt.outputs[0].bip32_derivation.clear();
            for index in 1..=count {
                let key = SecretKey::from_slice(&[index; 32])
                    .unwrap()
                    .public_key(&secp);
                match map {
                    "input_derivation" => {
                        psbt.inputs[0].bip32_derivation.insert(key, source.clone());
                    }
                    "input_signature" => {
                        psbt.inputs[0]
                            .partial_sigs
                            .insert(PublicKey::new(key), signature);
                    }
                    "output_derivation" => {
                        psbt.outputs[0].bip32_derivation.insert(key, source.clone());
                    }
                    _ => unreachable!(),
                }
            }
            let before = psbt.clone();
            let result = validate_mobile_psbt_work_budget(&psbt, &metadata);
            if count == 3 {
                result.unwrap();
            } else {
                assert_eq!(result.unwrap_err().code, "psbt_too_large", "{map}");
            }
            assert_eq!(psbt, before);
        }
    }
}

#[test]
fn mobile_review_sign_and_qr_roundtrip_at_reply_budget() {
    use bdk_wallet::bitcoin::psbt::raw;
    let (mnemonic, metadata, coordination, mut psbt) = mobile_signing_fixture();
    let key = raw::Key {
        type_value: 0x50,
        key: vec![1],
    };
    psbt.unknown.insert(key.clone(), vec![0; 70_000]);
    let overhead = psbt.serialize().len() - 70_000;
    psbt.unknown.insert(
        key,
        vec![0; MOBILE_REPLY_PSBT_BYTES - MOBILE_SIGNATURE_ENTRY_BYTES - overhead],
    );
    let encoded = encode_psbt(&psbt);
    let before = psbt.clone();
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
    let signed = sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).unwrap();
    assert_eq!(psbt, before);
    let decoded = ur_transport::decode_psbt(&signed.frames).unwrap();
    assert_eq!(decoded, signed.signed_psbt);
    assert!(decode_psbt(&decoded).unwrap().serialize().len() <= MOBILE_REPLY_PSBT_BYTES);
    assert_eq!(signed.frames.len(), ur_transport::MAX_UR_FRAMES);
}

#[test]
fn mobile_completion_faults_reconcile_against_reopened_registry_without_key_loss() {
    // Exercise the completion helper used by mobile_complete_inner, actual
    // registry rename, and startup reconciliation. This is storage composition,
    // not an OS keychain/UI authorization test.
    for failure in ["before_registry", "after_rename", "cleanup"] {
        let root = TemporaryPairingDirectory::new();
        let id = Uuid::new_v4();
        let session = Uuid::new_v4().to_string();
        let wallets = root.0.join("wallets");
        let profile = wallets.join(id.to_string());
        let pending = root.0.join("pending-mobile-pairings");
        fs::create_dir_all(&profile).unwrap();
        fs::create_dir_all(&pending).unwrap();
        let marker = consuming_mobile_secret_path_in(&pending, &session, id).unwrap();
        fs::write(&marker, b"synthetic staging envelope").unwrap();
        let registry_path = root.0.join("wallet-registry.json");
        registry::save_atomic(&registry_path, &WalletRegistry::default()).unwrap();
        let result = complete_mobile_profile_with(
            &profile,
            &pending,
            &session,
            id,
            || {
                fs::write(
                    profile.join("mobile-signer.json"),
                    b"synthetic encrypted envelope",
                )
                .unwrap();
                fs::write(
                    profile.join("coordination.json"),
                    serde_json::to_vec(&CoordinationMetadata {
                        version: 1,
                        wallet_id: id.to_string(),
                        role: DeviceRole::MobileCosigner,
                        mobile_signer_fingerprint: Some("12345678".into()),
                        key_protection: "synthetic".into(),
                        paired_at: 1,
                        pairing_session_id: Some(session.clone()),
                    })
                    .unwrap(),
                )
                .unwrap();
                if failure == "before_registry" {
                    return Err(api_error("internal_error", "Injected pre-commit failure"));
                }
                let mut registry = registry::load(&registry_path).unwrap();
                registry
                    .add(WalletProfile {
                        id,
                        name: "Synthetic".into(),
                        network: name().into(),
                        kind: WalletKind::Multisig,
                        descriptor_checksum: "12345678".into(),
                        created_at: 1,
                        backup_verified: true,
                    })
                    .unwrap();
                if failure == "after_rename" {
                    registry::save_atomic_failing_directory_sync(&registry_path, &registry)
                        .map_err(registry_api_error)
                } else {
                    registry::save_atomic(&registry_path, &registry).map_err(registry_api_error)
                }
            },
            |_| Err(api_error("internal_error", "Injected cleanup failure")),
        );
        let reopened = registry::load(&registry_path).unwrap();
        let registered = reopened
            .wallets
            .iter()
            .map(|wallet| wallet.id)
            .collect::<HashSet<_>>();
        let committed = reopened
            .wallets
            .iter()
            .map(|wallet| {
                let metadata: CoordinationMetadata = serde_json::from_slice(
                    &fs::read(
                        wallets
                            .join(wallet.id.to_string())
                            .join("coordination.json"),
                    )
                    .unwrap(),
                )
                .unwrap();
                (metadata.pairing_session_id.unwrap(), wallet.id)
            })
            .collect::<HashSet<_>>();
        reconcile_mobile_pairing_directory(&pending, &wallets, &registered, &committed).unwrap();
        // Restart reconciliation is idempotent; committed staging cannot replay.
        reconcile_mobile_pairing_directory(&pending, &wallets, &registered, &committed).unwrap();
        assert!(!marker.exists());
        if failure == "before_registry" {
            assert!(result.is_err());
            assert!(reopened.wallets.is_empty());
            assert!(!profile.exists());
            assert_eq!(
                active_mobile_pairing_sessions(&pending).unwrap(),
                vec![session]
            );
        } else {
            assert_eq!(result.is_ok(), failure == "cleanup");
            assert_eq!(reopened.wallets.len(), 1);
            assert_eq!(
                fs::read(profile.join("mobile-signer.json")).unwrap(),
                b"synthetic encrypted envelope"
            );
            assert!(active_mobile_pairing_sessions(&pending).unwrap().is_empty());
            assert!(
                consuming_mobile_secret_paths_for_session(&pending, &session)
                    .unwrap()
                    .is_empty()
            );
        }
    }
}

#[test]
fn mobile_review_accepts_recipient_only_payment_and_signs_the_reviewed_fee() {
    let (mnemonic, metadata, coordination, mut psbt) = mobile_signing_fixture();
    let recipient = psbt
        .outputs
        .iter()
        .position(|output| output.bip32_derivation.is_empty())
        .unwrap();
    psbt.unsigned_tx.output = vec![psbt.unsigned_tx.output[recipient].clone()];
    psbt.outputs = vec![psbt.outputs[recipient].clone()];
    psbt.unsigned_tx.output[0].value = Amount::from_sat(149_000);
    let encoded = encode_psbt(&psbt);
    let review = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap();
    assert_eq!(review.recipients.len(), 1);
    assert_eq!(review.recipients[0].amount_sats, 149_000);
    assert!(review.change.is_empty());
    assert_eq!(review.fee_sats, 1_000);
    let signed = sign_mobile_psbt_for(&metadata, &mnemonic, &encoded, review.revision_id).unwrap();
    let returned = decode_psbt(&signed.signed_psbt).unwrap();
    assert_eq!(returned.unsigned_tx, psbt.unsigned_tx);
    assert_eq!(returned.inputs[0].partial_sigs.len(), 1);
    assert_eq!(encode_psbt(&psbt), encoded);
}

#[test]
fn mobile_review_rejects_change_only_payment() {
    let (_, metadata, coordination, mut psbt) = mobile_signing_fixture();
    let change = psbt
        .outputs
        .iter()
        .position(|output| !output.bip32_derivation.is_empty())
        .unwrap();
    psbt.unsigned_tx.output = vec![psbt.unsigned_tx.output[change].clone()];
    psbt.outputs = vec![psbt.outputs[change].clone()];
    psbt.unsigned_tx.output[0].value = Amount::from_sat(149_000);
    let encoded = encode_psbt(&psbt);
    let error = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap_err();
    assert_eq!(error.code, "proposal_mismatch");
    assert_eq!(
        error.message,
        "The PSBT contains no independently reviewable recipient output."
    );
    assert!(psbt
        .inputs
        .iter()
        .all(|input| input.partial_sigs.is_empty()));
    assert_eq!(encode_psbt(&psbt), encoded);
}

#[test]
fn mobile_review_rejects_authenticated_amount_overflow_and_negative_fee() {
    let (_, metadata, coordination, original) = mobile_signing_fixture();
    assert_eq!(original.inputs.len(), 1);
    assert_eq!(original.outputs.len(), 2);
    let mut input_overflow = original.clone();
    let mut previous = original.inputs[0].non_witness_utxo.clone().unwrap();
    let referenced = original.unsigned_tx.input[0].previous_output.vout as usize;
    previous.output = vec![previous.output[referenced].clone(); 2];
    previous.output[0].value = Amount::from_sat(u64::MAX);
    previous.output[1].value = Amount::from_sat(1);
    input_overflow.inputs = vec![original.inputs[0].clone(); 2];
    input_overflow.unsigned_tx.input = vec![original.unsigned_tx.input[0].clone(); 2];
    for index in 0..2 {
        input_overflow.unsigned_tx.input[index].previous_output =
            bdk_wallet::bitcoin::OutPoint::new(previous.compute_txid(), index as u32);
        input_overflow.inputs[index].non_witness_utxo = Some(previous.clone());
        input_overflow.inputs[index].witness_utxo = Some(previous.output[index].clone());
    }
    let mut output_overflow = original.clone();
    output_overflow.unsigned_tx.output[0].value = Amount::from_sat(u64::MAX);
    output_overflow.unsigned_tx.output[1].value = Amount::from_sat(1);
    let mut negative_fee = original.clone();
    negative_fee.unsigned_tx.output[0].value = Amount::from_sat(150_001);
    negative_fee.unsigned_tx.output[1].value = Amount::ZERO;
    for (psbt, message) in [
        (input_overflow, "The PSBT input total overflowed."),
        (output_overflow, "The PSBT output total overflowed."),
        (
            negative_fee,
            "The PSBT outputs exceed its authenticated input values.",
        ),
    ] {
        // The deliberately impossible monetary values must reach checked arithmetic,
        // rather than pass this regression through unrelated prevout rejection.
        authenticate_mobile_prevouts(&psbt).unwrap();
        let encoded = encode_psbt(&psbt);
        let error = review_mobile_psbt_for(&metadata, &coordination, &encoded).unwrap_err();
        assert_eq!(error.code, "malformed_psbt");
        assert_eq!(error.message, message);
        assert!(psbt
            .inputs
            .iter()
            .all(|input| input.partial_sigs.is_empty()));
        assert_eq!(encode_psbt(&psbt), encoded);
    }
}

#[test]
fn pairing_storage_entrypoints_reject_untrusted_session_paths_before_io() {
    let missing = std::env::temp_dir().join(format!("groot-missing-pairing-{}", Uuid::new_v4()));
    let session = Uuid::new_v4();
    let wallet = Uuid::new_v4();
    assert_eq!(staging_session_uuid(&session.to_string()).unwrap(), session);
    for invalid in ["", "../outside", "/absolute", "not-a-uuid"] {
        assert_eq!(
            staging_session_uuid(invalid).unwrap_err().code,
            "invalid_coordination_payload"
        );
        assert_eq!(
            pending_mobile_secret_path_in(&missing, invalid)
                .unwrap_err()
                .code,
            "invalid_coordination_payload"
        );
        assert_eq!(
            consuming_mobile_secret_path_in(&missing, invalid, wallet)
                .unwrap_err()
                .code,
            "invalid_coordination_payload"
        );
        assert_eq!(
            consuming_mobile_secret_paths_for_session(&missing, invalid)
                .unwrap_err()
                .code,
            "invalid_coordination_payload"
        );
    }
    assert!(!missing.exists());
}

#[test]
fn watch_only_commands_validate_the_complete_qr_import_path() {
    let secp = Secp256k1::new();
    let path = crate::external_signer::singlesig_account_path();
    let master = Xpriv::new_master(NetworkKind::Test, &[42; 32]).unwrap();
    let account = master
        .derive_priv(&secp, &DerivationPath::from_str(path).unwrap())
        .unwrap();
    let signer = crate::external_signer::ExternalSignerInput {
        label: "Synthetic hardware".into(),
        fingerprint: master.fingerprint(&secp).to_string(),
        xpub: Xpub::from_priv(&secp, &account).to_string(),
        derivation_path: path.into(),
        source: crate::external_signer::SignerSource::Qr,
        device_type: None,
    };
    let (content, _) = crate::external_signer::descriptors(&signer).unwrap();
    let frames = coordination_watch_only_encode(content.clone()).unwrap();
    assert_eq!(coordination_watch_only_decode(frames).unwrap(), content);
    for invalid in [
        "not a public export",
        "{\"seed\":\"synthetic forbidden material\"}",
    ] {
        assert!(coordination_watch_only_encode(invalid.into()).is_err());
        let frames = encode_coordination(CoordinationUrType::Wallet, invalid.as_bytes()).unwrap();
        assert!(coordination_watch_only_decode(frames).is_err());
    }
    let private = r#"{"seed":"synthetic forbidden material"}"#;
    assert_eq!(
        coordination_watch_only_encode(private.into())
            .unwrap_err()
            .code,
        "private_material_rejected"
    );
    let private_frames =
        encode_coordination(CoordinationUrType::Wallet, private.as_bytes()).unwrap();
    assert_eq!(
        coordination_watch_only_decode(private_frames)
            .unwrap_err()
            .code,
        "private_material_rejected"
    );
    let wrong_type =
        encode_coordination(CoordinationUrType::Invitation, content.as_bytes()).unwrap();
    assert!(coordination_watch_only_decode(wrong_type).is_err());
    let frames = encode_coordination(CoordinationUrType::Wallet, &[0xff]).unwrap();
    assert_eq!(
        coordination_watch_only_decode(frames).unwrap_err().code,
        "invalid_coordination_payload"
    );
    assert!(coordination_watch_only_decode(vec!["ur:crypto-psbt/invalid".into()]).is_err());
}

#[test]
fn phone_recovery_inspection_validates_qr_policy_and_exact_mobile_manifest() {
    let (_, _, wallet, _) = coordinated_wallet();
    let record = mobile_public_wallet_record(&wallet);
    let inspect = |public: &PublicWalletRecord| {
        mobile_recovery_inspect_inner(
            encode_coordination(
                CoordinationUrType::Wallet,
                &serde_json::to_vec(public).unwrap(),
            )
            .unwrap(),
        )
    };
    let result = inspect(&record).unwrap();
    assert_eq!(result.wallet_name, wallet.name);
    assert_eq!(result.threshold, wallet.threshold);
    assert_eq!(result.signer_count, wallet.cosigners.len());
    assert_eq!(
        Some(result.mobile_signer_fingerprint),
        record.mobile_signer_fingerprint
    );
    let mut wrong = record.clone();
    wrong.role = DeviceRole::DesktopCoordinator;
    assert!(inspect(&wrong).is_err());
    let mut wrong = record.clone();
    wrong.mobile_signer_fingerprint = None;
    assert!(inspect(&wrong).is_err());
    let mut wrong = record.clone();
    wrong.signers[0].xpub = wrong.signers[1].xpub.clone();
    assert!(inspect(&wrong).is_err());
    let mut wrong = record.clone();
    wrong
        .signers
        .iter_mut()
        .for_each(|signer| signer.device_type = None);
    assert!(inspect(&wrong).is_err());
    let mut wrong = record;
    wrong
        .signers
        .iter_mut()
        .for_each(|signer| signer.device_type = Some(MOBILE_DEVICE_TYPE.into()));
    assert!(inspect(&wrong).is_err());
    let malformed = encode_coordination(CoordinationUrType::Wallet, b"{truncated").unwrap();
    assert!(mobile_recovery_inspect_inner(malformed).is_err());
}

#[test]
fn pairing_rejects_malformed_qr_records_without_consuming_the_pending_session() {
    let current_time = 1_000;
    let expected = invitation(current_time + 60);
    let session_id = expected.session_id.clone();
    let valid_frames = response_frames(&expected);
    let mut sessions = HashMap::from([(
        session_id.clone(),
        PendingDesktopPairing {
            invitation: expected,
            accepted_signer: None,
        },
    )]);
    for payload in [
        b"{truncated".as_slice(),
        br#"{"version":1}"#.as_slice(),
        br#"{"version":2,"sessionId":"invalid","encryptedRecord":"invalid"}"#.as_slice(),
    ] {
        let frames = encode_coordination(CoordinationUrType::Bsms, payload).unwrap();
        assert_eq!(
            accept_desktop_response(&mut sessions, &frames, current_time)
                .unwrap_err()
                .code,
            "invalid_coordination_payload"
        );
        assert_eq!(sessions.len(), 1);
        assert!(sessions[&session_id].accepted_signer.is_none());
    }
    // Malformed input must not make a legitimate retry impossible.
    let signer = accept_desktop_response(&mut sessions, &valid_frames, current_time).unwrap();
    assert_eq!(
        sessions[&session_id].accepted_signer.as_ref(),
        Some(&signer)
    );
    assert_eq!(
        accept_desktop_response(&mut sessions, &valid_frames, current_time)
            .unwrap_err()
            .code,
        "pairing_replay"
    );

    let malformed_invitation =
        encode_coordination(CoordinationUrType::Invitation, b"{truncated").unwrap();
    assert_eq!(
        coordination_decode_invitation(malformed_invitation)
            .unwrap_err()
            .code,
        "invalid_coordination_payload"
    );
    let malformed_wallet =
        encode_coordination(CoordinationUrType::Wallet, br#"{"version":2}"#).unwrap();
    assert_eq!(
        mobile_recovery_inspect_inner(malformed_wallet)
            .unwrap_err()
            .code,
        "invalid_coordination_payload"
    );
}
