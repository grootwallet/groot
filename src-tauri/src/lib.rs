#[cfg(feature = "app-runtime")]
use serde::Serialize;
#[cfg(feature = "app-runtime")]
use tauri::Manager as _;
#[cfg(all(feature = "app-runtime", desktop))]
use tauri_plugin_dialog::{DialogExt as _, MessageDialogButtons, MessageDialogKind};

#[cfg(feature = "app-runtime")]
mod auth;
pub mod bsms;
mod build_network;
pub mod coordination;
pub mod coordination_transport;
#[cfg(feature = "app-runtime")]
mod direct_rpc;
#[cfg(any(feature = "app-runtime", test))]
mod durable_file;
#[cfg(feature = "app-runtime")]
pub mod external_signer;
#[cfg(feature = "app-runtime")]
mod hardware;
mod label_format;
#[cfg(feature = "app-runtime")]
mod label_provenance;
#[cfg(feature = "app-runtime")]
mod managed_gateway;
mod multisig;
#[cfg(feature = "app-runtime")]
mod native_backup;
#[cfg(feature = "app-runtime")]
pub mod network;
#[cfg(feature = "app-runtime")]
mod notifications;
#[cfg(feature = "app-runtime")]
mod payjoin_support;
#[cfg(feature = "app-runtime")]
mod privacy_selection;
#[cfg(feature = "app-runtime")]
mod process_lock;
pub mod proposal;
pub mod recovery;
#[cfg(feature = "app-runtime")]
pub mod registry;
#[cfg(feature = "app-runtime")]
mod release_policy;
#[cfg(feature = "app-runtime")]
mod secure_store;
#[cfg(feature = "app-runtime")]
mod session;
#[cfg(feature = "app-runtime")]
mod updates;
pub mod ur_transport;
#[cfg(feature = "app-runtime")]
mod wallet;

#[cfg(feature = "app-runtime")]
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RuntimePlatformDto {
    platform: &'static str,
    mobile: bool,
    network: &'static str,
    network_switching: bool,
    version: &'static str,
    commit: &'static str,
}

#[cfg(feature = "app-runtime")]
#[derive(Debug, Serialize)]
struct NetworkSelectionApiError {
    code: &'static str,
    message: String,
}

#[cfg(feature = "app-runtime")]
fn network_selection_api_error(
    error: build_network::NetworkSelectionError,
) -> NetworkSelectionApiError {
    NetworkSelectionApiError {
        code: error.code(),
        message: error.to_string(),
    }
}

#[cfg(feature = "app-runtime")]
fn initialize_network(app: &tauri::AppHandle) -> Result<(), build_network::NetworkSelectionError> {
    if !build_network::switching_enabled()
        || std::env::var_os("GROOT_REGTEST_APP_DATA_DIR").is_some()
    {
        return Ok(());
    }
    let root = match build_network::multi_network_app_data_override()? {
        Some(path) => path,
        None => app
            .path()
            .app_data_dir()
            .map_err(|_| build_network::NetworkSelectionError::Io)?,
    };
    build_network::activate_selection(&root)
}

#[cfg(feature = "app-runtime")]
#[tauri::command]
fn bitcoin_network_switch(
    app: tauri::AppHandle,
    selected_network: String,
) -> Result<(), NetworkSelectionApiError> {
    if !build_network::switching_enabled()
        || std::env::var_os("GROOT_REGTEST_APP_DATA_DIR").is_some()
    {
        return Err(network_selection_api_error(
            build_network::NetworkSelectionError::Unavailable,
        ));
    }
    let selected =
        build_network::parse_selectable(&selected_network).map_err(network_selection_api_error)?;
    if selected == build_network::network() {
        return Ok(());
    }
    let root = match build_network::multi_network_app_data_override()
        .map_err(network_selection_api_error)?
    {
        Some(path) => path,
        None => app
            .path()
            .app_data_dir()
            .map_err(|_| network_selection_api_error(build_network::NetworkSelectionError::Io))?,
    };
    build_network::save_selection_at(&root, selected).map_err(network_selection_api_error)?;
    app.request_restart();
    Ok(())
}

#[cfg(feature = "app-runtime")]
#[tauri::command]
fn runtime_platform() -> RuntimePlatformDto {
    let platform = if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    RuntimePlatformDto {
        platform,
        mobile: cfg!(mobile),
        network: build_network::name(),
        network_switching: build_network::switching_enabled(),
        version: env!("CARGO_PKG_VERSION"),
        commit: env!("GROOT_BUILD_COMMIT"),
    }
}

#[cfg(all(feature = "app-runtime", desktop))]
fn present_already_running_dialog(app: &tauri::AppHandle) {
    let handle = app.clone();
    app.dialog()
        .message("Close the currently running Groot window, then open this version again.")
        .title("Groot is already open")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCustom("OK".to_owned()))
        .show(move |_| handle.exit(0));
}

#[cfg(feature = "app-runtime")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            #[cfg(all(feature = "app-runtime", desktop))]
            if let Some(window) = app.get_webview_window("main") {
                window.hide()?;
            }
            initialize_network(app.handle())?;
            let lock = match process_lock::ProcessLock::acquire_for_app(app.handle()) {
                Ok(lock) => lock,
                Err(process_lock::ProcessLockError::AlreadyRunning) => {
                    #[cfg(all(feature = "app-runtime", desktop))]
                    {
                        present_already_running_dialog(app.handle());
                        return Ok(());
                    }
                    #[cfg(not(desktop))]
                    return Err(process_lock::ProcessLockError::AlreadyRunning.into());
                }
                Err(error) => return Err(error.into()),
            };
            app.manage(lock);
            updates::cleanup(app.handle());
            #[cfg(all(feature = "app-runtime", desktop))]
            if let Some(window) = app.get_webview_window("main") {
                window.show()?;
                window.unminimize()?;
                window.set_focus()?;
            }
            let state = app.state::<wallet::AppState>();
            wallet::diagnostics::record(
                app.handle(),
                &state,
                wallet::diagnostics::DiagnosticEventKind::AppStarted,
                wallet::diagnostics::DiagnosticOutcome::Succeeded,
                wallet::diagnostics::DiagnosticContext {
                    trigger: wallet::diagnostics::DiagnosticTrigger::Startup,
                    ..Default::default()
                },
                None,
            );
            Ok(())
        })
        .manage(wallet::AppState::default())
        .manage(updates::UpdateState::default())
        .invoke_handler(tauri::generate_handler![
            runtime_platform,
            updates::update_check,
            updates::update_download,
            updates::update_cancel,
            updates::update_reveal,
            bitcoin_network_switch,
            wallet::diagnostics::diagnostics_list,
            wallet::diagnostics::diagnostics_export,
            wallet::profile_commands::wallet_exists,
            wallet::ur_encode_psbt,
            wallet::ur_decode_psbt,
            wallet::profile_commands::wallet_lock,
            wallet::profile_commands::wallet_lock_all,
            wallet::pin_change::wallet_pin_change,
            wallet::profile_commands::wallet_profiles,
            wallet::profile_commands::wallet_session,
            wallet::profile_commands::wallet_profile_compatibility,
            wallet::profile_commands::wallet_rename,
            wallet::profile_commands::wallet_inactivity_timeout_save,
            wallet::profile_commands::wallet_select,
            wallet::profile_commands::wallet_generate_mnemonic,
            wallet::profile_commands::wallet_cancel_onboarding,
            wallet::profile_commands::wallet_create,
            wallet::profile_commands::wallet_verify_backup,
            wallet::profile_commands::wallet_reveal_and_verify_backup,
            wallet::profile_commands::wallet_recover,
            wallet::profile_commands::wallet_unlock,
            wallet::payment_draft_commands::payment_draft,
            wallet::payment_draft_commands::payment_draft_save,
            wallet::payment_draft_commands::payment_draft_clear,
            wallet::profile_commands::wallet_snapshot,
            wallet::profile_commands::wallet_sync,
            wallet::profile_commands::wallet_sync_cancel,
            wallet::profile_commands::wallet_sync_status,
            wallet::profile_commands::wallet_notifications,
            wallet::activity::wallet_activity,
            wallet::activity::wallet_overview,
            wallet::profile_commands::wallet_notifications_ack,
            wallet::profile_commands::address_create,
            wallet::profile_commands::address_discard,
            wallet::profile_commands::coin_set_frozen,
            wallet::profile_commands::multisig_coin_set_frozen,
            wallet::profile_commands::fees_estimate,
            wallet::profile_commands::mainnet_core_admit,
            wallet::profile_commands::node_config,
            wallet::profile_commands::network_public_status,
            wallet::profile_commands::managed_node_configure,
            wallet::profile_commands::node_config_save,
            wallet::profile_commands::network_setup_sources,
            wallet::profile_commands::network_setup_adopt,
            wallet::profile_commands::node_connection_test,
            wallet::profile_commands::wallet_sync_source,
            wallet::profile_commands::wallet_sync_source_save,
            payjoin_support::payment_request_inspect,
            wallet::recovery_commands::recovery_scan_settings,
            wallet::recovery_commands::recovery_scan_settings_save,
            wallet::recovery_commands::recovery_scan_status,
            wallet::recovery_commands::wallet_full_rescan,
            wallet::recovery_commands::wallet_full_rescan_cancel,
            wallet::hardware_commands::hardware_list,
            wallet::hardware_commands::hardware_cancel_operations,
            wallet::hardware_commands::hardware_list_for_device_types,
            wallet::hardware_commands::hardware_find_saved_device,
            wallet::hardware_commands::hardware_prompt_pin,
            wallet::hardware_commands::hardware_send_pin,
            wallet::hardware_commands::hardware_check_cosigner,
            wallet::hardware_commands::hardware_check_external_signer,
            wallet::hardware_commands::hardware_identify_saved_device,
            wallet::hardware_commands::hardware_health_checks,
            wallet::hardware_commands::hardware_import_cosigner,
            wallet::hardware_commands::external_signer_parse_import,
            wallet::hardware_commands::hardware_import_external_signer,
            wallet::hardware_commands::external_signer_create,
            wallet::hardware_commands::external_signer_wallet,
            wallet::hardware_commands::external_signer_rename,
            wallet::hardware_commands::external_signer_export_descriptor,
            wallet::hardware_commands::external_signer_proposals,
            wallet::hardware_commands::external_signer_proposal_import,
            wallet::hardware_commands::external_signer_proposal_discard_signature,
            wallet::hardware_commands::hardware_sign_external,
            wallet::hardware_commands::external_signer_proposal_broadcast,
            wallet::hardware_commands::external_signer_proposal_cancel,
            wallet::hardware_commands::hardware_verify_multisig_address,
            wallet::hardware_commands::hardware_verify_multisig_policy,
            wallet::hardware_commands::hardware_verify_multisig_draft_policy,
            wallet::hardware_commands::hardware_verify_external_address,
            wallet::hardware_commands::multisig_signer_policy_verifications,
            wallet::multisig_acknowledge_coldcard_policy,
            wallet::hardware_commands::multisig_policy_verification_address,
            wallet::hardware_commands::multisig_draft_policy_verification_address,
            wallet::multisig_setup_commands::multisig_preview,
            wallet::coordination_commands::coordination_pairing_invitation,
            wallet::coordination_commands::coordination_pairing_cancel,
            wallet::coordination_commands::coordination_decode_invitation,
            wallet::coordination_commands::coordination_mobile_accept,
            wallet::coordination_commands::coordination_pending_mobile_pairings,
            wallet::coordination_commands::coordination_mobile_resume,
            wallet::coordination_commands::coordination_mobile_pending_backup,
            wallet::coordination_commands::coordination_mobile_await_final,
            wallet::coordination_commands::coordination_desktop_accept,
            wallet::coordination_commands::coordination_desktop_finalize,
            wallet::coordination_commands::coordination_mobile_final_inspect,
            wallet::coordination_commands::coordination_mobile_complete,
            wallet::coordination_commands::coordination_mobile_recovery_record,
            wallet::coordination_commands::coordination_mobile_recovery_inspect,
            wallet::coordination_commands::coordination_mobile_recover,
            wallet::coordination_commands::coordination_mobile_psbt_review,
            wallet::coordination_commands::coordination_mobile_signer_check,
            wallet::coordination_commands::coordination_mobile_sign_psbt,
            wallet::coordination_commands::coordination_status,
            wallet::coordination_commands::coordination_watch_only_encode,
            wallet::coordination_commands::coordination_watch_only_decode,
            wallet::multisig_setup_commands::multisig_setup_draft,
            wallet::multisig_setup_commands::multisig_setup_draft_save,
            wallet::multisig_setup_commands::multisig_setup_draft_discard,
            wallet::multisig_setup_commands::recovery_policy_analyze,
            wallet::multisig_proposal_commands::multisig_create,
            wallet::multisig_proposal_commands::multisig_recovery_create,
            wallet::multisig_setup_commands::multisig_wallet,
            wallet::multisig_setup_commands::multisig_signer_rename,
            wallet::multisig_setup_commands::multisig_export,
            wallet::multisig_setup_commands::multisig_export_bsms,
            wallet::public_backup_save,
            wallet::public_backup_pdf_prepare,
            wallet::public_backup_pdf_save,
            wallet::psbt_file_save,
            wallet::psbt_file_reveal,
            wallet::multisig_setup_commands::multisig_bsms_inspect,
            wallet::multisig_setup_commands::multisig_recover_bsms,
            wallet::multisig_setup_commands::multisig_recovery_drill,
            wallet::multisig_setup_commands::multisig_recovery_drill_status,
            wallet::multisig_setup_commands::multisig_recover,
            wallet::multisig_setup_commands::multisig_delete,
            wallet::multisig_setup_commands::multisig_snapshot,
            wallet::multisig_setup_commands::multisig_sync,
            wallet::multisig_setup_commands::multisig_address_create,
            wallet::multisig_setup_commands::multisig_address_claim_observed,
            wallet::multisig_setup_commands::multisig_address_discard,
            wallet::multisig_proposal_commands::multisig_tx_prepare,
            wallet::multisig_proposal_commands::multisig_policy_renewal_prepare,
            wallet::multisig_proposal_commands::multisig_delayed_spend_prepare,
            wallet::multisig_proposal_commands::multisig_spending_paths,
            wallet::multisig_proposal_commands::multisig_tx_max_spend,
            wallet::multisig_coin_selection_preview,
            wallet::multisig_proposal_commands::multisig_proposals,
            wallet::multisig_proposal_commands::multisig_proposal_import,
            wallet::multisig_proposal_commands::multisig_proposal_discard_signature,
            wallet::multisig_proposal_commands::hardware_sign_multisig,
            wallet::multisig_proposal_commands::multisig_proposal_broadcast,
            wallet::multisig_proposal_commands::multisig_proposal_cancel,
            wallet::transaction_commands::tx_prepare,
            wallet::transaction_commands::tx_proposals,
            wallet::transaction_commands::tx_proposal_cancel,
            wallet::transaction_commands::tx_max_spend,
            wallet::coin_selection_preview,
            wallet::transaction_commands::tx_acceleration_prepare,
            wallet::transaction_commands::multisig_acceleration_prepare,
            wallet::transaction_commands::rbf_acceleration_quote,
            wallet::transaction_commands::cpfp_acceleration_quote,
            wallet::explorer_commands::transaction_explorer_open,
            wallet::label_interchange::bip329_labels_export,
            wallet::label_interchange::bip329_labels_import,
            wallet::transaction_commands::tx_sign_and_broadcast,
            wallet::wallet_delete,
            wallet::wallet_reset_regtest,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Groot");
}

#[cfg(all(test, feature = "app-runtime"))]
mod runtime_tests {
    use super::*;

    #[test]
    fn runtime_identity_is_native_public_build_metadata() {
        let identity = runtime_platform();
        assert_eq!(identity.network, build_network::name());
        assert_eq!(identity.network_switching, cfg!(groot_network = "multi"));
        assert_eq!(identity.version, env!("CARGO_PKG_VERSION"));
        let commit = identity
            .commit
            .strip_suffix("-dirty")
            .unwrap_or(identity.commit);
        assert!(
            identity.commit == "unknown"
                || (commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()))
        );
        assert_eq!(
            identity.network == "mainnet",
            cfg!(groot_network = "mainnet")
        );
    }
}
