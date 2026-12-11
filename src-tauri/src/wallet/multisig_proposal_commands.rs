use super::transaction_commands::validate_fee_rate;
use super::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultisigCreationDto {
    wallet: MultisigWalletDto,
    network_setup_copied: bool,
}

pub(crate) fn build_policy_renewal(
    wallet: &mut Wallet,
    selected: OutPoint,
    rate: FeeRate,
) -> ApiResult<(Psbt, Address)> {
    let policy_paths = immediate_policy_paths(wallet)?;
    let destination = wallet.next_unused_address(KeychainKind::Internal).address;
    let destination_script = destination.script_pubkey();
    let mut builder = wallet.build_tx();
    builder
        .add_utxo(selected)
        .map_err(|_| {
            api_error(
                "coin_unavailable",
                "The selected coin is not available in this wallet.",
            )
        })?
        .manually_selected_only()
        .drain_to(destination_script)
        .fee_rate(rate)
        .add_global_xpubs();
    for (keychain, path) in policy_paths {
        builder.policy_path(path, keychain);
    }
    let psbt = builder.finish().map_err(create_tx_api_error)?;
    Ok((psbt, destination))
}

pub(crate) fn build_delayed_policy_sweep(
    wallet: &mut Wallet,
    selected: OutPoint,
    destination: &Address,
    rate: FeeRate,
) -> ApiResult<Psbt> {
    let policy_paths = delayed_policy_paths(wallet)?;
    let mut builder = wallet.build_tx();
    builder
        .add_utxo(selected)
        .map_err(|_| {
            api_error(
                "coin_unavailable",
                "The selected coin is not available in this wallet.",
            )
        })?
        .manually_selected_only()
        .drain_to(destination.script_pubkey())
        .fee_rate(rate)
        .add_global_xpubs();
    for (keychain, path) in policy_paths {
        builder.policy_path(path, keychain);
    }
    builder.finish().map_err(create_tx_api_error)
}

#[tauri::command]
pub async fn multisig_tx_prepare(
    app: AppHandle,
    recipient: String,
    labels: Vec<String>,
    amount: u64,
    fee_rate: String,
    coin_selection: CoinSelectionInput,
) -> ApiResult<MultisigProposalDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        multisig_tx_prepare_blocking(
            app.clone(),
            state,
            recipient,
            labels,
            amount,
            fee_rate,
            coin_selection,
        )
    })
    .await
    .map_err(internal)?
}

fn multisig_tx_prepare_blocking(
    app: AppHandle,
    state: State<'_, AppState>,
    recipient: String,
    labels: Vec<String>,
    amount: u64,
    fee_rate: String,
    coin_selection: CoinSelectionInput,
) -> ApiResult<MultisigProposalDto> {
    let _operation = operation_guard(&state)?;
    require_unlocked(&app, &state)?;
    let context = diagnostics::DiagnosticContext {
        wallet_kind: Some(diagnostics::DiagnosticWalletKind::Multisig),
        ..Default::default()
    };
    diagnostics::record(
        &app,
        &state,
        diagnostics::DiagnosticEventKind::TransactionPrepared,
        diagnostics::DiagnosticOutcome::Started,
        context,
        None,
    );
    let result = (|| {
        crate::release_policy::validate_spend(network(), 1, amount)
            .map_err(release_spend_api_error)?;
        let labels = normalize_labels(labels)?;
        let label = labels[0].clone();
        if amount == 0 {
            return Err(api_error(
                "invalid_amount",
                "Amount must be greater than zero.",
            ));
        }
        let unchecked = Address::from_str(recipient.trim()).map_err(|_| {
            api_error(
                "invalid_address",
                format!("Enter a valid {} Bitcoin address.", network_name()),
            )
        })?;
        let address = unchecked.require_network(network()).map_err(|_| {
            api_error(
                "invalid_address",
                format!("The address is not for {}.", network_name()),
            )
        })?;
        validate_supported_payment_destination(&address)?;
        let (applied_fee_rate, rate) = validate_fee_rate(&fee_rate)?;
        let metadata = read_multisig_metadata(&app)?;
        let uses_delayed_policy = metadata.recovery_template.is_some();
        let mut db = open_multisig_db(&app)?;
        let mut transaction = db.transaction().map_err(internal)?;
        let selection_strategy = coin_selection.strategy_name().to_owned();
        let frozen = frozen_outpoints(&transaction)?;
        let private_fee = if matches!(
            &coin_selection,
            CoinSelectionInput::Auto {
                strategy: AutomaticSelectionStrategy::LowerFee
            }
        ) {
            let mut comparison_wallet = load_wallet_transaction(&mut transaction)?;
            label_provenance::reconcile_wallet_outputs(&comparison_wallet, &transaction, now())
                .map_err(internal)?;
            let privacy = label_provenance::coin_privacy_map(&transaction).map_err(internal)?;
            let policy_paths = if uses_delayed_policy {
                immediate_policy_paths(&comparison_wallet)?
            } else {
                Vec::new()
            };
            let private_psbt = build_automatic_payment(
                &mut comparison_wallet,
                AutomaticPaymentOptions {
                    recipient: &address,
                    amount,
                    rate,
                    frozen: frozen.clone(),
                    strategy: AutomaticSelectionStrategy::Private,
                    privacy,
                    global_xpubs: true,
                    policy_paths,
                },
            )?;
            let fee = private_psbt
                .fee_amount()
                .ok_or_else(|| internal("Unable to calculate the private candidate fee."))?
                .to_sat();
            drop(comparison_wallet);
            Some(fee)
        } else {
            None
        };
        let mut wallet = load_wallet_transaction(&mut transaction)?;
        let psbt = match coin_selection {
            CoinSelectionInput::Auto { strategy } => {
                label_provenance::reconcile_wallet_outputs(&wallet, &transaction, now())
                    .map_err(internal)?;
                let privacy = label_provenance::coin_privacy_map(&transaction).map_err(internal)?;
                let policy_paths = if uses_delayed_policy {
                    immediate_policy_paths(&wallet)?
                } else {
                    Vec::new()
                };
                build_automatic_payment(
                    &mut wallet,
                    AutomaticPaymentOptions {
                        recipient: &address,
                        amount,
                        rate,
                        frozen,
                        strategy,
                        privacy,
                        global_xpubs: true,
                        policy_paths,
                    },
                )?
            }
            CoinSelectionInput::Manual { outpoints } => {
                let selected = validate_manual_outpoints(&outpoints, &frozen)?;
                let policy_paths = if uses_delayed_policy {
                    immediate_policy_paths(&wallet)?
                } else {
                    Vec::new()
                };
                let mut builder = wallet.build_tx();
                builder
                    .add_recipient(address.script_pubkey(), Amount::from_sat(amount))
                    .fee_rate(rate)
                    .add_global_xpubs()
                    .add_utxos(&selected)
                    .map_err(|_| {
                        api_error(
                            "coin_unavailable",
                            "A selected coin is not available in this wallet.",
                        )
                    })?
                    .manually_selected_only();
                for (keychain, path) in policy_paths {
                    builder.policy_path(path, keychain);
                }
                builder.finish().map_err(create_tx_api_error)?
            }
        };
        enforce_change_recovery_gap(&transaction, &wallet, &psbt)?;
        let fee = psbt
            .fee_amount()
            .ok_or_else(|| internal("Unable to calculate the transaction fee."))?
            .to_sat();
        let fee_difference_vs_private = fee_difference(fee, private_fee)?;
        let proposal_id = Uuid::new_v4().to_string();
        let encoded = encode_psbt(&psbt);
        let created_at = now();
        transaction.execute(
        "INSERT INTO groot_proposals (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, selection_strategy, fee_difference_vs_private) VALUES (?1,?2,?3,?4,?5,?6,?7,'collecting',?8,?9,?10)",
        params![proposal_id, address.to_string(), label, amount, fee, applied_fee_rate, encoded, created_at, selection_strategy, fee_difference_vs_private],
    ).map_err(internal)?;
        label_provenance::assign_labels(
            &transaction,
            &labels,
            LabelOrigin::Payment,
            "transaction_intent",
            &proposal_id,
            created_at,
        )
        .map_err(internal)?;
        wallet.persist(&mut transaction).map_err(internal)?;
        drop(wallet);
        transaction.commit().map_err(internal)?;
        load_multisig_proposal(&mut db, &metadata, &proposal_id)
    })();
    diagnostics::record_result(
        &app,
        &state,
        diagnostics::DiagnosticEventKind::TransactionPrepared,
        context,
        &result,
    );
    result
}

#[tauri::command]
pub async fn multisig_policy_renewal_prepare(
    app: AppHandle,
    outpoint: String,
    labels: Vec<String>,
    fee_rate: String,
) -> ApiResult<MultisigProposalDto> {
    let expected_wallet_id = load_registry(&app)?.selected_wallet_id;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();

    let _operation = operation_guard(&state)?;
        if load_registry(&app)?.selected_wallet_id != expected_wallet_id {
            return Err(api_error(
                "wallet_selection_changed",
                "The selected wallet changed. Retry in the current wallet.",
            ));
        }

    require_unlocked(&app, &state)?;
    let labels = normalize_labels(labels)?;
    let label = labels[0].clone();
    let (applied_fee_rate, rate) = validate_fee_rate(&fee_rate)?;
    let selected = OutPoint::from_str(outpoint.trim()).map_err(|_| {
        api_error(
            "coin_unavailable",
            "The selected coin is not available in this wallet.",
        )
    })?;
    let metadata = read_multisig_metadata(&app)?;
    let policy = MultisigOperationPolicy::new(&metadata);
    let delayed_policy = delayed_policy_context_with_policy(&policy)?.ok_or_else(|| {
        api_error(
            "unknown_spending_path",
            "Protection renewal is available only for a verified Recovery or Inheritance wallet.",
        )
    })?;
    let mut db = open_multisig_db(&app)?;
    let mut transaction = db.transaction().map_err(internal)?;
    let frozen = frozen_outpoints(&transaction)?;
    if frozen.contains(&selected) {
        return Err(api_error(
            "coin_unavailable",
            "Unfreeze this coin before renewing its protection.",
        ));
    }
    let mut wallet = load_wallet_transaction(&mut transaction)?;
    let snapshot = snapshot_from(&wallet, &transaction, None, true, Some(&delayed_policy))?;
    if snapshot.chain_tip.status != "recent" {
        return Err(api_error(
            "network_unavailable",
            "Sync this wallet before renewing protection so coin maturity can be verified.",
        ));
    }
    let coin = snapshot
        .utxos
        .iter()
        .find(|coin| coin.outpoint == selected.to_string())
        .ok_or_else(|| {
            api_error(
                "coin_unavailable",
                "The selected coin is not available in this wallet.",
            )
        })?;
    if !matches!(
        coin.policy_maturity.as_ref().map(|value| value.state),
        Some(MaturityState::Mature)
    ) && !(metadata.policy_type.contains("continuity") && coin.confirmations > 0) {
        return Err(api_error(
            "coin_unavailable",
            "The extra recovery or heir key cannot spend this coin yet.",
        ));
    }

    let (psbt, destination) = build_policy_renewal(&mut wallet, selected, rate)?;
    let destination_address = destination.to_string();
    let destination_script = destination.script_pubkey();
    enforce_change_recovery_gap(&transaction, &wallet, &psbt)?;
    let amount = psbt
        .unsigned_tx
        .output
        .iter()
        .find(|output| output.script_pubkey == destination_script)
        .map(|output| output.value.to_sat())
        .ok_or_else(|| {
            api_error(
                "insufficient_funds",
                "The selected coin cannot cover the network fee.",
            )
        })?;
    crate::release_policy::validate_spend(network(), 1, amount).map_err(release_spend_api_error)?;
    let fee = psbt
        .fee_amount()
        .ok_or_else(|| internal("Unable to calculate the transaction fee."))?
        .to_sat();
    let proposal_id = Uuid::new_v4().to_string();
    let encoded = encode_psbt(&psbt);
    let created_at = now();
    transaction.execute(
        "INSERT INTO groot_proposals (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, selection_strategy, fee_difference_vs_private) VALUES (?1,?2,?3,?4,?5,?6,?7,'collecting',?8,'manual',NULL)",
        params![proposal_id, destination_address, label, amount, fee, applied_fee_rate, encoded, created_at],
    ).map_err(internal)?;
    label_provenance::assign_labels(
        &transaction,
        &labels,
        LabelOrigin::Payment,
        "transaction_intent",
        &proposal_id,
        created_at,
    )
    .map_err(internal)?;
    wallet.persist(&mut transaction).map_err(internal)?;
    drop(wallet);
    transaction.commit().map_err(internal)?;
    load_multisig_proposal_with_policy(&mut db, &policy, &proposal_id)
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn multisig_spending_paths(
    app: AppHandle,
    outpoint: String,
) -> ApiResult<Vec<SpendingPathDetailsDto>> {
    if outpoint.len() > 80 || OutPoint::from_str(&outpoint).is_err() {
        return Err(api_error(
            "coin_unavailable",
            "Choose a valid coin from this wallet.",
        ));
    }
    let expected_wallet_id = load_registry(&app)?.selected_wallet_id;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _operation = operation_guard(&state)?;
        if load_registry(&app)?.selected_wallet_id != expected_wallet_id {
            return Err(api_error(
                "wallet_selection_changed",
                "The selected wallet changed. Retry in the current wallet.",
            ));
        }
        require_unlocked(&app, &state)?;
        let metadata = read_multisig_metadata(&app)?;
        let analysis = verified_analysis(&metadata)?;
        let mut db = open_multisig_db(&app)?;
        let wallet = load_wallet(&mut db)?;
        let snapshot = snapshot_from(&wallet, &db, None, true, None)?;
        let coin = snapshot
            .utxos
            .iter()
            .find(|coin| coin.outpoint == outpoint)
            .ok_or_else(|| {
                api_error(
                    "coin_unavailable",
                    "The selected coin is not available in this wallet.",
                )
            })?;
        (0..analysis.paths.len())
            .map(|index| {
                path_details(
                    &metadata,
                    &analysis,
                    index,
                    (coin.confirmations > 0).then_some(coin.confirmations),
                    snapshot.chain_tip.status == "recent",
                    coin.frozen,
                )
            })
            .collect()
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn multisig_delayed_spend_prepare(
    app: AppHandle,
    outpoint: String,
    recipient: String,
    labels: Vec<String>,
    fee_rate: String,
    path_index: Option<usize>,
) -> ApiResult<MultisigProposalDto> {
    let expected_wallet_id = load_registry(&app)?.selected_wallet_id;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();

    let _operation = operation_guard(&state)?;
        if load_registry(&app)?.selected_wallet_id != expected_wallet_id {
            return Err(api_error(
                "wallet_selection_changed",
                "The selected wallet changed. Retry in the current wallet.",
            ));
        }

    require_unlocked(&app, &state)?;
    let labels = normalize_labels(labels)?;
    let label = labels[0].clone();
    let destination = Address::from_str(recipient.trim())
        .map_err(|_| {
            api_error(
                "invalid_address",
                format!("Enter a valid {} Bitcoin address.", network_name()),
            )
        })?
        .require_network(network())
        .map_err(|_| {
            api_error(
                "invalid_address",
                format!("The address is not for {}.", network_name()),
            )
        })?;
    validate_supported_payment_destination(&destination)?;
    let (applied_fee_rate, rate) = validate_fee_rate(&fee_rate)?;
    let selected = OutPoint::from_str(outpoint.trim()).map_err(|_| {
        api_error(
            "coin_unavailable",
            "The selected coin is not available in this wallet.",
        )
    })?;
    let metadata = read_multisig_metadata(&app)?;
    let policy = MultisigOperationPolicy::new(&metadata);
    let delayed_policy = delayed_policy_context_with_policy(&policy)?.ok_or_else(|| {
        api_error(
            "unknown_spending_path",
            "Recovery-key spending is available only for a verified delayed policy.",
        )
    })?;
    let mut db = open_multisig_db(&app)?;
    let mut transaction = db.transaction().map_err(internal)?;
    let frozen = frozen_outpoints(&transaction)?;
    if frozen.contains(&selected) {
        return Err(api_error(
            "coin_unavailable",
            "Unfreeze this coin before spending with the recovery key.",
        ));
    }
    let mut wallet = load_wallet_transaction(&mut transaction)?;
    let snapshot = snapshot_from(&wallet, &transaction, None, true, Some(&delayed_policy))?;
    if snapshot.chain_tip.status != "recent" {
        return Err(api_error(
            "network_unavailable",
            "Sync this wallet before using the recovery key so coin maturity can be verified.",
        ));
    }
    let coin = snapshot
        .utxos
        .iter()
        .find(|coin| coin.outpoint == selected.to_string())
        .ok_or_else(|| {
            api_error(
                "coin_unavailable",
                "The selected coin is not available in this wallet.",
            )
        })?;
        let index = path_index.unwrap_or(1);
        if index == 0 { return Err(api_error("unknown_spending_path", "Choose a delayed path for this payment.")); }
        let analysis = policy.analysis()?.ok_or_else(|| internal("Missing verified policy analysis"))?;
        let details = path_details(&metadata, analysis, index, (coin.confirmations > 0).then_some(coin.confirmations), true, false)?;
        if !details.available { return Err(api_error("immature_spending_path", details.reason.unwrap_or("The selected path is unavailable."))); }
        let psbt = if matches!(metadata.recovery_template, Some(RecoveryTemplate::Recovery { .. })) {
            build_delayed_policy_sweep(&mut wallet, selected, &destination, rate)?
        } else {
            build_named_policy_sweep_with_analysis(&mut wallet, &metadata, analysis, index, selected, &destination, rate)?
        };
        if selected_delayed_index(analysis, &psbt)? != index { return Err(api_error("proposal_mismatch", "The transaction selected a different spending path.")); }
        validate_named_path_with_analysis(&wallet, &transaction, &metadata, analysis, &psbt, index)?;
    if psbt.unsigned_tx.input.len() != 1 || psbt.unsigned_tx.output.len() != 1 {
        return Err(api_error(
            "proposal_mismatch",
            "A recovery-key spend must contain exactly one selected coin and one destination.",
        ));
    }
    let amount = psbt.unsigned_tx.output[0].value.to_sat();
    crate::release_policy::validate_spend(network(), 1, amount).map_err(release_spend_api_error)?;
    let fee = psbt
        .fee_amount()
        .ok_or_else(|| internal("Unable to calculate the transaction fee."))?
        .to_sat();
    let proposal_id = Uuid::new_v4().to_string();
    let encoded = encode_psbt(&psbt);
    let created_at = now();
    transaction.execute(
        "INSERT INTO groot_proposals (proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, selection_strategy, fee_difference_vs_private) VALUES (?1,?2,?3,?4,?5,?6,?7,'collecting',?8,'recovery_key',NULL)",
        params![proposal_id, destination.to_string(), label, amount, fee, applied_fee_rate, encoded, created_at],
    ).map_err(internal)?;
    transaction
        .execute(
            "INSERT INTO groot_proposal_spend_paths (proposal_id, spend_path) VALUES (?1,'delayed')",
            params![proposal_id],
        )
        .map_err(internal)?;
    label_provenance::assign_labels(
        &transaction,
        &labels,
        LabelOrigin::Payment,
        "transaction_intent",
        &proposal_id,
        created_at,
    )
    .map_err(internal)?;
    wallet.persist(&mut transaction).map_err(internal)?;
    drop(wallet);
    transaction.commit().map_err(internal)?;
    load_multisig_proposal_with_policy(&mut db, &policy, &proposal_id)
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn multisig_tx_max_spend(
    app: AppHandle,
    recipient: String,
    fee_rate: String,
    coin_selection: CoinSelectionInput,
) -> ApiResult<MaxSpendDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        multisig_tx_max_spend_blocking(app.clone(), state, recipient, fee_rate, coin_selection)
    })
    .await
    .map_err(internal)?
}

fn multisig_tx_max_spend_blocking(
    app: AppHandle,
    state: State<'_, AppState>,
    recipient: String,
    fee_rate: String,
    coin_selection: CoinSelectionInput,
) -> ApiResult<MaxSpendDto> {
    let _operation = operation_guard(&state)?;
    require_unlocked(&app, &state)?;
    let address = Address::from_str(recipient.trim())
        .map_err(|_| {
            api_error(
                "invalid_address",
                format!("Enter a valid {} Bitcoin address.", network_name()),
            )
        })?
        .require_network(network())
        .map_err(|_| {
            api_error(
                "invalid_address",
                format!("The address is not for {}.", network_name()),
            )
        })?;
    validate_supported_payment_destination(&address)?;
    let (_applied, rate) = validate_fee_rate(&fee_rate)?;
    let uses_delayed_policy = read_multisig_metadata(&app)?.recovery_template.is_some();
    let mut db = open_multisig_db(&app)?;
    let mut transaction = db.transaction().map_err(internal)?;
    let frozen = frozen_outpoints(&transaction)?;
    let mut wallet = load_wallet_transaction(&mut transaction)?;
    let psbt = match coin_selection {
        CoinSelectionInput::Auto { strategy } => {
            label_provenance::reconcile_wallet_outputs(&wallet, &transaction, now())
                .map_err(internal)?;
            let privacy = label_provenance::coin_privacy_map(&transaction).map_err(internal)?;
            let policy_paths = if uses_delayed_policy {
                immediate_policy_paths(&wallet)?
            } else {
                Vec::new()
            };
            let mut builder = wallet
                .build_tx()
                .coin_selection(PrivacyAwareCoinSelection::new(strategy, privacy));
            builder
                .drain_wallet()
                .drain_to(address.script_pubkey())
                .fee_rate(rate)
                .unspendable(frozen)
                .add_global_xpubs();
            for (keychain, path) in policy_paths {
                builder.policy_path(path, keychain);
            }
            builder.finish().map_err(create_tx_api_error)?
        }
        CoinSelectionInput::Manual { outpoints } => {
            let selected = validate_manual_outpoints(&outpoints, &frozen)?;
            let policy_paths = if uses_delayed_policy {
                immediate_policy_paths(&wallet)?
            } else {
                Vec::new()
            };
            let mut builder = wallet.build_tx();
            builder
                .add_utxos(&selected)
                .map_err(|_| {
                    api_error(
                        "coin_unavailable",
                        "A selected coin is not available in this wallet.",
                    )
                })?
                .manually_selected_only()
                .drain_to(address.script_pubkey())
                .fee_rate(rate)
                .add_global_xpubs();
            for (keychain, path) in policy_paths {
                builder.policy_path(path, keychain);
            }
            builder.finish().map_err(create_tx_api_error)?
        }
    };
    let amount = psbt
        .unsigned_tx
        .output
        .iter()
        .find(|output| output.script_pubkey == address.script_pubkey())
        .map(|output| output.value.to_sat())
        .ok_or_else(|| {
            api_error(
                "insufficient_funds",
                "The selected balance cannot cover the network fee.",
            )
        })?;
    let fee = psbt
        .fee_amount()
        .ok_or_else(|| internal("Unable to calculate the transaction fee."))?
        .to_sat();
    Ok(MaxSpendDto { amount, fee })
}
#[tauri::command]
pub async fn multisig_proposals(app: AppHandle) -> ApiResult<Vec<MultisigProposalDto>> {
    with_selected_proposal_db(app, true, |app, db| {
        let metadata = read_multisig_metadata(app)?;
        let policy = MultisigOperationPolicy::new(&metadata);
        let wallet = load_wallet(db)?;
        let mut statement = db.prepare(
            "SELECT proposal_id, recipient, label, amount, fee, fee_rate, psbt, status, created_at, selection_strategy, fee_difference_vs_private FROM groot_proposals WHERE status IN ('collecting','ready') ORDER BY created_at DESC",
        ).map_err(internal)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                ))
            })
            .map_err(internal)?;
        rows.map(|row| {
            row.map_err(internal)
                .and_then(|row| proposal_dto_with_policy(row, &policy, &wallet, db))
        })
        .collect()
    })
    .await
}

pub(crate) fn import_multisig_proposal(
    app: &AppHandle,
    proposal_id: &str,
    signed_psbt: &str,
) -> ApiResult<MultisigProposalDto> {
    let metadata = read_multisig_metadata(app)?;
    let mut db = open_multisig_db(app)?;
    import_multisig_proposal_in_db(&mut db, &metadata, proposal_id, signed_psbt)
}

pub(crate) fn import_multisig_proposal_in_db(
    db: &mut Connection,
    metadata: &MultisigWalletDto,
    proposal_id: &str,
    signed_psbt: &str,
) -> ApiResult<MultisigProposalDto> {
    let policy = MultisigOperationPolicy::new(metadata);
    import_multisig_proposal_with_policy(db, &policy, proposal_id, signed_psbt)
}

fn import_multisig_proposal_with_policy(
    db: &mut Connection,
    policy: &MultisigOperationPolicy<'_>,
    proposal_id: &str,
    signed_psbt: &str,
) -> ApiResult<MultisigProposalDto> {
    let metadata = policy.metadata();
    let current = load_multisig_proposal_with_policy(db, policy, proposal_id)?;
    require_available_proposal_inputs(&current)?;
    let original_encoded = current.psbt.clone();
    let mut original = decode_psbt(&original_encoded).map_err(proposal_api_error)?;
    let imported = decode_psbt(signed_psbt).map_err(proposal_api_error)?;
    let signing = proposal_signing_context_with_policy(db, policy, proposal_id)?;
    if let Some(index) = signing.path_index.filter(|index| *index > 0) {
        let wallet = load_wallet(db)?;
        let analysis = signing
            .policy_analysis
            .as_ref()
            .ok_or_else(|| internal("Missing verified policy analysis"))?;
        validate_named_path_with_analysis(&wallet, db, metadata, analysis, &original, index)?;
    }
    let mut progress = merge_signed_psbt(
        &mut original,
        imported,
        &signing.fingerprints,
        signing.required,
    )
    .map_err(proposal_api_error)?;
    if let Some(index) = signing.path_index {
        progress.can_finalize &=
            path_signature_quorum(metadata, index, &progress.signed_fingerprints);
    }
    if progress.can_finalize {
        let wallet = load_wallet(db)?;
        let mut validation = original.clone();
        bind_psbt_inputs_to_wallet(&wallet, &mut validation)?;
        if !finalize_multisig_policy_psbt(&wallet, metadata, &mut validation)? {
            return Err(api_error(
                "finalization_failed",
                "The collected signatures do not validly satisfy this wallet policy.",
            ));
        }
    }
    let status = if progress.can_finalize {
        "ready"
    } else {
        "collecting"
    };
    let changed = db.execute(
        "UPDATE groot_proposals SET psbt = ?1, status = ?2 WHERE proposal_id = ?3 AND status IN ('collecting','ready') AND psbt = ?4",
        params![encode_psbt(&original), status, proposal_id, original_encoded],
    ).map_err(internal)?;
    if changed != 1 {
        return Err(api_error(
            "proposal_mismatch",
            "The proposal changed while signatures were being merged. Reload it and try again.",
        ));
    }
    load_multisig_proposal_with_policy(db, policy, proposal_id)
}

#[cfg(test)]
pub(crate) fn finalized_multisig_proposal_transaction(
    db: &mut Connection,
    metadata: &MultisigWalletDto,
    proposal_id: &str,
    reviewed_psbt: &str,
) -> ApiResult<Transaction> {
    let policy = MultisigOperationPolicy::new(metadata);
    finalized_multisig_proposal_transaction_with_policy(db, &policy, proposal_id, reviewed_psbt)
}

fn finalized_multisig_proposal_transaction_with_policy(
    db: &mut Connection,
    policy: &MultisigOperationPolicy<'_>,
    proposal_id: &str,
    reviewed_psbt: &str,
) -> ApiResult<Transaction> {
    let metadata = policy.metadata();
    let proposal = load_multisig_proposal_with_policy(db, policy, proposal_id)?;
    require_available_proposal_inputs(&proposal)?;
    require_reviewed_psbt_unchanged(
        &proposal.psbt,
        reviewed_psbt,
        "The signed proposal changed after review. Reload it before broadcast.",
    )?;
    let mut psbt = decode_psbt(&proposal.psbt).map_err(proposal_api_error)?;
    let wallet = load_wallet(db)?;
    let signing = proposal_signing_context_with_policy(db, policy, proposal_id)?;
    if let Some(index) = signing.path_index.filter(|index| *index > 0) {
        let analysis = signing
            .policy_analysis
            .as_ref()
            .ok_or_else(|| internal("Missing verified policy analysis"))?;
        validate_named_path_with_analysis(&wallet, db, metadata, analysis, &psbt, index)?;
    }
    if !proposal.can_finalize {
        return Err(api_error(
            "insufficient_signatures",
            if proposal.signed >= proposal.required {
                "Collect the required signer roles for this spending path before broadcasting."
            } else {
                "Collect the required signatures before broadcasting."
            },
        ));
    }
    bind_psbt_inputs_to_wallet(&wallet, &mut psbt)?;
    let acceleration = proposal_acceleration_method(db, proposal_id)?;
    if matches!(acceleration, Some(AccelerationMethod::Rbf)) {
        validate_rbf_original_intent(
            db,
            &wallet,
            proposal_id,
            &proposal.recipient,
            proposal.amount,
        )?;
    }
    validate_release_spend(
        &wallet,
        &psbt,
        &proposal.recipient,
        proposal.amount,
        acceleration,
    )?;
    validate_psbt_excludes_frozen(&psbt, &frozen_outpoints(db)?)?;
    if !finalize_multisig_policy_psbt(&wallet, metadata, &mut psbt)? {
        return Err(api_error(
            "finalization_failed",
            "The signed transaction does not satisfy the wallet policy.",
        ));
    }
    psbt.extract_tx().map_err(internal)
}

fn require_available_proposal_inputs(proposal: &MultisigProposalDto) -> ApiResult<()> {
    if proposal.inputs_available {
        Ok(())
    } else {
        Err(api_error(
            "coin_unavailable",
            "This payment uses coins no longer available in the wallet. Sync, then cancel it and prepare a new payment; no signatures were changed.",
        ))
    }
}

#[tauri::command]
pub async fn multisig_proposal_import(
    app: AppHandle,
    proposal_id: String,
    reviewed_psbt: String,
    signed_psbt: String,
) -> ApiResult<MultisigProposalDto> {
    let expected_wallet_id = load_registry(&app)?.selected_wallet_id;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();

        let _operation = operation_guard(&state)?;
        if load_registry(&app)?.selected_wallet_id != expected_wallet_id {
            return Err(api_error(
                "wallet_selection_changed",
                "The selected wallet changed. Retry in the current wallet.",
            ));
        }

        require_unlocked(&app, &state)?;
        let metadata = read_multisig_metadata(&app)?;
        let policy = MultisigOperationPolicy::new(&metadata);
        let mut db = open_multisig_db(&app)?;
        let current = load_multisig_proposal_with_policy(&mut db, &policy, &proposal_id)?;
        require_reviewed_psbt_unchanged(
            &current.psbt,
            &reviewed_psbt,
            "The proposal changed after review. Reload it before importing a signature.",
        )?;
        import_multisig_proposal_with_policy(&mut db, &policy, &proposal_id, &signed_psbt)
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn multisig_proposal_discard_signature(
    app: AppHandle,
    proposal_id: String,
    reviewed_psbt: String,
    signer_fingerprint: String,
) -> ApiResult<MultisigProposalDto> {
    let expected_wallet_id = load_registry(&app)?.selected_wallet_id;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();

    let _operation = operation_guard(&state)?;
        if load_registry(&app)?.selected_wallet_id != expected_wallet_id {
            return Err(api_error(
                "wallet_selection_changed",
                "The selected wallet changed. Retry in the current wallet.",
            ));
        }

    require_unlocked(&app, &state)?;
    let metadata = read_multisig_metadata(&app)?;
    let policy = MultisigOperationPolicy::new(&metadata);
    let mut db = open_multisig_db(&app)?;
    let current = load_multisig_proposal_with_policy(&mut db, &policy, &proposal_id)?;
    require_reviewed_psbt_unchanged(
        &current.psbt,
        &reviewed_psbt,
        "The proposal changed after review. Reload it before discarding a signature.",
    )?;

    let signer = Fingerprint::from_str(signer_fingerprint.trim()).map_err(|_| {
        api_error(
            "unknown_signer",
            "The selected signer does not belong to this wallet. No signatures were changed.",
        )
    })?;
    let signing = proposal_signing_context_with_policy(&db, &policy, &proposal_id)?;
    let mut psbt = decode_psbt(&current.psbt).map_err(proposal_api_error)?;
    let progress =
        discard_signer_signature(&mut psbt, signer, &signing.fingerprints, signing.required)
            .map_err(proposal_api_error)?;
    let mut progress = progress;
    if let Some(index) = signing.path_index {
        progress.can_finalize &=
            path_signature_quorum(&metadata, index, &progress.signed_fingerprints);
    }
    let status = if progress.can_finalize {
        "ready"
    } else {
        "collecting"
    };
    let changed = db
        .execute(
            "UPDATE groot_proposals SET psbt = ?1, status = ?2 WHERE proposal_id = ?3 AND status IN ('collecting','ready') AND psbt = ?4",
            params![encode_psbt(&psbt), status, proposal_id, reviewed_psbt],
        )
        .map_err(internal)?;
    if changed != 1 {
        return Err(api_error(
            "proposal_mismatch",
            "The proposal changed while the signature was being discarded. Reload it and try again.",
        ));
    }
    load_multisig_proposal_with_policy(&mut db, &policy, &proposal_id)
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn hardware_sign_multisig(
    app: AppHandle,
    state: State<'_, AppState>,
    proposal_id: String,
    device_id: String,
    reviewed_psbt: String,
) -> ApiResult<MultisigProposalDto> {
    require_desktop_key_operation()?;
    let context = diagnostics::DiagnosticContext {
        wallet_kind: Some(diagnostics::DiagnosticWalletKind::Multisig),
        ..Default::default()
    };
    diagnostics::record(
        &app,
        &state,
        diagnostics::DiagnosticEventKind::TransactionSigned,
        diagnostics::DiagnosticOutcome::Started,
        context,
        None,
    );
    let result = async {
    let (_wallet_id, _activity) = begin_unlocked_user_operation(&app, &state)?;
    let metadata = read_multisig_metadata(&app)?;
    require_hwi_supported_multisig_policy(&metadata)?;
    let mut db = open_multisig_db(&app)?;
    let (proposal, signing) = {
        // Drop the borrowed policy scope before device I/O. The returned
        // signature is imported through a fresh metadata/validation scope.
        let policy = MultisigOperationPolicy::new(&metadata);
        let proposal = load_multisig_proposal_with_policy(&mut db, &policy, &proposal_id)?;
        require_available_proposal_inputs(&proposal)?;
        require_reviewed_psbt_unchanged(
            &proposal.psbt,
            &reviewed_psbt,
            "The proposal changed after review. Reload it before signing.",
        )?;
        let signing = proposal_signing_context_with_policy(&db, &policy, &proposal_id)?;
        (proposal, signing)
    };
    let policy_verifications = signer_policy_verification_rows(&db)?;
    drop(db);
    let reviewed_hardware_psbt = decode_psbt(&proposal.psbt).map_err(proposal_api_error)?;
    let mut signing_psbt = reviewed_hardware_psbt.clone();
    let reviewed_global_xpubs = signing_psbt.xpub.clone();
    add_multisig_global_xpubs(&mut signing_psbt, &metadata)?;
    let encoded = encode_psbt(&signing_psbt);
    let hwi = hwi_cli(&app)?;
    let device = hardware_commands::recently_scanned_hardware_device(&state, &device_id)?;
    let eligible_cosigners = metadata
        .cosigners
        .iter()
        .filter(|signer| {
            signing
                .fingerprint_strings
                .iter()
                .any(|fingerprint| fingerprint.eq_ignore_ascii_case(&signer.fingerprint))
        })
        .cloned()
        .collect::<Vec<_>>();
    let expected_signers =
        hardware_commands::saved_cosigner_candidates_for_device(&eligible_cosigners, &device)?;
    let (signed, signing_identity) = tauri::async_runtime::spawn_blocking(move || {
        let operation = hwi.begin_signing_operation().map_err(hardware_api_error)?;
        let session = hardware_commands::scoped_cosigner_action(
            &hwi,
            &operation,
            &device,
            &expected_signers,
            crate::hardware::HwiSessionAction::Sign,
            Some(&encoded),
            |signer| {
                let identity = VerifiedHardwareIdentity {
                    device_type: device.device_type.clone(),
                    fingerprint: signer.fingerprint.to_ascii_lowercase(),
                };
                (!records_interactive_policy_verification(&identity.device_type)
                    || has_signer_policy_verification(&policy_verifications, &identity))
                    && (!identity.device_type.eq_ignore_ascii_case("coldcard")
                        || has_coldcard_policy_acknowledgement(&policy_verifications, &identity))
            },
        )?;
        let (session_output, identity) = if let Some((output, identity)) = session {
            (Some(output), identity)
        } else {
            let identity = hardware_commands::prove_live_cosigner_identity_for_candidates(
                &hwi, &operation, &device, &expected_signers,
            )?;
            (None, identity)
        };
        if records_interactive_policy_verification(&identity.device_type)
            && !has_signer_policy_verification(&policy_verifications, &identity)
        {
            return Err(api_error(
                "invalid_hardware_request",
                "Verify this signer's wallet policy and first address before signing.",
            ));
        }
        if identity.device_type.eq_ignore_ascii_case("coldcard")
            && !has_coldcard_policy_acknowledgement(&policy_verifications, &identity)
        {
            return Err(api_error(
                "invalid_hardware_request",
                "Import and verify this wallet's policy file on Coldcard before signing.",
            ));
        }
        let output = match session_output {
            Some(output) => output,
            None => hwi
                .sign_psbt_in_operation(&operation, &identity.device_type, &device.path, &encoded)
                .map_err(|error| hardware_signing_api_error(error, &identity.device_type, true))?,
        };
        let response: HwiPsbt = serde_json::from_slice(&output).map_err(internal)?;
        let signed = response.psbt.ok_or_else(|| {
            drop(response.error);
            missing_hardware_psbt(
                &identity.device_type,
                response.code,
                "The device did not return a signed PSBT.",
                true,
            )
        })?;
        Ok::<_, ApiError>((signed, identity))
    })
    .await
    .map_err(internal)??;
    let returned_psbt = decode_psbt(&signed).map_err(proposal_api_error)?;
    let mut signed_psbt = hardware_signature_response(&reviewed_hardware_psbt, returned_psbt)
        .map_err(proposal_api_error)?;
    let returned_progress =
        signature_progress(&signed_psbt, &signing.fingerprints, signing.required)
            .map_err(proposal_api_error)?;
    let signer_was_already_present = proposal
        .signed_fingerprints
        .iter()
        .any(|fingerprint| fingerprint.eq_ignore_ascii_case(&signing_identity.fingerprint));
    let signer_is_present = returned_progress
        .signed_fingerprints
        .iter()
        .any(|fingerprint| fingerprint.eq_ignore_ascii_case(&signing_identity.fingerprint));
    if !signer_was_already_present && !signer_is_present {
        let message = if signing_identity.device_type.eq_ignore_ascii_case("ledger") {
            "Ledger returned the PSBT without adding its signature. Keep Bitcoin Test open and approve the wallet policy and transaction on-device, then try again. No signatures were changed."
        } else {
            "The hardware signer returned the PSBT without adding its signature. Review any message on the device and try again. No signatures were changed."
        };
        return Err(api_error("hardware_signature_missing", message));
    }
    signed_psbt.xpub = reviewed_global_xpubs;
    import_multisig_proposal(&app, &proposal_id, &encode_psbt(&signed_psbt))
    }.await;
    diagnostics::record_result(
        &app,
        &state,
        diagnostics::DiagnosticEventKind::TransactionSigned,
        context,
        &result,
    );
    result
}

#[tauri::command]
pub async fn multisig_proposal_broadcast(
    app: AppHandle,
    proposal_id: String,
    reviewed_psbt: String,
    credential: String,
) -> ApiResult<BroadcastResultDto> {
    let credential = Zeroizing::new(credential);
    require_desktop_key_operation()?;
    let diagnostic_app = app.clone();
    let context = diagnostics::DiagnosticContext {
        wallet_kind: Some(diagnostics::DiagnosticWalletKind::Multisig),
        ..Default::default()
    };
    diagnostics::record(
        &app,
        &app.state::<AppState>(),
        diagnostics::DiagnosticEventKind::TransactionBroadcast,
        diagnostics::DiagnosticOutcome::Started,
        context,
        None,
    );
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _operation = operation_guard(&state)?;
        require_unlocked(&app, &state)?;
        check_auth_throttle(&app, &state)?;
        let credential_result = verify_multisig_credential(&app, credential.as_str());
        record_auth_result(&app, &state, &credential_result)?;
        credential_result?;
        let metadata = read_multisig_metadata(&app)?;
        let policy = MultisigOperationPolicy::new(&metadata);
        let mut db = open_multisig_db(&app)?;
        let transaction = finalized_multisig_proposal_transaction_with_policy(
            &mut db,
            &policy,
            &proposal_id,
            &reviewed_psbt,
        )?;
        let txid = broadcast_transaction(&app, &state, &db, &proposal_id, &transaction)?;
        Ok(accepted_broadcast_result(txid, || {
            let delayed_policy = delayed_policy_context_with_policy(&policy)?;
            let snapshot = commit_multisig_broadcast(
                &mut db,
                &transaction,
                &proposal_id,
                &txid,
                None,
                delayed_policy.as_ref(),
            )?;
            let (snapshot, sync_pending) =
                match sync_wallet_atomically(&app, &state, &mut db, true, None) {
                    Ok(snapshot) => (snapshot, false),
                    Err(_) => (snapshot, true),
                };
            Ok((snapshot, sync_pending))
        }))
    })
    .await
    .map_err(internal)?;
    let state = diagnostic_app.state::<AppState>();
    diagnostics::record_result(
        &diagnostic_app,
        &state,
        diagnostics::DiagnosticEventKind::TransactionBroadcast,
        context,
        &result,
    );
    result
}

#[tauri::command]
pub async fn multisig_proposal_cancel(app: AppHandle, proposal_id: String) -> ApiResult<()> {
    let expected_wallet_id = load_registry(&app)?.selected_wallet_id;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();

    let _operation = operation_guard(&state)?;
        if load_registry(&app)?.selected_wallet_id != expected_wallet_id {
            return Err(api_error(
                "wallet_selection_changed",
                "The selected wallet changed. Retry in the current wallet.",
            ));
        }

    require_unlocked(&app, &state)?;
    let db = open_multisig_db(&app)?;
    let changed = db.execute(
        "UPDATE groot_proposals SET status = 'cancelled' WHERE proposal_id = ?1 AND status IN ('collecting','ready')",
        params![proposal_id],
    ).map_err(internal)?;
    if changed == 1 {
        Ok(())
    } else {
        Err(api_error(
            "proposal_not_found",
            "Payment proposal was not found or is no longer active.",
        ))
    }
    })
    .await
    .map_err(internal)?
}

fn require_requested_network_setup(source_wallet_id: Option<&str>, copied: bool) -> ApiResult<()> {
    if source_wallet_id.is_some() && !copied {
        return Err(api_error(
            "invalid_node_config",
            "The selected network setup could not be copied. Check that wallet's Bitcoin Core connection and retry, or turn off reuse to create offline.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod network_setup_copy_tests {
    use super::require_requested_network_setup;

    #[test]
    fn explicitly_selected_setup_must_copy_before_multisig_profile_is_published() {
        let error = require_requested_network_setup(Some("source-wallet"), false).unwrap_err();
        assert_eq!(error.code, "invalid_node_config");
        assert!(require_requested_network_setup(Some("source-wallet"), true).is_ok());
        assert!(require_requested_network_setup(None, false).is_ok());
    }
}

#[cfg(test)]
mod stale_proposal_tests {
    use super::*;
    use bdk_wallet::bitcoin::{absolute::LockTime, transaction::Version, TxIn};

    #[test]
    fn an_externally_spent_input_cannot_remain_available_in_a_saved_proposal() {
        let first = OutPoint::from_str(&format!("{}:0", "11".repeat(32))).unwrap();
        let second = OutPoint::from_str(&format!("{}:1", "22".repeat(32))).unwrap();
        let psbt = Psbt::from_unsigned_tx(Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![
                TxIn {
                    previous_output: first,
                    ..Default::default()
                },
                TxIn {
                    previous_output: second,
                    ..Default::default()
                },
            ],
            output: vec![],
        })
        .unwrap();
        assert!(proposal_inputs_present(
            &psbt,
            &HashSet::from([first, second])
        ));
        assert!(!proposal_inputs_present(&psbt, &HashSet::from([first])));
        assert!(!proposal_inputs_present(&psbt, &HashSet::new()));
    }
}

#[tauri::command]
pub async fn multisig_create(
    app: AppHandle,
    policy: PolicyInput,
    credential: String,
    network_setup_source_wallet_id: Option<String>,
) -> ApiResult<MultisigCreationDto> {
    let credential = Zeroizing::new(credential);
    coordination_commands::require_new_multisig_without_phone_signer(&policy.cosigners)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _operation = operation_guard(&state)?;
        let _admission_cleanup = clear_new_wallet_admission_on_exit(&state);
        validate_credential(credential.as_str())?;
        reject_virtual_cosigners(&policy.cosigners)?;
        for cosigner in &policy.cosigners {
            validate_label_formatting(&cosigner.label)?;
        }
        // An offline, watch-only coordinator does not need a short-lived HWI
        // admission. Mainnet receive remains gated on durable device evidence.
        let preview = policy.preview().map_err(policy_api_error)?;
        if let Some(existing) = find_exact_descriptor_profile(
            &app,
            &load_registry(&app)?,
            &preview.external_descriptor,
        )? {
            return Err(wallet_already_exists(&existing));
        }
        let coldcard_registered =
            multisig_setup_commands::coldcard_registration_for_preview(&app, &preview)?;
        let preview_descriptor_checksum = descriptor_checksum(&preview.external_descriptor)?;
        let (id, dir) = prepare_profile_directory(&app)?;
        let result = (|| {
            let permit = database_open_permit_for_new_wallet(&state)?;
            let mut db = open_wallet_database(&dir.join("wallet.sqlite"), &permit)?;
            init_app_schema(&db)?;
            Wallet::create(
                preview.external_descriptor.clone(),
                preview.internal_descriptor.clone(),
            )
            .network(network())
            .create_wallet(&mut db)
            .map_err(internal)?;

            let pending = state
                .pending_policy_verifications
                .lock()
                .map_err(internal)?;
            for cosigner in &preview.cosigners {
                let key = format!(
                    "{}:{}",
                    preview_descriptor_checksum,
                    cosigner.fingerprint.to_ascii_lowercase()
                );
                if let Some(verification) = pending.get(&key) {
                    db.execute(
                        "INSERT INTO groot_signer_policy_verifications
                        (signer_fingerprint, device_type, scope, displayed_address, verified_at)
                     VALUES (?1, ?2, 'policy_and_address', ?3, ?4)",
                        params![
                            verification.signer_fingerprint,
                            verification.device_type,
                            verification.displayed_address,
                            verification.verified_at.parse::<u64>().map_err(internal)?
                        ],
                    )
                    .map_err(internal)?;
                }
            }
            drop(pending);

            if coldcard_registered {
                let acknowledged_at = now();
                for cosigner in &preview.cosigners {
                    if supports_coldcard_policy_acknowledgement(cosigner) {
                        db.execute(
                            "INSERT INTO groot_signer_policy_acknowledgements
                            (signer_fingerprint, device_type, scope, acknowledged_at)
                         VALUES (?1, 'coldcard', 'policy_file_acknowledgement', ?2)",
                            params![cosigner.fingerprint.to_ascii_lowercase(), acknowledged_at],
                        )
                        .map_err(internal)?;
                    }
                }
            }

            let marker = format!("groot-multisig:{}", preview.external_descriptor);
            secure_store::store(
                &dir.join("secret.json"),
                marker.as_bytes(),
                credential.as_str(),
                wallet_secret_context(id),
            )
            .map_err(secure_store_error)?;
            let wallet = MultisigWalletDto {
                kind: "multisig".to_owned(),
                name: preview.name,
                threshold: preview.threshold,
                cosigners: preview.cosigners,
                external_descriptor: preview.external_descriptor,
                internal_descriptor: preview.internal_descriptor,
                created_at: now().to_string(),
                policy_type: "standard".to_owned(),
                recovery_template: None,
                spending_paths: Vec::new(),
            };
            write_private_json(&dir.join("wallet.json"), &wallet)?;
            let network_setup = profile_commands::copy_network_setup_before_profile_commit(
                &app,
                &state,
                network_setup_source_wallet_id.as_deref(),
                id,
                credential.as_str(),
            )?;
            require_requested_network_setup(
                network_setup_source_wallet_id.as_deref(),
                network_setup.copied,
            )?;
            commit_multisig_profile(&app, id, &wallet)?;
            Ok((wallet, network_setup.copied))
        })();
        finish_new_profile_attempt(&state, id, &dir, result.is_ok())?;
        let (wallet, network_setup_copied) = result?;
        state
            .pending_policy_verifications
            .lock()
            .map_err(internal)?
            .clear();
        let _ = multisig_setup_commands::clear_multisig_setup_draft(&app);
        unlock_selected(&app, &state)?;
        reset_auth_throttle(&app, &state)?;
        diagnostics::record(
            &app,
            &state,
            diagnostics::DiagnosticEventKind::WalletCreated,
            diagnostics::DiagnosticOutcome::Succeeded,
            diagnostics::DiagnosticContext {
                wallet_kind: Some(diagnostics::DiagnosticWalletKind::Multisig),
                ..Default::default()
            },
            None,
        );
        Ok(MultisigCreationDto {
            wallet,
            network_setup_copied,
        })
    })
    .await
    .map_err(internal)?
}
#[tauri::command]
pub async fn multisig_recovery_create(
    app: AppHandle,
    name: String,
    template: RecoveryTemplate,
    cosigners: Vec<crate::multisig::CosignerInput>,
    credential: String,
    network_setup_source_wallet_id: Option<String>,
) -> ApiResult<MultisigCreationDto> {
    let credential = Zeroizing::new(credential);
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _operation = operation_guard(&state)?;
        let _admission_cleanup = clear_new_wallet_admission_on_exit(&state);
        validate_credential(credential.as_str())?;
        crate::release_policy::ensure_delayed_policy_creation_enabled(network()).map_err(|_| {
            api_error(
                "unsupported_wallet_policy",
                "Guided recovery and inheritance wallets are not included in the first mainnet release.",
            )
        })?;
        reject_virtual_cosigners(&cosigners)?;
        reject_usb_cosigners_for_delayed_policy(&cosigners)?;
        for cosigner in &cosigners {
            validate_label_formatting(&cosigner.label)?;
        }
        let policy = PolicyInput {
            name: name.clone(),
            threshold: 2,
            cosigners: cosigners.clone(),
        };
        policy.preview().map_err(policy_api_error)?;
        let analysis = analyze_template(&template, &cosigners).map_err(recovery_api_error)?;
        if let Some(existing) = find_exact_descriptor_profile(
            &app, &load_registry(&app)?, &analysis.external_descriptor,
        )? {
            return Err(wallet_already_exists(&existing));
        }
        let threshold = analysis
            .paths
            .first()
            .map(|path| path.threshold)
            .unwrap_or(2);
        let policy_type = verified_recovery_policy_type(&template, &analysis.paths);
        let (id, dir) = prepare_profile_directory(&app)?;
        let result = (|| {
            let permit = database_open_permit_for_new_wallet(&state)?;
            let mut db = open_wallet_database(&dir.join("wallet.sqlite"), &permit)?;
            init_app_schema(&db)?;
            Wallet::create(
                analysis.external_descriptor.clone(),
                analysis.internal_descriptor.clone(),
            )
            .network(network())
            .create_wallet(&mut db)
            .map_err(internal)?;
            let marker = format!("groot-multisig:{}", analysis.external_descriptor);
        secure_store::store(
            &dir.join("secret.json"),
            marker.as_bytes(),
            credential.as_str(),
            wallet_secret_context(id),
        )
            .map_err(secure_store_error)?;
            let wallet = MultisigWalletDto {
                kind: "multisig".to_owned(),
                name,
                threshold,
                cosigners,
                external_descriptor: analysis.external_descriptor,
                internal_descriptor: analysis.internal_descriptor,
                created_at: now().to_string(),
                policy_type: policy_type.to_owned(),
                recovery_template: Some(template),
                spending_paths: analysis.paths,
            };
            write_private_json(&dir.join("wallet.json"), &wallet)?;
            let network_setup = profile_commands::copy_network_setup_before_profile_commit(
                &app,
                &state,
                network_setup_source_wallet_id.as_deref(),
                id,
                credential.as_str(),
            )?;
            require_requested_network_setup(network_setup_source_wallet_id.as_deref(), network_setup.copied)?;
            commit_multisig_profile(&app, id, &wallet)?;
            Ok((wallet, network_setup.copied))
        })();
        finish_new_profile_attempt(&state, id, &dir, result.is_ok())?;
        let (wallet, network_setup_copied) = result?;
        let _ = multisig_setup_commands::clear_multisig_setup_draft(&app);
        unlock_selected(&app, &state)?;
        reset_auth_throttle(&app, &state)?;
        diagnostics::record(&app, &state, diagnostics::DiagnosticEventKind::WalletCreated, diagnostics::DiagnosticOutcome::Succeeded, diagnostics::DiagnosticContext { wallet_kind: Some(diagnostics::DiagnosticWalletKind::Multisig), ..Default::default() }, None);
        Ok(MultisigCreationDto {
            wallet,
            network_setup_copied,
        })
    })
    .await
    .map_err(internal)?
}
