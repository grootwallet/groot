//! Opt-in resource observation of actual Core-backed matched-block recovery.
use super::*;

#[cfg(test)]
#[test]
#[ignore = "opt-in actual Core matched-block recovery resource probe; fresh owned fixture required"]
fn measure_core_matched_block_recovery() -> Result<(), &'static str> {
    assert_eq!(std::env::var("GROOT_MEASURE_NATIVE").as_deref(), Ok("1"));
    if cfg!(debug_assertions) {
        return Err("Use cargo test --release");
    }
    if network() != Network::Regtest {
        return Err("Use a fixed Regtest build");
    }
    // No saved-profile/default-node path is permitted. The external runner
    // creates this marked directory, owns the Core child and removes it only
    // after that exact child has stopped.
    let directory = PathBuf::from(
        std::env::var_os("GROOT_MEASURE_CORE_DIR").ok_or("Missing owned Core fixture")?,
    );
    assert!(directory
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("groot-core-memory-"));
    assert_eq!(
        fs::read_to_string(directory.join(".groot-measurement-owned")).unwrap(),
        "disposable-regtest-memory-probe\n"
    );
    let port: u16 = std::env::var("GROOT_MEASURE_CORE_PORT")
        .map_err(|_| "Missing owned Core port")?
        .parse()
        .map_err(|_| "Invalid owned Core port")?;
    let rpc = Arc::new(
        Client::new(
            &format!("http://127.0.0.1:{port}"),
            Auth::CookieFile(directory.join("regtest/.cookie")),
        )
        .unwrap(),
    );
    let (chain, genesis) = checked_core_chain(rpc.as_ref()).unwrap();
    assert_eq!(
        chain.blocks, 0,
        "resource probe requires a fresh genesis-only Core"
    );
    assert_eq!(genesis, genesis_block(Network::Regtest).block_hash());
    let rows = benchmark_size("GROOT_BENCH_MATCHED_BLOCKS", 250).min(1_000);
    let path = directory.join("measurement-wallet.sqlite");
    assert!(!path.exists());
    let mut db = Connection::open(&path).unwrap();
    init_app_schema(&db).unwrap();
    let master = root_key(
        &Mnemonic::from_entropy(&[86; 32]).unwrap(),
        "Synthetic Core memory",
    )
    .unwrap();
    let settings = RecoveryScanSettingsDto {
        birthday_height: 1,
        gap_limit: 20,
    };
    db.execute(
        "INSERT INTO groot_recovery_settings (singleton,birthday_height,gap_limit) VALUES(1,?1,?2)",
        params![settings.birthday_height, settings.gap_limit],
    )
    .unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .lookahead(settings.gap_limit)
    .create_wallet(&mut db)
    .unwrap();
    let receive = wallet.reveal_next_address(KeychainKind::External).address;
    wallet.persist(&mut db).unwrap();
    let hashes = rpc.generate_to_address(rows as u64, &receive).unwrap();
    let mut total_block_bytes = 0_u64;
    for hash in &hashes {
        let block: serde_json::Value = rpc
            .call(
                "getblock",
                &[serde_json::json!(hash.to_string()), serde_json::json!(1)],
            )
            .unwrap();
        total_block_bytes += block["size"].as_u64().unwrap();
    }
    for attempt in 0..200 {
        if rpc
            .get_index_info()
            .unwrap()
            .basic_block_filter_index
            .is_some_and(|index| index.synced && index.best_block_height as usize == rows)
        {
            break;
        }
        assert!(attempt < 199, "owned Core filter index failed to catch up");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!has_completed_sync(&db).unwrap());
    let before_peak = peak_process_rss_bytes();
    let started = Instant::now();
    let cancel = AtomicBool::new(false);
    full_rescan_loaded_wallet(
        Arc::clone(&rpc),
        Some(RemoteHistorySource::CoreScan(rpc.as_ref())),
        &mut wallet,
        &mut db,
        &settings,
        "memory-probe",
        &cancel,
    )
    .unwrap();
    // The real recovery caller records the verified chain observation while
    // building its completion snapshot, inside the same SQLite transaction.
    // A successful rescan helper alone deliberately does not mark it synced.
    let completed = db.transaction().unwrap();
    snapshot_from(&wallet, &completed, Some(now().to_string()), false, None).unwrap();
    completed.commit().unwrap();
    finish_recovery_scan_record(&db, "memory-probe", "completed").unwrap();
    let elapsed = started.elapsed();
    let after_peak = peak_process_rss_bytes();
    assert_eq!(wallet.transactions().count(), rows);
    assert_eq!(wallet.latest_checkpoint().height(), rows as u32);
    assert!(has_completed_sync(&db).unwrap());
    let expected_balance = wallet.balance();
    drop(wallet);
    drop(db);
    let mut reopened = Connection::open(&path).unwrap();
    let recovered = load_wallet(&mut reopened).unwrap();
    assert!(has_completed_sync(&reopened).unwrap());
    assert_eq!(recovered.transactions().count(), rows);
    assert_eq!(recovered.latest_checkpoint().height(), rows as u32);
    assert_eq!(recovered.balance(), expected_balance);
    NativeMeasurements::report_resource(serde_json::json!({
        "kind": "actual-core-recovery-resource", "operation": "full_rescan_loaded_wallet_remote_core",
        "sourceCommit": std::env::var("GROOT_MEASUREMENT_COMMIT").ok(),
    "workingNativeSourceSha256": std::env::var("GROOT_MEASUREMENT_SOURCE_SHA256").ok(),
        "observations": 1, "matchedBlocks": rows, "serializedMatchedBlockBytes": total_block_bytes,
        "elapsedNs": elapsed.as_nanos(), "peakProcessRssBeforeBytes": before_peak,
        "peakProcessRssAfterBytes": after_peak,
        "peakHighWaterIncreaseBytes": after_peak.zip(before_peak).map(|(after,before)| after.saturating_sub(before)),
        "reopenedStateMatches": true, "result": "ok",
        "limits": "one fresh-process rescan plus transactional recovery-completion snapshot using small real Regtest coinbase blocks, not maximum-sized blocks, worst history, repeated latency or IPC; RSS is process-lifetime high-water"
    }));
    Ok(())
}
