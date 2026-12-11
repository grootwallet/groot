//! Opt-in disposable native storage for actual WKWebView/IPC observations.
//! No production command, application feature or alternate adapter is added.
use super::*;
use bdk_wallet::bitcoin::{
    absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
};

const FIXTURE_CREDENTIAL: &str = "synthetic-native-ipc-credential";
const FIXTURE_ROOT_PREFIX: &str = "groot-regtest-ipc-";

fn validate_destination(root: PathBuf, rows: usize) -> ApiResult<PathBuf> {
    if network() != Network::Regtest || rows > MAX_HISTORY_BENCHMARK_ROWS {
        return Err(internal(
            "IPC fixtures require Regtest and at most 10,000 rows.",
        ));
    }
    let root = validate_regtest_app_data_override(root)?;
    if !root
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(FIXTURE_ROOT_PREFIX))
    {
        return Err(internal("Use a fresh groot-regtest-ipc-* temporary root."));
    }
    // Use the validated canonical parent for subsequent creation rather than a
    // caller-owned symlink alias which could be replaced after preflight.
    let root = root
        .parent()
        .ok_or_else(|| internal("Missing temporary parent"))?
        .canonicalize()
        .map_err(internal)?
        .join(
            root.file_name()
                .ok_or_else(|| internal("Missing fixture name"))?,
        );
    match fs::symlink_metadata(&root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(root),
        _ => Err(internal(
            "IPC fixture preparation never reuses an existing root.",
        )),
    }
}

fn create_private_directory(path: &Path) -> ApiResult<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path).map_err(internal)
}

fn prepare_profile(root: PathBuf, rows: usize) -> ApiResult<()> {
    let root = validate_destination(root, rows)?;
    // create(), rather than create_all(), rejects a replacement between the
    // preflight and creation. Existing user/certification data is never opened.
    create_private_directory(&root)?;
    let wallets = root.join("wallets");
    create_private_directory(&wallets)?;
    let id = Uuid::new_v4();
    let directory = wallets.join(id.to_string());
    create_private_directory(&directory)?;

    // Publicly reproducible Regtest-only fixture entropy stays inside Rust.
    // The database receives the same watch-only templates as software creation;
    // mnemonic material is written only through the existing encrypted store.
    let mnemonic = Mnemonic::from_entropy(&[43; 32]).map_err(internal)?;
    let (external, internal_descriptor) = watch_templates(&mnemonic, FIXTURE_CREDENTIAL)?;
    let state = AppState::default();
    let permit = database_open_permit_for_new_wallet(&state)?;
    let mut db = open_wallet_database(&directory.join("wallet.sqlite"), &permit)?;
    init_app_schema(&db)?;
    let mut wallet = Wallet::create(external, internal_descriptor)
        .network(Network::Regtest)
        .create_wallet(&mut db)
        .map_err(internal)?;
    let transaction = db.transaction().map_err(internal)?;
    for index in 0..rows {
        let address = wallet.reveal_next_address(KeychainKind::External).address;
        let label = format!("IPC fixture receive {index}");
        transaction.execute(
            "INSERT INTO groot_addresses(idx,address,label,created_at,state,observed) VALUES(?1,?2,?3,?4,'used',1)",
            params![index, address.to_string(), label, index + 1],
        ).map_err(internal)?;
        label_provenance::assign_labels(
            &transaction,
            &[label],
            label_provenance::LabelOrigin::Receive,
            "address",
            &index.to_string(),
            index as u64 + 1,
        )
        .map_err(internal)?;
        let mut previous = [0; 32];
        previous[..8].copy_from_slice(&(index as u64 + 1).to_le_bytes());
        let tx = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint::new(Txid::from_byte_array(previous), 0),
                script_sig: ScriptBuf::new(),
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: Witness::new(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(10_000),
                script_pubkey: address.script_pubkey(),
            }],
        };
        wallet.apply_unconfirmed_txs([(tx, index as u64 + 1)]);
    }
    if let Some(changeset) = wallet.take_staged() {
        changeset
            .persist_to_sqlite(&transaction)
            .map_err(internal)?;
    }
    label_provenance::reconcile_wallet_outputs(&wallet, &transaction, rows as u64 + 1)
        .map_err(internal)?;
    transaction.commit().map_err(internal)?;
    let checksum =
        descriptor_checksum(&wallet.public_descriptor(KeychainKind::External).to_string())?;
    let words = Zeroizing::new(mnemonic.to_string());
    persist_secret_material(
        &directory.join("secret.json"),
        words.as_bytes(),
        FIXTURE_CREDENTIAL,
        id,
    )?;
    let mut registry = WalletRegistry {
        inactivity_timeout_minutes: 15,
        ..WalletRegistry::default()
    };
    registry
        .add(WalletProfile {
            id,
            name: format!("Native IPC fixture ({rows})"),
            network: network_name().to_owned(),
            kind: WalletKind::SingleKey,
            descriptor_checksum: checksum,
            created_at: now(),
            backup_verified: true,
        })
        .map_err(registry_api_error)?;
    // No completed-Core marker is fabricated. These synthetic transactions
    // measure native storage/IPC/render work, never chain recovery or funds.
    registry::save_atomic(&root.join("wallet-registry.json"), &registry)
        .map_err(registry_api_error)?;
    write_private_json(
        &root.join("ipc-fixture-ready.json"),
        &serde_json::json!({
            "version": 1, "kind": "synthetic-native-storage-only", "network": "regtest",
            "transactions": rows, "utxos": rows, "coreHistoryVerified": false,
            "containsPublicTestEntropyOnly": true, "inactivityTimeoutMinutes": 15
        }),
    )?;
    Ok(())
}

#[test]
#[ignore = "explicit disposable profile preparation; not a timing measurement"]
fn prepare_native_ipc_profile() -> ApiResult<()> {
    if std::env::var("GROOT_PREPARE_IPC_FIXTURE").as_deref() != Ok("1") {
        return Err(internal("Set the explicit IPC fixture preparation opt-in."));
    }
    let root = std::env::var_os("GROOT_REGTEST_APP_DATA_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| internal("Select a new isolated Regtest IPC fixture root."))?;
    let rows = std::env::var("GROOT_BENCH_TRANSACTIONS")
        .unwrap_or_else(|_| "1000".to_owned())
        .parse::<usize>()
        .map_err(|_| internal("The IPC fixture row count must be an integer."))?;
    prepare_profile(root, rows)
}

#[test]
fn ipc_fixture_destination_refuses_existing_or_nonisolated_data_before_writes() {
    #[cfg(unix)]
    let temporary = Path::new("/tmp").canonicalize().unwrap();
    #[cfg(not(unix))]
    let temporary = std::env::temp_dir().canonicalize().unwrap();
    let root = temporary.join(format!("{FIXTURE_ROOT_PREFIX}{}", Uuid::new_v4()));
    if network() == Network::Regtest {
        assert_eq!(validate_destination(root.clone(), 0).unwrap(), root);
        create_private_directory(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&root).unwrap().permissions().mode() & 0o077, 0);
        }
        let marker = root.join("untouched.txt");
        fs::write(&marker, b"existing fixture remains intact").unwrap();
        assert!(prepare_profile(root.clone(), 1).is_err());
        assert_eq!(
            fs::read(&marker).unwrap(),
            b"existing fixture remains intact"
        );
        fs::remove_file(marker).unwrap();
        fs::remove_dir(&root).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&temporary, &root).unwrap();
            assert!(validate_destination(root.clone(), 1).is_err());
            fs::remove_file(&root).unwrap();
        }
    } else {
        assert!(validate_destination(root.clone(), 0).is_err());
    }
    assert!(validate_destination(root.clone(), MAX_HISTORY_BENCHMARK_ROWS + 1).is_err());
    assert!(validate_destination(PathBuf::from("relative-ipc-root"), 1).is_err());
    assert!(validate_destination(
        temporary.join(format!("groot-regtest-certification-{}", Uuid::new_v4())),
        1
    )
    .is_err());
    assert!(!root.exists());
}

#[test]
fn ipc_fixture_prepares_reopenable_empty_and_one_row_profiles_with_native_identity() {
    #[cfg(unix)]
    let temporary = Path::new("/tmp").canonicalize().unwrap();
    #[cfg(not(unix))]
    let temporary = std::env::temp_dir().canonicalize().unwrap();
    for rows in [0, 1] {
        let root = temporary.join(format!("{FIXTURE_ROOT_PREFIX}{}", Uuid::new_v4()));
        if network() != Network::Regtest {
            assert!(prepare_profile(root.clone(), rows).is_err());
            assert!(!root.exists());
            continue;
        }
        prepare_profile(root.clone(), rows).unwrap();
        let registry = registry::load(&root.join("wallet-registry.json")).unwrap();
        assert_eq!(registry.wallets.len(), 1);
        let profile = &registry.wallets[0];
        assert_eq!(registry.selected_wallet_id, Some(profile.id));
        assert_eq!(registry.inactivity_timeout_minutes, 15);
        let directory = root.join("wallets").join(profile.id.to_string());
        let secret = directory.join("secret.json");
        let original = fs::read(&secret).unwrap();
        assert!(secure_store::load(
            &secret,
            "wrong synthetic credential",
            wallet_secret_context(profile.id)
        )
        .is_err());
        assert_eq!(fs::read(&secret).unwrap(), original);
        let words = secure_store::load(
            &secret,
            FIXTURE_CREDENTIAL,
            wallet_secret_context(profile.id),
        )
        .unwrap();
        let mnemonic = Mnemonic::parse(std::str::from_utf8(&words).unwrap()).unwrap();
        let authenticated = software_wallet_descriptors(&mnemonic, FIXTURE_CREDENTIAL).unwrap();
        let state = AppState::default();
        let permit = database_open_permit_for_new_wallet(&state).unwrap();
        let mut db = open_wallet_database(&directory.join("wallet.sqlite"), &permit).unwrap();
        init_app_schema(&db).unwrap();
        let wallet = load_wallet(&mut db).unwrap();
        assert_eq!(
            wallet.public_descriptor(KeychainKind::External).to_string(),
            authenticated.0
        );
        assert_eq!(
            wallet.public_descriptor(KeychainKind::Internal).to_string(),
            authenticated.1
        );
        assert_eq!(
            descriptor_checksum(&authenticated.0).unwrap(),
            profile.descriptor_checksum
        );
        let snapshot = snapshot_from(&wallet, &db, None, false, None).unwrap();
        assert_eq!(snapshot.transactions.len(), rows);
        assert_eq!(snapshot.utxos.len(), rows);
        assert_eq!(snapshot.balance.total, rows as u64 * 10_000);
        assert!(!has_completed_sync(&db).unwrap());
        drop(wallet);
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
}
