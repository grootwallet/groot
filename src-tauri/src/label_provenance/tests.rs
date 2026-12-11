// Frozen pre-optimization oracle. Keep independent of the production work queue.
use super::*;
use bdk_wallet::bitcoin::{
    absolute::LockTime, bip32::Xpriv, hashes::Hash, transaction::Version, Amount, Network,
    ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
};

fn fixture_db() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=ON;
         CREATE TABLE groot_addresses(idx INTEGER PRIMARY KEY, label TEXT NOT NULL, created_at INTEGER NOT NULL);
         CREATE TABLE groot_proposals(proposal_id TEXT PRIMARY KEY, label TEXT NOT NULL, created_at INTEGER NOT NULL, txid TEXT, status TEXT);"
    ).unwrap();
    init_schema(&db).unwrap();
    for index in 0..3 {
        insert_legacy_label(
            &db,
            &format!("label-{index}"),
            &format!("Label {index}"),
            LabelOrigin::Receive,
            1,
            "address",
            &index.to_string(),
        )
        .unwrap();
    }
    db
}

fn persisted_rows(db: &Connection) -> Vec<(String, Vec<String>)> {
    let tables = db
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    tables
        .into_iter()
        .map(|table| {
            let mut statement = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
            let columns = statement.column_count();
            let mut rows = statement
                .query_map([], |row| {
                    (0..columns)
                        .map(|column| row.get::<_, bdk_wallet::rusqlite::types::Value>(column))
                        .collect::<Result<Vec<_>, _>>()
                })
                .unwrap()
                .map(|row| format!("{:?}", row.unwrap()))
                .collect::<Vec<_>>();
            rows.sort();
            (table, rows)
        })
        .collect()
}

fn compare(wallet: &Wallet, old: &Connection, new: &Connection, time: u64) {
    legacy_reconcile_wallet_outputs(wallet, old, time).unwrap();
    reconcile_wallet_outputs(wallet, new, time).unwrap();
    assert_eq!(persisted_rows(old), persisted_rows(new));
    let context = summary_context(new).unwrap();
    for tx in wallet.transactions() {
        for (vout, output) in tx.tx_node.tx.output.iter().enumerate() {
            if wallet
                .derivation_of_spk(output.script_pubkey.clone())
                .is_some()
            {
                let outpoint = format!("{}:{vout}", tx.tx_node.txid);
                assert_eq!(
                    serde_json::to_value(legacy_output_summary(old, &outpoint).unwrap()).unwrap(),
                    serde_json::to_value(
                        output_summary_with_context(new, &outpoint, &context).unwrap()
                    )
                    .unwrap()
                );
            }
        }
    }
}

fn transaction(inputs: Vec<OutPoint>, script: ScriptBuf, value: u64) -> Transaction {
    Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: inputs
            .into_iter()
            .map(|previous_output| TxIn {
                previous_output,
                script_sig: ScriptBuf::new(),
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: Witness::new(),
            })
            .collect(),
        output: vec![TxOut {
            value: Amount::from_sat(value),
            script_pubkey: script,
        }],
    }
}

#[test]
fn work_queue_matches_legacy_for_chains_mixed_unknown_reuse_and_replacement() {
    for seed in 1..=8 {
        let master = Xpriv::new_master(Network::Regtest, &[seed; 32]).unwrap();
        let mut wallet =
            Wallet::create(format!("wpkh({master}/0/*)"), format!("wpkh({master}/1/*)"))
                .network(Network::Regtest)
                .create_wallet_no_persist()
                .unwrap();
        let old = fixture_db();
        let new = fixture_db();
        let roots = (0..4)
            .map(|i| {
                transaction(
                    vec![OutPoint::new(Txid::from_byte_array([i + 30; 32]), 0)],
                    wallet
                        .reveal_next_address(KeychainKind::External)
                        .address
                        .script_pubkey(),
                    100_000,
                )
            })
            .collect::<Vec<_>>();
        let mut graph = roots.clone();
        let mut input = OutPoint::new(roots[0].compute_txid(), 0);
        for depth in 0..12 {
            let mut inputs = vec![input];
            if depth < 3 {
                inputs.push(OutPoint::new(roots[depth + 1].compute_txid(), 0));
            }
            let tx = transaction(
                inputs,
                wallet
                    .reveal_next_address(KeychainKind::Internal)
                    .address
                    .script_pubkey(),
                90_000 - depth as u64 * 1_000,
            );
            input = OutPoint::new(tx.compute_txid(), 0);
            graph.push(tx);
        }
        // Reverse arrival and alternating timestamps exercise graph order independent
        // of insertion order. The fourth root is deliberately unlabeled.
        wallet.apply_unconfirmed_txs(graph.iter().rev().enumerate().map(|(i, tx)| {
            (
                tx.clone(),
                if seed % 2 == 0 {
                    i as u64 + 1
                } else {
                    100 - i as u64
                },
            )
        }));
        compare(&wallet, &old, &new, 200);
        compare(&wallet, &old, &new, 201);
        for db in [&old, &new] {
            insert_legacy_label(
                db,
                "extra",
                "Extra output label",
                LabelOrigin::Imported,
                202,
                "output",
                &format!("{}:0", graph[5].compute_txid()),
            )
            .unwrap();
        }
        compare(&wallet, &old, &new, 203);
        let original = graph.last().unwrap();
        let mut replacement = original.clone();
        replacement.output[0].value = Amount::from_sat(70_000);
        wallet.apply_unconfirmed_txs([(replacement.clone(), 300)]);
        assert!(wallet
            .transactions()
            .any(|tx| tx.tx_node.txid == replacement.compute_txid()));
        compare(&wallet, &old, &new, 301);
        wallet.apply_evicted_txs([(replacement.compute_txid(), 400)]);
        wallet.apply_unconfirmed_txs([(original.clone(), 401)]);
        assert!(wallet
            .transactions()
            .any(|tx| tx.tx_node.txid == original.compute_txid()));
        compare(&wallet, &old, &new, 402);
        // Returning to a receive address must preserve historical address reuse.
        let reused = transaction(
            vec![input],
            wallet
                .peek_address(KeychainKind::External, 0)
                .address
                .script_pubkey(),
            60_000,
        );
        wallet.apply_unconfirmed_txs([(reused, 500)]);
        compare(&wallet, &old, &new, 501);
        init_schema(&old).unwrap();
        init_schema(&new).unwrap();
        compare(&wallet, &old, &new, 502);
    }
}

// Frozen three-query read oracle, independent of the optimized compound query.
fn legacy_source_provenance(
    db: &Connection,
    outpoint: &str,
) -> Result<SourceProvenance, bdk_wallet::rusqlite::Error> {
    let state = db
        .query_row(
            "SELECT provenance_state FROM groot_output_lineage WHERE outpoint = ?1",
            params![outpoint],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(state) = state else {
        return Ok(SourceProvenance::unknown());
    };
    let labels: BTreeSet<String> = {
        let mut statement = db.prepare(
            "SELECT label_id FROM groot_output_provenance WHERE outpoint = ?1 ORDER BY label_id",
        )?;
        let values = statement
            .query_map(params![outpoint], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        values.into_iter().collect()
    };
    let clusters: BTreeSet<String> = {
        let mut statement = db.prepare(
            "SELECT cluster_id FROM groot_output_clusters WHERE outpoint = ?1 ORDER BY cluster_id",
        )?;
        let values = statement
            .query_map(params![outpoint], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        values.into_iter().collect()
    };
    if clusters.is_empty() || (state != "unknown" && labels.is_empty()) {
        return Err(bdk_wallet::rusqlite::Error::InvalidQuery);
    }
    Ok(SourceProvenance {
        labels,
        clusters,
        unknown: state == "unknown",
    })
}

#[test]
fn compound_provenance_read_matches_legacy_and_rejects_incomplete_evidence() {
    for state in [None, Some("unknown"), Some("known"), Some("mixed")] {
        for label_count in [0, 1, 3] {
            for cluster_count in [0, 1, 4] {
                let db = fixture_db();
                // Deliberately permit orphan rows to verify the missing-lineage
                // behavior of corrupt/partially imported fixture data as well.
                db.execute_batch("PRAGMA foreign_keys=OFF").unwrap();
                if let Some(state) = state {
                    db.execute("INSERT INTO groot_output_lineage(outpoint,source_txid,context,provenance_state) VALUES('synthetic:0','synthetic','received',?1)", [state]).unwrap();
                }
                for index in 0..label_count {
                    db.execute(
                        "INSERT INTO groot_output_provenance VALUES('synthetic:0',?1)",
                        [format!("label-{index}")],
                    )
                    .unwrap();
                }
                for index in 0..cluster_count {
                    db.execute(
                        "INSERT INTO groot_output_clusters VALUES('synthetic:0',?1)",
                        [format!("cluster-{index}")],
                    )
                    .unwrap();
                }
                let expected = legacy_source_provenance(&db, "synthetic:0");
                let actual = source_provenance(&db, "synthetic:0");
                match (expected, actual) {
                    (Ok(expected), Ok(actual)) => assert_eq!(actual, expected),
                    (Err(expected), Err(actual)) => {
                        assert_eq!(actual.to_string(), expected.to_string())
                    }
                    (expected, actual) => panic!("read mismatch: {expected:?} / {actual:?}"),
                }
            }
        }
    }
}

#[test]
fn compound_provenance_read_does_not_cache_wallet_data_or_hide_corruption() {
    let db = fixture_db();
    assert_eq!(
        source_provenance(&db, "synthetic:0").unwrap(),
        SourceProvenance::unknown()
    );
    db.execute("INSERT INTO groot_output_lineage(outpoint,source_txid,context,provenance_state) VALUES('synthetic:0','synthetic','received','unknown')", []).unwrap();
    assert!(source_provenance(&db, "synthetic:0").is_err());
    db.execute("INSERT INTO groot_privacy_clusters VALUES('cluster',1)", [])
        .unwrap();
    db.execute(
        "INSERT INTO groot_output_clusters VALUES('synthetic:0','cluster')",
        [],
    )
    .unwrap();
    assert!(source_provenance(&db, "synthetic:0").unwrap().unknown);
    db.execute(
        "UPDATE groot_output_lineage SET provenance_state='known'",
        [],
    )
    .unwrap();
    assert!(source_provenance(&db, "synthetic:0").is_err());
    db.execute(
        "INSERT INTO groot_output_provenance VALUES('synthetic:0','label-0')",
        [],
    )
    .unwrap();
    assert!(!source_provenance(&db, "synthetic:0").unwrap().unknown);
    let other = fixture_db();
    assert_eq!(
        source_provenance(&other, "synthetic:0").unwrap(),
        SourceProvenance::unknown()
    );
    db.execute_batch("PRAGMA foreign_keys=OFF; UPDATE groot_output_clusters SET cluster_id=x'80'")
        .unwrap();
    assert!(legacy_source_provenance(&db, "synthetic:0").is_err());
    assert!(source_provenance(&db, "synthetic:0").is_err());
}

#[test]
fn reuse_follows_canonical_receipts_not_retained_rbf_or_evicted_lineage() {
    for multisig in [false, true] {
        let keys =
            [61, 62, 63].map(|seed| Xpriv::new_master(Network::Regtest, &[seed; 32]).unwrap());
        let descriptor = |branch| {
            if multisig {
                format!(
                    "wsh(sortedmulti(2,{}/{branch}/*,{}/{branch}/*,{}/{branch}/*))",
                    keys[0], keys[1], keys[2]
                )
            } else {
                format!("wpkh({}/{branch}/*)", keys[0])
            }
        };
        let mut wallet = Wallet::create(descriptor(0), descriptor(1))
            .network(Network::Regtest)
            .create_wallet_no_persist()
            .unwrap();
        let db = fixture_db();
        let script = wallet
            .reveal_next_address(KeychainKind::External)
            .address
            .script_pubkey();
        let original = transaction(
            vec![OutPoint::new(Txid::from_byte_array([71; 32]), 0)],
            script.clone(),
            50_000,
        );
        let original_outpoint = OutPoint::new(original.compute_txid(), 0).to_string();
        wallet.apply_unconfirmed_txs([(original.clone(), 1)]);
        reconcile_wallet_outputs(&wallet, &db, 1).unwrap();
        assert!(
            !output_summary(&db, &original_outpoint)
                .unwrap()
                .address_reused
        );

        let mut replacement = original.clone();
        replacement.output[0].value = Amount::from_sat(49_000);
        let replacement_outpoint = OutPoint::new(replacement.compute_txid(), 0).to_string();
        wallet.apply_unconfirmed_txs([(replacement.clone(), 2)]);
        assert_eq!(wallet.transactions().count(), 1);
        reconcile_wallet_outputs(&wallet, &db, 2).unwrap();
        // Simulate a previously persisted false positive; ordinary reconciliation repairs it.
        db.execute("UPDATE groot_output_lineage SET address_reused=1", [])
            .unwrap();
        reconcile_wallet_outputs(&wallet, &db, 3).unwrap();
        for outpoint in [&original_outpoint, &replacement_outpoint] {
            let summary = output_summary(&db, outpoint).unwrap();
            assert!(!summary.address_reused);
            assert_eq!(summary.labels.len(), 1);
        }
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_output_lineage", [], |row| row
                .get::<_, u32>(
                0
            ))
            .unwrap(),
            2
        );
        let stable = persisted_rows(&db);
        reconcile_wallet_outputs(&wallet, &db, 4).unwrap();
        assert_eq!(persisted_rows(&db), stable);

        // If the original wins again, the replacement's retained row still is not reuse.
        wallet.apply_evicted_txs([(replacement.compute_txid(), 5)]);
        wallet.apply_unconfirmed_txs([(original.clone(), 6)]);
        reconcile_wallet_outputs(&wallet, &db, 6).unwrap();
        assert!(
            !output_summary(&db, &original_outpoint)
                .unwrap()
                .address_reused
        );

        let second = transaction(
            vec![OutPoint::new(Txid::from_byte_array([72; 32]), 0)],
            script,
            30_000,
        );
        wallet.apply_unconfirmed_txs([(second.clone(), 7)]);
        reconcile_wallet_outputs(&wallet, &db, 7).unwrap();
        assert!(
            output_summary(&db, &original_outpoint)
                .unwrap()
                .address_reused
        );
        // Spending one receipt does not erase real address reuse from history.
        let spend = transaction(
            vec![OutPoint::new(second.compute_txid(), 0)],
            wallet
                .reveal_next_address(KeychainKind::Internal)
                .address
                .script_pubkey(),
            29_000,
        );
        wallet.apply_unconfirmed_txs([(spend.clone(), 8)]);
        reconcile_wallet_outputs(&wallet, &db, 8).unwrap();
        assert!(
            output_summary(&db, &original_outpoint)
                .unwrap()
                .address_reused
        );
        wallet.apply_evicted_txs([(second.compute_txid(), 9), (spend.compute_txid(), 9)]);
        reconcile_wallet_outputs(&wallet, &db, 9).unwrap();
        assert!(
            !output_summary(&db, &original_outpoint)
                .unwrap()
                .address_reused
        );

        // Two outputs in one valid transaction to the same address really are reuse.
        let mut duplicate = original.clone();
        duplicate.output.push(duplicate.output[0].clone());
        wallet.apply_unconfirmed_txs([(duplicate, 10)]);
        reconcile_wallet_outputs(&wallet, &db, 10).unwrap();
        assert!(
            output_summary(&db, &original_outpoint)
                .unwrap()
                .address_reused
        );
    }
}

#[test]
fn grouped_reuse_refresh_matches_legacy_and_skips_unchanged_row_writes() {
    let db = fixture_db();
    for (index, (address, reused)) in [
        (Some(0), 0),
        (Some(0), 0),
        (Some(1), 1),
        (None, 1),
        (Some(2), 0),
        (Some(2), 1),
    ]
    .into_iter()
    .enumerate()
    {
        db.execute("INSERT INTO groot_output_lineage(outpoint,source_txid,context,provenance_state,address_idx,address_reused) VALUES(?1,'synthetic','received','unknown',?2,?3)", params![format!("synthetic:{index}"),address,reused]).unwrap();
    }
    let reused = BTreeSet::from([0, 2]);
    assert_eq!(refresh_address_reuse(&db, &reused).unwrap(), 5);
    assert_eq!(refresh_address_reuse(&db, &reused).unwrap(), 0);
    let before = persisted_rows(&db);
    db.execute("UPDATE groot_output_lineage SET address_reused = CASE WHEN address_idx IS NOT NULL AND (SELECT COUNT(*) FROM groot_output_lineage sibling WHERE sibling.address_idx = groot_output_lineage.address_idx) > 1 THEN 1 ELSE 0 END", []).unwrap();
    assert_eq!(persisted_rows(&db), before);
    db.execute_batch(
        "BEGIN; UPDATE groot_output_lineage SET address_idx=3 WHERE outpoint='synthetic:5'",
    )
    .unwrap();
    assert_eq!(refresh_address_reuse(&db, &BTreeSet::from([0])).unwrap(), 2);
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(persisted_rows(&db), before);
    assert_eq!(refresh_address_reuse(&db, &reused).unwrap(), 0);
}

#[test]
fn grouped_reuse_plan_has_no_per_output_correlated_scan() {
    let db = fixture_db();
    let mut statement = db
        .prepare(&format!("EXPLAIN QUERY PLAN {REFRESH_ADDRESS_REUSE_SQL}"))
        .unwrap();
    let plan = statement
        .query_map(params!["[]"], |row| row.get::<_, String>(3))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
        .join("\n");
    assert!(plan.contains("MATERIALIZE reused"), "{plan}");
    assert!(!plan.contains("CORRELATED"), "{plan}");
}

fn legacy_reconcile_wallet_outputs(
    wallet: &Wallet,
    db: &Connection,
    created_at: u64,
) -> Result<(), bdk_wallet::rusqlite::Error> {
    let transaction_count = wallet.transactions().count();
    for _ in 0..transaction_count.saturating_add(1) {
        for canonical in wallet.transactions() {
            let transaction = canonical.tx_node.tx.as_ref();
            let txid = transaction.compute_txid().to_string();
            let input_sources = transaction
                .input
                .iter()
                .map(|input| legacy_source_provenance(db, &input.previous_output.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            let derived = derive_change_provenance(&input_sources);
            record_cluster_links(db, &derived.clusters, &txid, created_at)?;
            for input in &transaction.input {
                db.execute(
                    "INSERT OR IGNORE INTO groot_transaction_inputs(txid, outpoint) VALUES(?1, ?2)",
                    params![txid, input.previous_output.to_string()],
                )?;
            }

            for (vout, output) in transaction.output.iter().enumerate() {
                let Some((keychain, derivation_index)) =
                    wallet.derivation_of_spk(output.script_pubkey.clone())
                else {
                    continue;
                };
                let outpoint = OutPoint {
                    txid: transaction.compute_txid(),
                    vout: vout as u32,
                }
                .to_string();
                if keychain == KeychainKind::External {
                    let labels = labels_for_subject(db, "address", &derivation_index.to_string())?;
                    let provenance = if labels.is_empty() {
                        DerivedProvenance {
                            labels: BTreeSet::new(),
                            clusters: BTreeSet::new(),
                            state: ProvenanceState::Unknown,
                        }
                    } else {
                        DerivedProvenance {
                            labels: labels.into_iter().map(|label| label.id).collect(),
                            clusters: BTreeSet::new(),
                            state: ProvenanceState::Known,
                        }
                    };
                    let receive_cluster =
                        BTreeSet::from([format!("cluster-address-{derivation_index}")]);
                    materialize_output(
                        db,
                        OutputMaterialization {
                            outpoint: &outpoint,
                            txid: &txid,
                            context: "received",
                            address_idx: Some(derivation_index),
                            provenance: &provenance,
                            clusters: &receive_cluster,
                            created_at,
                        },
                    )?;
                } else {
                    materialize_output(
                        db,
                        OutputMaterialization {
                            outpoint: &outpoint,
                            txid: &txid,
                            context: "change",
                            address_idx: None,
                            provenance: &derived,
                            clusters: &derived.clusters,
                            created_at,
                        },
                    )?;
                }
            }
        }
    }

    db.execute(
        "UPDATE groot_output_lineage
         SET address_reused = CASE WHEN address_idx IS NOT NULL AND (
           SELECT COUNT(*) FROM groot_output_lineage sibling
           WHERE sibling.address_idx = groot_output_lineage.address_idx
         ) > 1 THEN 1 ELSE 0 END",
        [],
    )?;
    Ok(())
}

// Read oracles retained from immutable 8a64ea15, independently of the bulk maps.
fn legacy_output_summary(
    db: &Connection,
    outpoint: &str,
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    let links = cluster_links(db)?;
    let lineage = db
        .query_row(
            "SELECT context, provenance_state, address_reused, source_txid FROM groot_output_lineage WHERE outpoint = ?1",
            params![outpoint],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((context, state, address_reused, source_transaction_id)) = lineage else {
        return Ok(ProvenanceSummaryDto::unknown("unknown"));
    };
    let labels = {
        let mut statement = db.prepare(
            "SELECT label.label_id, label.text, 'receive'
             FROM groot_output_provenance provenance
             JOIN groot_labels label ON label.label_id = provenance.label_id
             WHERE provenance.outpoint = ?1 ORDER BY label.created_at, label.label_id",
        )?;
        let labels = statement
            .query_map(params![outpoint], |row| {
                Ok(PermanentLabelDto {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    origin: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        labels
    };
    let clusters = legacy_source_provenance(db, outpoint)?.clusters;
    let source_intent_label = payment_label_for_txid(db, &source_transaction_id)?;
    let source_outpoints = {
        let mut statement = db.prepare(
            "SELECT outpoint FROM groot_transaction_inputs WHERE txid = ?1 ORDER BY outpoint",
        )?;
        let rows = statement
            .query_map(params![source_transaction_id], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    Ok(ProvenanceSummaryDto {
        state: match state.as_str() {
            "known" => ProvenanceState::Known,
            "mixed" => ProvenanceState::Mixed,
            _ => ProvenanceState::Unknown,
        },
        context,
        labels,
        cluster_count: connected_cluster_count(&clusters, &links),
        address_reused,
        source_transaction_id: Some(source_transaction_id),
        source_intent_label,
        source_outpoints,
    })
}

fn legacy_funding_summary(
    db: &Connection,
    outpoints: &[String],
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    let links = cluster_links(db)?;
    let sources = outpoints
        .iter()
        .map(|outpoint| legacy_source_provenance(db, outpoint))
        .collect::<Result<Vec<_>, _>>()?;
    let derived = derive_change_provenance(&sources);
    let mut labels = Vec::new();
    for label_id in &derived.labels {
        if let Some(label) = db
            .query_row(
                "SELECT label_id, text, 'receive' FROM groot_labels WHERE label_id = ?1",
                params![label_id],
                |row| {
                    Ok(PermanentLabelDto {
                        id: row.get(0)?,
                        text: row.get(1)?,
                        origin: row.get(2)?,
                    })
                },
            )
            .optional()?
        {
            labels.push(label);
        }
    }
    Ok(ProvenanceSummaryDto {
        state: derived.state,
        context: "funding".to_owned(),
        labels,
        cluster_count: connected_cluster_count(&derived.clusters, &links),
        address_reused: outpoints.iter().any(|outpoint| {
            db.query_row(
                "SELECT address_reused FROM groot_output_lineage WHERE outpoint = ?1",
                params![outpoint],
                |row| row.get::<_, bool>(0),
            )
            .unwrap_or(false)
        }),
        source_transaction_id: None,
        source_intent_label: None,
        source_outpoints: Vec::new(),
    })
}

fn legacy_transaction_funding_summary(
    db: &Connection,
    txid: &str,
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    let outpoints = {
        let mut statement = db.prepare(
            "SELECT outpoint FROM groot_transaction_inputs WHERE txid = ?1 ORDER BY outpoint",
        )?;
        let rows = statement
            .query_map(params![txid], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    legacy_funding_summary(db, &outpoints)
}

#[test]
fn bulk_summaries_match_frozen_reads_for_missing_orphan_unknown_and_corrupt_sources() {
    for state in [None, Some("unknown"), Some("known"), Some("mixed")] {
        for label_count in [0, 1, 3] {
            for cluster_count in [0, 1, 4] {
                let db = fixture_db();
                db.execute_batch("PRAGMA foreign_keys=OFF").unwrap();
                if let Some(state) = state {
                    db.execute("INSERT INTO groot_output_lineage(outpoint,source_txid,context,provenance_state) VALUES('synthetic:0','synthetic','received',?1)", [state]).unwrap();
                }
                for index in 0..label_count {
                    db.execute(
                        "INSERT INTO groot_output_provenance VALUES('synthetic:0',?1)",
                        [format!("label-{index}")],
                    )
                    .unwrap();
                }
                for index in 0..cluster_count {
                    db.execute(
                        "INSERT INTO groot_output_clusters VALUES('synthetic:0',?1)",
                        [format!("cluster-{index}")],
                    )
                    .unwrap();
                }
                db.execute(
                    "INSERT INTO groot_transaction_inputs VALUES('spend','synthetic:0')",
                    [],
                )
                .unwrap();
                let context = summary_context(&db).unwrap();
                for (expected, actual) in [
                    (
                        legacy_output_summary(&db, "synthetic:0"),
                        output_summary_with_context(&db, "synthetic:0", &context),
                    ),
                    (
                        legacy_funding_summary(&db, &["synthetic:0".into(), "absent:0".into()]),
                        funding_summary_with_context(
                            &db,
                            &["synthetic:0".into(), "absent:0".into()],
                            &context,
                        ),
                    ),
                    (
                        legacy_transaction_funding_summary(&db, "spend"),
                        transaction_funding_summary_with_context(&db, "spend", &context),
                    ),
                ] {
                    match (expected, actual) {
                        (Ok(expected), Ok(actual)) => assert_eq!(actual, expected),
                        (Err(expected), Err(actual)) => {
                            assert_eq!(actual.to_string(), expected.to_string())
                        }
                        (expected, actual) => {
                            panic!("bulk read mismatch: {expected:?} / {actual:?}")
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn bulk_reads_are_connection_bound_lazy_about_unused_corruption_and_fresh_per_operation() {
    let db = fixture_db();
    db.execute_batch("PRAGMA foreign_keys=OFF").unwrap();
    db.execute("INSERT INTO groot_output_lineage(outpoint,source_txid,context,provenance_state) VALUES('good:0','good','received','known'),('unused:0','unused','received','known')", []).unwrap();
    db.execute(
        "INSERT INTO groot_output_provenance VALUES('good:0','label-0')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_output_clusters VALUES('good:0','cluster'),('orphan:0',x'80')",
        [],
    )
    .unwrap();
    let other = fixture_db();
    {
        let context = summary_context(&db).unwrap();
        assert_eq!(
            output_summary_with_context(&db, "good:0", &context).unwrap(),
            legacy_output_summary(&db, "good:0").unwrap()
        );
        assert!(output_summary_with_context(&db, "unused:0", &context).is_err());
        assert_eq!(
            output_summary_with_context(&db, "orphan:0", &context).unwrap(),
            ProvenanceSummaryDto::unknown("unknown")
        );
        assert_eq!(
            funding_summary_with_context(&db, &["orphan:0".into()], &context)
                .unwrap()
                .state,
            ProvenanceState::Unknown
        );
        assert!(output_summary_with_context(&other, "good:0", &context).is_err());
        assert!(funding_summary_with_context(&other, &[], &context).is_err());
        assert!(payment_label_for_txid_with_context(&other, "good", &context).is_err());
        assert!(transaction_funding_summary_with_context(&other, "good", &context).is_err());
    }
    db.execute(
        "DELETE FROM groot_output_provenance WHERE outpoint='good:0'",
        [],
    )
    .unwrap();
    let next = summary_context(&db).unwrap();
    assert!(output_summary_with_context(&db, "good:0", &next).is_err());
}

#[test]
fn bulk_summaries_preserve_permanent_extra_label_order_payment_precedence_and_components() {
    let db = fixture_db();
    for (outpoint, cluster) in [("one:0", "a"), ("two:0", "b")] {
        materialize_output(
            &db,
            OutputMaterialization {
                outpoint,
                txid: "payment",
                context: "received",
                address_idx: Some(0),
                provenance: &DerivedProvenance {
                    labels: BTreeSet::from(["label-2".into(), "label-0".into()]),
                    clusters: BTreeSet::new(),
                    state: ProvenanceState::Known,
                },
                clusters: &BTreeSet::from([cluster.into()]),
                created_at: 3,
            },
        )
        .unwrap();
    }
    record_cluster_links(&db, &BTreeSet::from(["a".into(), "b".into()]), "payment", 4).unwrap();
    let first = assign_new_label(
        &db,
        "First intent",
        LabelOrigin::Payment,
        "transaction_intent",
        "p-one",
        4,
    )
    .unwrap();
    assign_labels(
        &db,
        &["Bound payment".into(), "Additional payment".into()],
        LabelOrigin::Payment,
        "transaction",
        "payment",
        5,
    )
    .unwrap();
    db.execute("INSERT INTO groot_proposals(proposal_id,label,created_at,txid,status) VALUES('p-one','First intent',4,'payment','broadcast'),('p-two','Second intent',5,'ambiguous','broadcast'),('p-three','Third intent',6,'ambiguous','broadcast')", []).unwrap();
    for id in ["p-two", "p-three"] {
        db.execute("INSERT INTO groot_label_assignments(label_id,subject_kind,subject_id,assigned_at) VALUES(?1,'transaction_intent',?2,6)", params![first, id]).unwrap();
    }
    db.execute(
        "INSERT INTO groot_transaction_inputs VALUES('payment','one:0'),('payment','two:0')",
        [],
    )
    .unwrap();
    let context = summary_context(&db).unwrap();
    for txid in ["payment", "ambiguous", "absent"] {
        assert_eq!(
            payment_label_for_txid_with_context(&db, txid, &context).unwrap(),
            payment_label_for_txid(&db, txid).unwrap()
        );
        assert_eq!(
            transaction_funding_summary_with_context(&db, txid, &context).unwrap(),
            legacy_transaction_funding_summary(&db, txid).unwrap()
        );
    }
    assert_eq!(
        output_summary_with_context(&db, "one:0", &context).unwrap(),
        legacy_output_summary(&db, "one:0").unwrap()
    );
    assert_eq!(
        funding_summary_with_context(&db, &["one:0".into(), "two:0".into()], &context)
            .unwrap()
            .cluster_count,
        1
    );
}

thread_local! {
    static STATEMENTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

unsafe extern "C" fn count_statement(
    _kind: u32,
    _context: *mut std::ffi::c_void,
    _statement: *mut std::ffi::c_void,
    _sql: *mut std::ffi::c_void,
) -> std::ffi::c_int {
    STATEMENTS.with(|count| count.set(count.get().saturating_add(1)));
    0
}

fn statement_count(db: &Connection, action: impl FnOnce()) -> usize {
    use bdk_wallet::rusqlite::ffi;
    STATEMENTS.with(|count| count.set(0));
    // SAFETY: this test owns the live connection; the callback records only a
    // count on the same thread and never reads SQL, bound values or pointers.
    unsafe {
        ffi::sqlite3_trace_v2(
            db.handle(),
            ffi::SQLITE_TRACE_STMT,
            Some(count_statement),
            std::ptr::null_mut(),
        );
    }
    action();
    // SAFETY: the connection remains live and the callback is disabled before return.
    unsafe {
        ffi::sqlite3_trace_v2(db.handle(), 0, None, std::ptr::null_mut());
    }
    STATEMENTS.with(std::cell::Cell::get)
}

#[test]
fn warm_reconcile_and_bulk_row_reads_have_constant_sql_and_do_not_rewrite_unchanged_evidence() {
    let mut budgets = Vec::new();
    for count in [8, 128] {
        let master = Xpriv::new_master(Network::Regtest, &[28; 32]).unwrap();
        let mut wallet =
            Wallet::create(format!("wpkh({master}/0/*)"), format!("wpkh({master}/1/*)"))
                .network(Network::Regtest)
                .create_wallet_no_persist()
                .unwrap();
        wallet
            .reveal_addresses_to(KeychainKind::External, 2)
            .for_each(drop);
        let db = fixture_db();
        let mut outpoints = Vec::new();
        for index in 0..count {
            let tx = transaction(
                vec![OutPoint::new(Txid::all_zeros(), index)],
                wallet
                    .peek_address(KeychainKind::External, index % 3)
                    .address
                    .script_pubkey(),
                10_000 + u64::from(index),
            );
            outpoints.push(format!("{}:0", tx.compute_txid()));
            wallet.apply_unconfirmed_txs([(tx, u64::from(index) + 1)]);
        }
        reconcile_wallet_outputs(&wallet, &db, 1).unwrap();
        let before = persisted_rows(&db);
        let changes = db.total_changes();
        let reconcile = statement_count(&db, || reconcile_wallet_outputs(&wallet, &db, 2).unwrap());
        assert_eq!(db.total_changes(), changes);
        assert_eq!(persisted_rows(&db), before);
        let summaries = statement_count(&db, || {
            let context = summary_context(&db).unwrap();
            for outpoint in &outpoints {
                let expected = output_summary_with_context(&db, outpoint, &context).unwrap();
                assert_eq!(expected.labels.len(), 1);
                funding_summary_with_context(&db, std::slice::from_ref(outpoint), &context)
                    .unwrap();
                let txid = outpoint.split(':').next().unwrap();
                transaction_funding_summary_with_context(&db, txid, &context).unwrap();
                payment_label_for_txid_with_context(&db, txid, &context).unwrap();
            }
        });
        assert!(
            reconcile <= 12,
            "unexpected warm reconciliation SQL budget: {reconcile}"
        );
        assert!(
            summaries <= 12,
            "unexpected bulk read SQL budget: {summaries}"
        );
        budgets.push((reconcile, summaries));
    }
    assert_eq!(budgets[0], budgets[1]);
}
