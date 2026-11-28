use super::*;

const PAYMENT_DRAFT_VERSION: u8 = 1;
const MAX_DRAFT_AMOUNT_LENGTH: usize = 32;
const MAX_DRAFT_OUTPOINTS: usize = 1_000;

fn default_payment_draft_version() -> u8 {
    PAYMENT_DRAFT_VERSION
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PaymentDraftKind {
    SingleKey,
    Multisig,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaymentDraftDto {
    #[serde(default = "default_payment_draft_version")]
    pub version: u8,
    pub kind: PaymentDraftKind,
    pub wallet_id: String,
    pub address: String,
    pub labels: Vec<String>,
    pub amount: String,
    pub stage: u8,
    pub selected_coins: Vec<String>,
    pub automatic_strategy: AutomaticSelectionStrategy,
    #[serde(default)]
    pub speed: Option<String>,
    #[serde(default)]
    pub custom_fee: Option<String>,
    #[serde(default)]
    pub selected_rate: Option<f64>,
}

fn payment_draft_path(app: &AppHandle, wallet_id: Uuid) -> ApiResult<PathBuf> {
    Ok(profile_directory(app, wallet_id)?.join("payment-draft.json"))
}

fn valid_amount_input(value: &str) -> bool {
    if value.len() > MAX_DRAFT_AMOUNT_LENGTH {
        return false;
    }
    let mut decimal_points = 0;
    value.chars().all(|character| {
        if character == '.' {
            decimal_points += 1;
            decimal_points == 1
        } else {
            character.is_ascii_digit()
        }
    })
}

fn validate_payment_draft(
    mut draft: PaymentDraftDto,
    profile: &WalletProfile,
) -> ApiResult<PaymentDraftDto> {
    if draft.version != PAYMENT_DRAFT_VERSION {
        return Err(api_error(
            "wallet_corrupt",
            "The saved payment draft uses an unsupported format. The wallet and proposals were not changed.",
        ));
    }
    let wallet_id = Uuid::parse_str(&draft.wallet_id).map_err(|_| {
        api_error(
            "wallet_corrupt",
            "The saved payment draft has an invalid wallet identity.",
        )
    })?;
    if wallet_id != profile.id {
        return Err(api_error(
            "wallet_corrupt",
            "The saved payment draft belongs to a different wallet.",
        ));
    }
    let kind_matches = matches!(
        (&draft.kind, &profile.kind),
        (
            PaymentDraftKind::SingleKey,
            WalletKind::SingleKey | WalletKind::WatchOnly
        ) | (PaymentDraftKind::Multisig, WalletKind::Multisig)
    );
    if !kind_matches {
        return Err(api_error(
            "wallet_corrupt",
            "The saved payment draft does not match this wallet type.",
        ));
    }
    let address = Address::from_str(draft.address.trim())
        .map_err(|_| api_error("wallet_corrupt", "The saved payment recipient is invalid."))?
        .require_network(network())
        .map_err(|_| {
            api_error(
                "wallet_corrupt",
                "The saved payment recipient belongs to a different Bitcoin network.",
            )
        })?;
    validate_supported_payment_destination(&address).map_err(|_| {
        api_error(
            "wallet_corrupt",
            "The saved payment recipient uses an unsupported address type.",
        )
    })?;
    draft.address = address.to_string();
    draft.labels = normalize_labels(draft.labels)?;
    if !matches!(draft.stage, 1 | 2) || !valid_amount_input(&draft.amount) {
        return Err(api_error(
            "wallet_corrupt",
            "The saved payment draft contains invalid progress or amount data.",
        ));
    }
    if draft.selected_coins.len() > MAX_DRAFT_OUTPOINTS {
        return Err(api_error(
            "wallet_corrupt",
            "The saved payment draft contains too many selected coins.",
        ));
    }
    let mut selected_coins = HashSet::with_capacity(draft.selected_coins.len());
    for outpoint in &draft.selected_coins {
        OutPoint::from_str(outpoint).map_err(|_| {
            api_error(
                "wallet_corrupt",
                "The saved payment draft contains an invalid coin reference.",
            )
        })?;
        if !selected_coins.insert(outpoint) {
            return Err(api_error(
                "wallet_corrupt",
                "The saved payment draft contains a duplicate coin reference.",
            ));
        }
    }
    match draft.kind {
        PaymentDraftKind::SingleKey => {
            if !matches!(
                draft.speed.as_deref(),
                Some("slow" | "medium" | "fast" | "custom")
            ) || draft.selected_rate.is_some()
                || !valid_amount_input(draft.custom_fee.as_deref().unwrap_or_default())
            {
                return Err(api_error(
                    "wallet_corrupt",
                    "The saved payment draft contains invalid fee settings.",
                ));
            }
        }
        PaymentDraftKind::Multisig => {
            let selected_rate = draft.selected_rate.ok_or_else(|| {
                api_error(
                    "wallet_corrupt",
                    "The saved payment draft is missing its fee rate.",
                )
            })?;
            if !selected_rate.is_finite()
                || !(0.0..=10_000.0).contains(&selected_rate)
                || draft.speed.is_some()
                || draft.custom_fee.is_some()
            {
                return Err(api_error(
                    "wallet_corrupt",
                    "The saved payment draft contains invalid fee settings.",
                ));
            }
        }
    }
    Ok(draft)
}

fn read_payment_draft_path(
    path: &Path,
    profile: &WalletProfile,
) -> ApiResult<Option<PaymentDraftDto>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(internal("The saved payment draft is not a regular file."))
        }
        Ok(_) => {
            let draft = serde_json::from_str::<PaymentDraftDto>(&read_private_text(path)?)
                .map_err(|_| {
                    api_error(
                        "wallet_corrupt",
                        "The saved payment draft is corrupt. The wallet and proposals were not changed.",
                    )
                })?;
            validate_payment_draft(draft, profile).map(Some)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(internal(error)),
    }
}

fn clear_payment_draft_path(path: &Path) -> ApiResult<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(internal("The saved payment draft is not a regular file."))
        }
        Ok(_) => {
            fs::remove_file(path).map_err(internal)?;
            #[cfg(unix)]
            if let Some(parent) = path.parent() {
                File::open(parent)
                    .and_then(|directory| directory.sync_all())
                    .map_err(internal)?;
            }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(internal(error)),
    }
}

fn requested_draft_wallet(value: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| {
        api_error(
            "wallet_selection_changed",
            "The requested wallet identity is invalid. Retry from the current wallet.",
        )
    })
}

fn capture_draft_context(app: &AppHandle, requested: Uuid) -> ApiResult<WalletCommandContext> {
    let context = capture_unlocked_wallet_command_context(app)?;
    validate_read_wallet(context.wallet_id, requested)?;
    Ok(context)
}

// The action receives only the admitted UUID, after epoch/session revalidation.
// Keep this metadata-only operation available while Core stages an isolated write.
fn with_payment_draft_operation<T>(
    state: &AppState,
    context: WalletCommandContext,
    current: impl FnOnce() -> ApiResult<WalletCommandContext>,
    action: impl FnOnce(Uuid) -> ApiResult<T>,
) -> ApiResult<T> {
    let _operation = metadata_operation_guard(state, context, current)?;
    action(context.wallet_id)
}

// FIFO starts when a command first polls this gate, after capturing its target
// and session. Keep the guard until its worker finishes so an earlier clear
// cannot overwrite a later save when blocking workers are scheduled out of order.
// This orders native admissions; it does not promise transport arrival order.
async fn queue_payment_draft_operation<T: Send + 'static>(
    state: &AppState,
    action: impl FnOnce() -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    let queue = Arc::clone(&state.payment_draft_operations)
        .lock_owned()
        .await;
    tauri::async_runtime::spawn_blocking(move || {
        // A response can disappear while an uncancellable blocking worker is
        // still scheduled/running. Worker ownership preserves serialization.
        let _queue = queue;
        action()
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn payment_draft(
    app: AppHandle,
    wallet_id: String,
) -> ApiResult<Option<PaymentDraftDto>> {
    let requested = requested_draft_wallet(&wallet_id)?;
    let context = capture_draft_context(&app, requested)?;
    let queued_app = app.clone();
    let queued_state = app.state::<AppState>();
    queue_payment_draft_operation(&queued_state, move || {
        let app = queued_app;
        let state = app.state::<AppState>();
        with_payment_draft_operation(
            &state,
            context,
            || recheck_unlocked_wallet_command_context(&app, &state, context),
            |wallet_id| {
                let profile = selected_profile(&app)?;
                validate_read_wallet(profile.id, wallet_id)?;
                read_payment_draft_path(&payment_draft_path(&app, wallet_id)?, &profile)
            },
        )
    })
    .await
}

#[tauri::command]
pub async fn payment_draft_save(
    app: AppHandle,
    mut draft: PaymentDraftDto,
) -> ApiResult<PaymentDraftDto> {
    let requested = requested_draft_wallet(&draft.wallet_id)?;
    let context = capture_draft_context(&app, requested)?;
    let queued_app = app.clone();
    let queued_state = app.state::<AppState>();
    queue_payment_draft_operation(&queued_state, move || {
        let app = queued_app;
        let state = app.state::<AppState>();
        with_payment_draft_operation(
            &state,
            context,
            || recheck_unlocked_wallet_command_context(&app, &state, context),
            |wallet_id| {
                let profile = selected_profile(&app)?;
                validate_read_wallet(profile.id, wallet_id)?;
                draft.version = PAYMENT_DRAFT_VERSION;
                let draft = validate_payment_draft(draft, &profile)?;
                write_private_json(&payment_draft_path(&app, wallet_id)?, &draft)?;
                Ok(draft)
            },
        )
    })
    .await
}

#[tauri::command]
pub async fn payment_draft_clear(app: AppHandle, wallet_id: String) -> ApiResult<()> {
    let requested = requested_draft_wallet(&wallet_id)?;
    let context = capture_draft_context(&app, requested)?;
    let queued_app = app.clone();
    let queued_state = app.state::<AppState>();
    queue_payment_draft_operation(&queued_state, move || {
        let app = queued_app;
        let state = app.state::<AppState>();
        with_payment_draft_operation(
            &state,
            context,
            || recheck_unlocked_wallet_command_context(&app, &state, context),
            |wallet_id| clear_payment_draft_path(&payment_draft_path(&app, wallet_id)?),
        )
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    enum DraftAction {
        Read,
        Save,
        Clear,
    }

    struct DraftActionOutcome {
        result: ApiResult<()>,
        touched: bool,
        first: Option<Vec<u8>>,
        second: Option<Vec<u8>>,
        original_first: Vec<u8>,
        original_second: Vec<u8>,
    }

    fn queued_draft_action(
        action: DraftAction,
        transition: impl FnOnce(&AppState, &Mutex<Uuid>, Uuid, Uuid),
    ) -> DraftActionOutcome {
        use std::sync::mpsc;
        let root = std::env::temp_dir().join(format!("groot-draft-authority-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = profile(WalletKind::Multisig);
        let second = profile(WalletKind::Multisig);
        let state = AppState::default();
        // Both wallets have valid unlocked sessions. The target may not be
        // substituted even when the other wallet is already authorized too.
        state.unlocked_wallets.lock().unwrap().unlock(first.id);
        state.unlocked_wallets.lock().unwrap().unlock(second.id);
        let selected = Mutex::new(first.id);
        for wallet in [&first, &second] {
            fs::create_dir(root.join(wallet.id.to_string())).unwrap();
            write_private_json(
                &root.join(wallet.id.to_string()).join("payment-draft.json"),
                &draft(wallet, PaymentDraftKind::Multisig),
            )
            .unwrap();
        }
        let first_path = root.join(first.id.to_string()).join("payment-draft.json");
        let second_path = root.join(second.id.to_string()).join("payment-draft.json");
        let original_first = fs::read(&first_path).unwrap();
        let original_second = fs::read(&second_path).unwrap();
        let context = wallet_command_context(&state, first.id).unwrap();
        let touched = AtomicBool::new(false);
        let operation = operation_guard(&state).unwrap();
        let (started_tx, started_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                started_tx.send(()).unwrap();
                let result = with_payment_draft_operation(
                    &state,
                    context,
                    || {
                        let selected = *selected.lock().unwrap();
                        validate_read_wallet(selected, context.wallet_id)?;
                        if !state
                            .unlocked_wallets
                            .lock()
                            .map_err(internal)?
                            .is_unlocked(selected)
                        {
                            return Err(api_error(
                                "wallet_locked",
                                "Unlock the wallet before continuing.",
                            ));
                        }
                        wallet_command_context(&state, selected)
                    },
                    |wallet_id| {
                        touched.store(true, Ordering::Release);
                        assert_eq!(wallet_id, first.id);
                        let path = root.join(wallet_id.to_string()).join("payment-draft.json");
                        match action {
                            DraftAction::Read => {
                                read_payment_draft_path(&path, &first)?;
                            }
                            DraftAction::Save => {
                                let mut updated = draft(&first, PaymentDraftKind::Multisig);
                                updated.amount = "9000".to_owned();
                                write_private_json(&path, &updated)?;
                            }
                            DraftAction::Clear => clear_payment_draft_path(&path)?,
                        }
                        Ok(())
                    },
                );
                result_tx.send(result).unwrap();
            });
            started_rx.recv().unwrap();
            transition(&state, &selected, first.id, second.id);
            drop(operation);
            result_rx.recv().unwrap()
        });
        let result = DraftActionOutcome {
            result,
            touched: touched.load(Ordering::Acquire),
            first: fs::read(&first_path).ok(),
            second: fs::read(&second_path).ok(),
            original_first,
            original_second,
        };
        fs::remove_dir_all(root).unwrap();
        result
    }

    #[test]
    fn queued_drafts_never_read_write_or_clear_another_wallet_or_an_aba_selection() {
        for action in [DraftAction::Read, DraftAction::Save, DraftAction::Clear] {
            for aba in [false, true] {
                let DraftActionOutcome {
                    result,
                    touched,
                    first,
                    second,
                    original_first,
                    original_second,
                } = queued_draft_action(action, |state, selected, a, b| {
                    invalidate_wallet_command_context(state).unwrap();
                    *selected.lock().unwrap() = b;
                    if aba {
                        invalidate_wallet_command_context(state).unwrap();
                        *selected.lock().unwrap() = a;
                    }
                });
                assert_eq!(result.unwrap_err().code, "wallet_selection_changed");
                assert!(!touched);
                assert_eq!(first.as_deref(), Some(original_first.as_slice()));
                assert_eq!(second.as_deref(), Some(original_second.as_slice()));
            }
        }
    }

    #[test]
    fn queued_drafts_reject_lock_reunlock_expiry_and_global_lock_before_file_access() {
        for action in [DraftAction::Read, DraftAction::Save, DraftAction::Clear] {
            for transition in 0..4 {
                let DraftActionOutcome {
                    result,
                    touched,
                    first,
                    second,
                    original_first,
                    original_second,
                } = queued_draft_action(action, |state, _, wallet_id, _| {
                    if transition != 2 {
                        invalidate_wallet_command_context(state).unwrap();
                    }
                    if transition == 3 {
                        state.unlocked_wallets.lock().unwrap().lock_all();
                    } else {
                        state.unlocked_wallets.lock().unwrap().lock(wallet_id);
                    }
                    if transition == 1 {
                        state.unlocked_wallets.lock().unwrap().unlock(wallet_id);
                    }
                });
                assert_eq!(
                    result.unwrap_err().code,
                    if transition == 1 {
                        "wallet_selection_changed"
                    } else {
                        "wallet_locked"
                    }
                );
                assert!(!touched);
                assert_eq!(first.as_deref(), Some(original_first.as_slice()));
                assert_eq!(second.as_deref(), Some(original_second.as_slice()));
            }
        }
    }

    #[test]
    fn current_draft_operations_access_only_the_captured_wallet() {
        for action in [DraftAction::Read, DraftAction::Save, DraftAction::Clear] {
            let DraftActionOutcome {
                result,
                touched,
                first,
                second,
                original_first,
                original_second,
            } = queued_draft_action(action, |_, _, _, _| {});
            result.unwrap();
            assert!(touched);
            assert_eq!(second.as_deref(), Some(original_second.as_slice()));
            match action {
                DraftAction::Read => assert_eq!(first.as_deref(), Some(original_first.as_slice())),
                DraftAction::Save => assert_ne!(first.as_deref(), Some(original_first.as_slice())),
                DraftAction::Clear => assert!(first.is_none()),
            }
        }
    }

    #[test]
    fn draft_metadata_work_remains_available_during_safe_staged_sync() {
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
        let value = with_payment_draft_operation(
            &state,
            context,
            || wallet_command_context(&state, wallet_id),
            Ok,
        )
        .unwrap();
        assert_eq!(value, wallet_id);
    }

    #[test]
    fn admitted_draft_mutations_finish_in_order_and_recheck_queued_authority() {
        use std::future::{poll_fn, Future};
        use std::task::{Context, Poll, Waker};

        for (first_action, second_action, stale) in [
            (DraftAction::Clear, DraftAction::Save, false),
            (DraftAction::Save, DraftAction::Clear, false),
            (DraftAction::Save, DraftAction::Clear, true),
        ] {
            let root = std::env::temp_dir().join(format!("groot-draft-order-{}", Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            let path = root.join("payment-draft.json");
            let profile = profile(WalletKind::Multisig);
            let original = draft(&profile, PaymentDraftKind::Multisig);
            write_private_json(&path, &original).unwrap();
            let state = Arc::new(AppState::default());
            state.unlocked_wallets.lock().unwrap().unlock(profile.id);
            let context = wallet_command_context(&state, profile.id).unwrap();
            let order = Arc::new(Mutex::new(Vec::new()));
            let operation = |action: DraftAction, position| {
                let state = Arc::clone(&state);
                let order = Arc::clone(&order);
                let path = path.clone();
                let mut replacement = original.clone();
                replacement.amount = "9000".to_owned();
                move || {
                    with_payment_draft_operation(
                        &state,
                        context,
                        || wallet_command_context(&state, context.wallet_id),
                        |_| {
                            order.lock().unwrap().push(position);
                            match action {
                                DraftAction::Save => write_private_json(&path, &replacement),
                                DraftAction::Clear => clear_payment_draft_path(&path),
                                DraftAction::Read => unreachable!(),
                            }
                        },
                    )
                }
            };
            let held = tauri::async_runtime::block_on(state.payment_draft_operations.lock());
            let mut first = Box::pin(queue_payment_draft_operation(
                &state,
                operation(first_action, 1),
            ));
            let mut second = Box::pin(queue_payment_draft_operation(
                &state,
                operation(second_action, 2),
            ));
            // Poll actual native admission futures in order while the queue is
            // held. Later poll them in reverse order to challenge worker scheduling.
            let mut initial = Context::from_waker(Waker::noop());
            assert!(first.as_mut().poll(&mut initial).is_pending());
            assert!(second.as_mut().poll(&mut initial).is_pending());
            if stale {
                invalidate_wallet_command_context(&state).unwrap();
            }
            drop(held);
            let mut first_result = None;
            let mut second_result = None;
            tauri::async_runtime::block_on(poll_fn(|cx| {
                if second_result.is_none() {
                    if let Poll::Ready(result) = second.as_mut().poll(cx) {
                        second_result = Some(result);
                    }
                }
                if first_result.is_none() {
                    if let Poll::Ready(result) = first.as_mut().poll(cx) {
                        first_result = Some(result);
                    }
                }
                if first_result.is_some() && second_result.is_some() {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            }));
            if stale {
                for result in [first_result, second_result] {
                    assert_eq!(
                        result.unwrap().unwrap_err().code,
                        "wallet_selection_changed"
                    );
                }
                assert!(order.lock().unwrap().is_empty());
                assert_eq!(
                    read_payment_draft_path(&path, &profile).unwrap(),
                    Some(original)
                );
            } else {
                first_result.unwrap().unwrap();
                second_result.unwrap().unwrap();
                assert_eq!(*order.lock().unwrap(), vec![1, 2]);
                match second_action {
                    DraftAction::Save => assert_eq!(
                        read_payment_draft_path(&path, &profile)
                            .unwrap()
                            .unwrap()
                            .amount,
                        "9000"
                    ),
                    DraftAction::Clear => assert!(!path.exists()),
                    DraftAction::Read => unreachable!(),
                }
            }
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn disappearing_response_cannot_release_the_queue_before_its_worker_finishes() {
        use std::future::Future;
        use std::sync::mpsc;
        use std::task::{Context, Waker};

        let state = AppState::default();
        let (started_tx, started_rx) = mpsc::channel();
        let (finish_tx, finish_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let mut first = Box::pin(queue_payment_draft_operation(&state, move || {
            started_tx.send(()).unwrap();
            finish_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            finished_tx.send(()).unwrap();
            Ok(())
        }));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(first.as_mut().poll(&mut cx).is_pending());
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(first);
        assert!(state.payment_draft_operations.try_lock().is_err());
        let mut second = Box::pin(queue_payment_draft_operation(&state, move || {
            finished_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }));
        assert!(second.as_mut().poll(&mut cx).is_pending());
        finish_tx.send(()).unwrap();
        tauri::async_runtime::block_on(second).unwrap();
    }

    #[test]
    fn draft_commands_require_explicit_targets_and_share_native_context_authority() {
        assert_eq!(
            requested_draft_wallet("not-a-wallet").unwrap_err().code,
            "wallet_selection_changed"
        );
        let source = include_str!("payment_draft_commands.rs");
        for name in ["payment_draft", "payment_draft_save", "payment_draft_clear"] {
            let command = source
                .split(&format!("pub async fn {name}("))
                .nth(1)
                .unwrap()
                .split("#[tauri::command]")
                .next()
                .unwrap();
            let queue = command.find("queue_payment_draft_operation").unwrap();
            assert!(
                command.find("capture_draft_context").unwrap() < queue,
                "{name}"
            );
            assert!(
                command[queue..].contains("with_payment_draft_operation("),
                "{name}"
            );
            assert!(
                command[queue..].contains("recheck_unlocked_wallet_command_context"),
                "{name}"
            );
            assert!(
                command[queue..].contains("payment_draft_path(&app, wallet_id)"),
                "{name}"
            );
            if name != "payment_draft_save" {
                assert!(command[..queue].contains("wallet_id: String"), "{name}");
            }
        }
    }

    fn profile(kind: WalletKind) -> WalletProfile {
        WalletProfile {
            id: Uuid::new_v4(),
            name: "Draft wallet".to_owned(),
            network: network_name().to_owned(),
            kind,
            descriptor_checksum: "12345678".to_owned(),
            created_at: 1,
            backup_verified: true,
        }
    }

    fn draft(profile: &WalletProfile, kind: PaymentDraftKind) -> PaymentDraftDto {
        let address = if network() == Network::Regtest {
            "bcrt1qf6n3a54f4nqc5976hjl556ukfdas8xsnf8k9mz"
        } else {
            "tb1qf6n3a54f4nqc5976hjl556ukfdas8xsntw0gvt"
        };
        PaymentDraftDto {
            version: PAYMENT_DRAFT_VERSION,
            kind,
            wallet_id: profile.id.to_string(),
            address: address.to_owned(),
            labels: vec!["Restart test".to_owned()],
            amount: "5000".to_owned(),
            stage: 2,
            selected_coins: vec![],
            automatic_strategy: AutomaticSelectionStrategy::Balanced,
            speed: None,
            custom_fee: None,
            selected_rate: Some(1.0),
        }
    }

    #[test]
    fn restart_file_round_trips_and_clears_without_touching_other_wallet_data() {
        let profile = profile(WalletKind::Multisig);
        let original =
            validate_payment_draft(draft(&profile, PaymentDraftKind::Multisig), &profile).unwrap();
        let directory =
            std::env::temp_dir().join(format!("groot-payment-draft-{}", Uuid::new_v4()));
        let path = directory.join("payment-draft.json");
        write_private_json(&path, &original).unwrap();
        assert_eq!(
            read_payment_draft_path(&path, &profile).unwrap(),
            Some(original)
        );
        clear_payment_draft_path(&path).unwrap();
        assert_eq!(read_payment_draft_path(&path, &profile).unwrap(), None);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn draft_validation_fails_closed_across_wallets_kinds_and_networks() {
        let multisig = profile(WalletKind::Multisig);
        let mut candidate = draft(&multisig, PaymentDraftKind::Multisig);
        candidate.wallet_id = Uuid::new_v4().to_string();
        assert_eq!(
            validate_payment_draft(candidate, &multisig)
                .unwrap_err()
                .code,
            "wallet_corrupt"
        );

        let single_key = profile(WalletKind::SingleKey);
        let candidate = draft(&single_key, PaymentDraftKind::Multisig);
        assert_eq!(
            validate_payment_draft(candidate, &single_key)
                .unwrap_err()
                .code,
            "wallet_corrupt"
        );

        let mut candidate = draft(&multisig, PaymentDraftKind::Multisig);
        candidate.selected_coins = vec!["not-an-outpoint".to_owned()];
        assert_eq!(
            validate_payment_draft(candidate, &multisig)
                .unwrap_err()
                .code,
            "wallet_corrupt"
        );
    }
}
