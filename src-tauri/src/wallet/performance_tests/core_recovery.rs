//! Opt-in resource observation of actual Core-backed matched-block recovery.
use super::*;

#[cfg(test)]
#[test]
#[ignore = "opt-in actual Core matched-block recovery resource probe; fresh owned fixture required"]
fn measure_core_matched_block_recovery() -> Result<(), &'static str> {
    measure_recovery(false)
}

#[cfg(test)]
#[test]
#[ignore = "opt-in Core-validated near-maximum block resource probe; fresh owned fixture required"]
fn measure_large_core_matched_block_recovery() -> Result<(), &'static str> {
    measure_recovery(true)
}

#[cfg(test)]
fn measure_recovery(large_blocks: bool) -> Result<(), &'static str> {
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
    let rows = if large_blocks {
        benchmark_size("GROOT_BENCH_MATCHED_BLOCKS", 16).min(128)
    } else {
        benchmark_size("GROOT_BENCH_MATCHED_BLOCKS", 250).min(1_000)
    };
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
        birthday_height: if large_blocks { 121 } else { 1 },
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
    let hashes = if large_blocks {
        generate_large_blocks(rpc.as_ref(), rows, receive.script_pubkey())
    } else {
        rpc.generate_to_address(rows as u64, &receive).unwrap()
    };
    let mut total_block_bytes = 0_u64;
    let mut min_weight = u64::MAX;
    let mut max_weight = 0;
    for hash in &hashes {
        let block: serde_json::Value = rpc
            .call(
                "getblock",
                &[serde_json::json!(hash.to_string()), serde_json::json!(1)],
            )
            .unwrap();
        total_block_bytes += block["size"].as_u64().unwrap();
        let weight = block["weight"].as_u64().unwrap();
        min_weight = min_weight.min(weight);
        max_weight = max_weight.max(weight);
    }
    let target_height = settings.birthday_height - 1 + rows as u32;
    for attempt in 0..600 {
        if rpc
            .get_index_info()
            .unwrap()
            .basic_block_filter_index
            .is_some_and(|index| index.synced && index.best_block_height == target_height)
        {
            break;
        }
        assert!(attempt < 599, "owned Core filter index failed to catch up");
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
    assert_eq!(wallet.latest_checkpoint().height(), target_height);
    assert!(has_completed_sync(&db).unwrap());
    let expected_balance = wallet.balance();
    drop(wallet);
    drop(db);
    let mut reopened = Connection::open(&path).unwrap();
    let recovered = load_wallet(&mut reopened).unwrap();
    assert!(has_completed_sync(&reopened).unwrap());
    assert_eq!(recovered.transactions().count(), rows);
    assert_eq!(recovered.latest_checkpoint().height(), target_height);
    assert_eq!(recovered.balance(), expected_balance);
    NativeMeasurements::report_resource(serde_json::json!({
        "kind": "actual-core-recovery-resource", "operation": "full_rescan_loaded_wallet_remote_core",
        "sourceCommit": std::env::var("GROOT_MEASUREMENT_COMMIT").ok(),
    "workingNativeSourceSha256": std::env::var("GROOT_MEASUREMENT_SOURCE_SHA256").ok(),
        "observations": 1, "matchedBlocks": rows, "serializedMatchedBlockBytes": total_block_bytes,
        "minimumBlockWeightWu": min_weight, "maximumBlockWeightWu": max_weight,
        "coreAcceptedAllBlocks": true, "targetHeight": target_height,
        "elapsedNs": elapsed.as_nanos(), "peakProcessRssBeforeBytes": before_peak,
        "peakProcessRssAfterBytes": after_peak,
        "peakHighWaterIncreaseBytes": after_peak.zip(before_peak).map(|(after,before)| after.saturating_sub(before)),
        "reopenedStateMatches": true, "result": "ok",
        "limits": if large_blocks {
            "one fresh-process rescan plus transactional completion snapshot; Core-validated near-4MWU witness blocks with small wallet-relevant coinbases, not worst wallet-relevant history, repeated latency or IPC; RSS is process-lifetime high-water"
        } else {
            "one fresh-process rescan plus transactional completion snapshot using small real Regtest coinbase blocks, not maximum-sized blocks, worst history, repeated latency or IPC; RSS is process-lifetime high-water"
        }
    }));
    Ok(())
}

// Large consensus-valid witnesses expose retained-block growth without
// inflating the wallet's own transaction graph. Core validates every block.
#[cfg(test)]
fn generate_large_blocks(
    rpc: &Client,
    count: usize,
    receive: bdk_wallet::bitcoin::ScriptBuf,
) -> Vec<BlockHash> {
    use bdk_wallet::bitcoin::{
        absolute, block, opcodes::all::OP_2DROP, script::Builder, transaction::Version, Block,
        ScriptBuf, Sequence, TxMerkleNode, TxOut, Witness,
    };
    let padding_script = (0..200)
        .fold(Builder::new(), |builder, _| builder.push_opcode(OP_2DROP))
        .push_int(1)
        .into_script();
    let funding_address = Address::p2wsh(&padding_script, Network::Regtest);
    let funding = rpc.generate_to_address(120, &funding_address).unwrap();
    let mut inputs = funding[..19]
        .iter()
        .map(|hash| OutPoint::new(rpc.get_block(hash).unwrap().txdata[0].compute_txid(), 0))
        .collect::<Vec<_>>();
    let mut previous = rpc.get_block(funding.last().unwrap()).unwrap().header;
    let mut hashes = Vec::with_capacity(count);
    let witness_elements = std::iter::repeat_n(vec![0u8; 520], 400)
        .chain(std::iter::once(padding_script.as_bytes().to_vec()))
        .collect::<Vec<_>>();
    for index in 0..count {
        let height = 121 + index as u32;
        let padding = Transaction {
            version: Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: inputs
                .iter()
                .map(|previous_output| TxIn {
                    previous_output: *previous_output,
                    script_sig: ScriptBuf::new(),
                    sequence: Sequence::MAX,
                    witness: Witness::from_slice(&witness_elements),
                })
                .collect(),
            output: vec![
                TxOut {
                    value: Amount::from_sat(5_000_000_000),
                    script_pubkey: funding_address.script_pubkey(),
                };
                19
            ],
        };
        let coinbase = Transaction {
            version: Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint::null(),
                script_sig: Builder::new().push_int(i64::from(height)).into_script(),
                sequence: Sequence::MAX,
                witness: Witness::from_slice(&[[0u8; 32]]),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(if height < 150 {
                    5_000_000_000
                } else {
                    2_500_000_000
                }),
                script_pubkey: receive.clone(),
            }],
        };
        let next_txid = padding.compute_txid();
        let mut block = Block {
            header: block::Header {
                version: block::Version::from_consensus(4),
                prev_blockhash: previous.block_hash(),
                merkle_root: TxMerkleNode::all_zeros(),
                time: previous.time + 1,
                bits: previous.bits,
                nonce: 0,
            },
            txdata: vec![coinbase, padding],
        };
        let commitment =
            Block::compute_witness_commitment(&block.witness_root().unwrap(), &[0; 32]);
        let mut encoded = vec![0x6a, 0x24, 0xaa, 0x21, 0xa9, 0xed];
        encoded.extend_from_slice(commitment.as_byte_array());
        block.txdata[0].output.push(TxOut {
            value: Amount::ZERO,
            script_pubkey: ScriptBuf::from_bytes(encoded),
        });
        block.header.merkle_root = block.compute_merkle_root().unwrap();
        assert!((3_980_000..=4_000_000).contains(&block.weight().to_wu()));
        while block.header.validate_pow(block.header.target()).is_err() {
            block.header.nonce += 1;
        }
        rpc.submit_block(&block).unwrap();
        let hash = block.block_hash();
        assert_eq!(rpc.get_best_block_hash().unwrap(), hash);
        previous = block.header;
        inputs = (0..19).map(|vout| OutPoint::new(next_txid, vout)).collect();
        hashes.push(hash);
    }
    hashes
}
