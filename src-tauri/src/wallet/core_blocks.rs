use super::*;
use bdk_wallet::bitcoin::Block;

pub(super) enum ScanPurpose {
    Refresh,
    Recovery,
}

impl ScanPurpose {
    fn invalid_range(&self) -> &'static str {
        match self {
            Self::Refresh => {
                "Bitcoin Core returned a block outside the verified compact-filter chain."
            }
            Self::Recovery => {
                "Bitcoin Core returned a block outside the verified recovery-scan range."
            }
        }
    }
}

pub(super) fn validate_fetched_body(block: &Block, expected_hash: BlockHash) -> ApiResult<()> {
    if block.block_hash() != expected_hash
        || block.weight().to_wu() > 4_000_000
        || !block.check_merkle_root()
        || !block.check_witness_commitment()
    {
        return Err(internal("Bitcoin Core returned an invalid block body."));
    }
    Ok(())
}

fn validate_body(
    block: &Block,
    expected_hash: BlockHash,
    previous_hash: BlockHash,
    expected_transactions: Option<&HashSet<Txid>>,
    purpose: &ScanPurpose,
) -> ApiResult<()> {
    if block.block_hash() != expected_hash || block.header.prev_blockhash != previous_hash {
        return Err(internal(purpose.invalid_range()));
    }
    validate_fetched_body(block, expected_hash)?;
    if let Some(expected) = expected_transactions {
        let observed = block
            .txdata
            .iter()
            .map(Transaction::compute_txid)
            .collect::<HashSet<_>>();
        if !expected.is_subset(&observed) {
            return Err(internal(
                "The managed history index returned a transaction outside its Bitcoin Core block.",
            ));
        }
    }
    Ok(())
}

pub(super) fn ensure_active_checkpoint(
    checkpoint: &CheckPoint,
    mut active_hash: impl FnMut(u32) -> ApiResult<BlockHash>,
) -> ApiResult<()> {
    if active_hash(checkpoint.height())? != checkpoint.hash() {
        return Err(internal(
            "Bitcoin Core changed chains during refresh. Refresh the wallet again.",
        ));
    }
    Ok(())
}

// Only wallet-relevant data survives each iteration. The caller must discard
// staged wallet changes on error and persist only after this function succeeds.
pub(super) fn apply_plan(
    wallet: &mut Wallet,
    plan: CoreFilterBlockPlan,
    target_height: u32,
    mut fetch: impl FnMut(BlockHash) -> ApiResult<Block>,
    mut active_hash: impl FnMut(u32) -> ApiResult<BlockHash>,
    check_cancelled: impl Fn() -> ApiResult<()>,
    purpose: ScanPurpose,
) -> ApiResult<()> {
    check_cancelled()?;
    if plan.checkpoint.height() != target_height {
        return Err(internal("The verified Core scan target is inconsistent."));
    }
    let checkpoint = plan.checkpoint.clone();
    wallet
        .apply_update(Update {
            chain: Some(plan.checkpoint),
            last_active_indices: plan.last_active_indices,
            ..Default::default()
        })
        .map_err(internal)?;
    for (height, expected_hash, previous_hash) in plan.matched_blocks {
        check_cancelled()?;
        let block = fetch(expected_hash)?;
        check_cancelled()?;
        validate_body(
            &block,
            expected_hash,
            previous_hash,
            plan.expected_transactions.get(&height),
            &purpose,
        )?;
        wallet.apply_block(&block, height).map_err(internal)?;
    }
    check_cancelled()?;
    ensure_active_checkpoint(&checkpoint, &mut active_hash)?;
    check_cancelled()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bdk_wallet::bitcoin::{
        absolute, block::Header, block::Version as BlockVersion, script::Builder,
        transaction::Version, CompactTarget, ScriptBuf, Sequence, TxMerkleNode, TxOut, Witness,
    };

    struct BlockResponse {
        block: Block,
        requested: BlockHash,
        cancel_after_request: Option<Arc<AtomicBool>>,
    }

    impl jsonrpc::client::Transport for BlockResponse {
        fn send_request(
            &self,
            request: jsonrpc::Request<'_>,
        ) -> Result<jsonrpc::Response, jsonrpc::Error> {
            assert_eq!(request.method, "getblock");
            let parameters: serde_json::Value =
                serde_json::from_str(request.params.unwrap().get())?;
            assert_eq!(parameters, serde_json::json!([self.requested, 0]));
            if let Some(cancel) = &self.cancel_after_request {
                cancel.store(true, Ordering::Release);
            }
            Ok(serde_json::from_value(serde_json::json!({
                "result": bdk_wallet::bitcoin::consensus::encode::serialize_hex(&self.block),
                "error": null,
                "id": request.id,
            }))?)
        }

        fn send_batch(
            &self,
            _: &[jsonrpc::Request<'_>],
        ) -> Result<Vec<jsonrpc::Response>, jsonrpc::Error> {
            Err(jsonrpc::Error::WrongBatchResponseSize)
        }

        fn fmt_target(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("block-body fixture")
        }
    }

    #[test]
    fn emitter_rpc_rejects_changed_body_wrong_hash_and_cancellation_after_fetch() {
        let original = genesis_block(Network::Regtest);
        for variant in 0..4 {
            let cancelled = Arc::new(AtomicBool::new(false));
            let mut response = original.clone();
            let requested = if variant == 2 {
                BlockHash::from_byte_array([1; 32])
            } else {
                original.block_hash()
            };
            if variant == 1 {
                response.txdata[0].output[0].value = Amount::ZERO;
                assert_eq!(response.block_hash(), original.block_hash());
            }
            let rpc =
                Client::from_jsonrpc(jsonrpc::client::Client::with_transport(BlockResponse {
                    block: response,
                    requested,
                    cancel_after_request: (variant == 3).then(|| Arc::clone(&cancelled)),
                }));
            let client = CancellableCoreClient {
                client: &rpc,
                cancel: &cancelled,
                prior_mempool: None,
                expected_wallet_mempool: HashSet::new(),
                observed_mempool: Mutex::new(None),
                mempool: Mutex::new(MempoolPrefetch::default()),
            };
            let result = client.get_block(&requested);
            match variant {
                0 => assert_eq!(result.unwrap(), original),
                1 | 2 => assert!(matches!(result, Err(CoreRpcError::Io(error))
                    if error.kind() == std::io::ErrorKind::InvalidData)),
                3 => assert!(matches!(result, Err(CoreRpcError::Io(error))
                    if error.kind() == std::io::ErrorKind::Interrupted)),
                _ => unreachable!(),
            }
        }
    }

    fn wallet() -> Wallet {
        let key = Xpriv::new_master(Network::Regtest, &[23; 32]).unwrap();
        Wallet::create(
            Bip84(key, KeychainKind::External),
            Bip84(key, KeychainKind::Internal),
        )
        .network(Network::Regtest)
        .create_wallet_no_persist()
        .unwrap()
    }

    // These fixtures test commitments, not independent consensus validation.
    fn block(previous: BlockHash, height: u32, script: ScriptBuf) -> Block {
        let transaction = Transaction {
            version: Version::TWO,
            lock_time: absolute::LockTime::ZERO,
            input: vec![TxIn {
                previous_output: OutPoint::null(),
                script_sig: Builder::new().push_int(i64::from(height)).into_script(),
                sequence: Sequence::MAX,
                witness: Witness::new(),
            }],
            output: vec![TxOut {
                value: Amount::from_sat(1_000),
                script_pubkey: script,
            }],
        };
        let mut block = Block {
            header: Header {
                version: BlockVersion::ONE,
                prev_blockhash: previous,
                merkle_root: TxMerkleNode::all_zeros(),
                time: 1_700_000_000 + height,
                bits: CompactTarget::from_consensus(0x207fffff),
                nonce: height,
            },
            txdata: vec![transaction],
        };
        block.header.merkle_root = block.compute_merkle_root().unwrap();
        block
    }

    fn fixture(wallet: &mut Wallet) -> (CoreFilterBlockPlan, Vec<Block>) {
        let script = wallet
            .reveal_next_address(KeychainKind::External)
            .address
            .script_pubkey();
        let first = block(
            genesis_block(Network::Regtest).block_hash(),
            1,
            script.clone(),
        );
        let second = block(first.block_hash(), 2, script);
        let mut checkpoint = wallet.latest_checkpoint();
        let blocks = vec![first, second];
        let matched_blocks = blocks
            .iter()
            .enumerate()
            .map(|(index, block)| {
                let height = index as u32 + 1;
                checkpoint = checkpoint
                    .clone()
                    .push(BlockId {
                        height,
                        hash: block.block_hash(),
                    })
                    .unwrap();
                (height, block.block_hash(), block.header.prev_blockhash)
            })
            .collect();
        (
            CoreFilterBlockPlan {
                checkpoint,
                matched_blocks,
                expected_transactions: BTreeMap::new(),
                last_active_indices: BTreeMap::new(),
            },
            blocks,
        )
    }

    #[test]
    fn body_validation_binds_transactions_witnesses_weight_and_managed_claims() {
        let historical = genesis_block(Network::Regtest);
        validate_body(
            &historical,
            historical.block_hash(),
            historical.header.prev_blockhash,
            None,
            &ScanPurpose::Refresh,
        )
        .unwrap();

        let mut altered = historical.clone();
        altered.txdata[0].output[0].value = Amount::ZERO;
        assert_eq!(altered.block_hash(), historical.block_hash());
        assert!(validate_body(
            &altered,
            historical.block_hash(),
            historical.header.prev_blockhash,
            None,
            &ScanPurpose::Refresh
        )
        .is_err());
        assert!(validate_body(
            &historical,
            historical.block_hash(),
            BlockHash::from_byte_array([1; 32]),
            None,
            &ScanPurpose::Recovery
        )
        .is_err());
        let claims = HashSet::from([Txid::from_byte_array([1; 32])]);
        assert!(validate_body(
            &historical,
            historical.block_hash(),
            historical.header.prev_blockhash,
            Some(&claims),
            &ScanPurpose::Refresh
        )
        .is_err());
        let claims = HashSet::from([historical.txdata[0].compute_txid()]);
        validate_body(
            &historical,
            historical.block_hash(),
            historical.header.prev_blockhash,
            Some(&claims),
            &ScanPurpose::Recovery,
        )
        .unwrap();

        let mut witness = historical.clone();
        witness.txdata[0].input[0].witness = Witness::from_slice(&[[0u8; 32]]);
        let mut spending = historical.txdata[0].clone();
        spending.input[0].previous_output = OutPoint::new(Txid::from_byte_array([2; 32]), 0);
        spending.input[0].witness = Witness::from_slice(&[vec![1u8; 32]]);
        witness.txdata.push(spending);
        let commitment =
            Block::compute_witness_commitment(&witness.witness_root().unwrap(), &[0u8; 32]);
        let mut encoded = vec![0x6a, 0x24, 0xaa, 0x21, 0xa9, 0xed];
        encoded.extend_from_slice(commitment.as_byte_array());
        witness.txdata[0].output.push(TxOut {
            value: Amount::ZERO,
            script_pubkey: ScriptBuf::from_bytes(encoded),
        });
        witness.header.merkle_root = witness.compute_merkle_root().unwrap();
        validate_body(
            &witness,
            witness.block_hash(),
            witness.header.prev_blockhash,
            None,
            &ScanPurpose::Refresh,
        )
        .unwrap();
        let expected_hash = witness.block_hash();
        witness.txdata[1].input[0].witness = Witness::from_slice(&[vec![2u8; 32]]);
        assert!(witness.check_merkle_root());
        assert_eq!(witness.block_hash(), expected_hash);
        assert!(validate_body(
            &witness,
            expected_hash,
            witness.header.prev_blockhash,
            None,
            &ScanPurpose::Refresh
        )
        .is_err());

        let mut overweight = historical;
        overweight.txdata[0].output[0].script_pubkey = ScriptBuf::from_bytes(vec![0; 1_000_001]);
        overweight.header.merkle_root = overweight.compute_merkle_root().unwrap();
        assert!(overweight.weight().to_wu() > 4_000_000);
        assert!(validate_body(
            &overweight,
            overweight.block_hash(),
            overweight.header.prev_blockhash,
            None,
            &ScanPurpose::Refresh
        )
        .is_err());
    }

    #[test]
    fn stream_applies_each_body_before_fetching_the_next_and_never_persists_errors() {
        let mut db = Connection::open_in_memory().unwrap();
        init_app_schema(&db).unwrap();
        let key = Xpriv::new_master(Network::Regtest, &[23; 32]).unwrap();
        let mut wallet = Wallet::create(
            Bip84(key, KeychainKind::External),
            Bip84(key, KeychainKind::Internal),
        )
        .network(Network::Regtest)
        .create_wallet(&mut db)
        .unwrap();
        let (plan, blocks) = fixture(&mut wallet);
        let first_txid = blocks[0].txdata[0].compute_txid();
        let mut next = blocks.into_iter();
        let error = apply_plan(
            &mut wallet,
            plan,
            2,
            |_| {
                next.next()
                    .filter(|block| block.header.nonce == 1)
                    .ok_or_else(|| internal("fixture fetch stopped"))
            },
            |_| unreachable!("failed fetch must not check the final chain"),
            || Ok(()),
            ScanPurpose::Refresh,
        )
        .unwrap_err();
        assert_eq!(error.code, "internal_error");
        assert!(wallet
            .transactions()
            .any(|tx| tx.tx_node.txid == first_txid));
        drop(wallet);
        let saved = Wallet::load().load_wallet(&mut db).unwrap().unwrap();
        assert_eq!(saved.latest_checkpoint().height(), 0);
        assert_eq!(saved.transactions().count(), 0);
    }

    #[test]
    fn cancellation_and_changed_target_prevent_a_successful_staged_scan() {
        let mut wallet = wallet();
        let (plan, blocks) = fixture(&mut wallet);
        let mut next = blocks.into_iter();
        let cancelled = AtomicBool::new(false);
        let result = apply_plan(
            &mut wallet,
            plan,
            2,
            |_| {
                cancelled.store(true, Ordering::Release);
                Ok(next.next().unwrap())
            },
            |_| unreachable!("cancelled scan must not query the final tip"),
            || ensure_foreground_sync_not_cancelled(Some(&cancelled)),
            ScanPurpose::Recovery,
        );
        assert_eq!(result.unwrap_err().code, "sync_cancelled");
        assert_eq!(wallet.transactions().count(), 0);

        let mut wallet = self::wallet();
        let (plan, blocks) = fixture(&mut wallet);
        let mut next = blocks.into_iter();
        let result = apply_plan(
            &mut wallet,
            plan,
            2,
            |_| Ok(next.next().unwrap()),
            |_| Ok(BlockHash::all_zeros()),
            || Ok(()),
            ScanPurpose::Refresh,
        );
        assert!(result.is_err());
        assert_eq!(wallet.transactions().count(), 2);
    }
}
