//! Opt-in timings of actual native helpers with disposable synthetic policies.
use super::*;

fn proposal_measurement_metadata(kind: &str) -> (MultisigWalletDto, Vec<Xpriv>) {
    use crate::recovery::SpendingPath;
    use bdk_wallet::bitcoin::NetworkKind;

    let count = match kind {
        "standard" => 3,
        "partner" => 8,
        "family" => 7,
        _ => unreachable!(),
    };
    let secp = Secp256k1::new();
    let roots = (1_u8..=count)
        .map(|index| Xpriv::new_master(NetworkKind::Test, &[index; 32]).unwrap())
        .collect::<Vec<_>>();
    let path = DerivationPath::from_str(multisig_account_path()).unwrap();
    let cosigners = roots
        .iter()
        .enumerate()
        .map(|(index, master)| {
            let account = master.derive_priv(&secp, &path).unwrap();
            CosignerInput {
                id: format!("key-{}", index + 1),
                label: format!("Synthetic signer {}", index + 1),
                fingerprint: master.fingerprint(&secp).to_string(),
                xpub: Xpub::from_priv(&secp, &account).to_string(),
                derivation_path: multisig_account_path().to_owned(),
                source: CosignerSource::Manual,
                device_type: None,
            }
        })
        .collect();
    let preview = PolicyInput {
        name: "Synthetic measurement".to_owned(),
        threshold: 2,
        cosigners,
    }
    .preview()
    .unwrap();
    let mut metadata = MultisigWalletDto {
        kind: "multisig".to_owned(),
        name: preview.name,
        threshold: preview.threshold,
        cosigners: preview.cosigners,
        external_descriptor: preview.external_descriptor,
        internal_descriptor: preview.internal_descriptor,
        created_at: "1".to_owned(),
        policy_type: "standard".to_owned(),
        recovery_template: None,
        spending_paths: Vec::new(),
    };
    let template = match kind {
        "partner" => Some(RecoveryTemplate::PartnerContinuityV1 {
            owner: SpendingPath::new(2, ["key-1", "key-2", "key-3"]),
            partner: SpendingPath::new(2, ["key-4", "key-5"]),
            estate: SpendingPath::new(2, ["key-6", "key-7", "key-8"]),
        }),
        "family" => Some(RecoveryTemplate::FamilyContinuityV1 {
            parents: SpendingPath::new(2, ["key-1", "key-2"]),
            child_assistance: SpendingPath::new(1, ["key-3", "key-4"]),
            child_inheritance: SpendingPath::new(2, ["key-5", "key-6"]),
            executor_signer_id: "key-7".to_owned(),
        }),
        _ => None,
    };
    if let Some(template) = template {
        let analysis = analyze_template(&template, &metadata.cosigners).unwrap();
        metadata.external_descriptor = analysis.external_descriptor;
        metadata.internal_descriptor = analysis.internal_descriptor;
        metadata.spending_paths = analysis.paths;
        metadata.policy_type = recovery_policy_type(&template).to_owned();
        metadata.recovery_template = Some(template);
    }
    (metadata, roots)
}

fn sign_measurement_psbt(unsigned: &Psbt, roots: &[Xpriv]) -> Psbt {
    use bdk_wallet::bitcoin::{ecdsa, sighash::SighashCache};

    let secp = Secp256k1::new();
    let mut signed = unsigned.clone();
    let mut cache = SighashCache::new(&unsigned.unsigned_tx);
    for (index, input) in unsigned.inputs.iter().enumerate() {
        let (message, sighash_type) = unsigned.sighash_ecdsa(index, &mut cache).unwrap();
        for (public_key, (fingerprint, path)) in &input.bip32_derivation {
            if let Some(master) = roots
                .iter()
                .find(|master| master.fingerprint(&secp) == *fingerprint)
            {
                let secret = master.derive_priv(&secp, path).unwrap().private_key;
                assert_eq!(secret.public_key(&secp), *public_key);
                signed.inputs[index].partial_sigs.insert(
                    bdk_wallet::bitcoin::PublicKey::new(*public_key),
                    ecdsa::Signature {
                        signature: secp.sign_ecdsa(&message, &secret),
                        sighash_type,
                    },
                );
            }
        }
    }
    signed
}

#[cfg(test)]
#[test]
#[ignore = "opt-in production-profile native proposal helper measurements; run alone"]
fn measure_standard_and_continuity_proposal_phases() -> Result<(), &'static str> {
    use super::multisig_proposal_commands::build_policy_renewal;
    use super::transaction_commands::summarize_payment_psbt;
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
    };

    assert_eq!(std::env::var("GROOT_MEASURE_NATIVE").as_deref(), Ok("1"));
    if cfg!(debug_assertions) {
        return Err("Use cargo test --release");
    }
    if network() != Network::Regtest {
        return Err("Use a fixed Regtest build for synthetic measurements");
    }
    for kind in ["standard", "partner", "family"] {
        let (metadata, roots) = proposal_measurement_metadata(kind);
        let directory =
            std::env::temp_dir().join(format!("groot-measure-proposal-{}", Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("wallet.sqlite");
        let mut db = Connection::open(&path).unwrap();
        init_app_schema(&db).unwrap();
        let mut wallet = Wallet::create(
            metadata.external_descriptor.clone(),
            metadata.internal_descriptor.clone(),
        )
        .network(Network::Regtest)
        .create_wallet(&mut db)
        .unwrap();
        let receive = wallet.reveal_next_address(KeychainKind::External).address;
        let funding = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint::new(Txid::from_byte_array([91; 32]), 0),
                script_sig: ScriptBuf::new(),
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: Witness::new(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: receive.script_pubkey(),
            }],
        };
        let selected = OutPoint::new(funding.compute_txid(), 0);
        wallet.apply_unconfirmed_txs([(funding, 1)]);
        wallet.persist(&mut db).unwrap();
        drop(wallet);
        let recipient_key = root_key(
            &Mnemonic::from_entropy(&[99; 32]).unwrap(),
            "Synthetic recipient",
        )
        .unwrap();
        let mut recipient_wallet = Wallet::create(
            Bip84(recipient_key, KeychainKind::External),
            Bip84(recipient_key, KeychainKind::Internal),
        )
        .network(Network::Regtest)
        .create_wallet_no_persist()
        .unwrap();
        let recipient = recipient_wallet
            .reveal_next_address(KeychainKind::External)
            .address;
        let mut measurements = NativeMeasurements::default();
        let mut psbt_bytes = 0;
        for sample in 0..MEASUREMENT_WARMUPS + MEASUREMENT_SAMPLES {
            let mut transaction = db.transaction().unwrap();
            let started = Instant::now();
            let mut wallet = load_wallet_transaction(&mut transaction).unwrap();
            measurements.record("load_persisted_wallet", sample, started.elapsed());
            let started = Instant::now();
            let psbt = if kind == "standard" {
                let mut builder = wallet.build_tx();
                builder
                    .add_utxo(selected)
                    .unwrap()
                    .manually_selected_only()
                    .add_recipient(recipient.script_pubkey(), Amount::from_sat(12_000))
                    .fee_rate(FeeRate::from_sat_per_vb(1).unwrap())
                    .add_global_xpubs();
                builder.finish().unwrap()
            } else {
                build_policy_renewal(&mut wallet, selected, FeeRate::from_sat_per_vb(1).unwrap())
                    .unwrap()
                    .0
            };
            measurements.record("build_psbt", sample, started.elapsed());
            let started = Instant::now();
            let proposal = summarize_payment_psbt(
                &transaction,
                &wallet,
                &psbt,
                1.0,
                kind != "standard",
                "Synthetic measurement".to_owned(),
            )
            .unwrap();
            measurements.record("derive_actual_psbt_review", sample, started.elapsed());
            assert_eq!(proposal.amount, if kind == "standard" { 12_000 } else { 0 });
            let started = Instant::now();
            let signing =
                proposal_signing_context(&transaction, &metadata, &proposal.proposal_id).unwrap();
            measurements.record(
                "verified_proposal_signing_context",
                sample,
                started.elapsed(),
            );
            assert_eq!(signing.required, 2);
            assert_eq!(signing.spend_path, ProposalSpendPath::Primary);
            assert_eq!(signing.policy_analysis.is_some(), kind != "standard");
            let mut candidate = psbt.clone();
            let signed = sign_measurement_psbt(&psbt, &roots[..2]);
            let started = Instant::now();
            let progress = merge_signed_psbt(
                &mut candidate,
                signed,
                &signing.fingerprints,
                signing.required,
            )
            .unwrap();
            measurements.record("verify_and_merge_signatures", sample, started.elapsed());
            assert_eq!(progress.signed, 2);
            assert!(progress.can_finalize);
            let started = Instant::now();
            assert!(finalize_multisig_policy_psbt(&wallet, &metadata, &mut candidate).unwrap());
            measurements.record("finalize_policy_psbt", sample, started.elapsed());
            let finalized = candidate.extract_tx().unwrap();
            assert_eq!(finalized.compute_txid(), psbt.unsigned_tx.compute_txid());
            assert!(!finalized.input[0].witness.is_empty());
            psbt_bytes = psbt.serialize().len();
            let started = Instant::now();
            persist_prepared_state(&mut transaction, &mut wallet, &proposal, &psbt, None).unwrap();
            transaction.commit().unwrap();
            measurements.record(
                "persist_prepared_wallet_and_proposal_commit",
                sample,
                started.elapsed(),
            );
        }
        let rows: u64 = db
            .query_row("SELECT count(*) FROM groot_proposals", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, (MEASUREMENT_WARMUPS + MEASUREMENT_SAMPLES) as u64);
        drop(db);
        let mut reopened = Connection::open(&path).unwrap();
        let wallet = load_wallet(&mut reopened).unwrap();
        assert_eq!(wallet.balance().total().to_sat(), 100_000);
        assert_eq!(
            reopened
                .query_row("SELECT count(*) FROM groot_proposals", [], |row| row
                    .get::<_, u64>(0))
                .unwrap(),
            rows
        );
        measurements.report(kind, serde_json::json!({
            "inputs": 1, "signatures": 2, "psbtBytes": psbt_bytes, "savedProposalRows": rows,
            "policyPath": "primary", "scope": "actual native helpers with synthetic funding; no RPC, maturity certification, command admission, IPC, hardware or phone",
            "saveScope": "file-backed SQLite transaction and actual persist_prepared_state; reopened afterward"
        }));
        drop(wallet);
        drop(reopened);
        fs::remove_dir_all(directory).unwrap();
    }
    Ok(())
}
