use super::hardware_commands::*;
use super::multisig_setup_commands::claim_observed_receive_output;
use super::profile_commands::*;
use super::transaction_commands::*;
use super::*;
use crate::external_signer::{self, singlesig_account_path, ExternalSignerInput, SignerSource};
use crate::multisig::PolicyError;
use crate::multisig::{multisig_account_path, CosignerInput, CosignerSource};
use crate::recovery::{SpendingPath, TimedSpendingPath};
use crate::secure_store::SecureStoreError;
use bdk_wallet::bitcoin::NetworkKind;
use bdk_wallet::bitcoin::{
    absolute::LockTime, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
};
use bdk_wallet::error::CreateTxError;
use std::{net::TcpListener, thread};

struct MempoolBatchFixture {
    txids: Vec<Txid>,
    singles: Arc<AtomicU64>,
    batches: Arc<AtomicU64>,
    reject_batch: bool,
}

struct MissingAccelerationOriginalFixture {
    original_txid: Txid,
}

impl jsonrpc::client::Transport for MissingAccelerationOriginalFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        assert!(matches!(
            request.method,
            "getmempoolentry" | "getrawtransaction"
        ));
        let params: Vec<serde_json::Value> =
            serde_json::from_str(request.params.expect("transaction parameters").get())?;
        assert_eq!(params[0], self.original_txid.to_string());
        Ok(serde_json::from_value(serde_json::json!({
            "result": null,
            "error": { "code": -5, "message": "Transaction not found" },
            "id": request.id,
            "jsonrpc": "2.0"
        }))?)
    }

    fn send_batch(
        &self,
        _requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        Err(jsonrpc::Error::WrongBatchResponseSize)
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("missing acceleration original fixture")
    }
}

struct BlockFilterBatchFixture {
    genesis: BlockHash,
    block_hash: BlockHash,
    filter: GetBlockFilterResult,
    batches: Arc<AtomicU64>,
    batch_methods: Arc<Mutex<Vec<String>>>,
    scan_params: Arc<Mutex<Vec<serde_json::Value>>>,
}

struct DescriptorActivityFixture {
    transaction: Transaction,
    activity_params: Arc<Mutex<Vec<serde_json::Value>>>,
}

struct RemoteCapabilityFixture {
    batches: Arc<AtomicU64>,
    supported: bool,
}

struct ManagedHistoryFixture {
    tip_height: u32,
    entries: Vec<serde_json::Value>,
}

struct AnchorReconciliationFixture {
    genesis: BlockHash,
    block: bdk_wallet::bitcoin::Block,
}

// A pruned node still has active-chain hashes, but no historical block body.
struct PrunedCheckpointFixture(BTreeMap<u32, BlockHash>);

impl jsonrpc::client::Transport for PrunedCheckpointFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        assert_eq!(
            request.method, "getblockhash",
            "checkpoint agreement must not request pruned bodies"
        );
        let params: Vec<u32> = serde_json::from_str(request.params.unwrap().get())?;
        BlockFilterBatchFixture::response(&request, serde_json::to_value(self.0[&params[0]])?)
    }

    fn send_batch(
        &self,
        _: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        Err(jsonrpc::Error::WrongBatchResponseSize)
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("pruned checkpoint fixture")
    }
}

#[test]
fn checkpoint_agreement_works_without_pruned_bodies_and_rejects_stale_hashes() {
    let (wallet, tip, _, _) = anchor_reconciliation_wallet(50, 22, 32);
    let genesis = genesis_block(Network::Regtest).block_hash();
    for (active_tip, expected_height, rewound) in [
        (tip.hash(), 2, false),
        (BlockHash::from_byte_array([33; 32]), 0, true),
    ] {
        let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
            PrunedCheckpointFixture(BTreeMap::from([(0, genesis), (2, active_tip)])),
        ));
        let (agreement, actual_rewound) = rewind_stale_core_checkpoints(&rpc, &wallet).unwrap();
        assert_eq!(agreement.height(), expected_height);
        assert_eq!(actual_rewound, rewound);
    }
}

impl jsonrpc::client::Transport for AnchorReconciliationFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        match request.method {
            "getblockhash" => {
                let params: Vec<u64> =
                    serde_json::from_str(request.params.expect("block-height parameters").get())?;
                let hash = match params.as_slice() {
                    [0] => self.genesis,
                    [1] => self.block.block_hash(),
                    other => panic!("unexpected block-height parameters: {other:?}"),
                };
                BlockFilterBatchFixture::response(&request, serde_json::to_value(hash)?)
            }
            "getblock" => BlockFilterBatchFixture::response(
                &request,
                serde_json::json!(bdk_wallet::bitcoin::consensus::encode::serialize_hex(
                    &self.block
                )),
            ),
            other => panic!("unexpected anchor-reconciliation RPC: {other}"),
        }
    }

    fn send_batch(
        &self,
        _requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        Err(jsonrpc::Error::WrongBatchResponseSize)
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("anchor-reconciliation fixture")
    }
}

fn anchor_reconciliation_wallet(
    entropy_byte: u8,
    previous_tx_byte: u8,
    tip_hash_byte: u8,
) -> (Wallet, CheckPoint, bdk_wallet::bitcoin::Block, Txid) {
    use bdk_wallet::bitcoin::{
        absolute::LockTime,
        block::{Header, Version as BlockVersion},
        transaction::Version,
        CompactTarget, ScriptBuf, Sequence, TxMerkleNode, TxOut, Witness,
    };
    use bdk_wallet::chain::TxUpdate;

    let mnemonic = Mnemonic::from_entropy(&[entropy_byte; 32]).unwrap();
    let master = root_key(&mnemonic, "anchor reconciliation fixture").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive_script = wallet
        .reveal_next_address(KeychainKind::External)
        .address
        .script_pubkey();
    let genesis = genesis_block(Network::Regtest).block_hash();
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: Txid::from_byte_array([previous_tx_byte; 32]),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(20_000),
            script_pubkey: receive_script,
        }],
    };
    let block = bdk_wallet::bitcoin::Block {
        header: Header {
            version: BlockVersion::ONE,
            prev_blockhash: genesis,
            merkle_root: TxMerkleNode::all_zeros(),
            time: 1,
            bits: CompactTarget::from_consensus(0),
            nonce: 0,
        },
        txdata: vec![transaction.clone()],
    };
    let txid = transaction.compute_txid();
    let sparse_tip = CheckPoint::new(BlockId {
        height: 0,
        hash: genesis,
    })
    .push(BlockId {
        height: 2,
        hash: BlockHash::from_byte_array([tip_hash_byte; 32]),
    })
    .unwrap();
    let mut tx_update = TxUpdate::default();
    tx_update.txs.push(Arc::new(transaction));
    tx_update.anchors.insert((
        ConfirmationBlockTime {
            block_id: BlockId {
                height: 1,
                hash: block.block_hash(),
            },
            confirmation_time: 1,
        },
        txid,
    ));
    tx_update.seen_ats.insert((txid, 1));
    wallet
        .apply_update(Update {
            chain: Some(sparse_tip.clone()),
            tx_update,
            ..Default::default()
        })
        .unwrap();
    (wallet, sparse_tip, block, txid)
}

#[test]
fn acceleration_review_is_derived_from_the_actual_psbt_for_external_and_self_spends() {
    let (mut wallet, _, _, funding_txid) = anchor_reconciliation_wallet(50, 22, 32);
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let selected = OutPoint {
        txid: funding_txid,
        vout: 0,
    };
    let fee_rate = FeeRate::from_sat_per_vb(1).unwrap();

    let other_mnemonic = Mnemonic::from_entropy(&[51; 32]).unwrap();
    let other_master = root_key(&other_mnemonic, "external recipient fixture").unwrap();
    let mut other_wallet = Wallet::create(
        Bip84(other_master, KeychainKind::External),
        Bip84(other_master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let external = other_wallet
        .reveal_next_address(KeychainKind::External)
        .address;
    let mut external_builder = wallet.build_tx();
    external_builder
        .add_utxo(selected)
        .unwrap()
        .manually_selected_only()
        .add_recipient(external.script_pubkey(), Amount::from_sat(5_000))
        .fee_rate(fee_rate);
    let external_psbt = external_builder.finish().unwrap();
    let external_review = summarize_payment_psbt(
        &db,
        &wallet,
        &external_psbt,
        1.0,
        false,
        "Original payment".to_owned(),
    )
    .unwrap();
    assert_eq!(external_review.recipient, external.to_string());
    assert_eq!(external_review.amount, 5_000);
    assert_eq!(external_review.total, 5_000 + external_review.fee);
    assert_eq!(
        external_review.selected_outpoints,
        vec![selected.to_string()]
    );
    assert!(!external_review.recipient_is_wallet_owned);
    assert!(!external_review.review_binding.is_empty());

    // A saved hardware-only proposal must reconstruct the same transaction
    // review before the signer is offered the PSBT.
    let hardware_row = (
        "saved-hardware-review".to_owned(),
        external.to_string(),
        "Original payment".to_owned(),
        5_000,
        external_psbt.fee_amount().unwrap().to_sat(),
        1.0,
        encode_psbt(&external_psbt),
        "collecting".to_owned(),
        123_u64,
        "manual".to_owned(),
        None,
    );
    let signer_master = root_key(
        &Mnemonic::from_entropy(&[50; 32]).unwrap(),
        "anchor reconciliation fixture",
    )
    .unwrap();
    let hardware_review = external_proposal_dto(
        hardware_row,
        &signer_master.fingerprint(&Secp256k1::new()).to_string(),
        &wallet,
        &db,
    )
    .unwrap();
    assert_eq!(hardware_review.recipient, external.to_string());
    assert_eq!(hardware_review.amount, 5_000);
    assert_eq!(hardware_review.required, 1);
    assert_eq!(
        hardware_review.selected_outpoints,
        vec![selected.to_string()]
    );

    let self_address = wallet.reveal_next_address(KeychainKind::Internal).address;
    let mut self_builder = wallet.build_tx();
    self_builder
        .add_utxo(selected)
        .unwrap()
        .manually_selected_only()
        .drain_to(self_address.script_pubkey())
        .fee_rate(fee_rate);
    let self_psbt = self_builder.finish().unwrap();
    assert!(matches!(
        summarize_payment_psbt(&db, &wallet, &self_psbt, 1.0, false, "Sweep".to_owned()),
        Err(ApiError {
            code: "acceleration_unavailable",
            ..
        })
    ));
    let self_review =
        summarize_payment_psbt(&db, &wallet, &self_psbt, 1.0, true, "Sweep".to_owned()).unwrap();
    assert_eq!(self_review.amount, 0);
    assert_eq!(self_review.recipient, self_address.to_string());
    assert_eq!(self_review.total, self_review.fee);
    assert!(self_review.recipient_is_wallet_owned);
}

#[test]
fn multisig_proposal_review_reconstructs_signers_and_payment_from_saved_psbt() {
    let metadata = descriptor_backup_with_signers(3).wallet;
    let mut wallet = Wallet::create(
        metadata.external_descriptor.clone(),
        metadata.internal_descriptor.clone(),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive = wallet.reveal_next_address(KeychainKind::External).address;
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([53; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: receive.script_pubkey(),
        }],
    };
    let funding_outpoint = OutPoint::new(funding.compute_txid(), 0);
    wallet.apply_unconfirmed_txs([(funding, 1)]);

    let other_mnemonic = Mnemonic::from_entropy(&[54; 32]).unwrap();
    let other_master = root_key(&other_mnemonic, "multisig recipient fixture").unwrap();
    let mut other_wallet = Wallet::create(
        Bip84(other_master, KeychainKind::External),
        Bip84(other_master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let recipient = other_wallet
        .reveal_next_address(KeychainKind::External)
        .address;
    let mut builder = wallet.build_tx();
    builder
        .add_utxo(funding_outpoint)
        .unwrap()
        .manually_selected_only()
        .add_recipient(recipient.script_pubkey(), Amount::from_sat(12_000))
        .fee_rate(FeeRate::from_sat_per_vb(1).unwrap())
        .add_global_xpubs();
    let psbt = builder.finish().unwrap();
    let fee = psbt.fee_amount().unwrap().to_sat();
    let proposal_id = "saved-multisig-review".to_owned();
    let encoded = encode_psbt(&psbt);
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let row = (
        proposal_id,
        recipient.to_string(),
        "Family payment".to_owned(),
        12_000,
        fee,
        1.0,
        encoded,
        "collecting".to_owned(),
        123_u64,
        "manual".to_owned(),
        None,
    );
    let review = proposal_dto(row, &metadata, &wallet, &db).unwrap();
    assert_eq!(review.recipient, recipient.to_string());
    assert_eq!(review.amount, 12_000);
    assert_eq!(review.total, 12_000 + fee);
    assert_eq!(review.required, 2);
    assert_eq!(review.signed, 0);
    assert!(!review.can_finalize);
    assert_eq!(review.eligible_signer_fingerprints.len(), 3);
    assert_eq!(
        review.selected_outpoints,
        vec![funding_outpoint.to_string()]
    );
    assert!(review.inputs_available);
}

#[test]
fn public_multisig_recovery_accepts_bsms_and_descriptor_pair_without_private_keys() {
    let metadata = descriptor_backup_with_signers(3).wallet;
    let first = first_multisig_address(&metadata).unwrap();
    let bsms = DescriptorRecord::from_descriptor_pair(
        &metadata.external_descriptor,
        &metadata.internal_descriptor,
        &first,
    )
    .unwrap()
    .encode();
    let parsed_bsms = multisig_setup_commands::parse_public_descriptor_record(&bsms).unwrap();
    assert_eq!(parsed_bsms.first_address, first);

    let descriptors = format!(
        "{}\n{}\n",
        metadata.external_descriptor, metadata.internal_descriptor
    );
    let parsed_pair =
        multisig_setup_commands::parse_public_descriptor_record(&descriptors).unwrap();
    assert_eq!(parsed_pair.first_address, first);
    assert!(parsed_pair
        .matches_descriptor_pair(&metadata.external_descriptor, &metadata.internal_descriptor)
        .unwrap());
    assert!(multisig_setup_commands::parse_public_descriptor_record("wsh(tprv-secret)").is_err());
}

#[test]
fn multisig_setup_commands_preview_only_public_signers_and_fixed_continuity_paths() {
    let standard = descriptor_backup_with_signers(3).wallet;
    let preview = multisig_setup_commands::multisig_preview(PolicyInput {
        name: standard.name.clone(),
        threshold: standard.threshold,
        cosigners: standard.cosigners.clone(),
    })
    .unwrap();
    assert_eq!(preview.external_descriptor, standard.external_descriptor);
    assert_eq!(preview.internal_descriptor, standard.internal_descriptor);

    for family in [false, true] {
        let metadata = continuity_test_metadata(family);
        let analysis = multisig_setup_commands::recovery_policy_analyze(
            metadata.recovery_template.clone().unwrap(),
            metadata.cosigners.clone(),
        )
        .unwrap();
        assert_eq!(analysis.external_descriptor, metadata.external_descriptor);
        assert_eq!(analysis.internal_descriptor, metadata.internal_descriptor);
        assert_eq!(analysis.paths, metadata.spending_paths);
    }

    let mut invalid = standard.cosigners;
    invalid[0].label = "Signer\u{e0020}hidden".to_owned();
    assert!(matches!(
        multisig_setup_commands::multisig_preview(PolicyInput {
            name: "Invalid signer".to_owned(),
            threshold: 2,
            cosigners: invalid,
        }),
        Err(ApiError {
            code: "invalid_label",
            ..
        })
    ));
}

fn canonical_prevout_psbt(wallet: &Wallet, txid: Txid) -> Psbt {
    let previous = wallet.get_tx(txid).unwrap().tx_node.tx.as_ref().clone();
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(txid, 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(19_000),
            script_pubkey: ScriptBuf::new(),
        }],
    };
    let mut psbt = Psbt::from_unsigned_tx(transaction).unwrap();
    psbt.inputs[0].witness_utxo = Some(previous.output[0].clone());
    psbt
}

#[test]
fn canonical_prevout_binding_enables_default_bdk_signing() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(51, 24, 33);
    let mut psbt = canonical_prevout_psbt(&wallet, txid);

    bind_psbt_inputs_to_wallet(&wallet, &mut psbt).unwrap();

    assert_eq!(
        psbt.inputs[0]
            .non_witness_utxo
            .as_ref()
            .unwrap()
            .compute_txid(),
        txid
    );
    assert!(wallet.sign(&mut psbt, SignOptions::default()).unwrap());
}

#[test]
fn canonical_prevout_binding_rejects_tampering_without_mutation() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(52, 25, 34);
    let mut wrong_output = canonical_prevout_psbt(&wallet, txid);
    wrong_output.inputs[0].witness_utxo.as_mut().unwrap().value += Amount::from_sat(1);
    let before = wrong_output.clone();

    let error = bind_psbt_inputs_to_wallet(&wallet, &mut wrong_output).unwrap_err();
    assert_eq!(error.code, "proposal_mismatch");
    assert_eq!(wrong_output, before);

    let mut wrong_transaction = canonical_prevout_psbt(&wallet, txid);
    wrong_transaction.inputs[0].non_witness_utxo = Some(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: Vec::new(),
        output: Vec::new(),
    });
    let before = wrong_transaction.clone();
    let error = bind_psbt_inputs_to_wallet(&wallet, &mut wrong_transaction).unwrap_err();
    assert_eq!(error.code, "proposal_mismatch");
    assert_eq!(wrong_transaction, before);

    let mut missing = canonical_prevout_psbt(&wallet, txid);
    missing.unsigned_tx.input[0].previous_output = OutPoint::new(Txid::all_zeros(), 0);
    let before = missing.clone();
    let error = bind_psbt_inputs_to_wallet(&wallet, &mut missing).unwrap_err();
    assert_eq!(error.code, "proposal_mismatch");
    assert_eq!(missing, before);
}

#[test]
fn canonical_prevout_binding_accepts_equivalent_witness_variant() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(53, 26, 35);
    let mut psbt = canonical_prevout_psbt(&wallet, txid);
    let mut witness_variant = wallet.get_tx(txid).unwrap().tx_node.tx.as_ref().clone();
    witness_variant.input[0].witness.push([1_u8]);
    assert_eq!(witness_variant.compute_txid(), txid);
    psbt.inputs[0].non_witness_utxo = Some(witness_variant);

    bind_psbt_inputs_to_wallet(&wallet, &mut psbt).unwrap();

    assert_eq!(
        psbt.inputs[0].non_witness_utxo.as_ref().unwrap(),
        wallet.get_tx(txid).unwrap().tx_node.tx.as_ref()
    );
}

#[test]
fn canonical_prevout_binding_rejects_duplicate_inputs_without_mutation() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(54, 27, 36);
    let mut psbt = canonical_prevout_psbt(&wallet, txid);
    psbt.unsigned_tx
        .input
        .push(psbt.unsigned_tx.input[0].clone());
    psbt.inputs.push(psbt.inputs[0].clone());
    let before = psbt.clone();

    let error = bind_psbt_inputs_to_wallet(&wallet, &mut psbt).unwrap_err();

    assert_eq!(error.code, "proposal_mismatch");
    assert_eq!(psbt, before);
}

#[test]
fn unavailable_external_proposal_inputs_fail_before_signing() {
    assert!(hardware_commands::require_external_proposal_inputs_available(true).is_ok());
    assert_eq!(
        hardware_commands::require_external_proposal_inputs_available(false)
            .unwrap_err()
            .code,
        "coin_unavailable"
    );
}

#[test]
fn hardware_signature_import_rechecks_inputs_under_operation_guard_before_mutation() {
    let source = include_str!("hardware_commands.rs");
    let import = source
        .split("fn import_external_proposal_in_db")
        .nth(1)
        .unwrap()
        .split("#[tauri::command]")
        .next()
        .unwrap();
    let reload = import.find("load_external_proposal(db").unwrap();
    let availability = import
        .find("require_external_proposal_inputs_available(current.inputs_available)")
        .unwrap();
    let decode = import.find("decode_psbt(signed_psbt)").unwrap();
    let persist = import.find("UPDATE groot_proposals SET psbt").unwrap();
    assert!(reload < availability);
    assert!(availability < decode);
    assert!(decode < persist);

    let command = source
        .split("pub async fn hardware_sign_external")
        .nth(1)
        .unwrap()
        .split("pub async fn external_signer_proposal_broadcast")
        .next()
        .unwrap();
    let device_sign = command.find("sign_psbt_in_operation").unwrap();
    let guard = command.rfind("operation_guard(&state)").unwrap();
    let import = command.find("import_external_proposal_in_db").unwrap();
    assert!(device_sign < guard);
    assert!(guard < import);
}

impl jsonrpc::client::Transport for ManagedHistoryFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        assert_eq!(request.method, "groot_getscripthistory");
        let params: Vec<serde_json::Value> =
            serde_json::from_str(request.params.expect("history parameters").get())?;
        let hashes = params[1].as_array().unwrap();
        BlockFilterBatchFixture::response(
            &request,
            serde_json::json!({
                "version": 1,
                "tip_height": self.tip_height,
                "histories": hashes.iter().map(|hash| serde_json::json!({
                    "scripthash": hash,
                    "entries": self.entries,
                })).collect::<Vec<_>>(),
            }),
        )
    }

    fn send_batch(
        &self,
        _requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        Err(jsonrpc::Error::WrongBatchResponseSize)
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("managed history fixture")
    }
}

impl jsonrpc::client::Transport for RemoteCapabilityFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        panic!("unexpected capability fixture request: {}", request.method)
    }

    fn send_batch(
        &self,
        requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        self.batches.fetch_add(1, Ordering::Relaxed);
        if !self.supported {
            return requests
                .iter()
                .map(|request| {
                    serde_json::from_value(serde_json::json!({
                        "result": null,
                        "error": {
                            "code": -32601,
                            "message": "Method not found"
                        },
                        "id": request.id,
                        "jsonrpc": "2.0"
                    }))
                    .map_err(jsonrpc::Error::Json)
                })
                .collect();
        }
        requests
            .iter()
            .map(|request| {
                assert_eq!(request.method, "help");
                let params: Vec<String> =
                    serde_json::from_str(request.params.expect("help parameters").get())?;
                assert!(matches!(
                    params.as_slice(),
                    [method] if method == "scanblocks" || method == "getdescriptoractivity"
                ));
                BlockFilterBatchFixture::response(request, serde_json::json!("supported"))
            })
            .collect()
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("remote capability fixture")
    }
}

impl jsonrpc::client::Transport for DescriptorActivityFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        match request.method {
            "getdescriptoractivity" => {
                let params: Vec<serde_json::Value> = serde_json::from_str(
                    request
                        .params
                        .expect("descriptor activity parameters")
                        .get(),
                )?;
                *self.activity_params.lock().unwrap() = params;
                BlockFilterBatchFixture::response(
                    &request,
                    serde_json::json!({
                        "activity": [{
                            "type": "receive",
                            "txid": self.transaction.compute_txid()
                        }]
                    }),
                )
            }
            "getrawtransaction" => BlockFilterBatchFixture::response(
                &request,
                serde_json::json!(bdk_wallet::bitcoin::consensus::encode::serialize_hex(
                    &self.transaction
                )),
            ),
            other => panic!("unexpected descriptor-activity fixture RPC: {other}"),
        }
    }

    fn send_batch(
        &self,
        _requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        Err(jsonrpc::Error::WrongBatchResponseSize)
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("descriptor-activity fixture")
    }
}

impl BlockFilterBatchFixture {
    fn response(
        request: &jsonrpc::Request<'_>,
        result: serde_json::Value,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        Ok(serde_json::from_value(serde_json::json!({
            "result": result,
            "error": null,
            "id": request.id,
            "jsonrpc": "2.0"
        }))?)
    }

    fn block_hash_for_request(&self, request: &jsonrpc::Request<'_>) -> BlockHash {
        let params: Vec<u64> =
            serde_json::from_str(request.params.expect("block-height parameters").get()).unwrap();
        match params.as_slice() {
            [0] => self.genesis,
            [1] => self.block_hash,
            other => panic!("unexpected block-height parameters: {other:?}"),
        }
    }

    fn block_info(&self) -> serde_json::Value {
        serde_json::json!({
            "hash": self.block_hash,
            "confirmations": 1,
            "size": 80,
            "weight": 320,
            "height": 1,
            "version": 1,
            "merkleroot": bdk_wallet::bitcoin::TxMerkleNode::all_zeros(),
            "tx": [],
            "time": 1,
            "nonce": 0,
            "bits": "207fffff",
            "difficulty": 1.0,
            "chainwork": "00",
            "nTx": 0,
            "previousblockhash": self.genesis
        })
    }
}

impl jsonrpc::client::Transport for BlockFilterBatchFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        match request.method {
            "getindexinfo" => Self::response(
                &request,
                serde_json::json!({
                    "basic block filter index": {
                        "synced": true,
                        "best_block_height": 1
                    }
                }),
            ),
            "getblockhash" => {
                let hash = self.block_hash_for_request(&request);
                Self::response(&request, serde_json::to_value(hash)?)
            }
            "getblockfilter" => Self::response(&request, serde_json::to_value(&self.filter)?),
            "scanblocks" => {
                let params: Vec<serde_json::Value> =
                    serde_json::from_str(request.params.expect("scanblocks parameters").get())?;
                *self.scan_params.lock().unwrap() = params;
                Self::response(
                    &request,
                    serde_json::json!({
                        "from_height": 1,
                        "to_height": 1,
                        "relevant_blocks": [self.block_hash],
                        "completed": true
                    }),
                )
            }
            other => panic!("unexpected fixture RPC: {other}"),
        }
    }

    fn send_batch(
        &self,
        requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        self.batches.fetch_add(1, Ordering::Relaxed);
        self.batch_methods
            .lock()
            .unwrap()
            .extend(requests.iter().map(|request| request.method.to_owned()));
        requests
            .iter()
            .map(|request| match request.method {
                "getblockhash" => {
                    let hash = self.block_hash_for_request(request);
                    Self::response(request, serde_json::to_value(hash)?)
                }
                "getblockfilter" => Self::response(request, serde_json::to_value(&self.filter)?),
                "getblock" => Self::response(request, self.block_info()),
                other => panic!("unexpected fixture batch RPC: {other}"),
            })
            .collect()
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("block-filter fixture")
    }
}

#[test]
fn core_filter_plan_batches_filters_and_keeps_matching_blocks() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime,
        bip158::BlockFilter,
        block::{Header, Version as BlockVersion},
        transaction::Version,
        CompactTarget, FilterHash, ScriptBuf, Sequence, TxMerkleNode, TxOut, Witness,
    };

    assert_eq!(CORE_BLOCK_HASH_BATCH_SIZE, 256);
    assert_eq!(CORE_BLOCK_FILTER_BATCH_SIZE, 8);

    let mnemonic = Mnemonic::from_entropy(&[42; 32]).unwrap();
    let master = root_key(&mnemonic, "filter fixture").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive_script = wallet
        .reveal_next_address(KeychainKind::External)
        .address
        .script_pubkey();
    let genesis = genesis_block(Network::Regtest).block_hash();
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: Txid::from_byte_array([9; 32]),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: receive_script,
        }],
    };
    let block = bdk_wallet::bitcoin::Block {
        header: Header {
            version: BlockVersion::ONE,
            prev_blockhash: genesis,
            merkle_root: TxMerkleNode::all_zeros(),
            time: 1,
            bits: CompactTarget::from_consensus(0),
            nonce: 0,
        },
        txdata: vec![transaction],
    };
    let block_hash = block.block_hash();
    let filter = BlockFilter::new_script_filter(&block, |_| {
        Ok::<ScriptBuf, bdk_wallet::bitcoin::bip158::Error>(ScriptBuf::new())
    })
    .unwrap();
    let batches = Arc::new(AtomicU64::new(0));
    let fixture = BlockFilterBatchFixture {
        genesis,
        block_hash,
        filter: GetBlockFilterResult {
            header: FilterHash::all_zeros(),
            filter: filter.content,
        },
        batches: Arc::clone(&batches),
        batch_methods: Arc::new(Mutex::new(Vec::new())),
        scan_params: Arc::new(Mutex::new(Vec::new())),
    };
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(fixture));
    let status = Arc::new(Mutex::new(None));
    let plan =
        try_core_filter_block_plan(&rpc, &wallet, &wallet.latest_checkpoint(), 1, None, &status)
            .unwrap()
            .unwrap();

    assert_eq!(plan.checkpoint.height(), 1);
    assert_eq!(plan.checkpoint.hash(), block_hash);
    assert_eq!(plan.matched_blocks, vec![(1, block_hash, genesis)]);
    assert_eq!(batches.load(Ordering::Relaxed), 2);
}

#[test]
fn remote_core_scan_sends_only_bounded_raw_scripts_and_keeps_matching_blocks() {
    use bdk_wallet::bitcoin::{hashes::Hash, FilterHash};

    let mnemonic = Mnemonic::from_entropy(&[43; 32]).unwrap();
    let master = root_key(&mnemonic, "server scan fixture").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    wallet.reveal_next_address(KeychainKind::External);
    let genesis = genesis_block(Network::Regtest).block_hash();
    let block_hash = BlockHash::from_byte_array([7; 32]);
    let scan_params = Arc::new(Mutex::new(Vec::new()));
    let batch_methods = Arc::new(Mutex::new(Vec::new()));
    let fixture = BlockFilterBatchFixture {
        genesis,
        block_hash,
        filter: GetBlockFilterResult {
            header: FilterHash::all_zeros(),
            filter: Vec::<u8>::new(),
        },
        batches: Arc::new(AtomicU64::new(0)),
        batch_methods: Arc::clone(&batch_methods),
        scan_params: Arc::clone(&scan_params),
    };
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(fixture));
    let plan = core_server_scan_block_plan(
        &rpc,
        &rpc,
        &wallet,
        &wallet.latest_checkpoint(),
        1,
        None,
        |_| Ok(()),
    )
    .unwrap();

    assert_eq!(plan.checkpoint.height(), 1);
    assert_eq!(plan.checkpoint.hash(), block_hash);
    assert_eq!(plan.matched_blocks, vec![(1, block_hash, genesis)]);
    let params = scan_params.lock().unwrap();
    assert_eq!(params[0], "start");
    let scripts = params[1].as_array().unwrap();
    assert!(!scripts.is_empty());
    assert!(scripts.len() <= MAX_CORE_SCAN_SCRIPTS);
    assert!(scripts.iter().all(|script| {
        let script = script.as_str().unwrap();
        script.starts_with("raw(") && script.ends_with(')') && !script.contains("pub")
    }));
    assert_eq!(params[2], 1);
    assert_eq!(params[3], 1);
    assert_eq!(params[4], "basic");
    assert_eq!(
        batch_methods.lock().unwrap().as_slice(),
        ["getblock"],
        "the indexed remote path must not walk every height with batched getblockhash calls"
    );
}

#[test]
fn remote_core_scans_large_ranges_in_gateway_safe_progress_chunks() {
    let ranges = core_server_scan_ranges(1, 967_562);
    assert_eq!(ranges.len(), 10);
    assert_eq!(ranges[0], (1, 100_000));
    assert_eq!(ranges[8], (800_001, 900_000));
    assert_eq!(ranges[9], (900_001, 967_562));
    assert_eq!(
        core_server_scan_ranges(967_500, 967_562),
        vec![(967_500, 967_562)]
    );
}

#[test]
fn remote_core_capabilities_use_one_batch_and_fail_closed() {
    let batches = Arc::new(AtomicU64::new(0));
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        RemoteCapabilityFixture {
            batches: Arc::clone(&batches),
            supported: true,
        },
    ));
    ensure_remote_core_sync_capabilities(&rpc, false).unwrap();
    assert_eq!(batches.load(Ordering::Relaxed), 1);

    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        RemoteCapabilityFixture {
            batches: Arc::new(AtomicU64::new(0)),
            supported: false,
        },
    ));
    let error = ensure_remote_core_sync_capabilities(&rpc, false).unwrap_err();
    assert_eq!(error.code, "invalid_node_config");
    assert_eq!(error.message, RPC_REMOTE_CAPABILITY_MESSAGE);
}

#[test]
fn managed_history_uses_electrum_scripthashes_and_requires_core_tip_agreement() {
    let script = bdk_wallet::bitcoin::ScriptBuf::new();
    assert_eq!(
        electrum_scripthash(&script),
        "55b852781b9995a44c939b64e441ae2724b96f99c8f4fb9a141cfc9842c4b0e3"
    );
    let txid = Txid::all_zeros();
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        ManagedHistoryFixture {
            tip_height: 42,
            entries: vec![serde_json::json!({"txid": txid, "height": 21})],
        },
    ));
    let histories = managed_history_for_scripts(&rpc, &[(7, script.clone())], 42).unwrap();
    assert_eq!(histories.len(), 1);
    assert_eq!(histories[0].0, 7);
    assert_eq!(histories[0].1[0].txid, txid);

    let stale = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        ManagedHistoryFixture {
            tip_height: 41,
            entries: Vec::new(),
        },
    ));
    let error = managed_history_for_scripts(&stale, &[(7, script)], 42).unwrap_err();
    assert_eq!(error.code, "network_unavailable");
}

#[test]
fn remote_core_mempool_requests_only_wallet_script_activity() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
    };

    let mnemonic = Mnemonic::from_entropy(&[44; 32]).unwrap();
    let master = root_key(&mnemonic, "descriptor activity fixture").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive_script = wallet
        .reveal_next_address(KeychainKind::External)
        .address
        .script_pubkey();
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: Txid::from_byte_array([10; 32]),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(21_000),
            script_pubkey: receive_script,
        }],
    };
    let txid = transaction.compute_txid();
    let activity_params = Arc::new(Mutex::new(Vec::new()));
    let fixture = DescriptorActivityFixture {
        transaction,
        activity_params: Arc::clone(&activity_params),
    };
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(fixture));

    sync_remote_core_mempool(&rpc, &mut wallet, &[], None).unwrap();

    assert!(wallet
        .transactions()
        .any(|canonical| canonical.tx_node.txid == txid));
    let params = activity_params.lock().unwrap();
    assert_eq!(params[0], serde_json::json!([]));
    assert_eq!(params[2], true);
    assert!(params[1].as_array().unwrap().iter().all(|script| {
        let script = script.as_str().unwrap();
        script.starts_with("raw(") && script.ends_with(')') && !script.contains("pub")
    }));
}

impl jsonrpc::client::Transport for MempoolBatchFixture {
    fn send_request(
        &self,
        request: jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        let result = match request.method {
            "getrawmempool" => serde_json::to_value(&self.txids)?,
            "getrawtransaction" => {
                self.singles.fetch_add(1, Ordering::Relaxed);
                let params: Vec<serde_json::Value> =
                    serde_json::from_str(request.params.expect("transaction parameters").get())?;
                params[0].clone()
            }
            other => panic!("unexpected fixture RPC: {other}"),
        };
        Ok(serde_json::from_value(serde_json::json!({
            "result": result,
            "error": null,
            "id": request.id,
            "jsonrpc": "2.0"
        }))?)
    }

    fn send_batch(
        &self,
        requests: &[jsonrpc::Request<'_>],
    ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
        self.batches.fetch_add(1, Ordering::Relaxed);
        if self.reject_batch {
            return Err(jsonrpc::Error::WrongBatchResponseSize);
        }
        requests
            .iter()
            .map(|request| self.send_request_for_batch(request))
            .collect()
    }

    fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("mempool fixture")
    }
}

impl MempoolBatchFixture {
    fn send_request_for_batch(
        &self,
        request: &jsonrpc::Request<'_>,
    ) -> Result<jsonrpc::Response, jsonrpc::Error> {
        assert_eq!(request.method, "getrawtransaction");
        let params: Vec<serde_json::Value> =
            serde_json::from_str(request.params.expect("transaction parameters").get())?;
        Ok(serde_json::from_value(serde_json::json!({
            "result": params[0],
            "error": null,
            "id": request.id,
            "jsonrpc": "2.0"
        }))?)
    }
}

#[test]
fn core_mempool_transactions_are_batched_and_direct_rpc_remains_a_fallback() {
    for reject_batch in [false, true] {
        let txids = (1u16..=257)
            .map(|number| {
                let mut bytes = [0u8; 32];
                bytes[..2].copy_from_slice(&number.to_be_bytes());
                Txid::from_byte_array(bytes)
            })
            .collect::<Vec<_>>();
        let singles = Arc::new(AtomicU64::new(0));
        let batches = Arc::new(AtomicU64::new(0));
        let fixture = MempoolBatchFixture {
            txids: txids.clone(),
            singles: Arc::clone(&singles),
            batches: Arc::clone(&batches),
            reject_batch,
        };
        let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(fixture));
        let cancelled = AtomicBool::new(false);
        let client = CancellableCoreClient {
            client: &rpc,
            cancel: &cancelled,
            prior_mempool: None,
            expected_wallet_mempool: HashSet::new(),
            observed_mempool: Mutex::new(None),
            mempool: Mutex::new(MempoolPrefetch::default()),
        };
        assert_eq!(client.get_raw_mempool().unwrap(), txids);
        for txid in &txids {
            assert_eq!(
                client.get_raw_transaction_hex(txid, None).unwrap(),
                txid.to_string()
            );
        }
        if reject_batch {
            assert_eq!(batches.load(Ordering::Relaxed), 1);
            assert_eq!(singles.load(Ordering::Relaxed), 257);
        } else {
            assert_eq!(batches.load(Ordering::Relaxed), 2);
            assert_eq!(singles.load(Ordering::Relaxed), 0);
        }
    }
}

#[test]
fn core_mempool_batch_starts_at_first_unknown_transaction() {
    let txids = (1u8..=65)
        .map(|byte| Txid::from_byte_array([byte; 32]))
        .collect::<Vec<_>>();
    let singles = Arc::new(AtomicU64::new(0));
    let batches = Arc::new(AtomicU64::new(0));
    let fixture = MempoolBatchFixture {
        txids: txids.clone(),
        singles: Arc::clone(&singles),
        batches: Arc::clone(&batches),
        reject_batch: false,
    };
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(fixture));
    let cancelled = AtomicBool::new(false);
    let client = CancellableCoreClient {
        client: &rpc,
        cancel: &cancelled,
        prior_mempool: None,
        expected_wallet_mempool: HashSet::new(),
        observed_mempool: Mutex::new(None),
        mempool: Mutex::new(MempoolPrefetch::default()),
    };
    assert_eq!(client.get_raw_mempool().unwrap(), txids);
    // BDK already knows the earlier mempool transactions and never requests them.
    assert_eq!(
        client.get_raw_transaction_hex(&txids[64], None).unwrap(),
        txids[64].to_string()
    );
    assert_eq!(batches.load(Ordering::Relaxed), 1);
    assert_eq!(singles.load(Ordering::Relaxed), 0);
}

#[test]
fn warm_core_mempool_scan_keeps_only_delta_and_wallet_pending_transactions() {
    let unchanged = Txid::from_byte_array([1; 32]);
    let wallet_pending = Txid::from_byte_array([2; 32]);
    let newly_seen = Txid::from_byte_array([3; 32]);
    let all = vec![unchanged, wallet_pending, newly_seen];
    let prior = HashSet::from([unchanged, wallet_pending]);
    let expected_wallet_mempool = HashSet::from([wallet_pending]);

    assert_eq!(
        mempool_delta_for_wallet(all.clone(), Some(&prior), &expected_wallet_mempool),
        vec![wallet_pending, newly_seen]
    );
    assert_eq!(
        mempool_delta_for_wallet(all.clone(), None, &expected_wallet_mempool),
        all
    );
}

#[test]
fn warm_core_client_prefetches_only_new_mempool_transactions() {
    let txids = (1u8..=65)
        .map(|byte| Txid::from_byte_array([byte; 32]))
        .collect::<Vec<_>>();
    let prior_mempool = txids[..64].iter().copied().collect::<HashSet<_>>();
    let expected_wallet_mempool = HashSet::from([txids[0]]);
    let singles = Arc::new(AtomicU64::new(0));
    let batches = Arc::new(AtomicU64::new(0));
    let fixture = MempoolBatchFixture {
        txids: txids.clone(),
        singles: Arc::clone(&singles),
        batches: Arc::clone(&batches),
        reject_batch: false,
    };
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(fixture));
    let cancelled = AtomicBool::new(false);
    let client = CancellableCoreClient {
        client: &rpc,
        cancel: &cancelled,
        prior_mempool: Some(prior_mempool),
        expected_wallet_mempool,
        observed_mempool: Mutex::new(None),
        mempool: Mutex::new(MempoolPrefetch::default()),
    };

    assert_eq!(client.get_raw_mempool().unwrap(), vec![txids[0], txids[64]]);
    assert_eq!(client.observed_mempool_snapshot().unwrap().len(), 65);
    assert_eq!(
        client.get_raw_transaction_hex(&txids[64], None).unwrap(),
        txids[64].to_string()
    );
    assert_eq!(batches.load(Ordering::Relaxed), 1);
    assert_eq!(singles.load(Ordering::Relaxed), 0);
}

#[test]
fn persisted_snapshot_and_activity_can_read_while_sync_stages_a_write() {
    let path = std::env::temp_dir().join(format!("groot-sync-read-{}.sqlite", Uuid::new_v4()));
    let mut writer = Connection::open(&path).unwrap();
    init_app_schema(&writer).unwrap();
    let mnemonic = Mnemonic::from_entropy(&[0; 32]).unwrap();
    let master = root_key(&mnemonic, "persisted read fixture").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(network())
    .create_wallet(&mut writer)
    .unwrap();
    wallet.persist(&mut writer).unwrap();
    drop(wallet);

    writer.execute_batch("BEGIN IMMEDIATE TRANSACTION").unwrap();
    let mut reader = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let loaded = load_wallet(&mut reader).unwrap();
    let snapshot = snapshot_for_view(&loaded, &reader, None, false, None, false, false).unwrap();
    assert_eq!(snapshot.balance.total, 0);
    let request = serde_json::from_value(serde_json::json!({
        "walletId": Uuid::nil(), "filter": "all", "query": "", "sort": "newest", "limit": 50, "cursor": null
    }))
    .unwrap();
    let page =
        activity::activity_from_wallet(&loaded, &reader, &request, Uuid::nil(), false).unwrap();
    assert!(serde_json::to_value(page).unwrap()["transactions"]
        .as_array()
        .unwrap()
        .is_empty());
    drop(loaded);
    drop(reader);
    writer.execute_batch("ROLLBACK").unwrap();
    drop(writer);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn foreground_sync_read_gate_closes_before_the_writer_commits() {
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    let reads_safe = Arc::new(AtomicBool::new(true));
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::new(AtomicBool::new(false)),
            persisted_reads_safe: Arc::clone(&reads_safe),
        });
    let reader = foreground_persisted_read_guard(&state, wallet_id)
        .unwrap()
        .unwrap();
    assert!(state.persisted_sync_reads.try_write().is_err());
    drop(reader);
    let _writer = stop_persisted_sync_reads(&state).unwrap();
    assert!(!reads_safe.load(Ordering::Acquire));
    assert!(foreground_persisted_read_guard(&state, wallet_id)
        .unwrap()
        .is_none());
}

#[test]
fn explicit_lock_cancels_only_the_selected_sync_and_fences_its_commit() {
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    let cancel = Arc::new(AtomicBool::new(false));
    let reads_safe = Arc::new(AtomicBool::new(true));
    let _sync_operation = state.operations.lock().unwrap();
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::clone(&cancel),
            persisted_reads_safe: Arc::clone(&reads_safe),
        });

    assert!(foreground_sync_read_gate(&state, Uuid::new_v4(), true)
        .unwrap()
        .is_none());
    assert!(ensure_foreground_sync_not_cancelled(Some(&cancel)).is_ok());
    let lock_fence = foreground_sync_read_gate(&state, wallet_id, true)
        .unwrap()
        .unwrap();
    assert!(state.persisted_sync_reads.try_write().is_err());
    assert!(state.metadata_operations.try_lock().is_ok());
    drop(lock_fence);

    let _commit_fence = stop_persisted_sync_reads(&state).unwrap();
    assert_eq!(
        ensure_foreground_sync_not_cancelled(Some(&cancel))
            .unwrap_err()
            .code,
        "sync_cancelled"
    );
    assert!(foreground_sync_read_gate(&state, wallet_id, true)
        .unwrap()
        .is_none());
}

#[test]
fn metadata_operations_do_not_wait_for_the_selected_wallet_sync() {
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::new(AtomicBool::new(false)),
            persisted_reads_safe: Arc::new(AtomicBool::new(true)),
        });
    let _sync_operation = state.operations.lock().unwrap();

    assert!(metadata_operation_lock(&state, wallet_id)
        .unwrap()
        ._operation
        .is_none());
}

#[test]
fn metadata_operations_serialize_when_the_wallet_is_idle() {
    let state = AppState::default();
    assert!(metadata_operation_lock(&state, Uuid::new_v4())
        .unwrap()
        ._operation
        .is_some());
}

#[test]
fn metadata_fast_path_serializes_selected_wallet_mutations() {
    use std::{sync::mpsc, time::Duration};

    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::new(AtomicBool::new(false)),
            persisted_reads_safe: Arc::new(AtomicBool::new(true)),
        });
    let _sync_operation = state.operations.lock().unwrap();
    let first = metadata_operation_lock(&state, wallet_id).unwrap();
    let (sender, receiver) = mpsc::channel();

    thread::scope(|scope| {
        scope.spawn(|| {
            let guard = metadata_operation_lock(&state, wallet_id).unwrap();
            sender.send(guard._operation.is_none()).unwrap();
        });
        assert!(receiver.recv_timeout(Duration::from_millis(100)).is_err());
        drop(first);
        assert!(receiver.recv_timeout(Duration::from_secs(1)).unwrap());
    });
}

#[test]
fn ordinary_operations_wait_for_in_flight_metadata_mutations() {
    use std::{sync::mpsc, time::Duration};

    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::new(AtomicBool::new(false)),
            persisted_reads_safe: Arc::new(AtomicBool::new(true)),
        });
    let sync_operation = state.operations.lock().unwrap();
    let metadata = metadata_operation_lock(&state, wallet_id).unwrap();
    let (sender, receiver) = mpsc::channel();

    thread::scope(|scope| {
        scope.spawn(|| {
            let _operation = operation_guard(&state).unwrap();
            sender.send(()).unwrap();
        });
        drop(sync_operation);
        assert!(receiver.recv_timeout(Duration::from_millis(100)).is_err());
        drop(metadata);
        receiver.recv_timeout(Duration::from_secs(1)).unwrap();
    });
}

// Exercise the production serialization boundary with a synthetic selection
// and metadata sink, without opening native windows or any saved wallet.
fn queued_wallet_context_attempt(
    metadata: bool,
    transition: impl FnOnce(&AppState, &Mutex<Uuid>, Uuid, Uuid),
) -> (ApiResult<()>, bool, bool) {
    queued_wallet_context_attempt_with_session(metadata, metadata, transition)
}

fn queued_wallet_context_attempt_with_session(
    metadata: bool,
    initially_unlocked: bool,
    transition: impl FnOnce(&AppState, &Mutex<Uuid>, Uuid, Uuid),
) -> (ApiResult<()>, bool, bool) {
    use std::sync::mpsc;
    let state = AppState::default();
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    if initially_unlocked {
        state.unlocked_wallets.lock().unwrap().unlock(first);
    }
    let selected = Mutex::new(first);
    let expected = wallet_command_context(&state, first).unwrap();
    let accessed = AtomicBool::new(false);
    let verified = AtomicBool::new(false);
    let (started_tx, started_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    let operation = operation_guard(&state).unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            started_tx.send(()).unwrap();
            let current = || wallet_command_context(&state, *selected.lock().unwrap());
            let result = if metadata {
                metadata_operation_guard(&state, expected, current).map(|_guard| {
                    accessed.store(true, Ordering::Release);
                })
            } else {
                wallet_unlock_operation_guard(&state, expected, current).map(|_guard| {
                    // Both synthetic wallets accept this same credential. A
                    // stale request must stop before even attempting it.
                    let credential = Zeroizing::new("same valid app PIN".to_owned());
                    assert_eq!(credential.as_str(), "same valid app PIN");
                    verified.store(true, Ordering::Release);
                })
            };
            finished_tx.send(result).unwrap();
        });
        started_rx.recv().unwrap();
        transition(&state, &selected, first, second);
        drop(operation);
        let result = finished_rx.recv().unwrap();
        (
            result,
            accessed.load(Ordering::Acquire),
            verified.load(Ordering::Acquire),
        )
    })
}

#[test]
fn wallet_context_metadata_rejects_cross_wallet_and_aba_selection_before_access() {
    for return_to_first in [false, true] {
        let (result, accessed, _) =
            queued_wallet_context_attempt(true, |state, selected, first, second| {
                invalidate_wallet_command_context(state).unwrap();
                *selected.lock().unwrap() = second;
                if return_to_first {
                    invalidate_wallet_command_context(state).unwrap();
                    *selected.lock().unwrap() = first;
                }
            });
        assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
        assert!(!accessed);
    }
}

#[test]
fn wallet_context_unlock_rejects_cross_wallet_and_aba_even_with_equal_credentials() {
    for return_to_first in [false, true] {
        let (result, _, verified) =
            queued_wallet_context_attempt(false, |state, selected, first, second| {
                invalidate_wallet_command_context(state).unwrap();
                *selected.lock().unwrap() = second;
                if return_to_first {
                    invalidate_wallet_command_context(state).unwrap();
                    *selected.lock().unwrap() = first;
                }
            });
        assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
        assert!(!verified);
    }
}

#[test]
fn wallet_context_rejects_lock_reunlock_and_explicit_lock_of_an_already_locked_wallet() {
    for metadata in [false, true] {
        for reopen in [false, true] {
            let (result, accessed, verified) =
                queued_wallet_context_attempt(metadata, |state, _, wallet_id, _| {
                    invalidate_wallet_command_context(state).unwrap();
                    state.unlocked_wallets.lock().unwrap().lock(wallet_id);
                    if reopen {
                        invalidate_wallet_command_context(state).unwrap();
                        state.unlocked_wallets.lock().unwrap().unlock(wallet_id);
                    }
                });
            assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
            assert!(!accessed);
            assert!(!verified);
        }
    }
}

#[test]
fn wallet_context_rejects_global_lock_and_session_expiry_before_queued_work() {
    for metadata in [false, true] {
        let (result, accessed, verified) =
            queued_wallet_context_attempt(metadata, |state, _, _, _| {
                invalidate_wallet_command_context(state).unwrap();
                state.unlocked_wallets.lock().unwrap().lock_all();
            });
        assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
        assert!(!accessed);
        assert!(!verified);
    }
    let (result, accessed, _) = queued_wallet_context_attempt(true, |state, _, wallet_id, _| {
        state.unlocked_wallets.lock().unwrap().lock(wallet_id);
    });
    assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
    assert!(!accessed);
}

#[test]
fn wallet_context_capture_is_nonblocking_and_rejects_transition_during_capture() {
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    let _operation = operation_guard(&state).unwrap();
    capture_wallet_command_context(&state, || Ok(wallet_id)).unwrap();
    let result = capture_wallet_command_context(&state, || {
        invalidate_wallet_command_context(&state)?;
        Ok(wallet_id)
    });
    assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
}

#[test]
fn wallet_context_metadata_guard_never_accepts_a_locked_context() {
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    let context = wallet_command_context(&state, wallet_id).unwrap();
    assert_eq!(
        metadata_operation_guard(&state, context, || Ok(context))
            .err()
            .unwrap()
            .code,
        "wallet_locked"
    );
}

#[test]
fn wallet_context_current_metadata_and_unlock_remain_available() {
    for metadata in [false, true] {
        let (result, accessed, verified) = queued_wallet_context_attempt(metadata, |_, _, _, _| {});
        result.unwrap();
        assert_eq!(accessed, metadata);
        assert_eq!(verified, !metadata);
    }
}

#[test]
fn node_settings_full_guard_rejects_queued_selection_and_session_changes_before_pin_or_io() {
    for return_to_first in [false, true] {
        let (result, accessed, verified) = queued_wallet_context_attempt_with_session(
            false,
            true,
            |state, selected, first, second| {
                // Both wallets accept the same synthetic PIN in this harness.
                state.unlocked_wallets.lock().unwrap().unlock(second);
                invalidate_wallet_command_context(state).unwrap();
                *selected.lock().unwrap() = second;
                if return_to_first {
                    invalidate_wallet_command_context(state).unwrap();
                    *selected.lock().unwrap() = first;
                }
            },
        );
        assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
        assert!(!accessed && !verified);
    }
    for reopen in [false, true] {
        let (result, accessed, verified) =
            queued_wallet_context_attempt_with_session(false, true, |state, _, wallet_id, _| {
                invalidate_wallet_command_context(state).unwrap();
                state.unlocked_wallets.lock().unwrap().lock(wallet_id);
                if reopen {
                    invalidate_wallet_command_context(state).unwrap();
                    state.unlocked_wallets.lock().unwrap().unlock(wallet_id);
                }
            });
        assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
        assert!(!accessed && !verified);
    }
    for expire_only in [false, true] {
        let (result, accessed, verified) =
            queued_wallet_context_attempt_with_session(false, true, |state, _, wallet_id, _| {
                if expire_only {
                    state.unlocked_wallets.lock().unwrap().lock(wallet_id);
                } else {
                    invalidate_wallet_command_context(state).unwrap();
                    state.unlocked_wallets.lock().unwrap().lock_all();
                }
            });
        assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
        assert!(!accessed && !verified);
    }
    let (result, _, verified) =
        queued_wallet_context_attempt_with_session(false, true, |_, _, _, _| {});
    result.unwrap();
    assert!(verified);
}

#[test]
fn node_settings_commands_capture_before_queue_and_recheck_before_pin_files_or_rpc() {
    let source = include_str!("profile_commands.rs");
    for name in ["node_config_save", "network_setup_adopt"] {
        let command = source
            .split(&format!("pub async fn {name}("))
            .nth(1)
            .unwrap()
            .split("#[tauri::command]")
            .next()
            .unwrap();
        let capture = command
            .find("capture_unlocked_wallet_command_context")
            .unwrap();
        let queued = command.find("spawn_blocking").unwrap();
        let guard = command
            .find("wallet_unlock_operation_guard(&state, context")
            .unwrap();
        let recheck = command
            .find("recheck_unlocked_wallet_command_context")
            .unwrap();
        assert!(
            capture < queued && queued < guard && guard < recheck,
            "{name}"
        );
        for sink in [
            "check_auth_throttle",
            "candidate_rpc_client",
            "node_config_path",
        ] {
            assert!(recheck < command.find(sink).unwrap(), "{name}: {sink}");
        }
        assert!(
            command.contains("validate_wallet_command_context("),
            "{name}"
        );
        assert!(
            command.contains("local_core_auth::save_cookie_config("),
            "{name}"
        );
    }
}

#[test]
fn wallet_context_fast_metadata_lane_revalidates_while_sync_keeps_operation_lock() {
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    state.unlocked_wallets.lock().unwrap().unlock(wallet_id);
    let context = wallet_command_context(&state, wallet_id).unwrap();
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::new(AtomicBool::new(false)),
            persisted_reads_safe: Arc::new(AtomicBool::new(true)),
        });
    let _sync = state.operations.lock().unwrap();
    let guard = metadata_operation_guard(&state, context, || {
        wallet_command_context(&state, wallet_id)
    })
    .unwrap();
    assert!(guard._operation.is_none());
    drop(guard);
    invalidate_wallet_command_context(&state).unwrap();
    assert_eq!(
        metadata_operation_guard(&state, context, || wallet_command_context(
            &state, wallet_id
        ))
        .err()
        .unwrap()
        .code,
        "wallet_selection_changed"
    );
}

#[test]
fn wallet_context_staged_sync_lock_waits_for_metadata_and_idle_expiry_cannot_interrupt_sink() {
    use std::sync::mpsc;
    let state = AppState::default();
    let wallet_id = Uuid::new_v4();
    state.unlocked_wallets.lock().unwrap().unlock(wallet_id);
    let context = wallet_command_context(&state, wallet_id).unwrap();
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id,
            cancel: Arc::new(AtomicBool::new(false)),
            persisted_reads_safe: Arc::new(AtomicBool::new(true)),
        });
    let _sync = state.operations.lock().unwrap();
    let metadata = metadata_operation_guard(&state, context, || {
        wallet_command_context(&state, wallet_id)
    })
    .unwrap();
    let future = Instant::now() + Duration::from_secs(121);
    assert!(state
        .unlocked_wallets
        .lock()
        .unwrap()
        .prune_expired_at(future, Duration::from_secs(60))
        .is_empty());
    let (blocked_tx, blocked_rx) = mpsc::channel();
    let (locked_tx, locked_rx) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            let _read = foreground_sync_read_gate(&state, wallet_id, true)
                .unwrap()
                .unwrap();
            assert!(matches!(
                state.metadata_operations.try_lock(),
                Err(TryLockError::WouldBlock)
            ));
            blocked_tx.send(()).unwrap();
            let _metadata = state.metadata_operations.lock().unwrap();
            invalidate_wallet_command_context(&state).unwrap();
            state.unlocked_wallets.lock().unwrap().lock(wallet_id);
            locked_tx.send(()).unwrap();
        });
        blocked_rx.recv().unwrap();
        assert!(state
            .unlocked_wallets
            .lock()
            .unwrap()
            .is_unlocked(wallet_id));
        drop(metadata);
        locked_rx.recv().unwrap();
        assert!(!state
            .unlocked_wallets
            .lock()
            .unwrap()
            .is_unlocked(wallet_id));
    });
}

#[test]
fn wallet_context_all_metadata_commands_capture_before_queue_and_use_shared_guard() {
    for (source, name) in [
        (include_str!("profile_commands.rs"), "wallet_rename"),
        (
            include_str!("hardware_commands.rs"),
            "external_signer_wallet",
        ),
        (
            include_str!("hardware_commands.rs"),
            "external_signer_rename",
        ),
        (
            include_str!("multisig_setup_commands.rs"),
            "multisig_wallet",
        ),
    ] {
        let command = source
            .split(&format!("pub async fn {name}("))
            .nth(1)
            .unwrap()
            .split("#[tauri::command]")
            .next()
            .unwrap();
        let queued = command.find("spawn_blocking").unwrap();
        assert!(
            command[..queued].contains("wallet_command_context"),
            "{name}"
        );
        assert!(
            command[queued..].contains("metadata_operation_guard(&state, context"),
            "{name}"
        );
        assert!(
            command[queued..].contains("recheck_unlocked_wallet_command_context"),
            "{name}"
        );
    }
    let source = include_str!("profile_commands.rs");
    let command = source
        .split("pub async fn wallet_unlock(")
        .nth(1)
        .unwrap()
        .split("#[tauri::command]")
        .next()
        .unwrap();
    assert!(
        command.find("Zeroizing::new(credential)").unwrap()
            < command
                .find("capture_selected_wallet_command_context")
                .unwrap()
    );
    assert!(
        command
            .find("capture_selected_wallet_command_context")
            .unwrap()
            < command.find("spawn_blocking").unwrap()
    );
    assert!(
        command.find("wallet_unlock_operation_guard").unwrap()
            < command.find("check_auth_throttle").unwrap()
    );
}

#[test]
fn mainnet_core_admission_rejects_initial_block_download() {
    let error = ensure_mainnet_core_ready_for_admission(true).unwrap_err();
    assert_eq!(error.code, "node_syncing");
    assert!(ensure_mainnet_core_ready_for_admission(false).is_ok());
}

#[test]
fn transaction_observation_time_is_stable_across_snapshot_refreshes() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    assert_eq!(transaction_observed_at(&db, "unseen").unwrap(), None);

    notifications::enqueue(
        &db,
        &WalletNotification::PaymentReceived {
            txid: "funding".to_owned(),
            amount: 100_000,
            balance: 100_000,
        },
        42,
    )
    .unwrap();
    notifications::enqueue(
        &db,
        &WalletNotification::FirstConfirmation {
            txid: "funding".to_owned(),
            balance: 100_000,
        },
        84,
    )
    .unwrap();

    assert_eq!(transaction_observed_at(&db, "funding").unwrap(), Some(42));
    assert_eq!(transaction_observed_at(&db, "funding").unwrap(), Some(42));
}

#[test]
fn confirmed_activity_prefers_first_observation_over_future_block_time() {
    let anchor = ConfirmationBlockTime {
        block_id: BlockId {
            height: 100,
            hash: BlockHash::from_byte_array([7; 32]),
        },
        confirmation_time: 500,
    };
    let position = ChainPosition::Confirmed {
        anchor,
        transitively: None,
    };
    let (count, block, displayed_time) = confirmations(&position, 100, Some(300));
    assert_eq!(count, 1);
    assert_eq!(block, Some(100));
    assert_eq!(displayed_time, "300");
}

#[test]
fn coldcard_policy_acknowledgement_is_serialized_before_authorization() {
    let source = include_str!("../wallet.rs");
    let command = source
        .split("pub async fn multisig_acknowledge_coldcard_policy")
        .nth(1)
        .unwrap()
        .split("fn snapshot_from")
        .next()
        .unwrap();
    let guard = command.find("operation_guard(&state)").unwrap();
    let authorization = command.find("require_unlocked(&app, &state)").unwrap();
    assert!(guard < authorization);
}

#[test]
fn wallet_exists_reconciles_pairing_storage_only_under_the_operation_lock() {
    // The startup poll must not race coordination_mobile_complete: an
    // unguarded reconcile could delete a profile directory or restore a
    // tombstone while completion is actively writing it.
    let source = include_str!("profile_commands.rs");
    let command = source
        .split("pub async fn wallet_exists")
        .nth(1)
        .unwrap()
        .split("pub(crate) fn registered_wallets_exist")
        .next()
        .unwrap();
    let guard = command.find("operation_guard(&state)").unwrap();
    let reconcile = command
        .find("reconcile_mobile_pairing_storage(&app)")
        .unwrap();
    assert!(guard < reconcile);
    assert!(command.find("spawn_blocking").unwrap() < guard);
}

#[test]
fn chain_tip_observations_survive_restart_age_to_stale_and_reject_corruption() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let unknown = chain_tip_dto(&db, 100, None).unwrap();
    assert_eq!(unknown.status, "unknown");
    assert!(unknown.observed_at.is_none());

    let observed = now();
    let recent = chain_tip_dto(&db, 100, Some(&observed.to_string())).unwrap();
    assert_eq!(recent.status, "recent");
    assert_eq!(
        chain_tip_dto(&db, 100, None).unwrap().observed_at,
        Some(observed.to_string())
    );

    db.execute(
        "UPDATE groot_chain_observation SET observed_at=?1 WHERE singleton=1",
        params![observed.saturating_sub(CHAIN_TIP_RECENT_SECONDS + 1)],
    )
    .unwrap();
    assert_eq!(chain_tip_dto(&db, 100, None).unwrap().status, "stale");
    assert_eq!(
        chain_tip_dto(&db, 99, None).unwrap_err().code,
        "wallet_corrupt"
    );

    db.execute(
        "UPDATE groot_chain_observation SET height=100,observed_at=?1 WHERE singleton=1",
        params![now().saturating_add(301)],
    )
    .unwrap();
    assert_eq!(
        chain_tip_dto(&db, 100, None).unwrap_err().code,
        "wallet_corrupt"
    );
}

#[test]
fn pdf_backup_filename_is_bounded_and_path_free() {
    assert_eq!(
        validate_public_backup_pdf_filename("groot-policy-backup.pdf").unwrap(),
        "groot-policy-backup.pdf"
    );
    for invalid in [
        "",
        "backup.json",
        "backup.PDF",
        "../backup.pdf",
        "folder/backup.pdf",
        "folder\\backup.pdf",
    ] {
        assert_eq!(
            validate_public_backup_pdf_filename(invalid)
                .unwrap_err()
                .code,
            "invalid_backup"
        );
    }
}

#[test]
fn pending_pdf_save_tokens_are_expiring_and_single_use() {
    let token = Uuid::new_v4().to_string();
    let now = Instant::now();
    let mut pending = HashMap::from([(
        token.clone(),
        PendingPdfExport {
            path: PathBuf::from("wallet.pdf"),
            prepared_at: now,
        },
    )]);

    assert_eq!(
        consume_pending_pdf_export(&mut pending, &token, now)
            .unwrap()
            .path,
        PathBuf::from("wallet.pdf")
    );
    assert!(consume_pending_pdf_export(&mut pending, &token, now).is_none());

    pending.insert(
        token.clone(),
        PendingPdfExport {
            path: PathBuf::from("expired.pdf"),
            prepared_at: now - PENDING_PDF_EXPORT_TIMEOUT - Duration::from_secs(1),
        },
    );
    assert!(consume_pending_pdf_export(&mut pending, &token, now).is_none());
    assert!(pending.is_empty());
}

#[test]
fn hardware_and_multisig_profiles_count_as_existing_without_software_secret_storage() {
    let mut registry = WalletRegistry::default();
    assert!(!registered_wallets_exist(&registry));
    registry
        .add(WalletProfile {
            id: Uuid::new_v4(),
            name: "Hardware policy".to_owned(),
            network: network_name().to_owned(),
            kind: WalletKind::Multisig,
            descriptor_checksum: "abcd1234".to_owned(),
            created_at: 1,
            backup_verified: true,
        })
        .unwrap();
    assert!(registered_wallets_exist(&registry));
}

#[test]
fn compiled_network_rejects_foreign_registry_and_public_reset() {
    let mut registry = WalletRegistry::default();
    registry.wallets.push(WalletProfile {
        id: Uuid::new_v4(),
        name: "Foreign wallet".to_owned(),
        network: if network_name() == "signet" {
            "testnet4"
        } else {
            "signet"
        }
        .to_owned(),
        kind: WalletKind::SingleKey,
        descriptor_checksum: "abcd1234".to_owned(),
        created_at: 1,
        backup_verified: true,
    });
    assert_eq!(
        ensure_registry_network(&registry).unwrap_err().code,
        "wrong_network"
    );
    assert!(ensure_registry_network(&WalletRegistry::default()).is_ok());
    assert_eq!(
        validate_regtest_reset_confirmation_for(false, "RESET REGTEST")
            .unwrap_err()
            .code,
        "wrong_network"
    );

    let correct = format!(
        r#"{{"version":1,"network":"{}","descriptor":"wpkh(key)"}}"#,
        network_name()
    );
    assert!(validate_external_signer_import_network(&correct).is_ok());
    assert_eq!(
        validate_external_signer_import_network(
            r#"{"version":1,"network":"bitcoin","descriptor":"wpkh(key)"}"#,
        )
        .unwrap_err()
        .code,
        "wrong_network"
    );
}

#[test]
fn core_fee_rates_fail_closed_and_preserve_sub_sat_per_vbyte_precision() {
    assert_eq!(core_fee_rate(Some(Amount::from_sat(1_001))).unwrap(), 1.001);
    assert_eq!(core_fee_rate(Some(Amount::from_sat(1_000))).unwrap(), 1.0);
    assert_eq!(core_fee_rate(Some(Amount::from_sat(200))).unwrap(), 0.2);
    for unavailable in [None, Some(Amount::ZERO)] {
        assert_eq!(
            core_fee_rate(unavailable).unwrap_err().code,
            "fee_estimate_unavailable"
        );
    }
    assert_eq!(
        core_fee_rate(Some(Amount::from_sat(10_000_001)))
            .unwrap_err()
            .code,
        "fee_estimate_unavailable"
    );
    assert_eq!(ordered_fee_estimates(5.0, 2.0, 1.0), (5.0, 5.0, 5.0));
    assert_eq!(ordered_fee_estimates(1.0, 2.0, 5.0), (1.0, 2.0, 5.0));
    assert_eq!(sparse_mempool_fee_rate([(141, 143), (220, 198)]), Some(1.0));
    assert_eq!(
        sparse_mempool_fee_rate([(141, 53_016), (220, 198)]),
        Some(1.0)
    );
    assert_eq!(sparse_mempool_fee_rate([(141, 423), (220, 660)]), Some(3.0));
    assert_eq!(sparse_mempool_fee_rate([]), None);
    assert_eq!(current_mempool_fee_rate([], 2.0), Some(2.0));
    assert_eq!(
        current_mempool_fee_rate([(141, 143), (220, 198)], 7.0),
        Some(1.0)
    );
    assert_eq!(sparse_mempool_fee_rate([(0, 1_000)]), None);
    assert_eq!(
        sparse_mempool_fee_rate([(100, (MAX_BACKEND_FEE_RATE_SAT_VB + 1) * 100)]),
        None
    );
    assert_eq!(
        sparse_mempool_fee_rate([(SPARSE_MEMPOOL_LIMIT_VBYTES + 1, 1_000)]),
        None
    );
}

#[test]
fn foreground_sync_cancellation_is_immediate_and_idempotent() {
    let state = AppState::default();
    assert!(!cancel_foreground_sync(&state).unwrap());

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .foreground_sync
        .lock()
        .unwrap()
        .replace(ActiveForegroundSync {
            wallet_id: Uuid::new_v4(),
            cancel: Arc::clone(&cancel),
            persisted_reads_safe: Arc::new(AtomicBool::new(false)),
        });

    assert!(cancel_foreground_sync(&state).unwrap());
    assert!(cancel.load(Ordering::Acquire));
    assert_eq!(
        ensure_foreground_sync_not_cancelled(Some(cancel.as_ref()))
            .unwrap_err()
            .code,
        "sync_cancelled"
    );
    assert!(cancel_foreground_sync(&state).unwrap());
}

#[test]
fn exact_drain_preview_amount_can_be_prepared_at_the_same_fee_rate() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxIn, TxOut,
        Witness,
    };

    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "max preview").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive = wallet.reveal_next_address(KeychainKind::External).address;
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([21; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(143_622),
            script_pubkey: receive.script_pubkey(),
        }],
    };
    wallet.apply_unconfirmed_txs([(funding, 1)]);

    let recipient_master = root_key(&mnemonic, "max recipient").unwrap();
    let mut recipient_wallet = Wallet::create(
        Bip84(recipient_master, KeychainKind::External),
        Bip84(recipient_master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let recipient = recipient_wallet
        .reveal_next_address(KeychainKind::External)
        .address;
    let fee_rate = FeeRate::from_sat_per_vb(2).unwrap();

    let mut max_builder = wallet.build_tx();
    max_builder
        .drain_wallet()
        .drain_to(recipient.script_pubkey())
        .fee_rate(fee_rate);
    let max_psbt = max_builder.finish().unwrap();
    let max_amount = max_psbt
        .unsigned_tx
        .output
        .iter()
        .find(|output| output.script_pubkey == recipient.script_pubkey())
        .unwrap()
        .value;
    let max_fee = max_psbt.fee_amount().unwrap();

    let mut prepare_builder = wallet.build_tx();
    prepare_builder
        .add_recipient(recipient.script_pubkey(), max_amount)
        .fee_rate(fee_rate);
    let prepared = prepare_builder.finish().unwrap();
    assert_eq!(prepared.fee_amount().unwrap(), max_fee);
    assert_eq!(max_amount + max_fee, Amount::from_sat(143_622));
}

#[test]
fn an_external_spend_invalidates_a_saved_psbt_without_erasing_it() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxIn, TxOut,
        Witness,
    };

    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "external-spend-guard").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .unwrap();
    let receive = wallet.reveal_next_address(KeychainKind::External).address;
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([23; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(50_000),
            script_pubkey: receive.script_pubkey(),
        }],
    };
    let funding_outpoint = OutPoint::new(funding.compute_txid(), 0);
    wallet.apply_unconfirmed_txs([(funding, 1)]);
    let destination = wallet.next_unused_address(KeychainKind::Internal).address;
    let mut builder = wallet.build_tx();
    builder
        .drain_wallet()
        .drain_to(destination.script_pubkey())
        .fee_rate(FeeRate::from_sat_per_vb(1).unwrap());
    let saved_psbt = builder.finish().unwrap();
    assert!(proposal_inputs_available(&wallet, &saved_psbt));

    let outside_spend = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: funding_outpoint,
            ..Default::default()
        }],
        output: vec![TxOut {
            value: Amount::from_sat(49_000),
            script_pubkey: ScriptBuf::new(),
        }],
    };
    wallet.apply_unconfirmed_txs([(outside_spend, 2)]);
    assert!(!proposal_inputs_available(&wallet, &saved_psbt));
    assert_eq!(
        saved_psbt.unsigned_tx.input[0].previous_output,
        funding_outpoint
    );
}

const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";

fn serve_one_http_response(response: Option<&'static [u8]>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0_u8; 4096];
        let _ = stream.read(&mut request);
        if let Some(response) = response {
            stream.write_all(response).unwrap();
        } else {
            thread::sleep(Duration::from_millis(250));
        }
    });
    format!("http://{address}")
}

fn serve_one_json(body: impl AsRef<str>) -> String {
    let body = body.as_ref();
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0_u8; 4096];
        let _ = stream.read(&mut request);
        stream.write_all(response.as_bytes()).unwrap();
    });
    format!("http://{address}")
}

#[test]
fn core_fee_estimator_uses_rpc_and_never_falls_back() {
    let available = serve_one_json(
        r#"{"result":{"feerate":0.00001001,"errors":[],"blocks":2},"error":null,"id":"groot"}"#,
    );
    let client = build_rpc_client(&available, Auth::None, None).unwrap();
    assert_eq!(
        estimate_core_fee(&client, 2, EstimateMode::Conservative).unwrap(),
        1.001
    );

    let unavailable = serve_one_json(
        r#"{"result":{"feerate":null,"errors":["Insufficient data"],"blocks":0},"error":null,"id":"groot"}"#,
    );
    let client = build_rpc_client(&unavailable, Auth::None, None).unwrap();
    assert_eq!(
        estimate_core_fee(&client, 2, EstimateMode::Conservative)
            .unwrap_err()
            .code,
        "fee_estimate_unavailable"
    );
}

#[test]
fn core_replacement_policy_uses_mempool_incremental_relay_fee() {
    let available = serve_one_json(
        r#"{"result":{"loaded":true,"size":0,"bytes":0,"usage":0,"total_fee":0.0,"maxmempool":300000000,"mempoolminfee":0.00001000,"minrelaytxfee":0.00001000,"incrementalrelayfee":0.00001000,"unbroadcastcount":0,"fullrbf":false},"error":null,"id":"groot"}"#,
    );
    let client = build_rpc_client(&available, Auth::None, None).unwrap();
    assert_eq!(core_incremental_relay_fee(&client).unwrap(), 1_000);

    let missing = serve_one_json(
        r#"{"result":{"loaded":true,"size":0,"bytes":0,"usage":0,"total_fee":0.0,"maxmempool":300000000,"mempoolminfee":0.00001000,"minrelaytxfee":0.00001000,"unbroadcastcount":0,"fullrbf":false},"error":null,"id":"groot"}"#,
    );
    let client = build_rpc_client(&missing, Auth::None, None).unwrap();
    assert_eq!(
        core_incremental_relay_fee(&client).unwrap_err().code,
        "fee_estimate_unavailable"
    );
}

#[test]
fn core_sync_progress_is_relative_to_the_persisted_wallet_tip() {
    assert_eq!(core_sync_progress_percent(20, 20, 120), 0);
    assert_eq!(core_sync_progress_percent(20, 70, 120), 50);
    assert_eq!(core_sync_progress_percent(20, 120, 120), 99);
    assert_eq!(core_sync_progress_percent(20, 130, 120), 99);
    assert_eq!(core_sync_progress_percent(20, 10, 120), 0);
    assert_eq!(core_sync_progress_percent(120, 120, 120), 99);
}

#[test]
fn cancelled_core_emitter_stops_before_a_remote_rpc_call() {
    let client = build_rpc_client("http://127.0.0.1:1", Auth::None, None).unwrap();
    let cancelled = AtomicBool::new(true);
    let client = CancellableCoreClient {
        client: &client,
        cancel: &cancelled,
        prior_mempool: None,
        expected_wallet_mempool: HashSet::new(),
        observed_mempool: Mutex::new(None),
        mempool: Mutex::new(MempoolPrefetch::default()),
    };
    let error = client.get_block_count().unwrap_err();
    assert!(matches!(error, CoreRpcError::Io(io) if io.kind() == std::io::ErrorKind::Interrupted));
    let result = retry_transient_core_rpc(
        || client.get_block_count(),
        |_| panic!("Cancellation must not retry an interrupted request"),
    );
    assert_eq!(result.unwrap_err().code, "sync_cancelled");
}

#[test]
fn wallet_history_waits_for_core_to_reach_the_verified_checkpoint() {
    assert!(ensure_core_ready_for_wallet_history(150_700, false, 150_570).is_ok());

    let behind = ensure_core_ready_for_wallet_history(150_500, false, 150_570).unwrap_err();
    assert_eq!(behind.code, "node_syncing");
    assert!(behind.message.contains("last verified block"));

    let initial_download =
        ensure_core_ready_for_wallet_history(150_700, true, 150_570).unwrap_err();
    assert_eq!(initial_download.code, "node_syncing");
}

#[test]
fn wallet_history_rejects_only_blocks_absent_from_a_pruned_node() {
    assert!(ensure_core_history_available(false, None, 0).is_ok());
    assert!(ensure_core_history_available(true, Some(140_000), 140_000).is_ok());
    assert!(ensure_core_history_available(true, Some(140_000), 150_000).is_ok());

    let unavailable = ensure_core_history_available(true, Some(140_000), 0).unwrap_err();
    assert_eq!(unavailable.code, "node_history_unavailable");
    assert!(unavailable.message.contains("archival node"));
    let details = unavailable.details.unwrap();
    assert_eq!(details.required_block, Some(0));
    assert_eq!(details.earliest_retained_block, Some(140_000));
}

#[test]
fn core_sync_restores_verified_transaction_anchors_missing_from_a_sparse_checkpoint() {
    let (mut wallet, sparse_tip, block, txid) = anchor_reconciliation_wallet(47, 17, 23);
    assert!(wallet
        .transactions()
        .find(|tx| tx.tx_node.txid == txid)
        .unwrap()
        .chain_position
        .is_unconfirmed());

    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        AnchorReconciliationFixture {
            genesis: genesis_block(Network::Regtest).block_hash(),
            block: block.clone(),
        },
    ));
    let reconciled =
        reconcile_known_active_anchors(&rpc, &mut wallet, sparse_tip, true, Some(1)).unwrap();

    assert_eq!(reconciled.get(1).unwrap().hash(), block.block_hash());
    assert!(wallet
        .transactions()
        .find(|tx| tx.tx_node.txid == txid)
        .unwrap()
        .chain_position
        .is_confirmed());
}

#[test]
fn core_sync_does_not_restore_an_anchor_from_a_pruned_block() {
    let (mut wallet, sparse_tip, block, _) = anchor_reconciliation_wallet(48, 19, 29);
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        AnchorReconciliationFixture {
            genesis: genesis_block(Network::Regtest).block_hash(),
            block,
        },
    ));

    let error =
        reconcile_known_active_anchors(&rpc, &mut wallet, sparse_tip, true, Some(2)).unwrap_err();
    assert_eq!(error.code, "node_history_unavailable");
    assert_eq!(error.details.unwrap().required_block, Some(1));
}

#[test]
fn core_sync_rejects_a_persisted_anchor_without_transaction_inclusion() {
    let (mut wallet, sparse_tip, mut block, _) = anchor_reconciliation_wallet(49, 21, 31);
    block.txdata.clear();
    let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
        AnchorReconciliationFixture {
            genesis: genesis_block(Network::Regtest).block_hash(),
            block,
        },
    ));

    let error =
        reconcile_known_active_anchors(&rpc, &mut wallet, sparse_tip, false, None).unwrap_err();
    assert_eq!(error.code, "wallet_corrupt");
    assert!(error.message.contains("does not match"));
}

#[test]
fn recovery_scan_anchors_immediately_before_the_birthday() {
    assert_eq!(recovery_scan_anchor_height(0), 0);
    assert_eq!(recovery_scan_anchor_height(1), 0);
    assert_eq!(recovery_scan_anchor_height(965_600), 965_599);

    assert!(ensure_recovery_scan_history_available(true, Some(960_062), 965_600).is_ok());
    let boundary =
        ensure_recovery_scan_history_available(true, Some(960_062), 960_062).unwrap_err();
    assert_eq!(boundary.code, "node_history_unavailable");
    assert!(boundary.message.contains("above the retained prune height"));
    let details = boundary.details.unwrap();
    assert_eq!(details.requested_birthday_block, Some(960_062));
    assert_eq!(details.required_block, Some(960_061));
    assert_eq!(details.earliest_retained_block, Some(960_062));
    assert_eq!(details.minimum_birthday_block, Some(960_063));

    let anchor_hash = "1111111111111111111111111111111111111111111111111111111111111111";
    let endpoint = serve_one_json(format!(
        r#"{{"result":"{anchor_hash}","error":null,"id":"groot"}}"#
    ));
    let client = build_rpc_client(&endpoint, Auth::None, None).unwrap();
    let genesis = genesis_block(Network::Bitcoin).block_hash();
    let genesis_checkpoint = CheckPoint::new(BlockId {
        height: 0,
        hash: genesis,
    });
    let retained_hash = "2222222222222222222222222222222222222222222222222222222222222222"
        .parse()
        .unwrap();
    let retained = genesis_checkpoint
        .push(BlockId {
            height: 960_000,
            hash: retained_hash,
        })
        .unwrap();
    let checkpoint = recovery_scan_checkpoint(&client, retained, 965_600).unwrap();
    assert_eq!(checkpoint.height(), 965_599);
    assert_eq!(checkpoint.hash().to_string(), anchor_hash);
    let base = checkpoint.prev().unwrap();
    assert_eq!(base.height(), 960_000);
    assert_eq!(base.hash(), retained_hash);
}

#[test]
fn direct_rpc_auth_timeout_tls_and_chain_fail_closed() {
    let unauthorized = serve_one_http_response(Some(
        b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    ));
    let error = checked_block_height(
        &build_rpc_client_with_timeout(
            &unauthorized,
            Auth::UserPass("groot".to_owned(), "wrong".to_owned()),
            None,
            Duration::from_millis(100),
        )
        .unwrap(),
    )
    .unwrap_err();
    assert_sanitized_rpc_error(error);

    let stalled = serve_one_http_response(None);
    let error = checked_block_height(
        &build_rpc_client_with_timeout(
            &stalled,
            Auth::UserPass("groot".to_owned(), "secret".to_owned()),
            None,
            Duration::from_millis(50),
        )
        .unwrap(),
    )
    .unwrap_err();
    assert_sanitized_rpc_error(error);

    let plaintext = serve_one_http_response(Some(
        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
    ));
    let tls_url = plaintext.replacen("http://", "https://", 1);
    let error = checked_block_height(
        &build_rpc_client_with_timeout(
            &tls_url,
            Auth::UserPass("groot".to_owned(), "secret".to_owned()),
            None,
            Duration::from_millis(100),
        )
        .unwrap(),
    )
    .unwrap_err();
    assert_sanitized_rpc_error(error);

    for network in [Network::Bitcoin, Network::Testnet, Network::Signet] {
        assert_eq!(
            ensure_expected_network(network).unwrap_err().code,
            "wrong_network"
        );
    }
    ensure_expected_network(Network::Regtest).unwrap();

    for network in [
        Network::Bitcoin,
        Network::Testnet,
        Network::Signet,
        Network::Regtest,
    ] {
        ensure_expected_genesis(network, genesis_block(network).block_hash()).unwrap();
    }
    assert_eq!(
        ensure_expected_genesis(
            Network::Regtest,
            genesis_block(Network::Bitcoin).block_hash()
        )
        .unwrap_err()
        .code,
        "wrong_network"
    );
}

fn assert_sanitized_rpc_error(error: ApiError) {
    assert_eq!(error.code, "network_unavailable");
    assert_eq!(error.message, RPC_UNAVAILABLE_MESSAGE);
    for internal_detail in ["JSON-RPC", "transport error", "endpoint rejected", "401"] {
        assert!(!error.message.contains(internal_detail));
    }
}

#[test]
fn rpc_whitelist_rejection_is_actionable_without_exposing_core_details() {
    let error = rpc_api_error(CoreRpcError::JsonRpc(jsonrpc::Error::Rpc(
        jsonrpc::error::RpcError {
            code: -1,
            message: "RPC User private-user not allowed to call method getmempoolinfo".to_owned(),
            data: None,
        },
    )));

    assert_eq!(error.code, "invalid_node_config");
    assert_eq!(error.message, RPC_PERMISSION_MESSAGE);
    for internal_detail in ["private-user", "getmempoolinfo", "JSON-RPC", "code -1"] {
        assert!(!error.message.contains(internal_detail));
    }
}

#[test]
fn missing_remote_sync_method_is_actionable_without_exposing_core_details() {
    let error = rpc_api_error(CoreRpcError::JsonRpc(jsonrpc::Error::Rpc(
        jsonrpc::error::RpcError {
            code: -32601,
            message: "Method not found: getdescriptoractivity".to_owned(),
            data: None,
        },
    )));

    assert_eq!(error.code, "invalid_node_config");
    assert_eq!(error.message, RPC_REMOTE_CAPABILITY_MESSAGE);
    assert!(!error.message.contains("getdescriptoractivity"));
}

#[test]
fn pruned_block_rpc_failure_is_actionable_without_exposing_core_details() {
    let error = rpc_api_error(CoreRpcError::JsonRpc(jsonrpc::Error::Rpc(
        jsonrpc::error::RpcError {
            code: -1,
            message: "Block not available (pruned data)".to_owned(),
            data: None,
        },
    )));

    assert_eq!(error.code, "node_history_unavailable");
    assert_eq!(error.message, RPC_PRUNED_HISTORY_MESSAGE);
    for internal_detail in ["JSON-RPC", "code -1", "Block not available"] {
        assert!(!error.message.contains(internal_detail));
    }
}

#[test]
fn concurrent_remote_scan_is_transient_without_becoming_a_connection_error() {
    let core_busy = rpc_api_error(CoreRpcError::JsonRpc(jsonrpc::Error::Rpc(
        jsonrpc::error::RpcError {
            code: -8,
            message: "Scan already in progress, use action 'abort' or 'status'".to_owned(),
            data: None,
        },
    )));
    assert_eq!(core_busy.code, "scan_in_progress");
    assert_eq!(core_busy.message, RPC_BUSY_MESSAGE);

    let gateway_busy = rejected_http_api_error(503).expect("gateway busy is recognized");
    assert_eq!(gateway_busy.code, "scan_in_progress");
    assert_eq!(gateway_busy.message, RPC_BUSY_MESSAGE);
}

#[test]
fn core_scanner_retries_transient_transport_failures_and_sanitizes_exhaustion() {
    let mut attempts = 0;
    let mut pauses = Vec::new();
    let result = retry_transient_core_rpc(
        || {
            attempts += 1;
            Err::<(), _>(CoreRpcError::JsonRpc(jsonrpc::Error::Transport(Box::new(
                std::io::Error::other("private transport detail"),
            ))))
        },
        |delay| pauses.push(delay),
    )
    .unwrap_err();

    assert_eq!(attempts, CORE_RPC_ATTEMPTS);
    assert_eq!(pauses, vec![NODE_HEALTH_RETRY_DELAY; CORE_RPC_ATTEMPTS - 1]);
    assert_sanitized_rpc_error(result);

    let mut recovering_attempts = 0;
    let recovered = retry_transient_core_rpc(
        || {
            recovering_attempts += 1;
            if recovering_attempts < CORE_RPC_ATTEMPTS {
                Err(CoreRpcError::JsonRpc(jsonrpc::Error::Transport(Box::new(
                    std::io::Error::other("temporary transport detail"),
                ))))
            } else {
                Ok(149_142_u64)
            }
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(recovered, 149_142);
}

#[test]
fn node_health_uses_one_bounded_attempt_and_never_retries_policy_failures() {
    let mut attempts = 0;
    let mut pauses = Vec::new();
    let error = retry_transient_node_health(
        || {
            attempts += 1;
            Err::<(), _>(rpc_unavailable())
        },
        |delay| pauses.push(delay),
    )
    .unwrap_err();
    assert_eq!(error.code, "network_unavailable");
    assert_eq!(attempts, NODE_HEALTH_ATTEMPTS);
    assert!(pauses.is_empty());

    let mut attempts = 0;
    let error = retry_transient_node_health(
        || {
            attempts += 1;
            Err::<(), _>(api_error("wrong_network", "Wrong network."))
        },
        |_| panic!("non-transient failures must not pause"),
    )
    .unwrap_err();
    assert_eq!(error.code, "wrong_network");
    assert_eq!(attempts, 1);
}

#[test]
fn modern_blockchain_info_does_not_require_getnetworkinfo_permission() {
    let endpoint = serve_one_json(
        r#"{"result":{"chain":"regtest","blocks":1,"headers":1,"bestblockhash":"0f9188f13cb7b2c71f2a335e3a4fc328bf5beb436012afca590b1a11466e2206","difficulty":1.0,"mediantime":1,"verificationprogress":1.0,"initialblockdownload":false,"chainwork":"00","size_on_disk":1,"pruned":false,"softforks":{},"warnings":[]},"error":null,"id":"groot"}"#,
    );
    let client = build_rpc_client(&endpoint, Auth::None, None).unwrap();

    let info = get_blockchain_info(&client).unwrap();

    assert_eq!(info.chain, Network::Regtest);
    assert_eq!(info.blocks, 1);
}

#[test]
fn saved_file_reveal_tokens_are_bounded_expiring_and_single_use() {
    let now = Instant::now();
    let valid_token = Uuid::new_v4().to_string();
    let expired_token = Uuid::new_v4().to_string();
    let mut saved_files = HashMap::from([
        (
            valid_token.clone(),
            SavedFileReveal {
                path: PathBuf::from("saved.psbt"),
                saved_at: now,
            },
        ),
        (
            expired_token.clone(),
            SavedFileReveal {
                path: PathBuf::from("expired.psbt"),
                saved_at: now - SAVED_FILE_REVEAL_TIMEOUT - Duration::from_secs(1),
            },
        ),
    ]);

    assert!(consume_saved_file_token(&mut saved_files, "not-a-token", now).is_none());
    assert!(consume_saved_file_token(&mut saved_files, &expired_token, now).is_none());
    assert_eq!(
        consume_saved_file_token(&mut saved_files, &valid_token, now)
            .unwrap()
            .path,
        PathBuf::from("saved.psbt")
    );
    assert!(consume_saved_file_token(&mut saved_files, &valid_token, now).is_none());
}

#[test]
fn external_signer_labels_are_normalized_and_bounded() {
    assert_eq!(
        normalize_external_signer_label("  Travel   signing key  ").unwrap(),
        "Travel signing key"
    );
    assert_eq!(
        normalize_external_signer_label("Travel\tsigning key")
            .unwrap_err()
            .code,
        "invalid_label"
    );
    assert_eq!(
        normalize_external_signer_label("").unwrap_err().code,
        "invalid_label"
    );
    assert_eq!(
        normalize_external_signer_label(&"x".repeat(49))
            .unwrap_err()
            .code,
        "invalid_label"
    );
}

#[test]
fn pending_balance_includes_trusted_and_untrusted_outputs() {
    assert_eq!(aggregate_pending_balance(100_000, 249_000), 349_000);
    assert_eq!(aggregate_pending_balance(u64::MAX, 1), u64::MAX);
}

#[test]
fn observed_unlabeled_receive_outputs_keep_one_assignment_and_may_reuse_label_text() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
    };

    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "observed receive label").unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet(&mut db)
    .unwrap();
    let first = wallet.peek_address(KeychainKind::External, 0).address;
    let second = wallet.peek_address(KeychainKind::External, 1).address;
    let change = wallet.peek_address(KeychainKind::Internal, 0).address;
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([7; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: first.script_pubkey(),
            },
            TxOut {
                value: Amount::from_sat(50_000),
                script_pubkey: second.script_pubkey(),
            },
            TxOut {
                value: Amount::from_sat(25_000),
                script_pubkey: change.script_pubkey(),
            },
        ],
    };
    let funding_txid = funding.compute_txid();
    wallet.apply_unconfirmed_txs([(funding, 1)]);
    label_provenance::reconcile_wallet_outputs(&wallet, &db, 1).unwrap();

    let claimed = claim_observed_receive_output(
        &mut db,
        &wallet,
        &format!("{funding_txid}:0"),
        &[
            "  Policy verification funding  ".to_owned(),
            "Recovered".to_owned(),
        ],
    )
    .unwrap();
    assert_eq!(
        claimed.labels,
        vec!["Policy verification funding", "Recovered"]
    );
    assert_eq!(claimed.id, 0);
    assert_eq!(claimed.label, "Policy verification funding");
    assert_eq!(claimed.status, "used");
    let provenance = label_provenance::output_summary(&db, &format!("{funding_txid}:0")).unwrap();
    assert_eq!(provenance.state, label_provenance::ProvenanceState::Known);
    assert_eq!(provenance.labels.len(), 2);
    assert!(provenance
        .labels
        .iter()
        .any(|label| label.text == "Policy verification funding"));
    assert!(provenance
        .labels
        .iter()
        .any(|label| label.text == "Recovered"));

    assert_eq!(
        claim_observed_receive_output(
            &mut db,
            &wallet,
            &format!("{funding_txid}:0"),
            &["Replacement label".to_owned()],
        )
        .err()
        .unwrap()
        .code,
        "invalid_label"
    );
    let related = claim_observed_receive_output(
        &mut db,
        &wallet,
        &format!("{funding_txid}:1"),
        &["  policy   verification FUNDING ".to_owned()],
    )
    .unwrap();
    assert_eq!(related.id, 1);
    assert_eq!(related.label, "policy verification FUNDING");
    let first_assignment = label_provenance::label_for_subject(&db, "address", "0")
        .unwrap()
        .unwrap();
    let related_assignment = label_provenance::label_for_subject(&db, "address", "1")
        .unwrap()
        .unwrap();
    assert_eq!(first_assignment.id, related_assignment.id);
    assert_eq!(related_assignment.text, "Policy verification funding");
    assert_eq!(
        claim_observed_receive_output(
            &mut db,
            &wallet,
            &format!("{funding_txid}:2"),
            &["Change label".to_owned()],
        )
        .err()
        .unwrap()
        .code,
        "address_not_found"
    );
}

#[test]
fn regtest_hardware_alias_must_decode_to_the_identical_output_script() {
    let regtest = "bcrt1qf6n3a54f4nqc5976hjl556ukfdas8xsnf8k9mz";
    let hardware_alias = regtest_testnet_address_alias(regtest).expect("valid Regtest address");
    assert_eq!(hardware_alias, "tb1qf6n3a54f4nqc5976hjl556ukfdas8xsntw0gvt");
    assert!(hardware_display_matches_expected_address(
        regtest,
        &hardware_alias
    ));
    assert!(hardware_display_matches_expected_address(regtest, regtest));

    let other = regtest_testnet_address_alias("bcrt1q5spdlkwvajjz9t0nvsqygmeaagxts4sqxy3a7t")
        .expect("valid different Regtest address");
    assert!(!hardware_display_matches_expected_address(regtest, &other));
    assert!(!hardware_display_matches_expected_address(
        regtest,
        "not-an-address"
    ));

    let change = "bcrt1q5spdlkwvajjz9t0nvsqygmeaagxts4sqxy3a7t".to_owned();
    let (recipient_alias, change_aliases) =
        proposal_testnet_aliases(regtest, std::slice::from_ref(&change));
    assert_eq!(recipient_alias.as_deref(), Some(hardware_alias.as_str()));
    assert_eq!(change_aliases.len(), 1);
    assert!(hardware_display_matches_expected_address(
        &change,
        change_aliases[0].as_deref().expect("change alias")
    ));
}

#[test]
fn testnet4_coldcard_must_return_the_exact_testnet4_address() {
    let regtest = "bcrt1qf6n3a54f4nqc5976hjl556ukfdas8xsnf8k9mz";
    let regtest = Address::from_str(regtest)
        .expect("valid Regtest address")
        .require_network(Network::Regtest)
        .expect("Regtest network");
    let testnet4 = Address::from_script(&regtest.script_pubkey(), Network::Testnet4)
        .expect("valid Testnet4 address")
        .to_string();
    assert!(hardware_display_matches_expected_address_for_network(
        Network::Testnet4,
        &testnet4,
        &testnet4,
    ));
    assert!(!hardware_display_matches_expected_address_for_network(
        Network::Testnet4,
        &testnet4,
        &regtest.to_string(),
    ));
    assert_eq!(
        validated_hardware_verification_metadata(
            Network::Testnet4,
            &testnet4,
            Some(&regtest.to_string()),
            Some(123),
            Some("f00dbabe".to_owned()),
        ),
        (None, None)
    );
    assert_eq!(
        validated_hardware_verification_metadata(
            Network::Testnet4,
            &testnet4,
            Some(&testnet4),
            Some(123),
            Some("f00dbabe".to_owned()),
        ),
        (Some("123".to_owned()), Some("f00dbabe".to_owned()))
    );
}

#[test]
fn hardware_address_verifications_are_append_only_and_restore_the_latest_event() {
    let mut db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    db.execute(
        "INSERT INTO groot_addresses (idx, address, label, created_at, state)
         VALUES (0, 'bcrt1qf6n3a54f4nqc5976hjl556ukfdas8xsnf8k9mz', 'deposit', 1, 'awaiting')",
        [],
    )
    .unwrap();

    let ledger = VerifiedHardwareIdentity {
        device_type: "ledger".to_owned(),
        fingerprint: "f573a32b".to_owned(),
    };
    let first = record_address_verification(
        &mut db,
        0,
        &ledger,
        "tb1qf6n3a54f4nqc5976hjl556ukfdas8xsntw0gvt",
        false,
    )
    .unwrap();
    assert!(first.hardware_verified_at.is_some());
    assert_eq!(first.hardware_verified_by.as_deref(), Some("f573a32b"));

    let replacement = VerifiedHardwareIdentity {
        device_type: "ledger".to_owned(),
        fingerprint: "c0ffee01".to_owned(),
    };
    let latest = record_address_verification(
        &mut db,
        0,
        &replacement,
        "tb1qf6n3a54f4nqc5976hjl556ukfdas8xsntw0gvt",
        false,
    )
    .unwrap();
    assert_eq!(latest.hardware_verified_by.as_deref(), Some("c0ffee01"));
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM groot_address_verifications WHERE address_idx = 0",
            [],
            |row| row.get::<_, u32>(0),
        )
        .unwrap(),
        2
    );
}

#[test]
fn transaction_kind_distinguishes_fee_only_self_spends_from_payments() {
    assert_eq!(transaction_kind(false, false), "self_spend");
    assert_eq!(transaction_kind(false, true), "payment");
    assert_eq!(transaction_kind(true, false), "payment");
    assert_eq!(transaction_kind(true, true), "payment");
}

#[test]
fn authentication_throttle_round_trips_through_wallet_storage() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let mut db = AuthenticationDatabase(db);
    let mut throttle = AuthThrottle::default();
    for _ in 0..7 {
        throttle.failed(100);
    }
    save_auth_throttle(&mut db, &throttle).unwrap();
    let restored = load_auth_throttle(&db).unwrap();
    assert_eq!(restored.snapshot(), throttle.snapshot());
    assert!(restored.check(100).is_err());
}

#[test]
fn recovery_scan_settings_default_and_persist_with_safe_bounds() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    assert!(!has_saved_recovery_scan_settings(&db).unwrap());
    assert_eq!(
        load_recovery_scan_settings(&db).unwrap(),
        RecoveryScanSettingsDto {
            birthday_height: 0,
            gap_limit: 20,
        }
    );
    persist_initial_recovery_scan_settings(&db, 840_000).unwrap();
    assert!(has_saved_recovery_scan_settings(&db).unwrap());
    assert_eq!(
        load_recovery_scan_settings(&db).unwrap(),
        RecoveryScanSettingsDto {
            birthday_height: 840_000,
            gap_limit: MIN_RECOVERY_GAP_LIMIT,
        }
    );
    db.execute(
        "UPDATE groot_recovery_settings SET gap_limit = 250 WHERE singleton = 1",
        [],
    )
    .unwrap();
    assert!(db
        .execute(
            "UPDATE groot_recovery_settings SET gap_limit = 19 WHERE singleton = 1",
            [],
        )
        .is_err());
    assert!(db
        .execute(
            "UPDATE groot_recovery_settings SET gap_limit = 1001 WHERE singleton = 1",
            [],
        )
        .is_err());
}

#[test]
fn completed_sync_requires_a_persisted_chain_observation() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    assert!(!has_completed_sync(&db).unwrap());
    db.execute(
        "INSERT INTO groot_chain_observation(singleton, height, observed_at) VALUES(1, 42, 100)",
        [],
    )
    .unwrap();
    assert!(has_completed_sync(&db).unwrap());
}

#[test]
fn recovery_scan_command_bounds_fail_closed_at_exact_edges() {
    assert!(validate_recovery_gap_limit(MIN_RECOVERY_GAP_LIMIT).is_ok());
    assert!(validate_recovery_gap_limit(MAX_RECOVERY_GAP_LIMIT).is_ok());
    assert_eq!(
        validate_recovery_gap_limit(MIN_RECOVERY_GAP_LIMIT - 1)
            .unwrap_err()
            .code,
        "invalid_scan_settings"
    );
    assert_eq!(
        validate_recovery_gap_limit(MAX_RECOVERY_GAP_LIMIT + 1)
            .unwrap_err()
            .code,
        "invalid_scan_settings"
    );
    assert!(validate_recovery_birthday(500, 500).is_ok());
    assert_eq!(
        validate_recovery_birthday(501, 500).unwrap_err().code,
        "invalid_scan_settings"
    );
}

#[test]
fn notification_acknowledgement_command_bounds_are_inclusive() {
    let maximum = vec!["n".repeat(64); 1_000];
    assert!(validate_notification_acknowledgements(&maximum).is_ok());
    assert_eq!(
        validate_notification_acknowledgements(&vec!["n".to_owned(); 1_001])
            .unwrap_err()
            .code,
        "internal_error"
    );
    assert_eq!(
        validate_notification_acknowledgements(&["n".repeat(65)])
            .unwrap_err()
            .code,
        "internal_error"
    );
}

#[test]
fn stale_notification_context_cannot_acknowledge_another_wallets_colliding_row() {
    let first_id = Uuid::new_v4();
    let second_id = Uuid::new_v4();
    let mut first = Connection::open_in_memory().unwrap();
    let mut second = Connection::open_in_memory().unwrap();
    for db in [&first, &second] {
        notifications::init(db).unwrap();
        notifications::enqueue(
            db,
            &WalletNotification::PaymentReceived {
                txid: "synthetic".into(),
                amount: 1,
                balance: 1,
            },
            1,
        )
        .unwrap();
    }
    let ids: Vec<_> = notifications::pending(&first)
        .unwrap()
        .into_iter()
        .map(|row| row.id)
        .collect();
    assert_eq!(ids[0], notifications::pending(&second).unwrap()[0].id);
    let ack = |current, expected, db: &mut Connection| -> ApiResult<()> {
        validate_read_wallet(current, expected)?;
        notifications::acknowledge(db, &ids).map_err(internal)?;
        Ok(())
    };
    assert_eq!(
        ack(second_id, first_id, &mut second).unwrap_err().code,
        "wallet_selection_changed"
    );
    assert_eq!(notifications::pending(&second).unwrap().len(), 1);
    ack(first_id, first_id, &mut first).unwrap();
    assert!(notifications::pending(&first).unwrap().is_empty());
    assert_eq!(notifications::pending(&second).unwrap().len(), 1);
}

#[test]
fn queued_reads_and_notification_acknowledgements_reject_a_replaced_unlock_session() {
    let wallet_id = Uuid::new_v4();
    let mut sessions = WalletSessions::default();
    sessions.unlock(wallet_id);
    let first = sessions.identity(wallet_id).unwrap();
    assert_eq!(
        validate_read_session(sessions.identity(wallet_id), Some(first)).unwrap(),
        first
    );
    sessions.lock(wallet_id);
    assert_eq!(
        validate_read_session(sessions.identity(wallet_id), Some(first))
            .unwrap_err()
            .code,
        "wallet_locked"
    );
    sessions.unlock(wallet_id);
    assert_eq!(
        validate_read_session(sessions.identity(wallet_id), Some(first))
            .unwrap_err()
            .code,
        "wallet_selection_changed"
    );
    assert!(validate_read_session(sessions.identity(wallet_id), None).is_ok());
}

#[test]
fn recovery_scan_progress_is_persisted_and_terminal_transitions_are_guarded() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let settings = RecoveryScanSettingsDto {
        birthday_height: 10,
        gap_limit: 250,
    };
    assert_eq!(
        idle_recovery_scan_status(&settings).status,
        "idle".to_owned()
    );
    let started = start_recovery_scan_record(&db, "run-one", &settings, 109).unwrap();
    assert_eq!(started.total_blocks, 100);
    assert_eq!(started.current_height, 9);
    update_recovery_scan_progress(&db, "run-one", 34, 25).unwrap();
    let progress = load_recovery_scan_record(&db).unwrap().unwrap();
    assert_eq!(progress.run_id, "run-one");
    assert_eq!(progress.status.status, "running");
    assert_eq!(progress.status.current_height, 34);
    assert_eq!(progress.status.processed_blocks, 25);

    finish_recovery_scan_record(&db, "run-one", "completed").unwrap();
    assert_eq!(
        load_recovery_scan_record(&db)
            .unwrap()
            .unwrap()
            .status
            .status,
        "completed"
    );
    assert_eq!(
        update_recovery_scan_progress(&db, "run-one", 36, 27)
            .unwrap_err()
            .code,
        "scan_interrupted"
    );
    assert_eq!(
        finish_recovery_scan_record(&db, "wrong-run", "completed")
            .unwrap_err()
            .code,
        "scan_interrupted"
    );
}

#[test]
fn cancelled_recovery_scan_discards_progress_and_legacy_cancelled_state() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let settings = RecoveryScanSettingsDto {
        birthday_height: 10,
        gap_limit: 20,
    };
    start_recovery_scan_record(&db, "first-run", &settings, 109).unwrap();
    update_recovery_scan_progress(&db, "first-run", 39, 30).unwrap();
    db.execute(
        "UPDATE groot_recovery_scans SET status = 'cancelling' WHERE singleton = 1",
        [],
    )
    .unwrap();
    discard_recovery_scan_record(&db, "first-run").unwrap();
    assert!(load_recovery_scan_record(&db).unwrap().is_none());

    start_recovery_scan_record(&db, "legacy-run", &settings, 109).unwrap();
    db.execute(
        "UPDATE groot_recovery_scans SET status = 'cancelled' WHERE singleton = 1",
        [],
    )
    .unwrap();
    assert!(reconcile_recovery_scan_record(&db, None).unwrap().is_none());
    assert!(load_recovery_scan_record(&db).unwrap().is_none());
}

#[test]
fn incomplete_recovery_scan_records_are_discarded_before_a_fresh_retry() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let settings = RecoveryScanSettingsDto {
        birthday_height: 10,
        gap_limit: 20,
    };
    start_recovery_scan_record(&db, "first-run", &settings, 109).unwrap();
    update_recovery_scan_progress(&db, "first-run", 39, 30).unwrap();
    finish_recovery_scan_record(&db, "first-run", "interrupted").unwrap();

    assert!(reconcile_recovery_scan_record(&db, None).unwrap().is_none());
    assert!(load_recovery_scan_record(&db).unwrap().is_none());

    let restarted = start_recovery_scan_record(&db, "second-run", &settings, 119).unwrap();
    assert_eq!(restarted.status, "running");
    assert_eq!(restarted.current_height, 9);
    assert_eq!(restarted.processed_blocks, 0);
    assert_eq!(restarted.total_blocks, 110);
    let persisted = load_recovery_scan_record(&db).unwrap().unwrap();
    assert_eq!(persisted.run_id, "second-run");
    assert_eq!(persisted.status.current_height, 9);
    assert_eq!(persisted.status.processed_blocks, 0);
}

#[test]
fn recovery_scan_restart_discards_persisted_partial_work() {
    let directory = std::env::temp_dir().join(format!("groot-scan-restart-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("wallet.sqlite");
    {
        let db = Connection::open(&path).unwrap();
        init_app_schema(&db).unwrap();
        let settings = RecoveryScanSettingsDto {
            birthday_height: 100,
            gap_limit: 80,
        };
        start_recovery_scan_record(&db, "persisted-run", &settings, 199).unwrap();
        update_recovery_scan_progress(&db, "persisted-run", 124, 25).unwrap();
        let active = reconcile_recovery_scan_record(&db, Some("persisted-run"))
            .unwrap()
            .unwrap();
        assert_eq!(active.status.status, "running");
    }
    {
        let db = Connection::open(&path).unwrap();
        init_app_schema(&db).unwrap();
        assert!(reconcile_recovery_scan_record(&db, None).unwrap().is_none());
        assert!(load_recovery_scan_record(&db).unwrap().is_none());
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn revealed_addresses_cannot_cross_the_configured_recovery_gap() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    for index in 0..MIN_RECOVERY_GAP_LIMIT {
        db.execute(
            "INSERT INTO groot_addresses (idx, address, label, created_at, state, observed)
             VALUES (?1, ?2, 'request', 1, 'awaiting', 0)",
            params![index, format!("address-{index}")],
        )
        .unwrap();
    }
    assert_eq!(required_recovery_gap(&db, None).unwrap(), 20);
    let error = enforce_recovery_gap(&db, 20).unwrap_err();
    assert_eq!(error.code, "address_gap_limit_reached");

    db.execute(
        "UPDATE groot_addresses SET observed = 1, state = 'used' WHERE idx = 5",
        [],
    )
    .unwrap();
    assert_eq!(required_recovery_gap(&db, Some(20)).unwrap(), 15);
    enforce_recovery_gap(&db, 20).unwrap();
}

#[test]
fn transaction_change_cannot_cross_the_configured_recovery_gap() {
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version, TxOut};

    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "change gap").unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(network())
    .create_wallet_no_persist()
    .unwrap();
    let change = (0..=MIN_RECOVERY_GAP_LIMIT)
        .map(|_| wallet.reveal_next_address(KeychainKind::Internal).address)
        .last()
        .unwrap();
    let psbt = Psbt::from_unsigned_tx(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![],
        output: vec![TxOut {
            value: Amount::from_sat(1_000),
            script_pubkey: change.script_pubkey(),
        }],
    })
    .unwrap();

    let error = enforce_change_recovery_gap(&db, &wallet, &psbt).unwrap_err();
    assert_eq!(error.code, "address_gap_limit_reached");
}

#[test]
fn proposal_review_rejects_any_non_recipient_output_not_owned_by_the_wallet() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxIn, TxOut,
        Witness,
    };

    fn test_wallet(words: &str, passphrase: &str) -> Wallet {
        let mnemonic = Mnemonic::parse(words).unwrap();
        let master = root_key(&mnemonic, passphrase).unwrap();
        Wallet::create(
            Bip84(master, KeychainKind::External),
            Bip84(master, KeychainKind::Internal),
        )
        .network(network())
        .create_wallet_no_persist()
        .unwrap()
    }

    let mut wallet = test_wallet(WORDS, "review wallet");
    let funding = wallet.reveal_next_address(KeychainKind::External).address;
    let change = wallet.reveal_next_address(KeychainKind::Internal).address;
    let mut recipient_wallet = test_wallet(WORDS, "recipient wallet");
    let recipient = recipient_wallet
        .reveal_next_address(KeychainKind::External)
        .address;
    let mut attacker_wallet = test_wallet(WORDS, "attacker wallet");
    let attacker = attacker_wallet
        .reveal_next_address(KeychainKind::External)
        .address;
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([3; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(10_000),
                script_pubkey: recipient.script_pubkey(),
            },
            TxOut {
                value: Amount::from_sat(5_000),
                script_pubkey: change.script_pubkey(),
            },
        ],
    };
    let mut psbt = Psbt::from_unsigned_tx(transaction).unwrap();
    psbt.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(16_000),
        script_pubkey: funding.script_pubkey(),
    });
    let (change_total, addresses) =
        proposal_change_details(&wallet, &psbt, &recipient.to_string(), 10_000).unwrap();
    assert_eq!(change_total, 5_000);
    assert_eq!(addresses, vec![change.to_string()]);
    assert_eq!(
        proposal_recipient_wallet_details(&wallet, &psbt, &recipient.to_string(), 10_000).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        proposal_wallet_controlled_output_amount(&wallet, &psbt, false).unwrap(),
        None
    );
    let mut self_transfer = psbt.clone();
    self_transfer.unsigned_tx.output[0].script_pubkey = funding.script_pubkey();
    assert_eq!(
        proposal_recipient_wallet_details(&wallet, &self_transfer, &funding.to_string(), 10_000)
            .unwrap(),
        (true, vec![])
    );
    assert_eq!(
        proposal_wallet_controlled_output_amount(&wallet, &self_transfer, true).unwrap(),
        Some(15_000)
    );
    let (inputs, actual_rate, locktime, rbf) =
        proposal_transaction_details(&wallet, &psbt, 1_000).unwrap();
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].amount, 16_000);
    assert!(inputs[0].derivation_paths.is_empty());
    assert_eq!(
        inputs[0].sequence,
        Sequence::ENABLE_RBF_NO_LOCKTIME.to_consensus_u32()
    );
    assert!(actual_rate > 0.0);
    assert_eq!(locktime, 0);
    assert!(rbf);
    assert_eq!(
        unique_derivation_paths(
            ["m/48'/1'/0'/2'/1/4", "m/48'/1'/0'/2'/1/4"]
                .into_iter()
                .map(str::to_owned)
        ),
        vec!["m/48'/1'/0'/2'/1/4"]
    );

    let mut duplicate_input = psbt.clone();
    duplicate_input
        .unsigned_tx
        .input
        .push(duplicate_input.unsigned_tx.input[0].clone());
    duplicate_input
        .inputs
        .push(duplicate_input.inputs[0].clone());
    assert_eq!(
        proposal_transaction_details(&wallet, &duplicate_input, 1_000)
            .unwrap_err()
            .code,
        "proposal_mismatch"
    );
    let mut overspend = psbt.clone();
    overspend.unsigned_tx.output[0].value = Amount::from_sat(20_000);
    assert_eq!(
        proposal_fee_amount(&overspend).unwrap_err().code,
        "proposal_mismatch"
    );
    let funding_outpoint = psbt.unsigned_tx.input[0].previous_output;
    validate_psbt_excludes_frozen(&psbt, &[]).unwrap();
    assert_eq!(
        validate_psbt_excludes_frozen(&psbt, &[funding_outpoint])
            .unwrap_err()
            .code,
        "coin_unavailable"
    );

    let mut redirected = psbt.clone();
    redirected.unsigned_tx.output[1].script_pubkey = attacker.script_pubkey();
    assert_eq!(
        proposal_change_details(&wallet, &redirected, &recipient.to_string(), 10_000)
            .unwrap_err()
            .code,
        "proposal_mismatch"
    );

    let mut duplicate_recipient = psbt;
    duplicate_recipient.unsigned_tx.output[1] = duplicate_recipient.unsigned_tx.output[0].clone();
    assert_eq!(
        proposal_change_details(
            &wallet,
            &duplicate_recipient,
            &recipient.to_string(),
            10_000,
        )
        .unwrap_err()
        .code,
        "proposal_mismatch"
    );
}

#[test]
fn cpfp_ownership_requires_one_descriptor_derived_wallet_output() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, transaction::Version, ScriptBuf, Sequence, TxIn, TxOut, Witness,
    };

    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "cpfp ownership").unwrap();
    let wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(network())
    .create_wallet_no_persist()
    .unwrap();
    let destination = wallet.peek_address(KeychainKind::Internal, 0).address;
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::null(),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(900),
            script_pubkey: destination.script_pubkey(),
        }],
    };
    let mut psbt = Psbt::from_unsigned_tx(transaction).unwrap();
    validate_cpfp_output_ownership(&wallet, &psbt, &destination.to_string()).unwrap();

    psbt.unsigned_tx
        .output
        .push(psbt.unsigned_tx.output[0].clone());
    psbt.outputs.push(psbt.outputs[0].clone());
    assert!(validate_cpfp_output_ownership(&wallet, &psbt, &destination.to_string()).is_err());
}

#[test]
fn fee_rates_preserve_decimal_and_sub_one_precision_and_errors_fail_closed() {
    for invalid in ["NaN", "inf", "-1", "0", "10000.1"] {
        assert_eq!(
            validate_fee_rate(invalid).unwrap_err().code,
            "invalid_amount"
        );
    }
    let (applied, rate) = validate_fee_rate("1.01").unwrap();
    assert_eq!(applied, 1.012);
    assert_eq!(rate.to_sat_per_kwu(), 253);
    let (applied, rate) = validate_fee_rate("2.5").unwrap();
    assert_eq!(applied, 2.5);
    assert_eq!(rate.to_sat_per_kwu(), 625);
    let (applied, rate) = validate_fee_rate("2.501").unwrap();
    assert_eq!(applied, 2.504);
    assert_eq!(rate.to_sat_per_kwu(), 626);
    let (applied, rate) = validate_fee_rate("2.45").unwrap();
    assert_eq!(applied, 2.452);
    assert_eq!(rate.to_sat_per_kwu(), 613);
    let (applied, rate) = validate_fee_rate("0.5").unwrap();
    assert_eq!(applied, 0.5);
    assert_eq!(rate.to_sat_per_kwu(), 125);
    assert_eq!(
        acceleration_error("transaction confirmed").code,
        "transaction_confirmed"
    );
    assert_eq!(
        acceleration_error("transaction is irreplaceable").code,
        "transaction_not_replaceable"
    );
    assert_eq!(
        acceleration_error("Fee rate too low: required 2 sat/vb").code,
        "fee_rate_too_low"
    );
    assert_eq!(
        acceleration_error("insufficient fee").code,
        "insufficient_funds"
    );
    let funding_shortfall = rbf_candidate_error("insufficient funds");
    assert_eq!(funding_shortfall.code, "insufficient_funds");
    assert!(funding_shortfall
        .message
        .contains("keeps the recipient amount unchanged"));
    assert_eq!(
        acceleration_error("unknown parent").code,
        "acceleration_unavailable"
    );
}

#[test]
fn rbf_replacement_must_preserve_the_original_recipient_and_amount() {
    validate_rbf_recipient_unchanged(Some("recipient"), 42, "recipient", 42).unwrap();
    assert_eq!(
        validate_rbf_recipient_unchanged(Some("recipient"), 42, "recipient", 43)
            .unwrap_err()
            .code,
        "proposal_mismatch"
    );
    assert_eq!(
        validate_rbf_recipient_unchanged(None, 42, "recipient", 42)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
}

#[test]
fn rbf_requires_the_exact_locally_broadcast_payment_not_a_forged_mempool_conflict() {
    let (mut wallet, _, _, funding_txid) = anchor_reconciliation_wallet(54, 25, 36);
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let mut recipient_wallet = anchor_reconciliation_wallet(55, 26, 37).0;
    let recipient = recipient_wallet
        .reveal_next_address(KeychainKind::External)
        .address;
    let mut attacker_wallet = anchor_reconciliation_wallet(56, 27, 38).0;
    let attacker = attacker_wallet
        .reveal_next_address(KeychainKind::External)
        .address;

    let mut builder = wallet.build_tx();
    builder
        .add_utxo(OutPoint::new(funding_txid, 0))
        .unwrap()
        .manually_selected_only()
        .add_recipient(recipient.script_pubkey(), Amount::from_sat(5_000))
        .fee_rate(FeeRate::from_sat_per_vb(1).unwrap());
    let mut reviewed = builder.finish().unwrap();
    let reviewed_txid = reviewed.unsigned_tx.compute_txid();
    assert!(wallet.sign(&mut reviewed, SignOptions::default()).unwrap());
    let signed = reviewed.clone().extract_tx().unwrap();
    db.execute(
        "INSERT INTO groot_proposals
         (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, txid)
         VALUES ('reviewed-original', ?1, 'Payment', 5000, ?2, 1, ?3, 'broadcast', 1, ?4)",
        params![
            recipient.to_string(),
            reviewed.fee_amount().unwrap().to_sat(),
            encode_psbt(&reviewed),
            reviewed_txid.to_string(),
        ],
    )
    .unwrap();
    wallet.apply_unconfirmed_txs([(signed.clone(), 1)]);
    assert_eq!(signed.compute_txid(), reviewed_txid);
    ensure_rbf_original_reviewed(&db, &wallet, reviewed_txid).unwrap();

    let recipient_index = reviewed
        .unsigned_tx
        .output
        .iter()
        .position(|output| output.script_pubkey == recipient.script_pubkey())
        .unwrap();
    let change_index = reviewed
        .unsigned_tx
        .output
        .iter()
        .enumerate()
        .find(|(index, output)| {
            *index != recipient_index && wallet.is_mine(output.script_pubkey.clone())
        })
        .map(|(index, _)| index)
        .unwrap();
    let mut valid_psbt = reviewed.clone();
    valid_psbt.unsigned_tx.output[change_index].value -= Amount::from_sat(100);
    let valid_replacement = valid_psbt.unsigned_tx.compute_txid();
    assert_eq!(
        valid_psbt.unsigned_tx.output[recipient_index].script_pubkey,
        recipient.script_pubkey()
    );
    assert!(wallet.is_mine(
        valid_psbt.unsigned_tx.output[change_index]
            .script_pubkey
            .clone()
    ));

    let mut forged = signed;
    forged.output[recipient_index].script_pubkey = attacker.script_pubkey();
    forged.input[0].witness = Witness::new();
    let forged_txid = forged.compute_txid();
    wallet.apply_unconfirmed_txs([(forged, 2)]);
    assert!(wallet.get_tx(forged_txid).is_some());
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, forged_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    // A proposal saved by an older build must not leave Groot for hardware or
    // offline signing, even though the graph accepts the forged transaction.
    let mut old_psbt = reviewed.clone();
    old_psbt.unsigned_tx.output[recipient_index].script_pubkey = attacker.script_pubkey();
    old_psbt.unsigned_tx.output[change_index].value -= Amount::from_sat(100);
    let old_txid = old_psbt.unsigned_tx.compute_txid();
    wallet.apply_unconfirmed_txs([(old_psbt.unsigned_tx.clone(), 3)]);
    db.execute(
        "INSERT INTO groot_proposals
         (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at)
         VALUES ('old-rbf', ?1, 'Old replacement', 5000, ?2, 2, ?3, 'collecting', 2)",
        params![
            attacker.to_string(),
            old_psbt.fee_amount().unwrap().to_sat(),
            encode_psbt(&old_psbt)
        ],
    )
    .unwrap();
    let saved = (
        "old-rbf".to_owned(),
        attacker.to_string(),
        "Old replacement".to_owned(),
        5_000,
        old_psbt.fee_amount().unwrap().to_sat(),
        1.0,
        encode_psbt(&old_psbt),
        "collecting".to_owned(),
        2,
        "acceleration".to_owned(),
        None,
    );
    db.execute(
        "INSERT INTO groot_accelerations
         (proposal_id, method, original_txid, original_kind, original_direction,
          original_amount, original_date, original_label, created_at)
         VALUES ('old-rbf', 'rbf', ?1, 'payment', 'sent', 5000, '2', 'Old replacement', 2)",
        params![forged_txid.to_string()],
    )
    .unwrap();
    assert_eq!(
        external_proposal_dto(saved.clone(), "00000000", &wallet, &db)
            .err()
            .unwrap()
            .code,
        "acceleration_unavailable"
    );
    assert_eq!(
        proposal_dto(saved, &operation_policy_test_metadata(), &wallet, &db)
            .err()
            .unwrap()
            .code,
        "acceleration_unavailable"
    );
    assert!(reconcile_broadcast_proposals(&wallet, &db)
        .unwrap()
        .is_empty());
    assert_eq!(
        db.query_row(
            "SELECT status FROM groot_proposals WHERE proposal_id = 'old-rbf'",
            [],
            |row| row.get::<_, String>(0)
        )
        .unwrap(),
        "collecting"
    );
    // Older versions may already have reconciled the unsafe draft. Its
    // broadcast status must not bypass verification of the original payment.
    db.execute(
        "UPDATE groot_proposals SET status = 'broadcast', txid = ?1 WHERE proposal_id = 'old-rbf'",
        params![old_txid.to_string()],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, old_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    db.execute(
        "UPDATE groot_accelerations SET original_txid = ?1 WHERE proposal_id = 'old-rbf'",
        params![old_txid.to_string()],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, old_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    db.execute(
        "UPDATE groot_accelerations SET original_txid = ?1 WHERE proposal_id = 'old-rbf'",
        params![reviewed_txid.to_string()],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, old_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    db.execute("UPDATE groot_proposals SET status = 'broadcast', recipient = ?1, psbt = ?2, txid = ?3 WHERE proposal_id = 'old-rbf'", params![recipient.to_string(), encode_psbt(&valid_psbt), valid_replacement.to_string()]).unwrap();
    ensure_rbf_original_reviewed(&db, &wallet, valid_replacement).unwrap();
    db.execute(
        "DELETE FROM groot_proposals WHERE proposal_id = 'old-rbf'",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE groot_proposals SET txid = ?1 WHERE proposal_id = 'reviewed-original'",
        params![forged_txid.to_string()],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, forged_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    db.execute(
        "UPDATE groot_proposals SET txid = ?1, amount = 4999
         WHERE proposal_id = 'reviewed-original'",
        params![reviewed_txid.to_string()],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, reviewed_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    db.execute(
        "UPDATE groot_proposals SET amount = 5000 WHERE proposal_id = 'reviewed-original'",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_proposals
         (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, txid)
         SELECT 'ambiguous-original', recipient, label, amount, fee, fee_rate, psbt,
                status, created_at, txid
         FROM groot_proposals WHERE proposal_id = 'reviewed-original'",
        [],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, reviewed_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
    db.execute(
        "DELETE FROM groot_proposals WHERE proposal_id = 'ambiguous-original'",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE groot_proposals SET psbt = 'invalid' WHERE proposal_id = 'reviewed-original'",
        [],
    )
    .unwrap();
    assert_eq!(
        ensure_rbf_original_reviewed(&db, &wallet, reviewed_txid)
            .unwrap_err()
            .code,
        "acceleration_unavailable"
    );
}

#[test]
fn fee_comparison_is_exact_signed_integer_arithmetic() {
    assert_eq!(fee_difference(700, Some(900)).unwrap(), Some(-200));
    assert_eq!(fee_difference(1_100, Some(900)).unwrap(), Some(200));
    assert_eq!(fee_difference(900, Some(900)).unwrap(), Some(0));
    assert_eq!(fee_difference(900, None).unwrap(), None);
}

#[test]
fn cpfp_uses_core_mempool_fee_when_an_incoming_parent_has_unknown_inputs() {
    let fetched = resolve_cpfp_parent_fee(None, || Ok(Amount::from_sat(1_234))).unwrap();
    assert_eq!(fetched, Amount::from_sat(1_234));

    let known = resolve_cpfp_parent_fee(Some(Amount::from_sat(432)), || {
        Err(api_error(
            "internal_error",
            "the mempool must not be queried when BDK knows the fee",
        ))
    })
    .unwrap();
    assert_eq!(known, Amount::from_sat(432));

    let unavailable = resolve_cpfp_parent_fee(None, || {
        Err(api_error(
            "acceleration_unavailable",
            "Bitcoin Core no longer has the parent.",
        ))
    })
    .unwrap_err();
    assert_eq!(unavailable.code, "acceleration_unavailable");
}

#[test]
fn cpfp_missing_parent_distinguishes_confirmed_from_unknown() {
    let confirmed = cpfp_parent_missing_from_mempool(true);
    assert_eq!(confirmed.code, "transaction_confirmed");
    assert!(!confirmed.message.contains("Bitcoin Core"));

    let unknown = cpfp_parent_missing_from_mempool(false);
    assert_eq!(unknown.code, "acceleration_unavailable");
    assert!(unknown
        .message
        .contains("may have confirmed or left the mempool"));
    assert!(!unknown.message.contains("Bitcoin Core"));
}

#[test]
fn final_broadcast_refuses_cpfp_and_rbf_when_original_left_mempool() {
    let original_txid = Txid::from_byte_array([37; 32]);
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE groot_accelerations (
            proposal_id TEXT PRIMARY KEY, method TEXT NOT NULL, original_txid TEXT NOT NULL
        );",
    )
    .unwrap();
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![],
        output: vec![],
    };
    for method in [AccelerationMethod::Cpfp, AccelerationMethod::Rbf] {
        db.execute(
            "INSERT INTO groot_accelerations (proposal_id, method, original_txid)
             VALUES (?1, ?2, ?3)",
            params![method.as_str(), method.as_str(), original_txid.to_string()],
        )
        .unwrap();
        let rpc = Client::from_jsonrpc(jsonrpc::client::Client::with_transport(
            MissingAccelerationOriginalFixture { original_txid },
        ));
        let error =
            broadcast_proposal_transaction_with_rpc(&rpc, &db, method.as_str(), &transaction)
                .unwrap_err();
        assert_eq!(error.code, "acceleration_unavailable");
        assert!(!error.message.contains("Bitcoin Core"));
    }
    assert_eq!(
        acceleration_original_missing_from_mempool(AccelerationMethod::Cpfp, true).code,
        "transaction_confirmed"
    );
    assert_eq!(
        acceleration_original_missing_from_mempool(AccelerationMethod::Rbf, true).code,
        "transaction_confirmed"
    );
}

#[test]
fn hardware_identity_requires_wallet_unlock_before_saved_signer_read() {
    let source = include_str!("hardware_commands.rs");
    let command = source
        .split("pub async fn hardware_identify_saved_device(")
        .nth(1)
        .unwrap()
        .split("#[tauri::command]")
        .next()
        .unwrap();
    let unlock = command
        .find("begin_unlocked_user_operation(&app, &state)")
        .unwrap();
    let metadata = command.find("read_multisig_metadata(&app)").unwrap();
    assert!(unlock < metadata);
    assert!(command.contains("selected.id != initiating_wallet_id"));
}

#[test]
fn cpfp_builds_from_an_incoming_parent_without_foreign_prevouts() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxIn, TxOut,
        Witness,
    };

    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "test passphrase").unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet(&mut db)
    .unwrap();
    let receive = wallet.reveal_next_address(KeychainKind::External);
    let parent = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([7; 32]), 1),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: receive.address.script_pubkey(),
            },
            TxOut {
                value: Amount::from_sat(50_000),
                script_pubkey: receive.address.script_pubkey(),
            },
        ],
    };
    let parent_txid = parent.compute_txid();
    wallet.apply_unconfirmed_txs([(parent.clone(), 1)]);

    assert!(wallet.calculate_fee(&parent).is_err());
    let child = build_cpfp(
        &mut wallet,
        parent_txid,
        Amount::from_sat(1_000),
        FeeRate::from_sat_per_vb(5).unwrap(),
        &[],
    )
    .unwrap();
    assert_eq!(child.unsigned_tx.input.len(), 1);
    assert_eq!(child.unsigned_tx.input[0].previous_output.txid, parent_txid);
    assert_eq!(child.unsigned_tx.input[0].previous_output.vout, 0);
    assert!(child.fee_amount().unwrap() > Amount::ZERO);
    let largest = OutPoint::new(parent_txid, 0);
    let fallback = build_cpfp(
        &mut wallet,
        parent_txid,
        Amount::from_sat(1_000),
        FeeRate::from_sat_per_vb(5).unwrap(),
        &[largest],
    )
    .unwrap();
    assert_eq!(fallback.unsigned_tx.input[0].previous_output.vout, 1);
    assert_eq!(
        build_cpfp(
            &mut wallet,
            parent_txid,
            Amount::from_sat(1_000),
            FeeRate::from_sat_per_vb(5).unwrap(),
            &[largest, OutPoint::new(parent_txid, 1)],
        )
        .unwrap_err()
        .code,
        "acceleration_unavailable"
    );
}

#[test]
fn credential_and_mnemonic_inputs_are_bounded() {
    assert_eq!(
        validate_credential("").unwrap_err().code,
        "invalid_credential"
    );
    assert!(validate_credential(&"x".repeat(MAX_CREDENTIAL_BYTES)).is_ok());
    assert_eq!(
        validate_credential(&"x".repeat(MAX_CREDENTIAL_BYTES + 1))
            .unwrap_err()
            .code,
        "invalid_credential"
    );
    assert!(WORDS.len() < MAX_MNEMONIC_INPUT_BYTES);
    assert!(validate_wallet_passphrase("x").is_ok());
    let missing_passphrase = validate_wallet_passphrase("").unwrap_err();
    assert_eq!(missing_passphrase.code, "invalid_credential");
    assert_eq!(
        missing_passphrase.message,
        "A wallet passphrase is required."
    );
    assert!(validate_wallet_passphrase(&"x".repeat(MAX_CREDENTIAL_BYTES)).is_ok());
    let long_passphrase =
        validate_wallet_passphrase(&"x".repeat(MAX_CREDENTIAL_BYTES + 1)).unwrap_err();
    assert_eq!(long_passphrase.code, "invalid_credential");
    assert_eq!(
        long_passphrase.message,
        "The wallet passphrase is too long."
    );
    let short_new_passphrase =
        validate_new_wallet_passphrase(&"x".repeat(MIN_NEW_WALLET_PASSPHRASE_CHARACTERS - 1))
            .unwrap_err();
    assert_eq!(short_new_passphrase.code, "invalid_credential");
    assert_eq!(
        short_new_passphrase.message,
        "New wallet passphrases must contain at least 16 characters."
    );
    assert!(validate_new_wallet_passphrase("abcdefghijklmnop").is_ok());
    assert!(validate_new_wallet_passphrase(&"🌳".repeat(16)).is_ok());
}

#[test]
fn command_boundary_error_translation_is_complete_and_stable() {
    let registry_cases = [
        (RegistryError::Missing, "wallet_not_found"),
        (RegistryError::UnknownSelection, "wallet_not_found"),
        (RegistryError::InvalidName, "invalid_wallet_name"),
        (RegistryError::Corrupt, "wallet_corrupt"),
        (RegistryError::UnsupportedVersion, "wallet_corrupt"),
        (RegistryError::InvalidNetwork, "internal_error"),
        (RegistryError::InvalidChecksum, "internal_error"),
        (RegistryError::DuplicateId, "internal_error"),
        (RegistryError::Io, "internal_error"),
    ];
    for (error, code) in registry_cases {
        assert_eq!(registry_api_error(error).code, code);
    }

    for error in [
        PolicyError::InvalidName,
        PolicyError::InvalidCosignerCount,
        PolicyError::UnsafeThreshold,
        PolicyError::DuplicateFingerprint,
        PolicyError::DuplicateXpub,
        PolicyError::InvalidDescriptor,
    ] {
        assert_eq!(policy_api_error(error).code, error.code());
    }

    for error in [
        HardwareError::InvalidArgument,
        HardwareError::Unavailable,
        HardwareError::TimedOut,
        HardwareError::OutputTooLarge,
        HardwareError::WrongNetwork,
        HardwareError::CommandFailed(Some(-12)),
        HardwareError::Io,
    ] {
        assert_eq!(hardware_api_error(error).code, error.code());
    }

    assert_eq!(
        secure_store_error(SecureStoreError::InvalidCredential).code,
        "invalid_credential"
    );
    assert_eq!(
        secure_store_error(SecureStoreError::Corrupt).code,
        "wallet_corrupt"
    );
    let unavailable = secure_store_error(SecureStoreError::Unavailable);
    assert_eq!(unavailable.code, "secure_storage_unavailable");
    assert!(unavailable.message.contains("application data"));

    let proposal_cases = [
        (
            crate::proposal::ProposalError::MalformedPsbt,
            "malformed_psbt",
            "The PSBT is malformed.",
        ),
        (
            crate::proposal::ProposalError::PsbtTooLarge,
            "psbt_too_large",
            "The PSBT exceeds Groot's size limit.",
        ),
        (
            crate::proposal::ProposalError::ProposalMismatch,
            "proposal_mismatch",
            "The PSBT does not match the transaction you reviewed. No signatures were changed.",
        ),
        (
            crate::proposal::ProposalError::UnknownSigner,
            "unknown_signer",
            "The PSBT contains a signature from an unknown signer. No signatures were changed.",
        ),
        (
            crate::proposal::ProposalError::UnsupportedSighash,
            "unsupported_sighash",
            "The PSBT uses an unsupported signature type. Groot accepts only SIGHASH_ALL. No signatures were changed.",
        ),
        (
            crate::proposal::ProposalError::InvalidSignature,
            "invalid_signature",
            "The PSBT contains an invalid signature. No signatures were changed.",
        ),
        (
            crate::proposal::ProposalError::PrematureFinalization,
            "premature_finalization",
            "The PSBT was finalized outside Groot. Import a partially signed PSBT instead.",
        ),
        (
            crate::proposal::ProposalError::NoInputs,
            "no_inputs",
            "The PSBT has no transaction inputs.",
        ),
        (
            crate::proposal::ProposalError::NoNewSignatures,
            "no_new_signatures",
            "This signer has already signed this proposal. No signatures were changed.",
        ),
        (
            crate::proposal::ProposalError::SignatureNotFound,
            "signature_not_found",
            "This signer has no complete signature in the current proposal. No signatures were changed.",
        ),
        (
            crate::proposal::ProposalError::MergeFailed,
            "psbt_merge_failed",
            "Groot could not safely merge the signed PSBT. No signatures were changed.",
        ),
    ];
    for (error, code, message) in proposal_cases {
        let translated = proposal_api_error(error);
        assert_eq!(translated.code, code);
        assert_eq!(translated.message, message);
        assert_ne!(translated.message, translated.code);
    }
}

#[test]
fn default_public_node_state_does_not_require_unsaved_rpc_credentials() {
    assert!(!saved_userpass_config_has_required_secret(false, false).unwrap());
    assert!(saved_userpass_config_has_required_secret(false, true).unwrap());
    assert!(saved_userpass_config_has_required_secret(true, true).unwrap());
    let missing = saved_userpass_config_has_required_secret(true, false).unwrap_err();
    assert_eq!(missing.code, "wallet_corrupt");
    assert!(missing
        .message
        .contains("Bitcoin Core credentials are missing"));
}

#[test]
fn transaction_builder_errors_preserve_actionable_api_codes() {
    assert_eq!(
        create_tx_api_error(CreateTxError::OutputBelowDustLimit(0)).code,
        "invalid_amount"
    );
    assert_eq!(
        create_tx_api_error(CreateTxError::NoUtxosSelected).code,
        "insufficient_funds"
    );
}

#[test]
fn descriptor_and_recovery_metadata_helpers_fail_closed() {
    assert_eq!(
        descriptor_checksum("wpkh(key)#12345678").unwrap(),
        "12345678"
    );
    assert_eq!(
        descriptor_checksum("wpkh(key)#short").unwrap_err().code,
        "internal_error"
    );
    assert_eq!(
        descriptor_checksum("wpkh(key)").unwrap_err().code,
        "internal_error"
    );

    let immediate = SpendingPath::new(2, ["a", "b"]);
    let delayed = TimedSpendingPath::new(144, 1, ["c"]);
    assert_eq!(
        recovery_policy_type(&RecoveryTemplate::Recovery {
            immediate,
            recovery: delayed.clone(),
        }),
        "recovery"
    );
    assert_eq!(
        recovery_policy_type(&RecoveryTemplate::Decaying {
            stages: vec![delayed.clone()],
        }),
        "decaying"
    );
    assert_eq!(
        recovery_policy_type(&RecoveryTemplate::Expanding {
            stages: vec![delayed],
        }),
        "expanding"
    );
}

#[test]
fn descriptor_checksum_collision_is_not_an_exact_wallet_identity_match() {
    let profile = WalletProfile {
        id: Uuid::new_v4(),
        name: "Existing wallet".to_owned(),
        network: network_name().to_owned(),
        kind: WalletKind::WatchOnly,
        descriptor_checksum: "same0001".to_owned(),
        created_at: 1,
        backup_verified: true,
    };
    let existing = "wpkh(existing-public-key)#same0001";
    let collision = "wpkh(different-public-key)#same0001";

    assert!(!exact_descriptor_identity_matches(collision, existing));
    assert!(exact_descriptor_identity_matches(existing, existing));

    let error = wallet_already_exists(&profile);
    assert_eq!(error.code, "wallet_already_exists");
    assert_eq!(error.existing_wallet_id, Some(profile.id));
}

#[test]
fn exact_identity_finder_scans_all_profiles_and_fails_closed_on_stale_checksums() {
    let first = WalletProfile {
        id: Uuid::new_v4(),
        name: "First".to_owned(),
        network: network_name().to_owned(),
        kind: WalletKind::WatchOnly,
        descriptor_checksum: "first001".to_owned(),
        created_at: 1,
        backup_verified: true,
    };
    let second = WalletProfile {
        id: Uuid::new_v4(),
        name: "Second".to_owned(),
        descriptor_checksum: "second02".to_owned(),
        ..first.clone()
    };
    let registry = WalletRegistry {
        wallets: vec![first.clone(), second.clone()],
        ..WalletRegistry::default()
    };
    let candidate = "wpkh(second)#second02";
    let mut visited = Vec::new();
    let matched = find_exact_descriptor_profile_with(&registry, candidate, |profile| {
        visited.push(profile.id);
        Ok(if profile.id == first.id {
            "wpkh(first)#first001".to_owned()
        } else {
            candidate.to_owned()
        })
    })
    .unwrap()
    .unwrap();
    assert_eq!(visited, vec![first.id, second.id]);
    assert_eq!(matched.id, second.id);

    let stale = find_exact_descriptor_profile_with(&registry, candidate, |profile| {
        if profile.id == first.id {
            Err(api_error(
                "wallet_corrupt",
                "Stored checksum does not match authoritative descriptor.",
            ))
        } else {
            Ok(candidate.to_owned())
        }
    })
    .unwrap_err();
    assert_eq!(stale.code, "wallet_corrupt");
}

#[test]
fn exact_identity_inspection_never_creates_a_missing_wallet_database() {
    let directory = std::env::temp_dir().join(format!(
        "groot-missing-identity-database-{}",
        Uuid::new_v4()
    ));
    fs::create_dir_all(&directory).unwrap();
    let database = directory.join("wallet.sqlite");

    let permit = database_open_permit_for_test();
    let error = open_existing_wallet_database_read_only(&database, &permit).unwrap_err();

    assert_eq!(error.code, "internal_error");
    assert!(!database.exists());
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn offline_identity_inspection_does_not_require_node_session_state() {
    let permit = database_open_permit_for_offline_identity_inspection()
        .expect("public descriptor identity checks remain available offline");
    assert!(validate_database_open_permit(&permit).is_ok());
}

#[test]
fn loaded_hardware_wallet_descriptors_must_match_receive_and_change_identity() {
    let external = "wpkh(key)#12345678";
    let internal_descriptor = "wpkh(change)#87654321";
    let profile = WalletProfile {
        id: Uuid::new_v4(),
        name: "Hardware wallet".to_owned(),
        network: "regtest".to_owned(),
        kind: WalletKind::WatchOnly,
        descriptor_checksum: "12345678".to_owned(),
        created_at: 1,
        backup_verified: true,
    };
    assert!(validate_loaded_descriptors(
        &profile,
        external,
        internal_descriptor,
        Some((external, internal_descriptor)),
    )
    .is_ok());

    let swapped_receive = validate_loaded_descriptors(
        &profile,
        "wpkh(other)#aaaaaaaa",
        internal_descriptor,
        Some((external, internal_descriptor)),
    )
    .unwrap_err();
    assert_eq!(swapped_receive.code, "wallet_corrupt");

    let swapped_change = validate_loaded_descriptors(
        &profile,
        external,
        "wpkh(attacker-change)#bbbbbbbb",
        Some((external, internal_descriptor)),
    )
    .unwrap_err();
    assert_eq!(swapped_change.code, "wallet_corrupt");
}

#[test]
fn cached_hwi_connection_identity_must_match_the_saved_signer() {
    let device = HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: Some("d34db33f".to_owned()),
        device_type: "trezor".to_owned(),
        model: "trezor_safe_3".to_owned(),
        path: "usb:1".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: Vec::new(),
    };
    let identity = connected_hardware_identity(device.clone(), &["D34DB33F".to_owned()]).unwrap();
    assert_eq!(identity.device_type, "trezor");
    assert_eq!(identity.fingerprint, "d34db33f");

    let error = connected_hardware_identity(device, &["f00dbabe".to_owned()]).unwrap_err();
    assert_eq!(error.code, "unknown_signer");
}

#[test]
fn hwi_response_codes_become_safe_actionable_errors() {
    let cases = [
        (-3, "quit other wallet apps"),
        (-12, "quit other wallet apps"),
        (-14, "cancelled"),
        (-15, "busy"),
        (-8, "does not support"),
        (-9, "does not support"),
        (-1, "could not select"),
        (-2, "could not select"),
        (-4, "could not select"),
        (-7, "could not select"),
    ];
    for (code, expected) in cases {
        let error = missing_hwi_value(Some(code), "fallback");
        assert_eq!(error.code, "hardware_unavailable");
        assert!(error.message.contains(expected));
    }
    assert_eq!(missing_hwi_value(None, "fallback").message, "fallback");

    let coldcard_policy = missing_hardware_psbt(
        "coldcard",
        Some(-7),
        "The device did not return a signed PSBT.",
        true,
    );
    assert_eq!(coldcard_policy.code, "hardware_command_failed");
    assert!(coldcard_policy
        .message
        .contains("rejected this multisig transaction"));

    let coldcard_single = missing_hardware_psbt(
        "coldcard",
        Some(-7),
        "The device did not return a signed PSBT.",
        false,
    );
    assert_eq!(coldcard_single.code, "hardware_command_failed");
    assert!(coldcard_single.message.contains("high-fee CPFP"));
    assert!(!coldcard_single.message.contains("multisig"));

    let bitbox = hardware_device_api_error(HardwareError::CommandFailed(Some(-12)), "bitbox02");
    assert_eq!(bitbox.code, "hardware_command_failed");
    assert!(bitbox.message.contains("connected and unlocked"));
    assert!(bitbox.message.contains("Quit BitBoxApp"));

    let unnamed_account =
        hardware_device_api_error(HardwareError::CommandFailed(Some(-9)), "bitbox02");
    assert!(unnamed_account.message.contains("account name"));
    assert!(unnamed_account.message.contains("address checks"));

    let cancelled = hardware_device_api_error(HardwareError::CommandFailed(Some(-14)), "bitbox02");
    assert!(cancelled.message.contains("cancelled"));

    let ledger_disconnected =
        hardware_device_api_error(HardwareError::CommandFailed(Some(-3)), "ledger");
    assert_eq!(
        ledger_disconnected.message,
        "Ledger disconnected. Reconnect it and try again."
    );
    assert!(!ledger_disconnected.message.contains("Trezor"));

    let ledger_not_ready =
        hardware_device_api_error(HardwareError::CommandFailed(Some(-12)), "ledger");
    assert!(ledger_not_ready.message.contains("wallet's Bitcoin app"));
    assert!(!ledger_not_ready.message.contains("wallet apps"));

    let ledger_policy =
        hardware_device_api_error(HardwareError::CommandFailed(Some(-13)), "ledger");
    assert!(ledger_policy
        .message
        .contains("register this wallet policy"));
    assert!(!ledger_policy.message.contains("Trezor"));

    let trezor_timeout = hardware_device_api_error(HardwareError::TimedOut, "trezor");
    assert_eq!(trezor_timeout.code, "hardware_timeout");
    assert!(trezor_timeout.message.contains("reconnect it"));
    assert!(trezor_timeout
        .message
        .contains("proposal and its signatures are unchanged"));

    let jade_network = hardware_device_api_error(HardwareError::WrongNetwork, "jade");
    assert_eq!(jade_network.code, "hardware_wrong_network");
    assert!(jade_network
        .message
        .contains("Jade is set to another network"));
    assert!(jade_network.message.contains("factory-reset"));

    let ledger = missing_hardware_xpub("ledger", "m/48'/1'/0'/2'", None, None, "fallback");
    assert_eq!(ledger.code, "hardware_unavailable");
    assert!(ledger.message.contains("approve the public-key export"));
    assert!(!ledger.message.contains("fallback"));

    let bitbox_xpub =
        missing_hardware_xpub("bitbox02", "m/48'/1'/0'/2'", Some(-13), None, "fallback");
    assert!(bitbox_xpub.message.contains("password again"));
    assert!(!bitbox_xpub.message.contains("m/48'"));

    let bitbox_pairing = missing_hardware_xpub(
        "bitbox02",
        "m/84'/1'/0'",
        Some(-3),
        Some(
            "Could not open client or get fingerprint information: Device not paired yet. Please pair using the BitBoxApp, then close the BitBoxApp and try again.",
        ),
        "fallback",
    );
    assert_eq!(bitbox_pairing.code, "hardware_pairing_required");
    assert!(bitbox_pairing
        .message
        .contains("Pair this BitBox in BitBoxApp"));
    assert!(!bitbox_pairing.message.contains("fingerprint"));

    let cancelled_xpub =
        missing_hardware_xpub("ledger", "m/84'/1'/0'", Some(-14), None, "fallback");
    assert!(cancelled_xpub.message.contains("cancelled"));

    let ledger_singlesig =
        missing_hardware_xpub("ledger", "m/84'/1'/0'", None, None, "sensitive fallback");
    assert!(ledger_singlesig.message.contains("BIP84 account key"));
    assert!(!ledger_singlesig.message.contains("approve"));
    assert!(!ledger_singlesig.message.contains("sensitive"));

    let ledger_device_failure = missing_hardware_xpub(
        "ledger",
        "m/84'/1'/0'",
        Some(-13),
        Some("Technical problem at /private/device/path"),
        "fallback",
    );
    assert!(ledger_device_failure.message.contains("Bitcoin Test"));
    assert!(!ledger_device_failure
        .message
        .contains("/private/device/path"));

    let ledger_command_failure = hardware_xpub_api_error(
        HardwareError::CommandFailed(Some(-13)),
        "ledger",
        "m/84'/1'/0'",
    );
    assert_eq!(ledger_command_failure.code, "hardware_command_failed");
    assert!(ledger_command_failure.message.contains("Bitcoin Test"));
    assert!(ledger_command_failure.message.contains("not Bitcoin"));

    let unsupported_safe_3 = missing_hardware_xpub(
        "trezor",
        "m/84'/1'/0'",
        Some(-13),
        Some("Could not open client: Unsupported Trezor model at /private/device/path"),
        "fallback",
    );
    assert!(unsupported_safe_3.message.contains("HWI 3.2.0"));
    assert!(!unsupported_safe_3.message.contains("/private/device/path"));

    let mainnet_ledger_failure = hardware_xpub_api_error(
        HardwareError::CommandFailed(Some(-13)),
        "ledger",
        "m/84'/0'/0'",
    );
    assert!(!mainnet_ledger_failure.message.contains("Bitcoin Test"));

    let locked_ledger = missing_hardware_fingerprint("ledger");
    assert_eq!(locked_ledger.code, "hardware_unavailable");
    assert!(locked_ledger.message.contains("Unlock Ledger"));
    assert!(locked_ledger.message.contains("Bitcoin Test—not Bitcoin"));
    assert!(!locked_ledger.message.contains("fingerprint"));

    for (device_type, expected) in [
        ("bitbox02", "Unlock BitBox"),
        ("jade", "enter your PIN on Jade"),
        ("coldcard", "enable USB communication"),
        ("trezor", "PIN-matrix"),
        ("unknown", "Unlock the hardware signer"),
    ] {
        let error = missing_hardware_fingerprint(device_type);
        assert_eq!(error.code, "hardware_unavailable");
        assert!(error.message.contains(expected));
        assert!(!error.message.contains("fingerprint"));
    }

    let wrong_signer = unknown_hardware_signer();
    assert_eq!(wrong_signer.code, "unknown_signer");
    assert_eq!(
        wrong_signer.message,
        "The connected device does not match any saved signer for this wallet."
    );
    assert!(!wrong_signer.message.contains("cosigner"));
    assert!(!wrong_signer.message.contains("policy"));
}

#[test]
fn not_ready_hardware_remains_visible_with_safe_device_specific_actions() {
    let passive_trezor = hardware_device_dto(HwiDevice {
        passive: true,
        observed_unlocked: false,
        capability: "opaque-passive-trezor".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        model: "trezor_candidate".to_owned(),
        path: "webusb:007:4".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(passive_trezor.label, "Trezor");
    assert_eq!(passive_trezor.status, "detected");
    assert_eq!(passive_trezor.action, "unlock");
    assert!(passive_trezor.fingerprint.is_none());

    let passive_safe_3 = hardware_device_dto(HwiDevice {
        passive: true,
        observed_unlocked: false,
        capability: "opaque-passive-safe-3".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        model: "trezor_t3b1".to_owned(),
        path: "webusb:007:5".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(passive_safe_3.label, "Trezor Safe 3");
    assert_eq!(passive_safe_3.status, "detected");
    assert_eq!(passive_safe_3.action, "unlock");
    assert!(passive_safe_3.fingerprint.is_none());

    let passive_model_one = hardware_device_dto(HwiDevice {
        passive: true,
        observed_unlocked: false,
        model: "trezor_1".to_owned(),
        capability: "opaque-passive-model-one".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        path: "hid:model-one".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(passive_model_one.status, "needs_pin");
    assert_eq!(passive_model_one.action, "prompt_pin");

    // A successful PIN exchange is only a short-lived routing hint. The next
    // action must still prove the full account identity, but must not issue a
    // redundant HWI promptpin request against an already-unlocked Model One.
    let recently_unlocked_model_one = hardware_device_dto(HwiDevice {
        passive: true,
        observed_unlocked: true,
        model: "trezor_1".to_owned(),
        capability: "opaque-passive-model-one".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        path: "hid:model-one".to_owned(),
        ..HwiDevice::default()
    });
    assert_eq!(recently_unlocked_model_one.status, "ready");
    assert_eq!(recently_unlocked_model_one.action, "import");

    let passive_coldcard = hardware_device_dto(HwiDevice {
        passive: true,
        observed_unlocked: false,
        capability: "opaque-passive-coldcard".to_owned(),
        fingerprint: None,
        device_type: "coldcard".to_owned(),
        model: "coldcard".to_owned(),
        path: "coldcard-path".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(passive_coldcard.status, "detected");
    assert_eq!(passive_coldcard.action, "import");
    assert!(!passive_coldcard.message.contains("coldcard-path"));

    let safe_3 = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-safe-3".to_owned(),
        fingerprint: Some("a1b2c3d4".to_owned()),
        device_type: "trezor".to_owned(),
        model: "trezor_safe 3".to_owned(),
        path: "webusb:sensitive-safe-3-path".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(safe_3.label, "Trezor Safe 3");
    assert_eq!(safe_3.status, "ready");
    assert!(!safe_3.message.contains("sensitive-safe-3-path"));

    let unsupported_safe_3 = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        model: String::new(),
        path: "webusb:sensitive-path".to_owned(),
        code: Some(-13),
        error: Some(
            "Could not open client or get fingerprint information: Unsupported Trezor model"
                .to_owned(),
        ),
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(unsupported_safe_3.status, "not_ready");
    assert_eq!(unsupported_safe_3.action, "retry");
    assert!(unsupported_safe_3.message.contains("HWI 3.2.0"));
    assert!(!unsupported_safe_3.message.contains("webusb:sensitive-path"));

    let trezor = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        model: "trezor_1".to_owned(),
        path: "sensitive-usb-path".to_owned(),
        code: Some(-12),
        error: None,
        needs_pin_sent: true,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(trezor.status, "needs_pin");
    assert_eq!(trezor.action, "prompt_pin");
    assert!(trezor.fingerprint.is_none());
    assert!(!trezor.message.contains("sensitive-usb-path"));

    let locked_passphrase_trezor = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "trezor".to_owned(),
        model: "trezor_1".to_owned(),
        path: "sensitive-usb-path".to_owned(),
        code: Some(-12),
        error: None,
        needs_pin_sent: true,
        needs_passphrase_sent: true,
        warnings: vec![vec![
            "Passphrase enabled; this wallet uses an empty string".to_owned()
        ]],
    });
    assert_eq!(locked_passphrase_trezor.status, "needs_pin");
    assert_eq!(locked_passphrase_trezor.action, "prompt_pin");
    assert!(locked_passphrase_trezor.fingerprint.is_none());

    let bitbox = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "bitbox02".to_owned(),
        model: "bitbox02_multi".to_owned(),
        path: "sensitive-usb-path".to_owned(),
        code: Some(-12),
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(bitbox.status, "detected");
    assert_eq!(bitbox.action, "import");
    assert!(bitbox.message.contains("password again"));

    let locked_nova = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "bitbox02".to_owned(),
        model: "bitbox02_nova_multi".to_owned(),
        path: "sensitive-nova-path".to_owned(),
        code: Some(-12),
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(locked_nova.label, "bitbox02_nova_multi");
    assert_eq!(locked_nova.model, "bitbox02");
    assert_eq!(locked_nova.status, "detected");
    assert_eq!(locked_nova.action, "import");
    assert!(locked_nova.message.contains("password again"));
    assert!(!locked_nova.message.contains("sensitive-nova-path"));

    let ready_nova = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: Some("deadbeef".to_owned()),
        device_type: "bitbox02".to_owned(),
        model: "bitbox02_nova_multi".to_owned(),
        path: "sensitive-nova-path".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(ready_nova.label, "bitbox02_nova_multi");
    assert_eq!(ready_nova.status, "ready");
    assert_eq!(ready_nova.action, "import");

    let jade = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "jade".to_owned(),
        model: "jade".to_owned(),
        path: "serial-path".to_owned(),
        code: Some(-12),
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(jade.status, "needs_device_unlock");
    assert_eq!(jade.action, "unlock");
    assert!(jade.message.contains("enter your PIN on Jade"));

    let ledger = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: Some("f00dbabe".to_owned()),
        device_type: "ledger".to_owned(),
        model: "ledger_nano_s_plus".to_owned(),
        path: "ledger-path".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(ledger.status, "detected");
    assert_eq!(ledger.action, "import");
    assert!(ledger.message.contains("Bitcoin Test"));

    for (device_type, expected, action) in [
        ("ledger", "Bitcoin Test", "unlock"),
        ("coldcard", "USB communication", "retry"),
    ] {
        let device = hardware_device_dto(HwiDevice {
            passive: false,
            observed_unlocked: false,
            capability: "opaque-device".to_owned(),
            fingerprint: None,
            device_type: device_type.to_owned(),
            model: device_type.to_owned(),
            path: "device-path".to_owned(),
            code: Some(-12),
            error: None,
            needs_pin_sent: false,
            needs_passphrase_sent: false,
            warnings: vec![],
        });
        assert_eq!(device.status, "needs_device_unlock");
        assert_eq!(device.action, action);
        assert!(device.message.contains(expected));
    }

    let keepkey = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: None,
        device_type: "keepkey".to_owned(),
        model: "keepkey".to_owned(),
        path: "device-path".to_owned(),
        code: Some(-12),
        error: None,
        needs_pin_sent: true,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(keepkey.status, "not_ready");
    assert_eq!(keepkey.action, "retry");
    assert_eq!(
        keepkey.message,
        "This hardware signer is not supported by Groot."
    );

    let ready = hardware_device_dto(HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: Some("f00dbabe".to_owned()),
        device_type: "coldcard".to_owned(),
        model: "coldcard".to_owned(),
        path: "sensitive-usb-path".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![],
    });
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.action, "import");
}

#[test]
fn trezor_passphrase_warning_requires_explicit_standard_wallet_selection() {
    let hwi_device = HwiDevice {
        passive: false,
        observed_unlocked: false,
        capability: "opaque-device".to_owned(),
        fingerprint: Some("emptywallet".to_owned()),
        device_type: "trezor".to_owned(),
        model: "trezor_1".to_owned(),
        path: "usb-path".to_owned(),
        code: None,
        error: None,
        needs_pin_sent: false,
        needs_passphrase_sent: false,
        warnings: vec![vec![
            "Passphrase enabled; using default passphrase of the empty string (\"\")".to_owned(),
        ]],
    };
    assert_eq!(
        require_explicit_standard_wallet_selection(&hwi_device, false)
            .unwrap_err()
            .code,
        "hardware_wallet_selection_required"
    );
    require_explicit_standard_wallet_selection(&hwi_device, true).unwrap();
    let device = hardware_device_dto(hwi_device);
    assert_eq!(device.status, "needs_passphrase");
    assert_eq!(device.action, "confirm_empty_passphrase");
    assert!(device.message.contains("standard wallet"));
}

#[test]
fn native_boundary_rejects_browser_only_virtual_cosigners() {
    let cosigner = CosignerInput {
        id: "virtual-1".to_owned(),
        label: "Browser fixture".to_owned(),
        fingerprint: "00000000".to_owned(),
        xpub: "fixture".to_owned(),
        derivation_path: multisig_account_path().to_owned(),
        source: CosignerSource::Virtual,
        device_type: None,
    };

    let error = reject_virtual_cosigners(&[cosigner]).expect_err("must reject fixture key");
    assert_eq!(error.code, "hardware_unavailable");
}

#[test]
fn locked_regtest_reset_requires_exact_confirmation() {
    assert!(validate_regtest_reset_confirmation("RESET REGTEST").is_ok());
    for value in ["", "reset regtest", "RESET", " RESET REGTEST"] {
        assert_eq!(
            validate_regtest_reset_confirmation(value).unwrap_err().code,
            "confirmation_mismatch"
        );
    }
}

#[test]
fn pending_mnemonic_session_has_a_bounded_lifetime() {
    assert!(onboarding_session_is_fresh(100, 100));
    assert!(onboarding_session_is_fresh(
        100,
        100 + ONBOARDING_SESSION_SECONDS
    ));
    assert!(!onboarding_session_is_fresh(
        100,
        101 + ONBOARDING_SESSION_SECONDS
    ));
    assert!(onboarding_session_is_fresh(200, 100));
}

#[test]
fn software_wallet_generation_always_creates_a_valid_24_word_mnemonic() {
    let mnemonic = generate_software_mnemonic(None).expect("OS-backed mnemonic generation");
    assert_eq!(mnemonic.word_count(), 24);
    let encoded = Zeroizing::new(mnemonic.to_string());
    let reparsed = Mnemonic::parse(encoded.as_str()).expect("generated words remain valid");
    assert_eq!(reparsed.word_count(), 24);
}

#[test]
fn software_wallet_generation_requires_exactly_256_bits_of_entropy() {
    let mut requested = 0;
    let mnemonic = generate_software_mnemonic_with(
        |entropy| {
            requested = entropy.len();
            entropy.copy_from_slice(&[0x5a; 32]);
            Ok(())
        },
        None,
    )
    .expect("valid 256-bit BIP39 entropy");
    assert_eq!(requested, 32);
    assert_eq!(mnemonic.word_count(), 24);
}

#[test]
fn software_wallet_generation_fails_closed_when_os_entropy_is_unavailable() {
    let error = generate_software_mnemonic_with(
        |entropy| {
            entropy[..8].copy_from_slice(&[0xa5; 8]);
            Err(api_error(
                "entropy_unavailable",
                "Secure operating-system randomness is unavailable.",
            ))
        },
        Some(&[0x33; 32]),
    )
    .expect_err("partial entropy must never produce a mnemonic");
    assert_eq!(error.code, "entropy_unavailable");
}

#[test]
fn supplemental_entropy_validation_is_bounded_and_source_specific() {
    for (source, outcomes) in [
        ("coin", "H".repeat(MIN_SUPPLEMENTAL_COIN_FLIPS)),
        ("coin", "T".repeat(MAX_SUPPLEMENTAL_COIN_FLIPS)),
        ("dice", "1".repeat(MIN_SUPPLEMENTAL_DICE_ROLLS)),
        ("dice", "6".repeat(MAX_SUPPLEMENTAL_DICE_ROLLS)),
    ] {
        assert!(supplemental_entropy_digest(SupplementalEntropyDto {
            source: source.to_owned(),
            outcomes,
        })
        .is_ok());
    }

    for (source, outcomes) in [
        ("coin", "H".repeat(MIN_SUPPLEMENTAL_COIN_FLIPS - 1)),
        ("coin", "H".repeat(MAX_SUPPLEMENTAL_COIN_FLIPS + 1)),
        (
            "coin",
            format!("{}X", "H".repeat(MIN_SUPPLEMENTAL_COIN_FLIPS - 1)),
        ),
        ("dice", "1".repeat(MIN_SUPPLEMENTAL_DICE_ROLLS - 1)),
        ("dice", "1".repeat(MAX_SUPPLEMENTAL_DICE_ROLLS + 1)),
        (
            "dice",
            format!("{}0", "1".repeat(MIN_SUPPLEMENTAL_DICE_ROLLS - 1)),
        ),
        ("cursor", "1".repeat(MIN_SUPPLEMENTAL_DICE_ROLLS)),
    ] {
        let error = supplemental_entropy_digest(SupplementalEntropyDto {
            source: source.to_owned(),
            outcomes,
        })
        .expect_err("invalid supplemental transcript must fail closed");
        assert_eq!(error.code, "invalid_supplemental_entropy");
    }
}

#[test]
fn supplemental_entropy_is_additive_and_domain_separated() {
    let coin_digest = supplemental_entropy_digest(SupplementalEntropyDto {
        source: "coin".to_owned(),
        outcomes: "HT".repeat(MIN_SUPPLEMENTAL_COIN_FLIPS / 2),
    })
    .expect("valid coin transcript");
    let dice_digest = supplemental_entropy_digest(SupplementalEntropyDto {
        source: "dice".to_owned(),
        outcomes: "123456".repeat(9),
    })
    .expect("valid dice transcript");
    let fill = |entropy: &mut [u8]| {
        entropy.copy_from_slice(&[0x42; 32]);
        Ok(())
    };
    let without = generate_software_mnemonic_with(fill, None).expect("OS-only mnemonic");
    let with_coin = generate_software_mnemonic_with(fill, Some(&coin_digest))
        .expect("coin-supplemented mnemonic");
    let with_dice = generate_software_mnemonic_with(fill, Some(&dice_digest))
        .expect("dice-supplemented mnemonic");
    assert_ne!(without, with_coin);
    assert_ne!(without, with_dice);
    assert_ne!(with_coin, with_dice);
}

#[test]
fn mnemonic_encryption_rejects_the_wrong_credential() {
    let mnemonic = Mnemonic::parse(WORDS).expect("valid public test mnemonic");
    let secret = encrypt_mnemonic(&mnemonic, "correct horse").expect("encrypt");
    let error = decrypt_encrypted_mnemonic(secret, "wrong horse").expect_err("must reject");
    assert_eq!(error.code, "invalid_credential");
}

#[test]
fn persisted_descriptors_are_watch_only() {
    let mnemonic = Mnemonic::parse(WORDS).expect("valid public test mnemonic");
    let (external, internal_template) =
        watch_templates(&mnemonic, "public-regtest-pin").expect("templates");
    let wallet = Wallet::create(external, internal_template)
        .network(network())
        .create_wallet_no_persist()
        .expect("wallet");
    for keychain in [KeychainKind::External, KeychainKind::Internal] {
        let descriptor = wallet.public_descriptor(keychain).to_string();
        assert!(descriptor.contains("tpub"));
        assert!(!descriptor.contains("prv"));
    }
}

#[test]
fn software_master_fingerprint_is_stable_and_bound_to_the_wallet_passphrase() {
    let mnemonic = Mnemonic::parse(WORDS).expect("valid public test mnemonic");
    let first = software_wallet_master_fingerprint(&mnemonic, "wallet passphrase").unwrap();
    let repeated = software_wallet_master_fingerprint(&mnemonic, "wallet passphrase").unwrap();
    let alternate = software_wallet_master_fingerprint(&mnemonic, "different passphrase").unwrap();

    assert_eq!(first.len(), 8);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(first, repeated);
    assert_ne!(first, alternate);
}

#[test]
fn software_descriptor_identity_is_stable_and_bound_to_the_wallet_passphrase() {
    let mnemonic = Mnemonic::parse(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    )
    .unwrap();
    let first = software_wallet_descriptors(&mnemonic, "wallet passphrase").unwrap();
    let repeated = software_wallet_descriptors(&mnemonic, "wallet passphrase").unwrap();
    let alternate = software_wallet_descriptors(&mnemonic, "different passphrase").unwrap();

    assert_eq!(first, repeated);
    assert_ne!(first, alternate);
    assert!(!first.0.contains("prv"));
    assert!(!first.1.contains("prv"));
}

#[test]
fn labels_are_mandatory_and_bounded() {
    assert_eq!(normalize_label("  Invoice 42  ").unwrap(), "Invoice 42");
    assert_eq!(normalize_label("Café 🌱").unwrap(), "Café 🌱");
    assert_eq!(normalize_label(&"🌱".repeat(48)).unwrap(), "🌱".repeat(48));
    assert_eq!(normalize_label("   ").unwrap_err().code, "invalid_label");
    assert_eq!(
        normalize_label(&"x".repeat(49)).unwrap_err().code,
        "invalid_label"
    );
    assert_eq!(
        normalize_label(&"🌱".repeat(49)).unwrap_err().code,
        "invalid_label"
    );
    for label in [
        "invoice\nreplacement",
        "invoice\u{200b}replacement",
        "invoice\u{202e}replacement",
        "invoice\u{2066}replacement",
        "invoice\u{feff}replacement",
        "invoice\u{0600}replacement",
        "invoice\u{2028}replacement",
        "invoice\u{115f}replacement",
        "invoice\u{3164}replacement",
        "invoice\u{fe0f}replacement",
        "invoice\u{e0001}replacement",
        "invoice\u{e007f}replacement",
        "invoice\u{e0100}replacement",
        "invoice\u{e01ef}replacement",
    ] {
        assert_eq!(normalize_label(label).unwrap_err().code, "invalid_label");
    }
}

#[test]
fn explicit_label_drafts_are_limited_to_five() {
    let five = (1..=5).map(|index| format!("Label {index}")).collect();
    assert_eq!(normalize_labels(five).unwrap().len(), 5);
    let six = (1..=6).map(|index| format!("Label {index}")).collect();
    let error = normalize_labels(six).unwrap_err();
    assert_eq!(error.code, "invalid_label");
    assert!(error.message.contains("between 1 and 5"));
}

#[test]
fn manual_selection_rejects_empty_malformed_duplicate_and_frozen_outpoints() {
    let outpoint = format!("{}:0", "00".repeat(32));
    let parsed = OutPoint::from_str(&outpoint).unwrap();
    assert_eq!(
        validate_manual_outpoints(&[], &[]).unwrap_err().code,
        "invalid_coin"
    );
    assert_eq!(
        validate_manual_outpoints(&["not-an-outpoint".to_owned()], &[])
            .unwrap_err()
            .code,
        "invalid_coin"
    );
    assert_eq!(
        validate_manual_outpoints(&[outpoint.clone(), outpoint.clone()], &[])
            .unwrap_err()
            .code,
        "invalid_coin"
    );
    assert_eq!(
        validate_manual_outpoints(&[outpoint], &[parsed])
            .unwrap_err()
            .code,
        "coin_unavailable"
    );
    assert_eq!(
        validate_manual_outpoints(&vec!["x".to_owned(); 10_001], &[])
            .unwrap_err()
            .code,
        "invalid_coin"
    );
}

fn descriptor_backup() -> MultisigBackupDto {
    descriptor_backup_with_signers(4)
}

fn descriptor_backup_with_signers(count: u8) -> MultisigBackupDto {
    let secp = Secp256k1::new();
    let path = DerivationPath::from_str(multisig_account_path()).unwrap();
    let cosigners = (1_u8..=count)
        .map(|index| {
            let master = Xpriv::new_master(NetworkKind::Test, &[index; 32]).unwrap();
            let account = master.derive_priv(&secp, &path).unwrap();
            CosignerInput {
                id: format!("key-{index}"),
                label: format!("Key {index}"),
                fingerprint: master.fingerprint(&secp).to_string(),
                xpub: Xpub::from_priv(&secp, &account).to_string(),
                derivation_path: multisig_account_path().to_owned(),
                source: CosignerSource::Manual,
                device_type: None,
            }
        })
        .collect::<Vec<_>>();
    let preview = PolicyInput {
        name: "Recovery test".to_owned(),
        threshold: 2,
        cosigners,
    }
    .preview()
    .unwrap();
    MultisigBackupDto {
        version: 1,
        network: "regtest".to_owned(),
        wallet: MultisigWalletDto {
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
        },
    }
}

#[test]
fn delayed_policies_fail_closed_at_the_hwi_boundary() {
    let mut standard = descriptor_backup().wallet;
    assert!(require_hwi_supported_multisig_policy(&standard).is_ok());

    standard.policy_type = "recovery".to_owned();
    let error = require_hwi_supported_multisig_policy(&standard).unwrap_err();
    assert_eq!(error.code, "hardware_policy_unsupported");

    let mut usb = standard.cosigners.clone();
    usb[0].source = CosignerSource::Usb;
    assert_eq!(
        reject_usb_cosigners_for_delayed_policy(&usb)
            .unwrap_err()
            .code,
        "hardware_policy_unsupported"
    );
    let offline = standard
        .cosigners
        .iter()
        .cloned()
        .map(|mut signer| {
            signer.source = CosignerSource::File;
            signer
        })
        .collect::<Vec<_>>();
    assert!(reject_usb_cosigners_for_delayed_policy(&offline).is_ok());
}

#[test]
fn continuity_primary_paths_preserve_roles_and_descriptor_identity() {
    for (template, count, eligible) in [
        (
            RecoveryTemplate::PartnerContinuityV1 {
                owner: SpendingPath::new(2, ["key-1", "key-2", "key-3"]),
                partner: SpendingPath::new(2, ["key-4", "key-5"]),
                estate: SpendingPath::new(2, ["key-6", "key-7", "key-8"]),
            },
            8,
            3,
        ),
        (
            RecoveryTemplate::FamilyContinuityV1 {
                parents: SpendingPath::new(2, ["key-1", "key-2"]),
                child_assistance: SpendingPath::new(1, ["key-3", "key-4"]),
                child_inheritance: SpendingPath::new(2, ["key-5", "key-6"]),
                executor_signer_id: "key-7".to_owned(),
            },
            7,
            2,
        ),
    ] {
        let mut metadata = descriptor_backup_with_signers(count).wallet;
        let analysis = analyze_template(&template, &metadata.cosigners).unwrap();
        metadata.external_descriptor = analysis.external_descriptor;
        metadata.internal_descriptor = analysis.internal_descriptor;
        metadata.spending_paths = analysis.paths;
        metadata.policy_type = recovery_policy_type(&template).to_owned();
        metadata.recovery_template = Some(template);
        let wallet = Wallet::create(
            metadata.external_descriptor.clone(),
            metadata.internal_descriptor.clone(),
        )
        .network(network())
        .create_wallet_no_persist()
        .unwrap();
        assert_eq!(immediate_policy_paths(&wallet).unwrap().len(), 2);
        let db = Connection::open_in_memory().unwrap();
        init_app_schema(&db).unwrap();
        let signing = proposal_signing_context(&db, &metadata, "legacy-primary").unwrap();
        assert_eq!(signing.required, 2);
        assert_eq!(
            signing.fingerprint_strings,
            (1..=eligible)
                .map(|index| metadata
                    .cosigners
                    .iter()
                    .find(|key| key.id == format!("key-{index}"))
                    .unwrap()
                    .fingerprint
                    .clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            require_hwi_supported_multisig_policy(&metadata)
                .unwrap_err()
                .code,
            "hardware_policy_unsupported"
        );
        // Legacy backup readers still derive the same exact policy and first address.
        let backup = MultisigBackupDto {
            version: 1,
            network: network_name().to_owned(),
            wallet: metadata.clone(),
        };
        let restored = validate_multisig_backup(&serde_json::to_string(&backup).unwrap())
            .unwrap()
            .wallet;
        assert_eq!(
            first_multisig_address(&restored).unwrap(),
            first_multisig_address(&metadata).unwrap()
        );
        metadata.spending_paths[0].threshold = 1;
        assert_eq!(
            proposal_signing_context(&db, &metadata, "legacy-primary")
                .unwrap_err()
                .code,
            "wallet_corrupt"
        );
    }
}

#[test]
fn proposal_spend_path_is_additive_and_limits_eligible_signers() {
    let mut wallet = descriptor_backup().wallet;
    let template = RecoveryTemplate::Recovery {
        immediate: SpendingPath::new(2, ["key-1", "key-2", "key-3"]),
        recovery: TimedSpendingPath::new(4_320, 1, ["key-4"]),
    };
    let analysis = analyze_template(&template, &wallet.cosigners).unwrap();
    wallet.external_descriptor = analysis.external_descriptor;
    wallet.internal_descriptor = analysis.internal_descriptor;
    wallet.policy_type = "recovery".to_owned();
    wallet.spending_paths = analysis.paths;
    wallet.recovery_template = Some(template);

    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    db.execute(
        "INSERT INTO groot_proposals (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, selection_strategy) VALUES ('legacy','bcrt1qtest','Legacy',1,1,1,'psbt','collecting',1,'manual')",
        [],
    )
    .unwrap();
    let primary = proposal_signing_context(&db, &wallet, "legacy").unwrap();
    assert_eq!(primary.spend_path, ProposalSpendPath::Primary);
    assert_eq!(primary.required, 2);
    assert_eq!(primary.fingerprint_strings.len(), 3);

    db.execute(
        "INSERT INTO groot_proposals (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, selection_strategy) VALUES ('delayed','bcrt1qtest','Delayed',1,1,1,'psbt','collecting',1,'recovery_key')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_proposal_spend_paths (proposal_id, spend_path) VALUES ('delayed','delayed')",
        [],
    )
    .unwrap();
    let delayed = proposal_signing_context(&db, &wallet, "delayed").unwrap();
    assert_eq!(delayed.spend_path, ProposalSpendPath::Delayed);
    assert_eq!(delayed.required, 1);
    assert_eq!(
        delayed.fingerprint_strings,
        vec![wallet
            .cosigners
            .iter()
            .find(|signer| signer.id == "key-4")
            .unwrap()
            .fingerprint
            .clone()]
    );

    db.execute(
        "UPDATE groot_proposal_spend_paths SET spend_path='hostile' WHERE proposal_id='delayed'",
        [],
    )
    .unwrap_err();
}

#[test]
fn legacy_hardware_profiles_are_explicitly_unsupported_without_current_lock_files() {
    let directory = std::env::temp_dir().join(format!("groot-legacy-status-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let mut profile = WalletProfile {
        id: Uuid::new_v4(),
        name: "Legacy".to_owned(),
        network: network_name().to_owned(),
        kind: WalletKind::WatchOnly,
        descriptor_checksum: "abcd1234".to_owned(),
        created_at: 1,
        backup_verified: true,
    };
    assert!(!profile_compatibility_for(&profile, &directory).supported);

    fs::write(directory.join("wallet.json"), b"{}").unwrap();
    fs::write(directory.join("secret.json"), b"{}").unwrap();
    assert!(profile_compatibility_for(&profile, &directory).supported);

    fs::remove_file(directory.join("wallet.json")).unwrap();
    profile.kind = WalletKind::SingleKey;
    assert!(profile_compatibility_for(&profile, &directory).supported);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn hardware_policy_evidence_is_bound_to_the_initiating_wallet_and_policy() {
    let metadata = descriptor_backup().wallet;
    let wallet_id = Uuid::new_v4();
    ensure_hardware_verification_context(
        wallet_id,
        wallet_id,
        &metadata.external_descriptor,
        &metadata.internal_descriptor,
        &metadata,
    )
    .unwrap();

    assert_eq!(
        ensure_hardware_verification_context(
            wallet_id,
            Uuid::new_v4(),
            &metadata.external_descriptor,
            &metadata.internal_descriptor,
            &metadata,
        )
        .unwrap_err()
        .code,
        "wallet_selection_changed"
    );

    let mut changed = metadata.clone();
    changed.internal_descriptor.push('x');
    assert_eq!(
        ensure_hardware_verification_context(
            wallet_id,
            wallet_id,
            &metadata.external_descriptor,
            &metadata.internal_descriptor,
            &changed,
        )
        .unwrap_err()
        .code,
        "wallet_policy_changed"
    );
}

#[test]
fn multisig_hardware_psbt_includes_policy_xpub_origins_without_rewriting_legacy_review() {
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version};

    let metadata = descriptor_backup().wallet;
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: Vec::new(),
        output: Vec::new(),
    };
    let mut psbt = Psbt::from_unsigned_tx(transaction).unwrap();
    let reviewed_global_xpubs = psbt.xpub.clone();

    add_multisig_global_xpubs(&mut psbt, &metadata).unwrap();
    assert_eq!(psbt.xpub.len(), metadata.cosigners.len());
    for cosigner in &metadata.cosigners {
        let xpub = Xpub::from_str(&cosigner.xpub).unwrap();
        let expected = (
            Fingerprint::from_str(&cosigner.fingerprint).unwrap(),
            DerivationPath::from_str(&cosigner.derivation_path).unwrap(),
        );
        assert_eq!(psbt.xpub.get(&xpub), Some(&expected));
    }

    psbt.xpub = reviewed_global_xpubs;
    assert!(psbt.xpub.is_empty());
}

#[test]
fn multisig_hardware_psbt_rejects_conflicting_global_xpub_origin() {
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version};

    let metadata = descriptor_backup().wallet;
    let cosigner = &metadata.cosigners[0];
    let xpub = Xpub::from_str(&cosigner.xpub).unwrap();
    let path = DerivationPath::from_str(&cosigner.derivation_path).unwrap();
    let transaction = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: Vec::new(),
        output: Vec::new(),
    };
    let mut psbt = Psbt::from_unsigned_tx(transaction).unwrap();
    psbt.xpub
        .insert(xpub, (Fingerprint::from_str("ffffffff").unwrap(), path));

    let error = add_multisig_global_xpubs(&mut psbt, &metadata).unwrap_err();
    assert_eq!(error.code, "proposal_mismatch");
}

#[test]
fn descriptor_backup_round_trips_and_reconstructs_a_stable_address() {
    let backup = descriptor_backup();
    let encoded = serde_json::to_string(&backup).unwrap();
    let validated = validate_multisig_backup(&encoded).unwrap();
    assert_eq!(
        first_multisig_address(&validated.wallet).unwrap(),
        first_multisig_address(&backup.wallet).unwrap()
    );
}

#[test]
fn descriptor_backup_rejects_new_invisible_signer_labels() {
    let mut backup = descriptor_backup();
    backup.wallet.cosigners[0].label = "Signer\u{e0020}hidden".to_owned();
    assert_eq!(
        validate_multisig_backup(&serde_json::to_string(&backup).unwrap())
            .unwrap_err()
            .code,
        "invalid_label"
    );
}

#[test]
fn recovery_descriptor_backup_recompiles_the_persisted_template() {
    use crate::recovery::{SpendingPath, TimedSpendingPath};

    let mut backup = descriptor_backup();
    let ids = backup
        .wallet
        .cosigners
        .iter()
        .map(|key| key.id.clone())
        .collect::<Vec<_>>();
    let template = RecoveryTemplate::Recovery {
        immediate: SpendingPath::new(2, ids[..3].to_vec()),
        recovery: TimedSpendingPath::new(4_320, 1, [ids[3].clone()]),
    };
    let analysis = analyze_template(&template, &backup.wallet.cosigners).unwrap();
    backup.wallet.external_descriptor = analysis.external_descriptor;
    backup.wallet.internal_descriptor = analysis.internal_descriptor;
    backup.wallet.policy_type = "recovery".to_owned();
    backup.wallet.recovery_template = Some(template);
    backup.wallet.spending_paths = analysis.paths;

    let validated = validate_multisig_backup(&serde_json::to_string(&backup).unwrap()).unwrap();
    assert_eq!(validated.wallet.policy_type, "recovery");
    assert_eq!(validated.wallet.spending_paths.len(), 2);
    assert_eq!(
        first_multisig_address(&validated.wallet).unwrap(),
        first_multisig_address(&backup.wallet).unwrap()
    );
}

#[test]
fn inheritance_descriptor_backup_recompiles_the_persisted_template() {
    use crate::recovery::{SpendingPath, TimedSpendingPath};

    let mut backup = descriptor_backup();
    let ids = backup
        .wallet
        .cosigners
        .iter()
        .map(|key| key.id.clone())
        .collect::<Vec<_>>();
    let template = RecoveryTemplate::Recovery {
        immediate: SpendingPath::new(2, ids[..3].to_vec()),
        recovery: TimedSpendingPath::new(52_560, 1, [ids[3].clone()]),
    };
    let analysis = analyze_template(&template, &backup.wallet.cosigners).unwrap();
    backup.wallet.external_descriptor = analysis.external_descriptor;
    backup.wallet.internal_descriptor = analysis.internal_descriptor;
    backup.wallet.threshold = analysis.paths[0].threshold;
    backup.wallet.policy_type = "inheritance".to_owned();
    backup.wallet.recovery_template = Some(template);
    backup.wallet.spending_paths = analysis.paths;

    let validated = validate_multisig_backup(&serde_json::to_string(&backup).unwrap()).unwrap();
    assert_eq!(validated.wallet.policy_type, "inheritance");
    assert_eq!(
        validated.wallet.spending_paths[1].available_after_blocks,
        52_560
    );
    assert_eq!(
        first_multisig_address(&validated.wallet).unwrap(),
        first_multisig_address(&backup.wallet).unwrap()
    );
}

#[test]
fn recovery_drill_presents_valid_advanced_backups_without_enabling_the_coordinator() {
    use crate::recovery::TimedSpendingPath;

    for template in [
        RecoveryTemplate::Decaying {
            stages: vec![
                TimedSpendingPath::new(0, 3, ["key-1", "key-2", "key-3", "key-4"]),
                TimedSpendingPath::new(4_320, 2, ["key-1", "key-2", "key-3", "key-4"]),
            ],
        },
        RecoveryTemplate::Expanding {
            stages: vec![
                TimedSpendingPath::new(0, 2, ["key-1", "key-2"]),
                TimedSpendingPath::new(4_320, 2, ["key-1", "key-2", "key-3"]),
            ],
        },
    ] {
        let mut backup = descriptor_backup();
        let analysis = analyze_template(&template, &backup.wallet.cosigners).unwrap();
        backup.wallet.external_descriptor = analysis.external_descriptor;
        backup.wallet.internal_descriptor = analysis.internal_descriptor;
        backup.wallet.threshold = analysis.paths[0].threshold;
        backup.wallet.policy_type = recovery_policy_type(&template).to_owned();
        backup.wallet.recovery_template = Some(template);
        backup.wallet.spending_paths = analysis.paths;

        let validated = validate_multisig_backup(&serde_json::to_string(&backup).unwrap()).unwrap();
        let (policy_type, paths) = recovery_drill_policy_presentation(&validated.wallet).unwrap();
        assert_eq!(
            policy_type.as_deref(),
            Some(validated.wallet.policy_type.as_str())
        );
        assert_eq!(paths.len(), validated.wallet.spending_paths.len());
        assert_eq!(paths[0].available_after_blocks, 0);
        assert_eq!(paths[1].available_after_blocks, 4_320);
        assert_eq!(
            verified_analysis(&validated.wallet).unwrap_err().code,
            "hardware_policy_unsupported",
            "inspection compatibility must not expand transaction-coordinator support"
        );
    }
}

#[test]
fn descriptor_backup_rejects_oversize_network_and_policy_tampering() {
    assert_eq!(
        validate_multisig_backup(&"x".repeat(256 * 1024 + 1))
            .unwrap_err()
            .code,
        "backup_too_large"
    );
    let mut wrong_network = descriptor_backup();
    wrong_network.network = "signet".to_owned();
    assert_eq!(
        validate_multisig_backup(&serde_json::to_string(&wrong_network).unwrap())
            .unwrap_err()
            .code,
        "invalid_backup"
    );
    let mut tampered = descriptor_backup();
    tampered.wallet.threshold = 3;
    assert_eq!(
        validate_multisig_backup(&serde_json::to_string(&tampered).unwrap())
            .unwrap_err()
            .code,
        "backup_mismatch"
    );
    assert_eq!(
        validate_multisig_backup("not json").unwrap_err().code,
        "invalid_backup"
    );
}

#[test]
fn private_json_is_atomic_owner_only_and_bounded() {
    let dir = std::env::temp_dir().join(format!("groot-secret-test-{}", Uuid::new_v4()));
    let path = dir.join("secret.json");
    let secret = EncryptedSecret {
        version: 1,
        salt: "salt".into(),
        nonce: "nonce".into(),
        ciphertext: "ciphertext".into(),
    };
    write_private_json(&path, &secret).unwrap();
    let decoded: EncryptedSecret =
        serde_json::from_str(&read_private_text(&path).unwrap()).unwrap();
    assert_eq!(decoded.version, 1);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    fs::write(&path, vec![b'x'; MAX_PRIVATE_JSON_BYTES as usize + 1]).unwrap();
    assert_eq!(read_private_text(&path).unwrap_err().code, "internal_error");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bundled_sqlite_includes_the_wal_page_size_fix() {
    let version = bdk_wallet::rusqlite::version_number();
    assert!(
        version >= 3_054_000,
        "SQLite 3.54.0 or later is required, linked version is {version}"
    );
}

#[test]
fn wallet_database_is_owner_only_and_uses_defensive_settings() {
    let dir = std::env::temp_dir().join(format!("groot-db-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wallet.sqlite");
    let permit = database_open_permit_for_test();
    let db = open_wallet_database(&path, &permit).unwrap();
    assert!(db.db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE).unwrap());
    assert!(db.db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY).unwrap());
    let trusted: bool = db
        .query_row("PRAGMA trusted_schema", [], |row| row.get(0))
        .unwrap();
    assert!(!trusted);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    drop(db);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn exact_identity_inspection_reads_an_existing_wallet_database_without_mutating_storage() {
    let dir = std::env::temp_dir().join(format!("groot-db-identity-read-{}", Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wallet.sqlite");
    let permit = database_open_permit_for_test();
    let mut writable = open_wallet_database(&path, &permit).unwrap();
    init_app_schema(&writable).unwrap();
    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let (external, internal) = watch_templates(&mnemonic, "identity read only").unwrap();
    let wallet = Wallet::create(external, internal)
        .network(network())
        .create_wallet(&mut writable)
        .unwrap();
    let expected = wallet.public_descriptor(KeychainKind::External).to_string();
    drop(wallet);
    drop(writable);
    let before = fs::metadata(&path).unwrap();
    let mut entries_before = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    entries_before.sort();

    let permit = database_open_permit_for_test();
    let mut read_only = open_existing_wallet_database_read_only(&path, &permit).unwrap();
    let loaded = load_wallet(&mut read_only).unwrap();
    assert_eq!(
        loaded.public_descriptor(KeychainKind::External).to_string(),
        expected
    );
    drop(loaded);
    drop(read_only);

    let after = fs::metadata(&path).unwrap();
    let mut entries_after = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    entries_after.sort();
    assert_eq!(before.len(), after.len());
    assert_eq!(before.permissions(), after.permissions());
    assert_eq!(entries_before, entries_after);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn wallet_database_rejects_symlink_storage() {
    use std::os::unix::fs::symlink;

    let dir = std::env::temp_dir().join(format!("groot-db-link-{}", Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let target = dir.join("target.sqlite");
    Connection::open(&target).unwrap();
    let link = dir.join("wallet.sqlite");
    symlink(&target, &link).unwrap();
    assert_eq!(
        open_wallet_database(&link, &database_open_permit_for_test())
            .unwrap_err()
            .code,
        "internal_error"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn mainnet_node_admission_lifetime_is_monotonic_and_bounded() {
    let created_at = Instant::now();
    assert!(mainnet_node_admission_is_current_at(created_at, created_at));
    assert!(mainnet_node_admission_is_current_at(
        created_at,
        created_at + MAINNET_NODE_ADMISSION_LIFETIME
    ));
    assert!(!mainnet_node_admission_is_current_at(
        created_at,
        created_at + MAINNET_NODE_ADMISSION_LIFETIME + Duration::from_nanos(1)
    ));
    assert!(!mainnet_node_admission_is_current_at(
        created_at,
        created_at - Duration::from_secs(1)
    ));
}

#[test]
fn new_wallet_admission_cleanup_invalidates_the_attempt() {
    let state = AppState::default();
    *state.pending_mainnet_node_admission.lock().unwrap() = Some(PendingMainnetNodeAdmission {
        config: default_node_config(),
        password: Zeroizing::new("disposable-test-password".to_owned()),
        created_at: Instant::now(),
        scope: MainnetNodeAdmissionScope::NewWallet,
    });

    let cleanup = clear_new_wallet_admission_on_exit(&state);
    assert!(state
        .pending_mainnet_node_admission
        .lock()
        .unwrap()
        .is_some());
    drop(cleanup);
    assert!(state
        .pending_mainnet_node_admission
        .lock()
        .unwrap()
        .is_none());
}

fn test_mainnet_admission(
    scope: MainnetNodeAdmissionScope,
    config: CoreNodeConfig,
) -> PendingMainnetNodeAdmission {
    PendingMainnetNodeAdmission {
        config,
        password: Zeroizing::new("disposable-test-password".to_owned()),
        created_at: Instant::now(),
        scope,
    }
}

#[test]
fn selected_wallet_admission_rejects_a_different_wallet() {
    let selected = Uuid::new_v4();
    let config = default_node_config();
    let admission = test_mainnet_admission(
        MainnetNodeAdmissionScope::ExistingWallet(Uuid::new_v4()),
        config.clone(),
    );
    assert!(!admission_allows_selected_wallet(
        &admission, selected, &config
    ));
}

#[test]
fn selected_wallet_admission_rejects_changed_core_configuration() {
    let selected = Uuid::new_v4();
    let config = default_node_config();
    let admission = test_mainnet_admission(
        MainnetNodeAdmissionScope::ExistingWallet(selected),
        config.clone(),
    );
    let mut changed = config.clone();
    changed.username = Some("different-test-user".to_owned());
    assert!(admission_allows_selected_wallet(
        &admission, selected, &config
    ));
    assert!(!admission_allows_selected_wallet(
        &admission, selected, &changed
    ));
}

#[test]
fn regtest_app_data_override_is_limited_to_named_temporary_directories() {
    #[cfg(unix)]
    let allowed = PathBuf::from("/tmp").join(format!("groot-regtest-{}", Uuid::new_v4()));
    #[cfg(not(unix))]
    let allowed = std::env::temp_dir().join(format!("groot-regtest-{}", Uuid::new_v4()));
    assert_eq!(
        validate_regtest_app_data_override(allowed.clone()).unwrap(),
        allowed
    );
    assert_eq!(
        validate_regtest_app_data_override(allowed.with_file_name("unscoped-wallet-data"))
            .unwrap_err()
            .code,
        "internal_error"
    );
    assert_eq!(
        validate_regtest_app_data_override(PathBuf::from("groot-regtest-relative"))
            .unwrap_err()
            .code,
        "internal_error"
    );
}

#[test]
#[cfg(groot_network = "regtest")]
fn default_regtest_directory_is_independent_of_process_working_directory() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        default_regtest_dir().unwrap(),
        manifest_dir.parent().unwrap().join(".regtest")
    );
}

#[test]
#[cfg(not(groot_network = "regtest"))]
fn public_network_build_has_no_compiled_regtest_repository_path() {
    assert_eq!(
        default_regtest_dir().unwrap_err().code,
        "invalid_node_config"
    );
}

#[cfg(unix)]
#[test]
fn regtest_app_data_override_rejects_symlinks() {
    use std::os::unix::fs::symlink;

    let target = std::env::temp_dir().join(format!("groot-target-{}", Uuid::new_v4()));
    let link = std::env::temp_dir().join(format!("groot-regtest-{}", Uuid::new_v4()));
    fs::create_dir(&target).unwrap();
    symlink(&target, &link).unwrap();
    assert_eq!(
        validate_regtest_app_data_override(link.clone())
            .unwrap_err()
            .code,
        "internal_error"
    );
    fs::remove_file(link).unwrap();
    fs::remove_dir(target).unwrap();
}

#[test]
fn frozen_coin_schema_persists_and_corrupt_rows_fail_closed() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let outpoint = format!("{}:0", "01".repeat(32));
    db.execute(
        "INSERT INTO groot_frozen_coins (outpoint, frozen_at) VALUES (?1, ?2)",
        params![outpoint, 1_u64],
    )
    .unwrap();
    let stored: String = db
        .query_row("SELECT outpoint FROM groot_frozen_coins", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(OutPoint::from_str(&stored).is_ok());
    db.execute("UPDATE groot_frozen_coins SET outpoint = 'corrupt'", [])
        .unwrap();
    assert_eq!(frozen_outpoints(&db).unwrap_err().code, "internal_error");
}

#[test]
fn persisted_checkpoints_are_bounded_without_dropping_transaction_anchors() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE bdk_blocks (
            block_height INTEGER PRIMARY KEY NOT NULL,
            block_hash TEXT NOT NULL
        ) STRICT;
        CREATE TABLE bdk_anchors (
            block_height INTEGER NOT NULL
        ) STRICT;",
    )
    .unwrap();
    let transaction = db.transaction().unwrap();
    {
        let mut insert = transaction
            .prepare("INSERT INTO bdk_blocks(block_height, block_hash) VALUES(?1, ?2)")
            .unwrap();
        for height in 0_u32..5_000 {
            insert
                .execute(params![height, format!("hash-{height}")])
                .unwrap();
        }
    }
    transaction
        .execute("INSERT INTO bdk_anchors(block_height) VALUES(1234)", [])
        .unwrap();
    transaction.commit().unwrap();

    compact_persisted_checkpoints(&mut db).unwrap();

    let retained = db
        .prepare("SELECT block_height FROM bdk_blocks ORDER BY block_height")
        .unwrap()
        .query_map([], |row| row.get::<_, u32>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(retained.len() <= RECENT_CHECKPOINT_WINDOW as usize + 3);
    assert!(retained.contains(&0));
    assert!(retained.contains(&1234));
    assert!(retained.contains(&PERIODIC_CHECKPOINT_INTERVAL));
    assert!(retained.contains(&4_999));
    assert!(!retained.contains(&1));
    assert_eq!(
        retained.iter().filter(|height| **height >= 2_984).count(),
        RECENT_CHECKPOINT_WINDOW as usize
    );
}

#[test]
fn synced_snapshots_enqueue_received_and_first_confirmation_events_once() {
    let mut db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let transaction = |id: &str, direction: &str, confirmations: u32| TransactionDto {
        id: id.repeat(64),
        kind: "payment".to_owned(),
        direction: direction.to_owned(),
        amount: 42,
        fee: None,
        status: if confirmations > 0 {
            "confirmed"
        } else {
            "pending"
        }
        .to_owned(),
        confirmations,
        date: "1".to_owned(),
        block_timestamp: None,
        address: Some("bcrt1qnotificationfixture".to_owned()),
        label: "Test deposit".to_owned(),
        block: (confirmations > 0).then_some(1),
        replaced_by: None,
        replaces: None,
        input_count: Some(1),
        output_count: Some(1),
        fee_rate: None,
        wallet_input_amount: None,
        wallet_output_amount: Some(42),
        locktime: Some(0),
        rbf: Some(false),
        rbf_history: None,
        intent_label: None,
        provenance: ProvenanceSummaryDto::unknown("received"),
    };
    let mut snapshot = WalletSnapshotDto {
        network: "regtest",
        balance: BalanceDto {
            confirmed: 84,
            pending: 42,
            trusted_pending: 42,
            total: 126,
        },
        transactions: vec![
            transaction("a", "received", 0),
            transaction("b", "received", 1),
            transaction("c", "sent", 1),
        ],
        utxos: vec![],
        receive_addresses: vec![],
        label_suggestions: vec![],
        synced_at: Some("1".to_owned()),
        chain_tip: ChainTipDto {
            height: 1,
            observed_at: Some("1".to_owned()),
            status: "stale",
        },
        policy_paths: vec![],
    };

    enqueue_snapshot_notifications(&db, &snapshot).unwrap();
    assert!(notifications::pending(&db).unwrap().is_empty());

    snapshot.transactions[0].confirmations = 1;
    snapshot.transactions.push(transaction("d", "received", 0));
    enqueue_snapshot_notifications(&db, &snapshot).unwrap();
    enqueue_snapshot_notifications(&db, &snapshot).unwrap();
    let events = notifications::pending(&db).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event.event, WalletNotification::PaymentReceived { .. }))
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event.event, WalletNotification::FirstConfirmation { .. }))
            .count(),
        1
    );

    let ids = events
        .iter()
        .map(|event| event.id.clone())
        .collect::<Vec<_>>();
    notifications::acknowledge(&mut db, &ids).unwrap();
    snapshot.transactions[0].confirmations = 0;
    snapshot.transactions[0].status = "pending".to_owned();
    enqueue_snapshot_notifications(&db, &snapshot).unwrap();
    assert!(
        notifications::pending(&db).unwrap().is_empty(),
        "a reorg retains history without creating a new receipt notification"
    );
    snapshot.transactions[0].confirmations = 1;
    snapshot.transactions[0].status = "confirmed".to_owned();
    enqueue_snapshot_notifications(&db, &snapshot).unwrap();
    assert!(
        notifications::pending(&db).unwrap().is_empty(),
        "re-anchoring a previously confirmed transaction does not duplicate its confirmation"
    );
    assert_eq!(
        snapshot
            .transactions
            .iter()
            .filter(|tx| tx.id == "a".repeat(64))
            .count(),
        1
    );
}

#[test]
fn transaction_dto_serializes_authoritative_detail_fields() {
    let value = serde_json::to_value(TransactionDto {
        id: "11".repeat(32),
        kind: "self_spend".to_owned(),
        direction: "sent".to_owned(),
        amount: 548,
        fee: Some(548),
        status: "pending".to_owned(),
        confirmations: 0,
        date: "1".to_owned(),
        block_timestamp: None,
        address: None,
        label: "Self-spend".to_owned(),
        block: None,
        replaced_by: None,
        replaces: None,
        input_count: Some(1),
        output_count: Some(1),
        fee_rate: Some(5.03),
        wallet_input_amount: Some(64_016),
        wallet_output_amount: Some(63_468),
        locktime: Some(126),
        rbf: Some(true),
        rbf_history: None,
        intent_label: None,
        provenance: ProvenanceSummaryDto::unknown("funding"),
    })
    .unwrap();

    assert_eq!(value["inputCount"], 1);
    assert_eq!(value["outputCount"], 1);
    assert_eq!(value["feeRate"], 5.03);
    assert_eq!(value["walletInputAmount"], 64_016);
    assert_eq!(value["walletOutputAmount"], 63_468);
    assert_eq!(value["locktime"], 126);
    assert_eq!(value["rbf"], true);
}

#[test]
fn replacement_history_collapses_a_confirmed_replacement_into_one_payment_row() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let original_txid = "11".repeat(32);
    let replacement_txid = "22".repeat(32);
    db.execute(
        "INSERT INTO groot_proposals
         (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, txid)
         VALUES ('rbf-proposal', 'bcrt1qfixture', 'Miner fee increase', 100, 5, 2, 'fixture', 'broadcast', 2, ?1)",
        params![replacement_txid],
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_accelerations
         (proposal_id, method, original_txid, replacement_txid, original_kind,
          original_direction, original_amount, original_fee, original_date,
          original_address, original_label, created_at)
         VALUES ('rbf-proposal', 'rbf', ?1, ?2, 'payment', 'sent', 100, 2, '1',
                 'bcrt1qfixture', 'Original payment', 2)",
        params![original_txid, replacement_txid],
    )
    .unwrap();
    let mut transactions = vec![TransactionDto {
        id: replacement_txid.clone(),
        kind: "payment".to_owned(),
        direction: "sent".to_owned(),
        amount: 100,
        fee: Some(5),
        status: "confirmed".to_owned(),
        confirmations: 1,
        date: "2".to_owned(),
        block_timestamp: None,
        address: Some("bcrt1qfixture".to_owned()),
        label: "Original payment".to_owned(),
        block: Some(101),
        replaced_by: None,
        replaces: None,
        input_count: Some(1),
        output_count: Some(2),
        fee_rate: Some(2.5),
        wallet_input_amount: Some(200),
        wallet_output_amount: Some(95),
        locktime: Some(100),
        rbf: Some(true),
        rbf_history: None,
        intent_label: None,
        provenance: ProvenanceSummaryDto::unknown("funding"),
    }];

    apply_replacement_history(
        &db,
        &mut transactions,
        &label_provenance::summary_context(&db).unwrap(),
    )
    .unwrap();

    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[0].id, replacement_txid);
    assert_eq!(transactions[0].status, "confirmed");
    assert_eq!(
        transactions[0].replaces.as_deref(),
        Some(original_txid.as_str())
    );
    let history = transactions[0].rbf_history.as_ref().unwrap();
    assert_eq!(history.original_txid, original_txid);
    assert_eq!(history.replacement_txid, transactions[0].id);
    assert_eq!(history.outcome, "replacement_confirmed");
    assert_eq!(
        acceleration_label(AccelerationMethod::Rbf, &transactions[0]),
        "Original payment"
    );
    assert_eq!(
        acceleration_label(AccelerationMethod::Cpfp, &transactions[0]),
        "Fee acceleration"
    );
}

#[test]
fn replacement_history_keeps_a_canonical_original_counted_when_it_wins_the_race() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let original_txid = "11".repeat(32);
    let replacement_txid = "22".repeat(32);
    db.execute(
        "INSERT INTO groot_proposals
         (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, txid)
         VALUES ('rbf-race', 'bcrt1qfixture', 'Miner fee increase', 100, 5, 2,
                 'fixture', 'broadcast', 2, ?1)",
        params![replacement_txid],
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_accelerations
         (proposal_id, method, original_txid, replacement_txid, original_kind,
          original_direction, original_amount, original_fee, original_date,
          original_address, original_label, created_at)
         VALUES ('rbf-race', 'rbf', ?1, ?2, 'payment', 'sent', 100, 2, '1',
                 'bcrt1qfixture', 'Original payment', 2)",
        params![original_txid, replacement_txid],
    )
    .unwrap();
    let mut transactions = vec![TransactionDto {
        id: original_txid.clone(),
        kind: "payment".to_owned(),
        direction: "sent".to_owned(),
        amount: 100,
        fee: Some(2),
        status: "confirmed".to_owned(),
        confirmations: 42,
        date: "3".to_owned(),
        block_timestamp: None,
        address: Some("bcrt1qfixture".to_owned()),
        label: "Original payment".to_owned(),
        block: Some(101),
        replaced_by: None,
        replaces: None,
        input_count: Some(1),
        output_count: Some(2),
        fee_rate: Some(1.0),
        wallet_input_amount: Some(200),
        wallet_output_amount: Some(98),
        locktime: Some(100),
        rbf: Some(true),
        rbf_history: None,
        intent_label: None,
        provenance: ProvenanceSummaryDto::unknown("funding"),
    }];

    apply_replacement_history(
        &db,
        &mut transactions,
        &label_provenance::summary_context(&db).unwrap(),
    )
    .unwrap();

    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[0].id, original_txid);
    assert_eq!(transactions[0].status, "confirmed");
    assert_eq!(transactions[0].confirmations, 42);
    assert_eq!(transactions[0].block, Some(101));
    assert_eq!(transactions[0].replaced_by, None);
    assert_eq!(transactions[0].replaces, None);
    let history = transactions[0].rbf_history.as_ref().unwrap();
    assert_eq!(history.original_txid, original_txid);
    assert_eq!(history.replacement_txid, replacement_txid);
    assert_eq!(history.outcome, "original_confirmed");
}

#[test]
fn acceleration_drafts_resume_once_and_legacy_duplicates_are_cancelled() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let pending_txid = Txid::from_str(&"33".repeat(32)).unwrap();
    let completed_txid = "44".repeat(32);
    let replacement_txid = "55".repeat(32);

    for (proposal_id, status, created_at) in [
        ("older-active", "collecting", 1),
        ("newer-active", "ready", 2),
        ("completed", "broadcast", 3),
        ("stale-after-broadcast", "collecting", 4),
    ] {
        db.execute(
            "INSERT INTO groot_proposals
             (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at)
             VALUES (?1, 'bcrt1qfixture', 'Acceleration', 100, 5, 2, 'fixture', ?2, ?3)",
            params![proposal_id, status, created_at],
        )
        .unwrap();
    }
    for (proposal_id, original_txid, replacement, created_at) in [
        ("older-active", pending_txid.to_string(), None, 1),
        ("newer-active", pending_txid.to_string(), None, 2),
        (
            "completed",
            completed_txid.clone(),
            Some(replacement_txid.as_str()),
            3,
        ),
        ("stale-after-broadcast", completed_txid, None, 4),
    ] {
        db.execute(
            "INSERT INTO groot_accelerations
             (proposal_id, method, original_txid, replacement_txid, original_kind,
              original_direction, original_amount, original_fee, original_date,
              original_address, original_label, created_at)
             VALUES (?1, 'rbf', ?2, ?3, 'payment', 'sent', 100, 2, '1',
                     'bcrt1qfixture', 'Original payment', ?4)",
            params![proposal_id, original_txid, replacement, created_at],
        )
        .unwrap();
    }

    assert_eq!(
        active_acceleration_proposal_id(&db, &pending_txid, AccelerationMethod::Rbf)
            .unwrap()
            .as_deref(),
        Some("newer-active")
    );
    reconcile_active_acceleration_proposals(&db).unwrap();

    let statuses = db
        .prepare("SELECT proposal_id, status FROM groot_proposals ORDER BY proposal_id")
        .unwrap()
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(statuses.contains(&("older-active".to_owned(), "cancelled".to_owned())));
    assert!(statuses.contains(&("newer-active".to_owned(), "ready".to_owned())));
    assert!(statuses.contains(&("stale-after-broadcast".to_owned(), "cancelled".to_owned())));
    assert_eq!(
        active_acceleration_proposal_id(
            &db,
            &Txid::from_str(&"44".repeat(32)).unwrap(),
            AccelerationMethod::Rbf
        )
        .unwrap(),
        None
    );
}

#[test]
fn restart_restores_proposals_frozen_coins_and_acknowledged_notifications() {
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version, Transaction};

    let directory = std::env::temp_dir().join(format!("groot-restart-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("wallet.sqlite");
    let proposal_id = Uuid::new_v4().to_string();
    let outpoint = format!("{}:0", "11".repeat(32));
    {
        let db = Connection::open(&path).unwrap();
        init_app_schema(&db).unwrap();
        db.execute(
            "INSERT INTO groot_frozen_coins (outpoint, frozen_at) VALUES (?1, 1)",
            params![outpoint],
        )
        .unwrap();
        let psbt = Psbt::from_unsigned_tx(Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![],
            output: vec![],
        })
        .unwrap();
        persist_proposal(
            &db,
            &PaymentProposalDto {
                review_binding: "fixture-review-binding".to_owned(),
                proposal_id: proposal_id.clone(),
                recipient: "bcrt1qrestartfixture".into(),
                recipient_testnet_alias: None,
                recipient_is_wallet_owned: false,
                wallet_controlled_output_amount: None,
                recipient_derivation_paths: vec![],
                label: "Restart fixture".into(),
                labels: vec!["Restart fixture".into()],
                amount: 10,
                fee: 1,
                fee_rate: 1.0,
                total: 11,
                change: 0,
                change_addresses: vec![],
                change_testnet_aliases: vec![],
                change_derivation_paths: vec![],
                output_count: 0,
                selected_outpoints: vec![outpoint.clone()],
                inputs: vec![],
                locktime: 0,
                rbf: false,
                network: "regtest",
                selection_impact: SelectionImpactDto {
                    strategy: "balanced".into(),
                    selected_input_count: 0,
                    estimated_input_weight: 0,
                    funding_labels: vec![],
                    provenance_state: ProvenanceState::Unknown,
                    existing_cluster_count: 0,
                    new_cluster_links: 0,
                    has_unknown_provenance: true,
                    has_address_reuse: false,
                    fee_difference_vs_private: None,
                },
                acceleration: None,
            },
            &psbt,
            false,
        )
        .unwrap();
        notifications::enqueue(
            &db,
            &WalletNotification::TransactionBroadcast {
                txid: "22".repeat(32),
                balance: 99,
            },
            1,
        )
        .unwrap();
    }

    let mut restarted_db = Connection::open(&path).unwrap();
    init_app_schema(&restarted_db).unwrap();
    assert_eq!(
        frozen_outpoints(&restarted_db).unwrap()[0].to_string(),
        outpoint
    );
    assert_eq!(
        load_single_proposal(&restarted_db, &proposal_id)
            .unwrap()
            .psbt
            .unsigned_tx
            .version,
        Version::TWO
    );
    let pending = notifications::pending(&restarted_db).unwrap();
    assert_eq!(pending.len(), 1);
    notifications::acknowledge(
        &mut restarted_db,
        &pending
            .iter()
            .map(|event| event.id.clone())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(notifications::pending(&restarted_db).unwrap().is_empty());

    restarted_db
        .execute(
            "UPDATE groot_proposals SET psbt = 'corrupt' WHERE proposal_id = ?1",
            params![proposal_id],
        )
        .unwrap();
    assert_eq!(
        load_single_proposal(&restarted_db, &proposal_id)
            .unwrap_err()
            .code,
        "malformed_psbt"
    );
    drop(restarted_db);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn restart_lists_only_active_payment_proposals_newest_first() {
    let directory = std::env::temp_dir().join(format!("groot-proposal-list-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("wallet.sqlite");
    {
        let db = Connection::open(&path).unwrap();
        init_app_schema(&db).unwrap();
        for (proposal_id, status, created_at) in [
            ("older-active", "collecting", 10),
            ("already-sent", "broadcast", 30),
            ("newer-active", "ready", 20),
            ("cancelled", "cancelled", 40),
        ] {
            db.execute(
                "INSERT INTO groot_proposals
                 (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at)
                 VALUES (?1, 'bcrt1qfixture', 'Draft', 10, 1, 1, 'fixture', ?2, ?3)",
                params![proposal_id, status, created_at],
            )
            .unwrap();
        }
    }

    let restarted_db = Connection::open(&path).unwrap();
    init_app_schema(&restarted_db).unwrap();
    assert_eq!(
        active_payment_proposal_ids(&restarted_db).unwrap(),
        vec!["newer-active", "older-active"]
    );
    drop(restarted_db);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn locally_broadcast_transaction_is_pending_after_database_restart() {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
    };

    let directory = std::env::temp_dir().join(format!("groot-local-broadcast-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("wallet.sqlite");
    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let master = root_key(&mnemonic, "test passphrase").unwrap();
    let mut db = Connection::open(&path).unwrap();
    init_app_schema(&db).unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet(&mut db)
    .unwrap();
    let receive = wallet.reveal_next_address(KeychainKind::External);
    let funding = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(Txid::from_byte_array([9; 32]), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(100_000),
            script_pubkey: receive.address.script_pubkey(),
        }],
    };
    let funding_txid = funding.compute_txid();
    wallet.apply_unconfirmed_txs([(funding, 1)]);
    wallet.persist(&mut db).unwrap();
    drop(wallet);

    let outgoing = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(funding_txid, 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(99_000),
            script_pubkey: ScriptBuf::new(),
        }],
    };
    let outgoing_txid = outgoing.compute_txid();
    let mut persisted = db.transaction().unwrap();
    let mut wallet = load_wallet_transaction(&mut persisted).unwrap();
    apply_locally_broadcast_transaction(&mut wallet, &outgoing);
    wallet.persist(&mut persisted).unwrap();
    drop(wallet);
    persisted.commit().unwrap();
    drop(db);

    let mut restarted = Connection::open(&path).unwrap();
    init_app_schema(&restarted).unwrap();
    let wallet = load_wallet(&mut restarted).unwrap();
    let outgoing = wallet.get_tx(outgoing_txid).expect("outgoing transaction");
    assert!(outgoing.chain_position.is_unconfirmed());
    assert_eq!(wallet.balance().total(), Amount::ZERO);
    drop(wallet);
    drop(restarted);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn prepared_wallet_proposal_and_acceleration_roll_back_as_one_unit() {
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version, Transaction};

    let mut db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let (external, internal) = watch_templates(&mnemonic, "atomic prepare").unwrap();
    Wallet::create(external, internal)
        .network(network())
        .create_wallet(&mut db)
        .unwrap();

    let psbt = Psbt::from_unsigned_tx(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![],
        output: vec![],
    })
    .unwrap();
    let proposal = PaymentProposalDto {
        review_binding: "fixture-review-binding".to_owned(),
        proposal_id: "atomic-proposal".into(),
        recipient: "bcrt1qatomicfixture".into(),
        recipient_testnet_alias: None,
        recipient_is_wallet_owned: false,
        wallet_controlled_output_amount: None,
        recipient_derivation_paths: vec![],
        label: "Atomic fixture".into(),
        labels: vec!["Atomic fixture".into()],
        amount: 10,
        fee: 1,
        fee_rate: 1.0,
        total: 11,
        change: 0,
        change_addresses: vec![],
        change_testnet_aliases: vec![],
        change_derivation_paths: vec![],
        output_count: 0,
        selected_outpoints: vec![],
        inputs: vec![],
        locktime: 0,
        rbf: false,
        network: "regtest",
        selection_impact: SelectionImpactDto {
            strategy: "balanced".into(),
            selected_input_count: 0,
            estimated_input_weight: 0,
            funding_labels: vec![],
            provenance_state: ProvenanceState::Unknown,
            existing_cluster_count: 0,
            new_cluster_links: 0,
            has_unknown_provenance: true,
            has_address_reuse: false,
            fee_difference_vs_private: None,
        },
        acceleration: None,
    };
    let original = TransactionDto {
        id: "11".repeat(32),
        kind: "payment".into(),
        direction: "sent".into(),
        amount: 10,
        fee: Some(1),
        status: "pending".into(),
        confirmations: 0,
        date: "1".into(),
        block_timestamp: None,
        address: Some("bcrt1qoriginalfixture".into()),
        label: "Original".into(),
        block: None,
        replaced_by: None,
        replaces: None,
        input_count: Some(1),
        output_count: Some(2),
        fee_rate: Some(1.0),
        wallet_input_amount: Some(11),
        wallet_output_amount: Some(1),
        locktime: Some(0),
        rbf: Some(true),
        rbf_history: None,
        intent_label: None,
        provenance: ProvenanceSummaryDto::unknown("funding"),
    };

    let mut transaction = db.transaction().unwrap();
    let mut wallet = load_wallet_transaction(&mut transaction).unwrap();
    assert_eq!(wallet.reveal_next_address(KeychainKind::Internal).index, 0);
    persist_prepared_state(
        &mut transaction,
        &mut wallet,
        &proposal,
        &psbt,
        Some((AccelerationMethod::Rbf, &original)),
    )
    .unwrap();
    drop(wallet);
    transaction.rollback().unwrap();

    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM groot_proposals", [], |row| row
            .get::<_, u64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM groot_accelerations", [], |row| row
            .get::<_, u64>(0))
            .unwrap(),
        0
    );
    let mut reloaded = load_wallet(&mut db).unwrap();
    assert_eq!(
        reloaded.reveal_next_address(KeychainKind::Internal).index,
        0,
        "rolled-back BDK changes must not consume a change address"
    );
    drop(reloaded);

    let page_count = db
        .query_row("PRAGMA page_count", [], |row| row.get::<_, u64>(0))
        .unwrap();
    db.execute_batch(&format!("PRAGMA max_page_count = {page_count};"))
        .unwrap();
    let mut transaction = db.transaction().unwrap();
    let mut wallet = load_wallet_transaction(&mut transaction).unwrap();
    assert_eq!(wallet.reveal_next_address(KeychainKind::Internal).index, 0);
    let mut disk_full_proposal = proposal;
    disk_full_proposal.proposal_id = "disk-full-proposal".into();
    disk_full_proposal.label = "x".repeat(2 * 1024 * 1024);
    assert!(persist_prepared_state(
        &mut transaction,
        &mut wallet,
        &disk_full_proposal,
        &psbt,
        None,
    )
    .is_err());
    drop(wallet);
    drop(transaction);

    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM groot_proposals", [], |row| row
            .get::<_, u64>(0))
            .unwrap(),
        0
    );
    let mut reloaded = load_wallet(&mut db).unwrap();
    assert_eq!(
        reloaded.reveal_next_address(KeychainKind::Internal).index,
        0,
        "SQLITE_FULL must not consume a change address"
    );
}

#[test]
fn legacy_directory_migration_commits_or_rolls_back_as_a_unit() {
    let directory = std::env::temp_dir().join(format!("groot-migration-{}", Uuid::new_v4()));
    let first = directory.join("regtest-wallet");
    let second = directory.join("regtest-multisig");
    let first_destination = directory.join("wallets/one");
    let second_destination = directory.join("wallets/two");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    fs::create_dir_all(directory.join("wallets")).unwrap();
    let moves = vec![
        (first.clone(), first_destination.clone()),
        (second.clone(), second_destination.clone()),
    ];
    let error = migrate_directories_with_rollback(&moves, || {
        Err(api_error(
            "internal_error",
            "simulated registry interruption",
        ))
    })
    .unwrap_err();
    assert_eq!(error.code, "internal_error");
    assert!(first.exists() && second.exists());
    assert!(!first_destination.exists() && !second_destination.exists());

    migrate_directories_with_rollback(&moves, || Ok(())).unwrap();
    assert!(!first.exists() && !second.exists());
    assert!(first_destination.exists() && second_destination.exists());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn wallet_directory_deletion_is_idempotent_and_rejects_non_directories() {
    let root = std::env::temp_dir().join(format!("groot-delete-test-{}", Uuid::new_v4()));
    let wallet = root.join("wallet");
    fs::create_dir_all(&wallet).unwrap();
    fs::write(wallet.join("secret.json"), b"encrypted").unwrap();
    delete_wallet_directory(&wallet).unwrap();
    assert!(!wallet.exists());
    delete_wallet_directory(&wallet).unwrap();
    let file = root.join("not-a-wallet");
    fs::write(&file, b"keep").unwrap();
    assert_eq!(
        delete_wallet_directory(&file).unwrap_err().code,
        "internal_error"
    );
    assert!(file.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn public_backup_filename_is_bounded_and_has_an_interoperable_extension() {
    assert_eq!(
        validate_public_backup_filename("wallet.bsms").unwrap(),
        "wallet.bsms"
    );
    assert_eq!(
        validate_public_backup_filename("wallet.json").unwrap(),
        "wallet.json"
    );
    assert_eq!(
        validate_public_backup_filename("wallet.txt").unwrap(),
        "wallet.txt"
    );
    for invalid in [
        "",
        "wallet.pdf",
        "../wallet.json",
        "folder/wallet.bsms",
        "wallet.json\0extra",
    ] {
        assert_eq!(
            validate_public_backup_filename(invalid).unwrap_err().code,
            "invalid_backup"
        );
    }
    assert_eq!(
        validate_public_backup_filename(&format!("{}.json", "a".repeat(129)))
            .unwrap_err()
            .code,
        "invalid_backup"
    );
}

#[cfg(unix)]
#[test]
fn public_exports_replace_symlinks_without_writing_through_them() {
    let root = std::env::temp_dir().join(format!("groot-export-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let target = root.join("target.txt");
    let export = root.join("wallet.txt");
    fs::write(&target, b"keep").unwrap();
    std::os::unix::fs::symlink(&target, &export).unwrap();

    write_public_export(&export, b"public backup").unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"keep");
    assert_eq!(fs::read(&export).unwrap(), b"public backup");
    assert!(!fs::symlink_metadata(&export)
        .unwrap()
        .file_type()
        .is_symlink());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn public_exports_atomically_replace_regular_files_with_owner_only_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("groot-export-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let export = root.join("wallet.txt");
    fs::write(&export, b"old backup").unwrap();
    fs::set_permissions(&export, fs::Permissions::from_mode(0o644)).unwrap();

    write_public_export(&export, b"replacement backup").unwrap();

    let metadata = fs::symlink_metadata(&export).unwrap();
    assert!(metadata.is_file());
    assert!(!metadata.file_type().is_symlink());
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::read(&export).unwrap(), b"replacement backup");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn external_signer_json_backup_is_directly_importable() {
    let secp = Secp256k1::new();
    let path = DerivationPath::from_str(singlesig_account_path()).unwrap();
    let master = Xpriv::new_master(NetworkKind::Test, &[42_u8; 32]).unwrap();
    let account = master.derive_priv(&secp, &path).unwrap();
    let signer = ExternalSignerInput {
        label: "Ledger".to_owned(),
        fingerprint: master.fingerprint(&secp).to_string(),
        xpub: Xpub::from_priv(&secp, &account).to_string(),
        derivation_path: singlesig_account_path().to_owned(),
        source: SignerSource::Usb,
        device_type: Some("ledger".to_owned()),
    };
    let expected = external_signer::descriptors(&signer).unwrap();
    let backup = external_signer_backup(expected.0.clone()).unwrap();
    let recovered =
        external_signer::parse_import(&backup.content, "Recovered", SignerSource::File).unwrap();
    assert_eq!(backup.descriptor, expected.0);
    assert_eq!(external_signer::descriptors(&recovered).unwrap(), expected);
    assert!(!backup.content.contains("prv"));
}

#[test]
fn external_signer_command_rejects_oversized_json_before_network_parsing() {
    let oversized = format!(
        "{{\"version\":1,\"network\":\"{}\",\"descriptor\":\"{}\"}}",
        network_name(),
        "x".repeat(external_signer::MAX_IMPORT_BYTES)
    );
    let error = external_signer_parse_import(oversized, "Signer".to_owned(), SignerSource::File)
        .unwrap_err();
    assert_eq!(error.code, "import_too_large");
}

#[test]
fn protected_rpc_password_is_bound_to_the_complete_node_config() {
    let config = CoreNodeConfig {
        backend: ChainBackend::RemoteCore {
            url: "https://node.example:8332".to_owned(),
        },
        auth: RpcAuthMode::UserPass,
        username: Some("groot".to_owned()),
        tor_proxy: None,
    };
    let encoded = serde_json::to_vec(&ProtectedNodeAuthRef {
        version: PROTECTED_NODE_AUTH_VERSION,
        config: &config,
        password: "secret",
    })
    .unwrap();
    let decoded = decode_protected_node_auth(&encoded, &config)
        .unwrap()
        .unwrap();
    assert_eq!(decoded.password, "secret");

    let mut tampered = config.clone();
    tampered.backend = ChainBackend::RemoteCore {
        url: "https://attacker.example:8332".to_owned(),
    };
    let error = match decode_protected_node_auth(&encoded, &tampered) {
        Err(error) => error,
        Ok(_) => panic!("tampered node config must be rejected"),
    };
    assert_eq!(error.code, "invalid_node_config");
    assert!(
        decode_protected_node_auth(b"legacy plaintext password", &config)
            .unwrap()
            .is_none()
    );
}

#[test]
fn restored_mainnet_node_auth_requires_fresh_verification_before_database_open() {
    let config = CoreNodeConfig {
        backend: ChainBackend::LocalCore {
            url: "http://127.0.0.1:8332".to_owned(),
        },
        auth: RpcAuthMode::UserPass,
        username: Some("groot".to_owned()),
        tor_proxy: None,
    };
    let mut session = NodeAuthSession {
        identity: Uuid::new_v4(),
        config: config.clone(),
        password: Zeroizing::new("secret".to_owned()),
        mainnet_node_verified: false,
    };
    assert!(!node_auth_session_allows_database_open(&session, &config));

    session.mainnet_node_verified = true;
    assert!(node_auth_session_allows_database_open(&session, &config));

    let mut changed = config.clone();
    changed.username = Some("other".to_owned());
    assert!(!node_auth_session_allows_database_open(&session, &changed));
}

#[test]
fn authentication_database_permit_is_short_lived_and_does_not_require_node_admission() {
    let permit = authentication_database_open_permit().unwrap();
    validate_authentication_database_open_permit(&permit).unwrap();

    let directory = std::env::temp_dir().join(format!("groot-auth-db-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("wallet.sqlite");
    let wallet_db = open_wallet_database(&path, &database_open_permit_for_test()).unwrap();
    wallet_db
        .execute_batch(
            "CREATE TABLE groot_auth_throttle (
                singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
                failures INTEGER NOT NULL CHECK(failures >= 0),
                retry_at INTEGER NOT NULL CHECK(retry_at >= 0)
            );",
        )
        .unwrap();
    drop(wallet_db);
    let auth_db = open_authentication_database(&path, &permit).unwrap();
    assert_eq!(load_auth_throttle(&auth_db).unwrap().snapshot(), (0, 0));
    drop(auth_db);
    fs::remove_dir_all(directory).unwrap();

    let expired = AuthenticationDatabaseOpenPermit {
        issued_at: Instant::now() - MAINNET_NODE_ADMISSION_LIFETIME - Duration::from_secs(1),
    };
    assert_eq!(
        validate_authentication_database_open_permit(&expired)
            .unwrap_err()
            .code,
        "internal_error"
    );
}

#[test]
fn psbt_filename_is_bounded_and_cannot_escape_the_save_location() {
    assert_eq!(
        validate_psbt_filename("payment.psbt").unwrap(),
        "payment.psbt"
    );
    for invalid in [
        "",
        "payment.txt",
        "../payment.psbt",
        "folder/payment.psbt",
        "payment.psbt\0extra",
    ] {
        assert_eq!(
            validate_psbt_filename(invalid).unwrap_err().code,
            "invalid_backup"
        );
    }
    assert_eq!(
        validate_psbt_filename(&format!("{}.psbt", "a".repeat(129)))
            .unwrap_err()
            .code,
        "invalid_backup"
    );
}

#[test]
fn policy_readiness_is_limited_to_devices_with_interactive_registration() {
    for supported in ["ledger", "bitbox02", "jade"] {
        assert!(records_interactive_policy_verification(supported));
    }
    for other in ["coldcard", "trezor", "keepkey", "passport"] {
        assert!(!records_interactive_policy_verification(other));
    }
    assert!(require_matching_policy_device_type(Some("ledger"), "ledger").is_ok());
    assert_eq!(
        require_matching_policy_device_type(Some("ledger"), "bitbox02")
            .unwrap_err()
            .code,
        "unknown_signer"
    );
    assert!(require_matching_policy_device_type(None, "jade").is_ok());
}

#[test]
fn bitbox_policy_address_reports_a_safe_account_name_conflict() {
    let conflict = hardware_commands::bitbox_policy_address_error(
        "bitbox02",
        Some(-13),
        Some(
            "A multisig account configuration with this name already exists.\nChoose another name.",
        ),
    )
    .unwrap();
    assert_eq!(conflict.code, "hardware_policy_name_conflict");
    assert!(conflict.message.contains("new unique name"));
    assert!(hardware_commands::bitbox_policy_address_error(
        "bitbox02",
        Some(-14),
        Some("same text")
    )
    .is_none());
    assert!(
        hardware_commands::bitbox_policy_address_error("jade", Some(-13), Some("same text"))
            .is_none()
    );
}

#[test]
fn signer_policy_verification_keeps_latest_evidence_per_fingerprint() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let identity = VerifiedHardwareIdentity {
        device_type: "ledger".to_owned(),
        fingerprint: "a1b2c3d4".to_owned(),
    };
    record_signer_policy_verification(&db, &identity, "tb1qfirst").unwrap();
    record_signer_policy_verification(&db, &identity, "tb1qlatest").unwrap();
    let rows = signer_policy_verification_rows(&db).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].signer_fingerprint, "a1b2c3d4");
    assert_eq!(rows[0].displayed_address.as_deref(), Some("tb1qlatest"));
    assert_eq!(rows[0].scope, "policy_and_address");
    assert!(has_signer_policy_verification(&rows, &identity));
    assert!(!has_signer_policy_verification(
        &rows,
        &VerifiedHardwareIdentity {
            device_type: "bitbox02".to_owned(),
            fingerprint: identity.fingerprint,
        }
    ));
}

#[test]
fn coldcard_policy_acknowledgement_is_distinct_from_address_evidence() {
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    db.execute(
        "INSERT INTO groot_signer_policy_acknowledgements
            (signer_fingerprint, device_type, scope, acknowledged_at)
         VALUES ('f00dbabe', 'coldcard', 'policy_file_acknowledgement', 42)",
        [],
    )
    .unwrap();
    let identity = VerifiedHardwareIdentity {
        device_type: "coldcard".to_owned(),
        fingerprint: "f00dbabe".to_owned(),
    };
    let rows = signer_policy_verification_rows(&db).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].scope, "policy_file_acknowledgement");
    assert_eq!(rows[0].displayed_address, None);
    assert!(has_coldcard_policy_acknowledgement(&rows, &identity));
    assert!(!has_signer_policy_verification(&rows, &identity));
}

#[test]
fn mainnet_receive_requires_a_verified_spendable_quorum_and_coldcard_import() {
    let mut wallet = descriptor_backup().wallet;
    wallet.cosigners[0].device_type = Some("ledger".to_owned());
    wallet.cosigners[1].device_type = Some("bitbox02".to_owned());
    wallet.cosigners[2].device_type = Some("coldcard".to_owned());
    wallet.cosigners[3].device_type = Some("jade".to_owned());
    let first_address = first_multisig_address(&wallet).unwrap();
    let evidence = |index: usize, address: &str| SignerPolicyVerificationDto {
        signer_fingerprint: wallet.cosigners[index].fingerprint.clone(),
        device_type: wallet.cosigners[index].device_type.clone().unwrap(),
        verified_at: "1".to_owned(),
        scope: "policy_and_address",
        displayed_address: Some(address.to_owned()),
    };
    let coldcard_import = SignerPolicyVerificationDto {
        signer_fingerprint: wallet.cosigners[2].fingerprint.clone(),
        device_type: "coldcard".to_owned(),
        verified_at: "1".to_owned(),
        scope: "policy_file_acknowledgement",
        displayed_address: None,
    };
    assert!(require_multisig_receive_readiness(Network::Regtest, &wallet, &[]).is_ok());
    assert!(require_multisig_receive_readiness(Network::Bitcoin, &wallet, &[]).is_err());
    assert!(require_multisig_receive_readiness(
        Network::Bitcoin,
        &wallet,
        &[evidence(0, &first_address), coldcard_import.clone()]
    )
    .is_err());
    assert!(require_multisig_receive_readiness(
        Network::Bitcoin,
        &wallet,
        &[evidence(0, &first_address), evidence(1, &first_address)]
    )
    .is_err());
    assert!(require_multisig_receive_readiness(
        Network::Bitcoin,
        &wallet,
        &[
            evidence(0, &first_address),
            evidence(1, &first_address),
            coldcard_import.clone()
        ]
    )
    .is_err());
    assert!(require_multisig_receive_readiness(
        Network::Bitcoin,
        &wallet,
        &[
            evidence(0, &first_address),
            evidence(1, &first_address),
            evidence(3, &first_address),
            coldcard_import.clone()
        ]
    )
    .is_ok());
    assert!(require_multisig_receive_readiness(
        Network::Bitcoin,
        &wallet,
        &[
            evidence(0, &first_address),
            evidence(1, "bc1qwrong"),
            coldcard_import
        ]
    )
    .is_err());
}

#[test]
fn coldcard_policy_acknowledgement_accepts_recognized_and_legacy_file_imports() {
    let signer = |source, device_type: Option<&str>| CosignerInput {
        id: "signer".to_owned(),
        label: "Coldcard MK4".to_owned(),
        fingerprint: "f00dbabe".to_owned(),
        xpub: "tpub-public".to_owned(),
        derivation_path: multisig_account_path().to_owned(),
        source,
        device_type: device_type.map(str::to_owned),
    };

    assert!(supports_coldcard_policy_acknowledgement(&signer(
        CosignerSource::File,
        Some("coldcard")
    )));
    assert!(supports_coldcard_policy_acknowledgement(&signer(
        CosignerSource::File,
        None
    )));
    assert!(!supports_coldcard_policy_acknowledgement(&signer(
        CosignerSource::Usb,
        Some("ledger")
    )));
}

#[test]
fn deletion_requires_keys_and_separate_software_passphrase_backups() {
    for kind in [
        WalletKind::SingleKey,
        WalletKind::WatchOnly,
        WalletKind::Multisig,
    ] {
        assert_eq!(
            validate_wallet_deletion_backup(kind.clone(), true, 0, false, true)
                .unwrap_err()
                .code,
            "backup_mismatch"
        );
        assert!(validate_wallet_deletion_backup(kind, true, 0, true, true).is_ok());
    }
    assert_eq!(
        validate_wallet_deletion_backup(WalletKind::SingleKey, true, 0, true, false)
            .unwrap_err()
            .code,
        "backup_mismatch"
    );
    assert!(validate_wallet_deletion_backup(WalletKind::SingleKey, false, 0, true, true).is_ok());
    assert_eq!(
        validate_wallet_deletion_backup(WalletKind::SingleKey, false, 1, true, true)
            .unwrap_err()
            .code,
        "backup_mismatch"
    );
    assert!(validate_wallet_deletion_backup(WalletKind::SingleKey, true, 1, true, true).is_ok());
}

#[test]
fn mobile_key_operations_fail_closed_without_affecting_desktop() {
    assert!(validate_key_operation_platform(false).is_ok());
    let error = validate_key_operation_platform(true).unwrap_err();
    assert_eq!(error.code, "mobile_operation_unavailable");
    assert!(error.existing_wallet_id.is_none());
    assert!(error.details.is_none());
}

#[test]
fn software_mobile_capability_is_explicitly_ios_testnet4_only() {
    for network in ["regtest", "signet", "testnet4", "mainnet", "multi"] {
        assert!(validate_software_key_platform(false, false, network).is_ok());
        assert_eq!(
            validate_software_key_platform(true, false, network).is_ok(),
            network == "testnet4"
        );
        assert!(validate_software_key_platform(false, true, network).is_err());
    }
}

#[test]
fn mobile_key_operation_guards_precede_command_work() {
    for (source, names) in [
        (
            include_str!("profile_commands.rs"),
            vec![
                "wallet_generate_mnemonic",
                "wallet_create",
                "wallet_recover",
                "wallet_verify_backup",
                "wallet_reveal_and_verify_backup",
            ],
        ),
        (
            include_str!("transaction_commands.rs"),
            vec!["tx_sign_and_broadcast"],
        ),
        (
            include_str!("multisig_proposal_commands.rs"),
            vec!["hardware_sign_multisig", "multisig_proposal_broadcast"],
        ),
        (
            include_str!("hardware_commands.rs"),
            vec![
                "hardware_sign_external",
                "external_signer_proposal_broadcast",
            ],
        ),
    ] {
        for name in names {
            let function = source.split(&format!("fn {name}(")).nth(1).unwrap();
            let body = function.split_once('{').unwrap().1.trim_start();
            let body = body
                .strip_prefix("let credential = Zeroizing::new(credential);")
                .unwrap_or(body)
                .trim_start();
            assert!(
                body.starts_with("require_desktop_key_operation()?;")
                    || body.starts_with("require_software_key_operation()?;"),
                "{name} must reject mobile before performing work"
            );
        }
    }
}

#[test]
fn accepted_broadcast_preserves_txid_after_sqlite_failure_without_a_false_snapshot() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE recording(value INTEGER); CREATE TRIGGER reject_recording BEFORE INSERT ON recording BEGIN SELECT RAISE(ABORT, 'synthetic storage failure'); END;").unwrap();
    let txid = Txid::from_byte_array([42; 32]);
    let outcome = accepted_broadcast_result(txid, || {
        let transaction = db.transaction().map_err(internal)?;
        transaction
            .execute("INSERT INTO recording VALUES(1)", [])
            .map_err(internal)?;
        Err(internal("unreachable after injected failure"))
    });
    assert_eq!(outcome.txid, txid.to_string());
    assert!(outcome.snapshot.is_none());
    assert!(outcome.persistence_pending && outcome.sync_pending);
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM recording", [], |row| row
            .get::<_, u64>(0))
            .unwrap(),
        0
    );
    let encoded = serde_json::to_value(outcome).unwrap();
    assert!(encoded["snapshot"].is_null());
    assert_eq!(encoded["persistencePending"], true);
}

#[test]
fn accepted_broadcast_distinguishes_committed_state_from_a_later_sync_failure() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(71, 72, 73);
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let snapshot = snapshot_from(&wallet, &db, None, false, None).unwrap();
    let outcome = accepted_broadcast_result(txid, || Ok((snapshot, true)));
    assert!(outcome.snapshot.is_some());
    assert!(outcome.sync_pending);
    assert!(!outcome.persistence_pending);
}

#[test]
fn sync_reconciles_only_exact_observed_proposals_atomically_and_after_reopen() {
    let path =
        std::env::temp_dir().join(format!("groot-broadcast-repair-{}.sqlite", Uuid::new_v4()));
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(74, 75, 76);
    let observed = wallet.get_tx(txid).unwrap().tx_node.tx.as_ref().clone();
    let psbt = Psbt::from_unsigned_tx(observed).unwrap();
    let mut other = psbt.clone();
    other.unsigned_tx.output[0].value = Amount::from_sat(123);
    let mut db = Connection::open(&path).unwrap();
    init_app_schema(&db).unwrap();
    for (id, psbt, status) in [
        ("accepted", &psbt, "ready"),
        ("foreign", &other, "collecting"),
        ("cancelled", &psbt, "cancelled"),
    ] {
        db.execute("INSERT INTO groot_proposals (proposal_id,recipient,label,amount,fee,fee_rate,psbt,status,created_at) VALUES(?1,'synthetic','Synthetic',1,1,1,?2,?3,1)", params![id, encode_psbt(psbt), status]).unwrap();
    }
    label_provenance::assign_labels(
        &db,
        &["Synthetic intent".to_owned()],
        LabelOrigin::Payment,
        "transaction_intent",
        "accepted",
        1,
    )
    .unwrap();
    db.execute("INSERT INTO groot_accelerations (proposal_id, method, original_txid, original_kind, original_direction, original_amount, original_date, original_label, created_at) VALUES('accepted','cpfp',?1,'payment','sent',1,'1','Synthetic',1)", [Txid::from_byte_array([77;32]).to_string()]).unwrap();
    db.execute_batch("CREATE TRIGGER fail_notification BEFORE INSERT ON groot_notifications BEGIN SELECT RAISE(ABORT, 'synthetic write failure'); END;").unwrap();
    {
        let transaction = db.transaction().unwrap();
        let repaired = reconcile_broadcast_proposals(&wallet, &transaction).unwrap();
        assert_eq!(repaired, [txid]);
        assert!(enqueue_reconciled_broadcasts(&transaction, &repaired, 0).is_err());
        // The actual notification write failed after proposal/label changes.
        // Drop and reopen before retry, preserving the accepted transaction.
    }
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    db.execute_batch("DROP TRIGGER fail_notification;").unwrap();
    assert_eq!(
        db.query_row(
            "SELECT status FROM groot_proposals WHERE proposal_id='accepted'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "ready"
    );
    assert!(notifications::pending(&db).unwrap().is_empty());
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM groot_label_assignments WHERE subject_kind='transaction'",
            [],
            |r| r.get::<_, u64>(0)
        )
        .unwrap(),
        0
    );
    assert!(db
        .query_row(
            "SELECT replacement_txid FROM groot_accelerations WHERE proposal_id='accepted'",
            [],
            |r| r.get::<_, Option<String>>(0)
        )
        .unwrap()
        .is_none());
    {
        let transaction = db.transaction().unwrap();
        let repaired = reconcile_broadcast_proposals(&wallet, &transaction).unwrap();
        enqueue_reconciled_broadcasts(&transaction, &repaired, 0).unwrap();
        transaction.commit().unwrap();
    }
    drop(db);
    let db = Connection::open(&path).unwrap();
    assert!(reconcile_broadcast_proposals(&wallet, &db)
        .unwrap()
        .is_empty());
    assert_eq!(notifications::pending(&db).unwrap().len(), 1);
    assert_eq!(db.query_row("SELECT COUNT(*) FROM groot_label_assignments WHERE subject_kind='transaction' AND subject_id=?1", [txid.to_string()], |r| r.get::<_, u64>(0)).unwrap(), 1);
    assert_eq!(
        db.query_row(
            "SELECT replacement_txid FROM groot_accelerations WHERE proposal_id='accepted'",
            [],
            |r| r.get::<_, Option<String>>(0)
        )
        .unwrap(),
        None
    );
    for (id, status) in [
        ("accepted", "broadcast"),
        ("foreign", "collecting"),
        ("cancelled", "cancelled"),
    ] {
        assert_eq!(
            db.query_row(
                "SELECT status FROM groot_proposals WHERE proposal_id=?1",
                [id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            status
        );
    }
    drop(db);
    fs::remove_file(path).unwrap();
}

#[test]
fn release_spend_errors_explain_each_policy_rejection() {
    use crate::release_policy::ReleasePolicyError;
    let cases = [
        (ReleasePolicyError::MainnetDisabled, "Mainnet payments are unavailable in this build. Use a mainnet-enabled Groot release."),
        (ReleasePolicyError::BackendAdmissionRequired, "Connect and verify a Bitcoin Core node before making a mainnet payment."),
        (ReleasePolicyError::WrongGenesis, "The connected node is on another Bitcoin network. Check the connection in Settings."),
        (ReleasePolicyError::UnsupportedBackend, "This node connection cannot be used for mainnet payments. Choose a supported Bitcoin Core connection in Settings."),
        (ReleasePolicyError::InvalidAmount, "Amount must be greater than zero."),
        (ReleasePolicyError::AmountOutOfRange, "The payment amount plus fee exceeds Bitcoin's maximum supply."),
        (ReleasePolicyError::InvalidFeeChild, "A fee acceleration child must pay only an address owned by this wallet."),
        (ReleasePolicyError::FeeCapExceeded, "The network fee exceeds Groot's mainnet limit of 100,000 sats. Lower the fee rate and try again."),
        (ReleasePolicyError::BatchSpendingDisabled, "Mainnet payments support one recipient at a time."),
        (ReleasePolicyError::UnsupportedWalletPolicy, "This wallet policy is not supported for mainnet payments."),
    ];
    for (reason, message) in cases {
        let error = release_spend_api_error(reason);
        assert_eq!(error.code, "invalid_amount");
        assert_eq!(error.message, message);
    }
}

fn continuity_test_metadata(family: bool) -> MultisigWalletDto {
    let template = if family {
        RecoveryTemplate::FamilyContinuityV1 {
            parents: SpendingPath::new(2, ["key-1", "key-2"]),
            child_assistance: SpendingPath::new(1, ["key-3", "key-4"]),
            child_inheritance: SpendingPath::new(2, ["key-5", "key-6"]),
            executor_signer_id: "key-7".to_owned(),
        }
    } else {
        RecoveryTemplate::PartnerContinuityV1 {
            owner: SpendingPath::new(2, ["key-1", "key-2", "key-3"]),
            partner: SpendingPath::new(2, ["key-4", "key-5"]),
            estate: SpendingPath::new(2, ["key-6", "key-7", "key-8"]),
        }
    };
    let mut metadata = descriptor_backup_with_signers(if family { 7 } else { 8 }).wallet;
    let analysis = analyze_template(&template, &metadata.cosigners).unwrap();
    metadata.external_descriptor = analysis.external_descriptor;
    metadata.internal_descriptor = analysis.internal_descriptor;
    metadata.spending_paths = analysis.paths;
    metadata.policy_type = recovery_policy_type(&template).to_owned();
    metadata.recovery_template = Some(template);
    metadata
}

fn operation_policy_test_metadata() -> MultisigWalletDto {
    let mut metadata = descriptor_backup_with_signers(4).wallet;
    let template = RecoveryTemplate::Recovery {
        immediate: SpendingPath::new(2, ["key-1", "key-2", "key-3"]),
        recovery: TimedSpendingPath::new(4_320, 1, ["key-4"]),
    };
    let analysis = analyze_template(&template, &metadata.cosigners).unwrap();
    metadata.external_descriptor = analysis.external_descriptor;
    metadata.internal_descriptor = analysis.internal_descriptor;
    metadata.spending_paths = analysis.paths;
    metadata.policy_type = "recovery".to_owned();
    metadata.recovery_template = Some(template);
    metadata
}

#[test]
fn multisig_operation_policy_is_lazy_and_ends_with_its_operation() {
    let ordinary = descriptor_backup().wallet;
    let before = analysis_call_count();
    assert!(MultisigOperationPolicy::new(&ordinary)
        .analysis()
        .unwrap()
        .is_none());
    assert_eq!(analysis_call_count(), before);

    let metadata = operation_policy_test_metadata();
    {
        let policy = MultisigOperationPolicy::new(&metadata);
        assert_eq!(analysis_call_count(), before);
        let first = policy.analysis().unwrap().unwrap();
        let second = policy.analysis().unwrap().unwrap();
        assert!(std::ptr::eq(first, second));
        assert_eq!(analysis_call_count(), before + 1);
        let definitions = policy_path_definitions(&metadata, first).unwrap();
        let delay = first.paths[1].available_after_blocks;
        for (age, recent, frozen, available) in [
            (Some(delay - 1), true, false, false),
            (Some(delay), true, false, true),
            (Some(delay), false, false, false),
            (Some(delay), true, true, false),
            (None, true, false, false),
        ] {
            let detail = path_details(&metadata, first, 1, age, recent, frozen).unwrap();
            assert_eq!(detail.available, available);
        }
        assert_eq!(definitions.len(), 2);
        assert_eq!(analysis_call_count(), before + 1);
    }
    let next = MultisigOperationPolicy::new(&metadata);
    next.analysis().unwrap();
    assert_eq!(analysis_call_count(), before + 2);
}

#[test]
fn multisig_operation_policy_revalidates_new_metadata_and_never_reuses_a_failure() {
    let original = operation_policy_test_metadata();
    MultisigOperationPolicy::new(&original).analysis().unwrap();
    let mut changed = Vec::new();
    let mut external = original.clone();
    external.external_descriptor.push(' ');
    changed.push(external);
    let mut internal = original.clone();
    internal.internal_descriptor.push(' ');
    changed.push(internal);
    let mut path = original.clone();
    path.spending_paths[1].available_after_blocks += 1;
    changed.push(path);
    let mut signer = original.clone();
    signer.cosigners[0].xpub = "not-an-extended-key".to_owned();
    changed.push(signer);
    let mut template = original.clone();
    if let Some(RecoveryTemplate::Recovery { recovery, .. }) = template.recovery_template.as_mut() {
        recovery.available_after_blocks += 1;
    }
    changed.push(template);
    let mut legacy = original.clone();
    legacy.policy_type = "inheritance".to_owned();
    changed.push(legacy);
    for metadata in changed {
        let policy = MultisigOperationPolicy::new(&metadata);
        let before = analysis_call_count();
        assert!(policy.analysis().is_err());
        assert!(policy.analysis().is_err());
        assert_eq!(analysis_call_count(), before + 2);
    }
    let policy = MultisigOperationPolicy::new(&original);
    let wrong = if network() == Network::Bitcoin {
        Network::Regtest
    } else {
        Network::Bitcoin
    };
    assert_eq!(
        policy.require_network(wrong).unwrap_err().code,
        "wrong_network"
    );
    policy.require_network(network()).unwrap();
    policy.analysis().unwrap();
}

#[test]
fn multisig_operation_policy_rereads_proposal_path_and_psbt_between_checks() {
    let metadata = continuity_test_metadata(true);
    let policy = MultisigOperationPolicy::new(&metadata);
    let before = analysis_call_count();
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let primary = proposal_signing_context_with_policy(&db, &policy, "changing").unwrap();
    assert_eq!(primary.path_index, Some(0));
    let analysis = policy.analysis().unwrap().unwrap();
    let mut psbt = Psbt::from_unsigned_tx(Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            sequence: Sequence(analysis.paths[1].available_after_blocks),
            ..Default::default()
        }],
        output: vec![],
    })
    .unwrap();
    db.execute("INSERT INTO groot_proposals (proposal_id,recipient,label,amount,fee,fee_rate,psbt,status,created_at) VALUES('changing','synthetic','Scoped policy',1,1,1,?1,'collecting',1)", [encode_psbt(&psbt)]).unwrap();
    db.execute("INSERT INTO groot_proposal_spend_paths(proposal_id,spend_path) VALUES('changing','delayed')", []).unwrap();
    assert_eq!(
        proposal_signing_context_with_policy(&db, &policy, "changing")
            .unwrap()
            .path_index,
        Some(1)
    );
    psbt.unsigned_tx.input[0].sequence = Sequence(analysis.paths[2].available_after_blocks);
    db.execute(
        "UPDATE groot_proposals SET psbt=?1 WHERE proposal_id='changing'",
        [encode_psbt(&psbt)],
    )
    .unwrap();
    let changed = proposal_signing_context_with_policy(&db, &policy, "changing").unwrap();
    assert_eq!(changed.path_index, Some(2));
    assert_eq!(changed.required, analysis.paths[2].threshold);
    psbt.unsigned_tx.input[0].sequence = Sequence::ENABLE_RBF_NO_LOCKTIME;
    let corrupt = encode_psbt(&psbt);
    db.execute(
        "UPDATE groot_proposals SET psbt=?1 WHERE proposal_id='changing'",
        [&corrupt],
    )
    .unwrap();
    assert_eq!(
        proposal_signing_context_with_policy(&db, &policy, "changing")
            .unwrap_err()
            .code,
        "proposal_mismatch"
    );
    assert_eq!(
        db.query_row(
            "SELECT psbt FROM groot_proposals WHERE proposal_id='changing'",
            [],
            |row| row.get::<_, String>(0)
        )
        .unwrap(),
        corrupt
    );
    assert_eq!(analysis_call_count(), before + 1);
}

#[test]
fn every_named_continuity_path_selects_its_exact_csv_and_preserves_roles() {
    for family in [false, true] {
        let metadata = continuity_test_metadata(family);
        let wallet = Wallet::create(
            metadata.external_descriptor.clone(),
            metadata.internal_descriptor.clone(),
        )
        .network(network())
        .create_wallet_no_persist()
        .unwrap();
        let analysis = verified_analysis(&metadata).unwrap();
        for (index, path) in analysis.paths.iter().enumerate() {
            for (keychain, selected) in named_policy_paths(&wallet, &metadata, index).unwrap() {
                let policy = wallet.policies(keychain).unwrap().unwrap();
                let condition = policy.get_condition(&selected).unwrap();
                assert_eq!(
                    condition
                        .csv
                        .map(|value| value.to_consensus_u32())
                        .unwrap_or(0),
                    path.available_after_blocks
                );
            }
            if index == 0 {
                continue;
            }
            for (age, available) in [
                (path.available_after_blocks - 1, false),
                (path.available_after_blocks, true),
                (path.available_after_blocks + 1, true),
            ] {
                let details =
                    path_details(&metadata, &analysis, index, Some(age), true, false).unwrap();
                assert_eq!(details.available, available);
                assert_eq!(details.required, path.threshold);
            }
            assert!(
                !path_details(
                    &metadata,
                    &analysis,
                    index,
                    Some(path.available_after_blocks),
                    false,
                    false
                )
                .unwrap()
                .available
            );
            assert!(
                !path_details(
                    &metadata,
                    &analysis,
                    index,
                    Some(path.available_after_blocks),
                    true,
                    true
                )
                .unwrap()
                .available
            );
            assert!(
                !path_details(&metadata, &analysis, index, None, true, false)
                    .unwrap()
                    .available
            );
        }
    }
}

#[test]
fn named_continuity_paths_resume_from_existing_psbt_and_reject_sequence_substitution() {
    for family in [false, true] {
        let metadata = continuity_test_metadata(family);
        let analysis = verified_analysis(&metadata).unwrap();
        for (index, path) in analysis.paths.iter().enumerate().skip(1) {
            let transaction = Transaction {
                version: Version::TWO,
                lock_time: LockTime::ZERO,
                input: vec![TxIn {
                    previous_output: OutPoint::null(),
                    script_sig: ScriptBuf::new(),
                    sequence: Sequence(path.available_after_blocks),
                    witness: Witness::new(),
                }],
                output: vec![],
            };
            let mut psbt = Psbt::from_unsigned_tx(transaction).unwrap();
            assert_eq!(selected_delayed_index(&analysis, &psbt).unwrap(), index);
            let reopened = decode_psbt(&encode_psbt(&psbt)).unwrap();
            assert_eq!(selected_delayed_index(&analysis, &reopened).unwrap(), index);
            let db = Connection::open_in_memory().unwrap();
            init_app_schema(&db).unwrap();
            db.execute("INSERT INTO groot_proposals (proposal_id,recipient,label,amount,fee,fee_rate,psbt,status,created_at) VALUES('named','synthetic','Test',1,1,1,?1,'collecting',1)", [encode_psbt(&psbt)]).unwrap();
            db.execute("INSERT INTO groot_proposal_spend_paths(proposal_id,spend_path) VALUES('named','delayed')", []).unwrap();
            let context = proposal_signing_context(&db, &metadata, "named").unwrap();
            assert_eq!(context.path_index, Some(index));
            assert_eq!(context.required, path.threshold);
            assert_eq!(context.fingerprint_strings.len(), path.signer_ids.len());
            psbt.unsigned_tx.input[0].sequence = Sequence::ENABLE_RBF_NO_LOCKTIME;
            assert!(selected_delayed_index(&analysis, &psbt).is_err());
            psbt.unsigned_tx.input[0].sequence = Sequence(path.available_after_blocks | (1 << 22));
            assert!(selected_delayed_index(&analysis, &psbt).is_err());
        }
    }
}

#[test]
fn family_assistance_requires_a_parent_and_an_assistance_role() {
    let metadata = continuity_test_metadata(true);
    let fp = |index: usize| {
        metadata
            .cosigners
            .iter()
            .find(|key| key.id == format!("key-{}", index + 1))
            .unwrap()
            .fingerprint
            .clone()
    };
    assert!(!path_signature_quorum(&metadata, 1, &[fp(2), fp(3)]));
    assert!(!path_signature_quorum(&metadata, 1, &[fp(0), fp(1)]));
    for parent in [0, 1] {
        for child in [2, 3] {
            assert!(path_signature_quorum(
                &metadata,
                1,
                &[fp(parent), fp(child)]
            ));
        }
    }
}

#[test]
fn per_coin_policy_status_preserves_the_bip68_inclusion_boundary() {
    let metadata = continuity_test_metadata(false);
    let analysis = verified_analysis(&metadata).unwrap();
    let definitions = policy_path_definitions(&metadata, &analysis).unwrap();
    let delayed = &definitions[1];
    let delay = delayed.available_after_blocks;
    let confirmation_height = 100;

    let waiting_confirmations = delay - 1;
    let waiting_tip = confirmation_height + waiting_confirmations - 1;
    let waiting =
        policy_path_coin_status(delayed, waiting_confirmations, waiting_tip, true, false).unwrap();
    assert_eq!(waiting.policy_state, "waiting");
    assert_eq!(waiting.blocks_until_broadcast_eligible, Some(1));
    assert_eq!(waiting.confirmation_height, Some(confirmation_height));
    assert_eq!(
        waiting.earliest_inclusion_height,
        Some(confirmation_height + delay)
    );

    let eligible_tip = confirmation_height + delay - 1;
    let eligible = policy_path_coin_status(delayed, delay, eligible_tip, true, false).unwrap();
    assert_eq!(eligible.policy_state, "available");
    assert_eq!(eligible.blocks_until_broadcast_eligible, Some(0));
    assert_eq!(eligible.confirmation_height, Some(confirmation_height));
    assert_eq!(
        eligible.earliest_inclusion_height,
        Some(eligible_tip + 1),
        "the first valid inclusion block is the block after the tip where the coin reaches the required confirmation count"
    );
}

#[test]
fn per_coin_policy_status_keeps_action_blockers_separate_from_path_state() {
    let metadata = continuity_test_metadata(false);
    let analysis = verified_analysis(&metadata).unwrap();
    let definitions = policy_path_definitions(&metadata, &analysis).unwrap();
    let delayed = &definitions[1];
    let confirmations = delayed.available_after_blocks;
    let tip = 100 + confirmations - 1;

    let frozen = policy_path_coin_status(delayed, confirmations, tip, true, true).unwrap();
    assert_eq!(frozen.policy_state, "available");
    assert_eq!(frozen.action_blockers, vec!["frozen"]);

    let stale = policy_path_coin_status(delayed, confirmations, tip, false, false).unwrap();
    assert_eq!(stale.policy_state, "unknown");
    assert_eq!(stale.action_blockers, vec!["stale_chain"]);

    let primary = policy_path_coin_status(&definitions[0], 1, 100, false, true).unwrap();
    assert_eq!(primary.policy_state, "available");
    assert_eq!(primary.action_blockers, vec!["frozen", "stale_chain"]);
}

#[test]
fn per_coin_policy_unconfirmed_has_no_path_height_or_calendar_estimate() {
    let metadata = continuity_test_metadata(false);
    let analysis = verified_analysis(&metadata).unwrap();
    let definitions = policy_path_definitions(&metadata, &analysis).unwrap();

    let status = policy_path_coin_status(&definitions[1], 0, 500, true, false).unwrap();
    assert_eq!(status.policy_state, "unconfirmed");
    assert_eq!(status.age_blocks, 0);
    assert_eq!(status.blocks_until_broadcast_eligible, None);
    assert_eq!(status.confirmation_height, None);
    assert_eq!(status.earliest_inclusion_height, None);
    assert_eq!(status.approximate_seconds_remaining, None);
    assert!(status.action_blockers.is_empty());
}

#[test]
fn per_coin_policy_continuity_renewal_becomes_due_at_26_280_confirmations() {
    let confirmation_height = 200;
    let before_confirmations = CONTINUITY_RENEWAL_BLOCKS - 1;
    let before_tip = confirmation_height + before_confirmations - 1;
    let before =
        policy_renewal_recommendation("partner_continuity_v1", before_confirmations, before_tip)
            .unwrap()
            .unwrap();
    assert!(!before.due);
    assert_eq!(before.remaining_blocks, Some(1));
    assert_eq!(
        before.recommended_at_height,
        Some(confirmation_height + CONTINUITY_RENEWAL_BLOCKS - 1)
    );

    let due_tip = confirmation_height + CONTINUITY_RENEWAL_BLOCKS - 1;
    let due =
        policy_renewal_recommendation("family_continuity_v1", CONTINUITY_RENEWAL_BLOCKS, due_tip)
            .unwrap()
            .unwrap();
    assert!(due.due);
    assert_eq!(due.recommended_at_age_blocks, 26_280);
    assert_eq!(due.remaining_blocks, Some(0));
    assert_eq!(due.recommended_at_height, Some(due_tip));
    assert_eq!(due.approximate_seconds_remaining, Some(0));

    assert!(policy_renewal_recommendation("recovery", 26_280, due_tip)
        .unwrap()
        .is_none());
}

#[test]
fn per_coin_policy_family_assistance_preserves_parent_and_child_role_groups() {
    let metadata = continuity_test_metadata(true);
    let analysis = verified_analysis(&metadata).unwrap();
    let definitions = policy_path_definitions(&metadata, &analysis).unwrap();
    let assistance = &definitions[1];

    assert_eq!(assistance.code, "family_assistance");
    assert_eq!(assistance.required, 2);
    assert_eq!(assistance.signer_groups.len(), 2);
    assert_eq!(assistance.signer_groups[0].code, "parents");
    assert_eq!(assistance.signer_groups[0].required, 1);
    assert_eq!(assistance.signer_groups[0].signers.len(), 2);
    assert!(assistance.signer_groups[0]
        .signers
        .iter()
        .all(|signer| signer.role == "parent"));
    assert_eq!(assistance.signer_groups[1].code, "child_assistance_signers");
    assert_eq!(assistance.signer_groups[1].required, 1);
    assert_eq!(assistance.signer_groups[1].signers.len(), 2);
    assert!(assistance.signer_groups[1]
        .signers
        .iter()
        .all(|signer| signer.role == "child_assistance"));
    let mut grouped_fingerprints = assistance
        .signer_groups
        .iter()
        .flat_map(|group| group.signers.iter())
        .map(|signer| signer.fingerprint.clone())
        .collect::<Vec<_>>();
    grouped_fingerprints.sort();
    grouped_fingerprints.dedup();
    let mut eligible_fingerprints = assistance.eligible_signer_fingerprints.clone();
    eligible_fingerprints.sort();
    eligible_fingerprints.dedup();
    assert_eq!(grouped_fingerprints, eligible_fingerprints);
    assert_eq!(
        assistance
            .signer_groups
            .iter()
            .map(|group| group.required)
            .sum::<usize>(),
        assistance.required
    );
}

#[test]
fn fee_estimates_preserve_each_available_target_without_filling_missing_targets() {
    for mask in 0..8 {
        let known = [0.2, 0.5, 1.25];
        let available = |index: usize| ((mask & (1 << index)) != 0).then_some(known[index]);
        let result = partial_fee_estimates(available(0), available(1), available(2));
        if mask == 0 {
            assert_eq!(result.err().unwrap().code, "fee_estimate_unavailable");
            continue;
        }
        let result = result.unwrap();
        assert_eq!(result.economy, available(0));
        assert_eq!(result.standard, available(1));
        assert_eq!(result.priority, available(2));
        let json = serde_json::to_value(result).unwrap();
        for (index, name) in ["economy", "standard", "priority"].into_iter().enumerate() {
            assert_eq!(json[name].is_null(), available(index).is_none());
        }
    }
    let result = partial_fee_estimates(Some(5.0), None, Some(1.0)).unwrap();
    assert_eq!(result.standard, None);
    assert_eq!(result.priority, Some(5.0));
    let result = partial_fee_estimates(None, Some(5.0), Some(1.0)).unwrap();
    assert_eq!(result.economy, None);
    assert_eq!(result.priority, Some(5.0));
}

#[test]
fn manual_coin_preview_uses_the_actual_wallet_utxo_and_refuses_frozen_or_foreign_coins() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(81, 82, 83);
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let outpoint = OutPoint { txid, vout: 0 };
    let selected = vec![outpoint.to_string()];
    let preview = manual_selection_preview(&db, &wallet, &selected, 10_000).unwrap();
    assert_eq!(preview.selected_amount, 20_000);
    assert_eq!(preview.selected_input_count, 1);
    assert!(preview.estimated_input_weight > 0);
    assert!(preview.has_unknown_provenance);

    let foreign = vec![format!("{}:0", Txid::from_byte_array([84; 32]))];
    assert_eq!(
        manual_selection_preview(&db, &wallet, &foreign, 10_000)
            .err()
            .unwrap()
            .code,
        "coin_unavailable"
    );
    db.execute(
        "INSERT INTO groot_frozen_coins(outpoint,frozen_at) VALUES(?1,1)",
        [outpoint.to_string()],
    )
    .unwrap();
    assert_eq!(
        manual_selection_preview(&db, &wallet, &selected, 10_000)
            .err()
            .unwrap()
            .code,
        "coin_unavailable"
    );
}

#[test]
fn qr_command_bridge_round_trips_a_psbt_and_rejects_the_wrong_payload_type() {
    let (wallet, _, _, txid) = anchor_reconciliation_wallet(85, 86, 87);
    let transaction = wallet.get_tx(txid).unwrap().tx_node.tx.as_ref().clone();
    let encoded = encode_psbt(&Psbt::from_unsigned_tx(transaction).unwrap());
    let frames = ur_encode_psbt(encoded.clone(), 400).unwrap();
    assert_eq!(ur_decode_psbt(frames).unwrap(), encoded);
    assert_eq!(
        ur_decode_psbt(vec!["ur:crypto-seed/invalid".to_owned()])
            .err()
            .unwrap()
            .code,
        "invalid_ur"
    );
}

#[test]
fn wallet_boundary_errors_keep_network_backup_qr_and_recovery_guidance() {
    use crate::bsms::BsmsError;
    use crate::network::NetworkConfigError;
    use crate::recovery::RecoveryError;
    use crate::ur_transport::UrTransportError;

    for (reason, phrase) in [
        (NetworkConfigError::InvalidUrl, "valid node URL"),
        (NetworkConfigError::InsecureRemote, "HTTPS"),
        (NetworkConfigError::CredentialsInUrl, "protected credential"),
        (NetworkConfigError::ProxyDnsLeak, "DNS leaks"),
        (NetworkConfigError::UnsupportedSyncSource, "Bitcoin Core"),
    ] {
        let error = network_config_api_error(reason);
        assert_eq!(error.code, "invalid_node_config");
        assert!(error.message.contains(phrase));
    }
    let private = bsms_api_error(BsmsError::PrivateMaterial);
    assert_eq!(private.code, "private_material_rejected");
    assert!(private.message.contains("private key material"));
    let qr = ur_api_error(UrTransportError::WrongType);
    assert_eq!(qr.code, "invalid_ur");
    assert!(qr.message.contains("crypto-psbt"));
    let recovery = recovery_api_error(RecoveryError::ImmaturePath);
    assert_eq!(recovery.code, "immature_spending_path");
    let cancelled = recovery_scan_error(api_error("sync_cancelled", "Cancelled"));
    assert_eq!(cancelled.code, "scan_cancelled");
    assert!(cancelled.message.contains("Start a new scan"));
    assert_eq!(
        recovery_scan_error(api_error("network_unavailable", "Offline")).message,
        "Offline"
    );
}

#[test]
fn wallet_context_and_diagnostics_keep_sensitive_domains_distinct() {
    use crate::network::WalletSyncSource;
    use crate::privacy_selection::AutomaticSelectionStrategy;
    use crate::release_policy::ReleasePolicyError;

    let id = Uuid::new_v4();
    assert_ne!(node_auth_context(id), wallet_secret_context(id));
    assert_eq!(
        database_admission_error(ReleasePolicyError::BackendAdmissionRequired).code,
        "node_admission_required"
    );
    assert_eq!(
        database_admission_error(ReleasePolicyError::MainnetDisabled).code,
        "internal_error"
    );
    let mnemonic = Mnemonic::from_entropy(&[88; 32]).unwrap();
    assert_eq!(
        parse_mnemonic_bytes(Zeroizing::new(mnemonic.to_string().into_bytes())).unwrap(),
        mnemonic
    );
    assert!(parse_mnemonic_bytes(Zeroizing::new(vec![0xff])).is_err());
    assert_eq!(
        CoinSelectionInput::Auto {
            strategy: AutomaticSelectionStrategy::Private
        }
        .strategy_name(),
        "private"
    );
    assert_eq!(
        CoinSelectionInput::Manual { outpoints: vec![] }.strategy_name(),
        "manual"
    );
    assert_eq!(
        serde_json::to_value(diagnostics::wallet_kind(WalletKind::WatchOnly)).unwrap(),
        "hardware"
    );
    assert_eq!(
        serde_json::to_value(diagnostics::sync_source(&WalletSyncSource::BitcoinCore)).unwrap(),
        "bitcoin_core"
    );
}

#[test]
fn payment_metadata_and_release_guards_report_exact_user_visible_results() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE groot_addresses (idx INTEGER PRIMARY KEY, address TEXT, label TEXT);
         CREATE TABLE groot_notifications (txid TEXT, kind TEXT, created_at INTEGER);",
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_addresses(idx,address,label) VALUES(7,'bc1qexample','Rent')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO groot_notifications(txid,kind,created_at) VALUES('tx','payment_received',42)",
        [],
    )
    .unwrap();
    assert_eq!(
        address_metadata(&db, 7),
        Some(("bc1qexample".into(), "Rent".into()))
    );
    assert_eq!(address_metadata(&db, 8), None);
    assert_eq!(transaction_observed_at(&db, "tx").unwrap(), Some(42));
    assert_eq!(transaction_observed_at(&db, "other").unwrap(), None);
    assert_eq!(transaction_kind(false, false), "self_spend");
    assert_eq!(transaction_kind(false, true), "payment");
    assert_eq!(transaction_kind(true, false), "payment");
    assert_eq!(AccelerationMethod::Rbf.as_str(), "rbf");
    assert_eq!(AccelerationMethod::Cpfp.as_str(), "cpfp");
    assert_eq!(fee_difference(200, Some(150)).unwrap(), Some(50));
    assert_eq!(fee_difference(200, None).unwrap(), None);
    assert!(fee_difference(u64::MAX, Some(1)).is_err());
    assert!(validate_regtest_reset_confirmation_for(true, "RESET REGTEST").is_ok());
    assert_eq!(
        validate_regtest_reset_confirmation_for(true, "reset regtest")
            .unwrap_err()
            .code,
        "confirmation_mismatch"
    );
    assert_eq!(
        validate_regtest_reset_confirmation_for(false, "RESET REGTEST")
            .unwrap_err()
            .code,
        "wrong_network"
    );
}

#[test]
fn observed_receive_output_marks_its_permanent_address_without_touching_others() {
    let (wallet, _, _, _) = anchor_reconciliation_wallet(91, 92, 93);
    let db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    for index in [0, 1] {
        db.execute(
            "INSERT INTO groot_addresses(idx,address,label,created_at,state,observed)
             VALUES(?1,?2,'request',1,'awaiting',0)",
            params![index, format!("address-{index}")],
        )
        .unwrap();
    }
    mark_observed_addresses(&wallet, &db).unwrap();
    let marked: (String, i64) = db
        .query_row(
            "SELECT state,observed FROM groot_addresses WHERE idx=0",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(marked, ("used".to_owned(), 1));
    let untouched: (String, i64) = db
        .query_row(
            "SELECT state,observed FROM groot_addresses WHERE idx=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(untouched, ("awaiting".to_owned(), 0));
}

#[test]
fn failed_profile_cleanup_preserves_a_visible_registry_commit() {
    let root = std::env::temp_dir().join(format!("groot-profile-commit-{}", Uuid::new_v4()));
    let id = Uuid::new_v4();
    let directory = root.join("wallets").join(id.to_string());
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("synthetic-state"), b"preserve").unwrap();
    let mut registry = WalletRegistry::default();
    registry
        .add(WalletProfile {
            id,
            name: "Synthetic".into(),
            network: network_name().into(),
            kind: WalletKind::Multisig,
            descriptor_checksum: "12345678".into(),
            created_at: 1,
            backup_verified: true,
        })
        .unwrap();
    registry::save_atomic(&root.join("wallet-registry.json"), &registry).unwrap();
    assert!(cleanup_failed_profile(&directory).is_err());
    assert_eq!(
        fs::read(directory.join("synthetic-state")).unwrap(),
        b"preserve"
    );
    // Uncertain/corrupt registry state also forbids destructive cleanup.
    fs::write(root.join("wallet-registry.json"), b"truncated").unwrap();
    assert!(cleanup_failed_profile(&directory).is_err());
    assert!(directory.exists());
    registry::save_atomic(
        &root.join("wallet-registry.json"),
        &WalletRegistry::default(),
    )
    .unwrap();
    cleanup_failed_profile(&directory).unwrap();
    assert!(!directory.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn persisted_profile_identity_reopens_all_wallet_kinds_and_rejects_metadata_substitution() {
    let root = std::env::temp_dir().join(format!("groot-profile-identity-{}", Uuid::new_v4()));
    let mnemonic = Mnemonic::parse(WORDS).unwrap();
    let software = software_wallet_descriptors(&mnemonic, "synthetic passphrase").unwrap();
    let multisig = descriptor_backup().wallet;
    let secp = Secp256k1::new();
    let master = Xpriv::new_master(NetworkKind::Test, &[42; 32]).unwrap();
    let account = master
        .derive_priv(
            &secp,
            &DerivationPath::from_str(singlesig_account_path()).unwrap(),
        )
        .unwrap();
    let signer = ExternalSignerInput {
        label: "Synthetic signer".into(),
        fingerprint: master.fingerprint(&secp).to_string(),
        xpub: Xpub::from_priv(&secp, &account).to_string(),
        derivation_path: singlesig_account_path().into(),
        source: SignerSource::Qr,
        device_type: None,
    };
    let hardware_pair = external_signer::descriptors(&signer).unwrap();
    let hardware = ExternalSignerWallet {
        version: 1,
        name: "Synthetic hardware".into(),
        signer,
        external_descriptor: hardware_pair.0.clone(),
        internal_descriptor: hardware_pair.1.clone(),
    };
    for (kind, pair, metadata, expected_name) in [
        (WalletKind::SingleKey, software, None, "Primary wallet"),
        (
            WalletKind::Multisig,
            (
                multisig.external_descriptor.clone(),
                multisig.internal_descriptor.clone(),
            ),
            Some(serde_json::to_value(&multisig).unwrap()),
            multisig.name.as_str(),
        ),
        (
            WalletKind::WatchOnly,
            hardware_pair,
            Some(serde_json::to_value(&hardware).unwrap()),
            hardware.name.as_str(),
        ),
    ] {
        let id = Uuid::new_v4();
        let directory = root.join(id.to_string());
        ensure_private_directory(&directory).unwrap();
        let db_path = directory.join("wallet.sqlite");
        let mut db = Connection::open(&db_path).unwrap();
        init_app_schema(&db).unwrap();
        Wallet::create(pair.0.clone(), pair.1.clone())
            .network(network())
            .create_wallet(&mut db)
            .unwrap();
        drop(db);
        if let Some(value) = &metadata {
            fs::write(
                directory.join("wallet.json"),
                serde_json::to_vec(value).unwrap(),
            )
            .unwrap();
        }
        let profile = profile_from_directory(&directory, id, kind.clone()).unwrap();
        assert_eq!(profile.id, id);
        assert_eq!(profile.name, expected_name);
        assert_eq!(profile.kind, kind);
        assert_eq!(profile.network, network_name());
        assert!(profile.backup_verified);
        assert_eq!(
            descriptor_pair_from_directory(&directory, &profile).unwrap(),
            pair
        );
        let before = fs::read(&db_path).unwrap();
        let mut wrong_identity = profile.clone();
        wrong_identity.descriptor_checksum = "00000000".into();
        assert_eq!(
            descriptor_pair_from_directory(&directory, &wrong_identity)
                .unwrap_err()
                .code,
            "wallet_corrupt"
        );
        if let Some(mut value) = metadata {
            value["internalDescriptor"] = serde_json::Value::String(pair.0.clone());
            fs::write(
                directory.join("wallet.json"),
                serde_json::to_vec(&value).unwrap(),
            )
            .unwrap();
            assert_eq!(
                descriptor_pair_from_directory(&directory, &profile)
                    .unwrap_err()
                    .code,
                "wallet_corrupt"
            );
            fs::write(directory.join("wallet.json"), b"truncated").unwrap();
            assert!(descriptor_pair_from_directory(&directory, &profile).is_err());
        }
        assert_eq!(
            fs::read(&db_path).unwrap(),
            before,
            "identity inspection must not rewrite the database"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn profile_attempt_cleanup_clears_only_failed_auth_and_preserves_uncertain_commits() {
    let root = std::env::temp_dir().join(format!("groot-profile-attempt-{}", Uuid::new_v4()));
    let id = Uuid::new_v4();
    let other = Uuid::new_v4();
    let directory = root.join("wallets").join(id.to_string());
    ensure_private_directory(&directory).unwrap();
    fs::write(directory.join("synthetic-state"), b"preserve").unwrap();
    let state = AppState::default();
    for wallet_id in [id, other] {
        state.node_auth.lock().unwrap().insert(
            wallet_id,
            NodeAuthSession {
                identity: Uuid::new_v4(),
                config: CoreNodeConfig {
                    backend: ChainBackend::LocalCore {
                        url: "http://127.0.0.1:18443".into(),
                    },
                    auth: RpcAuthMode::UserPass,
                    username: Some("synthetic".into()),
                    tor_proxy: None,
                },
                password: Zeroizing::new("synthetic credential".into()),
                mainnet_node_verified: false,
            },
        );
    }
    finish_new_profile_attempt(&state, id, &directory, true).unwrap();
    assert!(directory.exists());
    assert_eq!(state.node_auth.lock().unwrap().len(), 2);
    fs::write(root.join("wallet-registry.json"), b"truncated").unwrap();
    assert!(finish_new_profile_attempt(&state, id, &directory, false).is_err());
    assert_eq!(
        fs::read(directory.join("synthetic-state")).unwrap(),
        b"preserve"
    );
    let sessions = state.node_auth.lock().unwrap();
    assert!(!sessions.contains_key(&id));
    assert!(sessions.contains_key(&other));
    drop(sessions);
    registry::save_atomic(
        &root.join("wallet-registry.json"),
        &WalletRegistry::default(),
    )
    .unwrap();
    finish_new_profile_attempt(&state, id, &directory, false).unwrap();
    assert!(!directory.exists());
    // Cleanup is idempotent, but never guesses at malformed ownership paths.
    finish_new_profile_attempt(&state, id, &directory, false).unwrap();
    for invalid in [
        root.join("wallets/not-a-uuid"),
        root.join("other").join(id.to_string()),
    ] {
        ensure_private_directory(&invalid).unwrap();
        fs::write(invalid.join("synthetic-state"), b"preserve").unwrap();
        assert!(cleanup_failed_profile(&invalid).is_err());
        assert_eq!(
            fs::read(invalid.join("synthetic-state")).unwrap(),
            b"preserve"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn private_profile_storage_rejects_links_and_restores_owner_only_permissions() {
    use std::os::unix::{fs::symlink, fs::PermissionsExt};
    let root = std::env::temp_dir().join(format!("groot-private-directory-{}", Uuid::new_v4()));
    let directory = root.join("regular");
    ensure_private_directory(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
    ensure_private_directory(&directory).unwrap();
    assert_eq!(
        fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let file = directory.join("record.json");
    fs::write(&file, b"public synthetic record").unwrap();
    let dir_link = root.join("directory-link");
    symlink(&directory, &dir_link).unwrap();
    assert!(ensure_private_directory(&dir_link).is_err());
    assert!(ensure_private_directory(&file).is_err());
    let file_link = root.join("file-link");
    symlink(&file, &file_link).unwrap();
    assert!(read_private_text(&file_link).is_err());
    assert!(read_private_text(&directory).is_err());
    assert_eq!(read_private_text(&file).unwrap(), "public synthetic record");
    assert_eq!(fs::read(&file).unwrap(), b"public synthetic record");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn retired_network_settings_remain_bound_but_cannot_open_a_transport() {
    let config = CoreNodeConfig {
        backend: ChainBackend::RemoteCore {
            url: format!("http://{}.onion:8332", "a".repeat(56)),
        },
        auth: RpcAuthMode::UserPass,
        username: Some("synthetic-client".into()),
        tor_proxy: Some("127.0.0.1:1".into()),
    };
    let protected = serde_json::to_vec(&ProtectedNodeAuthRef {
        version: PROTECTED_NODE_AUTH_VERSION,
        config: &config,
        password: "synthetic-rpc-password",
    })
    .unwrap();
    assert!(decode_protected_node_auth(&protected, &config)
        .unwrap()
        .is_some());
    let mut changed = config.clone();
    changed.tor_proxy = None;
    assert_eq!(
        decode_protected_node_auth(&protected, &changed)
            .err()
            .unwrap()
            .code,
        "invalid_node_config"
    );
    let error = match build_rpc_client_with_credentials(
        config.backend.validate().unwrap().as_str(),
        config.username.as_deref(),
        Some("synthetic-rpc-password"),
        config.tor_proxy.as_deref(),
        Duration::from_secs(1),
    ) {
        Ok(_) => panic!("retired transport must be rejected before I/O"),
        Err(error) => error,
    };
    assert_eq!(error.code, "invalid_node_config");
    assert!(error.message.contains("no longer supported"));
}
