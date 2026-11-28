use super::*;
use crate::recovery::{
    CONTINUITY_ASSISTANCE_BLOCKS, CONTINUITY_ESTATE_BLOCKS, PARTNER_SOLO_BLOCKS,
};
use std::{hint::black_box, io::Write, time::Instant};

const DEFAULT_ADDRESS_ROWS: usize = 10_000;
const DEFAULT_SIGNERS: usize = 5_000;
const MAX_BENCHMARK_ROWS: usize = 100_000;
const MAX_HISTORY_BENCHMARK_ROWS: usize = 10_000;
const MEASUREMENT_WARMUPS: usize = 5;
const MEASUREMENT_SAMPLES: usize = 100;

#[derive(Default)]
struct NativeMeasurements(BTreeMap<&'static str, Vec<u128>>);

impl NativeMeasurements {
    fn record(&mut self, operation: &'static str, sample: usize, elapsed: Duration) {
        if sample >= MEASUREMENT_WARMUPS {
            self.0
                .entry(operation)
                .or_default()
                .push(elapsed.as_nanos());
        }
    }

    fn report(self, fixture: &str, details: serde_json::Value) {
        for (operation, mut values) in self.0 {
            assert_eq!(values.len(), MEASUREMENT_SAMPLES);
            values.sort_unstable();
            Self::report_resource(serde_json::json!({
                "kind": "synthetic-native-core", "fixture": fixture, "operation": operation,
                "sourceCommit": std::env::var("GROOT_MEASUREMENT_COMMIT").ok(),
                "workingNativeSourceSha256": std::env::var("GROOT_MEASUREMENT_SOURCE_SHA256").ok(),
                "warmups": MEASUREMENT_WARMUPS, "samples": values.len(), "unit": "ns",
                "min": values[0], "median": values[49], "p95": values[94], "max": values[99],
                "sortedSamplesNs": values,
                "peakProcessRssBytes": peak_process_rss_bytes(), "details": details,
                "result": "ok", "includesIpcOrPhysicalDevice": false
            }));
        }
    }

    // Nested probes share this cfg(test) output owner. Production sources
    // receive no logging exception or new output sink.
    fn report_resource(observation: serde_json::Value) {
        println!("{observation}");
    }
}

fn peak_process_rss_bytes() -> Option<u64> {
    #[cfg(unix)]
    {
        let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
        // SAFETY: getrusage writes one correctly sized, initialized rusage. It
        // reads no wallet data; ru_maxrss is the process-lifetime peak, not a
        // current allocation or the memory used by one operation.
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
            return None;
        }
        let bytes = u64::try_from(unsafe { usage.assume_init() }.ru_maxrss).ok()?;
        bytes.checked_mul(if cfg!(target_os = "macos") { 1 } else { 1024 })
    }
    #[cfg(not(unix))]
    {
        None
    }
}

thread_local! {
    static SNAPSHOT_STATEMENTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

unsafe extern "C" fn count_snapshot_statement(
    _: std::ffi::c_uint,
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
) -> std::ffi::c_int {
    SNAPSHOT_STATEMENTS.with(|count| count.set(count.get() + 1));
    0
}

#[test]
#[ignore = "synthetic snapshot benchmark; run alone with --ignored --nocapture"]
fn snapshot_history_benchmark() -> Result<(), &'static str> {
    if cfg!(debug_assertions) {
        return Err("Use the production profile for timing");
    }
    snapshot_history_fixture(
        benchmark_size("GROOT_BENCH_TRANSACTIONS", 100).min(MAX_HISTORY_BENCHMARK_ROWS),
        MEASUREMENT_WARMUPS + MEASUREMENT_SAMPLES,
        true,
    );
    Ok(())
}

#[test]
fn independent_receive_snapshots_keep_a_linear_statement_budget() {
    for rows in [10, 100] {
        snapshot_history_fixture(rows, 2, false);
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PolicyCoinProjectionFixture {
    coin_index: usize,
    policy_path_statuses: Vec<PolicyPathCoinStatusDto>,
    policy_renewal_recommendation: Option<PolicyRenewalRecommendationDto>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PolicyProjectionFixture {
    policy_paths: Vec<PolicyPathDefinitionDto>,
    coins: Vec<PolicyCoinProjectionFixture>,
}

fn performance_policy_path(
    index: usize,
    code: &str,
    name: &str,
    required: usize,
    signer_count: usize,
    available_after_blocks: u32,
) -> PolicyPathDefinitionDto {
    let signers = (0..signer_count)
        .map(|signer_index| PolicyPathSignerDto {
            label: format!("Signer {}", signer_index + 1),
            fingerprint: format!("{:08x}", index * 16 + signer_index),
            role: code.to_owned(),
        })
        .collect::<Vec<_>>();
    PolicyPathDefinitionDto {
        index,
        code: code.to_owned(),
        name: name.to_owned(),
        required,
        eligible_signer_fingerprints: signers
            .iter()
            .map(|signer| signer.fingerprint.clone())
            .collect(),
        signer_groups: vec![PolicySignerGroupDto {
            code: format!("{code}_signers"),
            label: "Eligible signers".to_owned(),
            required,
            signers,
        }],
        available_after_blocks,
    }
}

#[test]
fn continuity_policy_projection_for_1_000_coins_is_bounded_and_database_free() {
    use bdk_wallet::rusqlite::ffi;

    const COINS: usize = 1_000;
    const MAX_SERIALIZED_BYTES: usize = 1_500_000;
    let policy_paths = vec![
        performance_policy_path(0, "partner_owner", "Owner: 2 of 3", 2, 3, 0),
        performance_policy_path(
            1,
            "partner_assistance",
            "Both partner signers",
            2,
            2,
            CONTINUITY_ASSISTANCE_BLOCKS,
        ),
        performance_policy_path(
            2,
            "partner_solo",
            "Either partner signer",
            1,
            2,
            PARTNER_SOLO_BLOCKS,
        ),
        performance_policy_path(
            3,
            "partner_estate",
            "Estate guardians: 2 of 3",
            2,
            3,
            CONTINUITY_ESTATE_BLOCKS,
        ),
    ];
    let db = Connection::open_in_memory().unwrap();
    // The projection helpers accept only in-memory values. SQLite tracing makes a
    // future accidental query in this bounded pass visible without timing it.
    unsafe {
        assert_eq!(
            ffi::sqlite3_trace_v2(
                db.handle(),
                ffi::SQLITE_TRACE_STMT,
                Some(count_snapshot_statement),
                std::ptr::null_mut()
            ),
            ffi::SQLITE_OK
        );
    }
    SNAPSHOT_STATEMENTS.with(|count| count.set(0));
    let mut status_calculations = 0;
    let coins = (0..COINS)
        .map(|coin_index| {
            let confirmations = match coin_index % 5 {
                0 => 0,
                1 => CONTINUITY_ASSISTANCE_BLOCKS - 1,
                2 => CONTINUITY_RENEWAL_BLOCKS,
                3 => PARTNER_SOLO_BLOCKS,
                _ => CONTINUITY_ESTATE_BLOCKS,
            };
            let statuses = policy_paths
                .iter()
                .map(|path| {
                    status_calculations += 1;
                    policy_path_coin_status(
                        path,
                        confirmations,
                        100_000,
                        coin_index % 17 != 0,
                        coin_index % 29 == 0,
                    )
                    .unwrap()
                })
                .collect();
            PolicyCoinProjectionFixture {
                coin_index,
                policy_path_statuses: statuses,
                policy_renewal_recommendation: policy_renewal_recommendation(
                    "partner_continuity_v1",
                    confirmations,
                    100_000,
                )
                .unwrap(),
            }
        })
        .collect::<Vec<_>>();
    let statements = SNAPSHOT_STATEMENTS.with(std::cell::Cell::get);
    unsafe {
        ffi::sqlite3_trace_v2(db.handle(), 0, None, std::ptr::null_mut());
    }

    assert_eq!(coins.len(), COINS);
    assert_eq!(status_calculations, COINS * policy_paths.len());
    assert_eq!(statements, 0, "policy projection must remain database-free");
    let bytes = serde_json::to_vec(&PolicyProjectionFixture {
        policy_paths,
        coins,
    })
    .unwrap()
    .len();
    assert!(
        bytes <= MAX_SERIALIZED_BYTES,
        "1,000-coin policy projection grew to {bytes} bytes"
    );
    let _ = writeln!(
        std::io::stderr(),
        "continuity_policy_projection coins={COINS} paths=4 status_calculations={status_calculations} sql_statements={statements} serialized_bytes={bytes}"
    );
}

fn snapshot_history_fixture(rows: usize, samples: usize, report: bool) {
    use bdk_wallet::bitcoin::{
        absolute::LockTime, hashes::Hash, transaction::Version, ScriptBuf, Sequence, TxOut, Witness,
    };
    use bdk_wallet::rusqlite::ffi;

    let mnemonic = Mnemonic::from_entropy(&[0; 32]).unwrap();
    let master = root_key(&mnemonic, "synthetic benchmark").unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    init_app_schema(&db).unwrap();
    let mut wallet = Wallet::create(
        Bip84(master, KeychainKind::External),
        Bip84(master, KeychainKind::Internal),
    )
    .network(network())
    .create_wallet(&mut db)
    .unwrap();
    for index in 0..rows {
        let address = wallet.reveal_next_address(KeychainKind::External).address;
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
    wallet.persist(&mut db).unwrap();
    // Test-only SQLite tracing counts statements without inspecting SQL or values.
    // SAFETY: db stays alive on this thread, the callback dereferences no pointers,
    // and tracing is removed before db is dropped. No production tracing is enabled.
    unsafe {
        assert_eq!(
            ffi::sqlite3_trace_v2(
                db.handle(),
                ffi::SQLITE_TRACE_STMT,
                Some(count_snapshot_statement),
                std::ptr::null_mut()
            ),
            ffi::SQLITE_OK
        );
    }
    let mut measurements = NativeMeasurements::default();
    let mut latest_sizes = serde_json::Value::Null;
    for sample in 0..samples {
        SNAPSHOT_STATEMENTS.with(|count| count.set(0));
        let started = Instant::now();
        let snapshot = black_box(snapshot_from(&wallet, &db, None, false, None).unwrap());
        let elapsed = started.elapsed();
        measurements.record("full_snapshot", sample, elapsed);
        let statements = SNAPSHOT_STATEMENTS.with(std::cell::Cell::get);
        assert_eq!(snapshot.transactions.len(), rows);
        assert_eq!(snapshot.utxos.len(), rows);
        assert_eq!(snapshot.balance.total, rows as u64 * 10_000);
        assert!(
            statements <= 20 * rows as u64 + 10,
            "independent receives exceeded linear SQL budget: {statements} for {rows}"
        );
        let serialization_started = Instant::now();
        let full_bytes = black_box(serde_json::to_vec(&snapshot).unwrap()).len();
        measurements.record(
            "full_snapshot_serialization",
            sample,
            serialization_started.elapsed(),
        );
        let projection_started = Instant::now();
        let overview = activity::overview_from_snapshot(snapshot).unwrap();
        measurements.record("overview_projection", sample, projection_started.elapsed());
        let serialization_started = Instant::now();
        let overview_bytes = black_box(serde_json::to_vec(&overview).unwrap()).len();
        measurements.record(
            "overview_serialization",
            sample,
            serialization_started.elapsed(),
        );
        let request = serde_json::from_value(serde_json::json!({
            "walletId": Uuid::nil(), "filter": "all", "query": "", "sort": "newest", "limit": 50, "cursor": null,
        })).unwrap();
        SNAPSHOT_STATEMENTS.with(|count| count.set(0));
        let activity_started = Instant::now();
        let page =
            activity::activity_from_wallet(&wallet, &db, &request, Uuid::nil(), true).unwrap();
        let activity_elapsed = activity_started.elapsed();
        measurements.record("history_first_page", sample, activity_elapsed);
        let activity_statements = SNAPSHOT_STATEMENTS.with(std::cell::Cell::get);
        let page_json = serde_json::to_value(&page).unwrap();
        let serialization_started = Instant::now();
        let page_bytes = black_box(serde_json::to_vec(&page).unwrap()).len();
        measurements.record(
            "history_page_serialization",
            sample,
            serialization_started.elapsed(),
        );
        assert_eq!(
            page_json["transactions"].as_array().unwrap().len(),
            rows.min(50)
        );
        assert!(activity_statements < statements);
        assert!(
            activity_statements <= 13 * rows as u64 + 10,
            "independent receive page exceeded SQL budget: {activity_statements} for {rows}"
        );
        latest_sizes = serde_json::json!({"rows": rows, "snapshotStatements": statements,
            "pageStatements": activity_statements, "fullBytes": full_bytes,
            "overviewBytes": overview_bytes, "pageBytes": page_bytes,
            "memoryScope": "process-lifetime peak including fixture construction; run each size in its own process"});
        if report {
            for (operation, filter, query, sort, expected_rows) in [
                (
                    "history_received_oldest",
                    "received",
                    "",
                    "oldest",
                    rows.min(50),
                ),
                (
                    "history_nonmatching_search",
                    "all",
                    "absent synthetic search label",
                    "newest",
                    0,
                ),
                ("history_empty_sent_filter", "sent", "", "newest", 0),
            ] {
                let request = serde_json::from_value(serde_json::json!({
                    "walletId": Uuid::nil(), "filter": filter, "query": query,
                    "sort": sort, "limit": 50, "cursor": null,
                }))
                .unwrap();
                SNAPSHOT_STATEMENTS.with(|count| count.set(0));
                let started = Instant::now();
                let page = black_box(
                    activity::activity_from_wallet(&wallet, &db, &request, Uuid::nil(), true)
                        .unwrap(),
                );
                measurements.record(operation, sample, started.elapsed());
                assert_eq!(
                    serde_json::to_value(page).unwrap()["transactions"]
                        .as_array()
                        .unwrap()
                        .len(),
                    expected_rows
                );
                assert!(SNAPSHOT_STATEMENTS.with(std::cell::Cell::get) <= 13 * rows as u64 + 10);
            }
        }
    }
    // SAFETY: the same live connection is exclusively owned by this test.
    unsafe {
        ffi::sqlite3_trace_v2(db.handle(), 0, None, std::ptr::null_mut());
    }
    if report {
        measurements.report("independent-receives", latest_sizes);
    }
}

fn benchmark_size(variable: &str, default: usize) -> usize {
    std::env::var(variable)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default)
        .clamp(1, MAX_BENCHMARK_ROWS)
}

#[test]
#[ignore = "manual performance benchmark; run with --ignored --nocapture"]
fn receive_history_query_benchmark() {
    let rows = benchmark_size("GROOT_BENCH_ADDRESS_ROWS", DEFAULT_ADDRESS_ROWS);
    let mut db = Connection::open_in_memory().expect("in-memory database");
    init_app_schema(&db).expect("application schema");
    let transaction = db.transaction().expect("benchmark transaction");
    {
        let mut insert = transaction
            .prepare(
                "INSERT INTO groot_addresses
                    (idx, address, label, created_at, state, observed)
                 VALUES (?1, ?2, ?3, ?4, 'used', 1)",
            )
            .expect("address insert");
        for index in 0..rows {
            insert
                .execute(params![
                    index as u32,
                    format!("benchmark-address-{index}"),
                    format!("Benchmark label {index}"),
                    index as u64
                ])
                .expect("insert benchmark address");
        }
    }
    transaction.commit().expect("commit benchmark fixture");

    let started = Instant::now();
    let result = black_box(address_rows(&db, false).expect("read benchmark addresses"));
    let elapsed = started.elapsed();
    assert_eq!(result.len(), rows);
    let _ = writeln!(
        std::io::stderr(),
        "receive_history_query rows={rows} elapsed_ms={} ns_per_row={}",
        elapsed.as_millis(),
        elapsed.as_nanos() / rows as u128
    );
}

#[test]
#[ignore = "manual performance benchmark; run with --ignored --nocapture"]
fn latest_signer_evidence_query_benchmark() {
    let signers = benchmark_size("GROOT_BENCH_SIGNERS", DEFAULT_SIGNERS);
    let mut db = Connection::open_in_memory().expect("in-memory database");
    init_app_schema(&db).expect("application schema");
    let transaction = db.transaction().expect("benchmark transaction");
    {
        let mut insert = transaction
            .prepare(
                "INSERT INTO groot_signer_policy_verifications
                    (signer_fingerprint, device_type, scope, displayed_address, verified_at)
                 VALUES (?1, 'bitbox02', 'policy_and_address', ?2, ?3)",
            )
            .expect("verification insert");
        for index in 0..signers {
            let fingerprint = format!("{:08x}", index as u32);
            for revision in 0..3_u64 {
                insert
                    .execute(params![
                        fingerprint,
                        format!("benchmark-address-{index}"),
                        revision
                    ])
                    .expect("insert benchmark verification");
            }
        }
    }
    transaction.commit().expect("commit benchmark fixture");

    let started = Instant::now();
    let result =
        black_box(signer_policy_verification_rows(&db).expect("read latest signer evidence"));
    let elapsed = started.elapsed();
    assert_eq!(result.len(), signers);
    let _ = writeln!(
        std::io::stderr(),
        "latest_signer_evidence_query signers={signers} events={} elapsed_ms={} ns_per_signer={}",
        signers * 3,
        elapsed.as_millis(),
        elapsed.as_nanos() / signers as u128
    );
}

#[test]
#[ignore = "opt-in production-profile queue and durable registry measurements"]
fn measure_operation_lock_and_registry_save() -> Result<(), &'static str> {
    assert_eq!(std::env::var("GROOT_MEASURE_NATIVE").as_deref(), Ok("1"));
    if cfg!(debug_assertions) {
        return Err("Use cargo test --release");
    }
    let directory = std::env::temp_dir().join(format!("groot-measure-registry-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let state = AppState::default();
    let registry = WalletRegistry::default();
    let mut lock_ns = Vec::new();
    let mut save_us = Vec::new();
    for sample in 0..105 {
        let started = Instant::now();
        let guard = operation_guard(&state).unwrap();
        let acquired = started.elapsed().as_nanos();
        let started = Instant::now();
        registry::save_atomic(&directory.join("registry.json"), &registry).unwrap();
        let saved = started.elapsed().as_micros();
        drop(guard);
        if sample >= 5 {
            lock_ns.push(acquired);
            save_us.push(saved);
        }
    }
    assert_eq!(
        registry::load(&directory.join("registry.json")).unwrap(),
        registry
    );
    fs::remove_dir_all(directory).unwrap();
    for (operation, unit, mut values) in [
        ("uncontended_operation_lock", "ns", lock_ns),
        ("empty_registry_atomic_save", "us", save_us),
    ] {
        values.sort_unstable();
        println!(
            "{}",
            serde_json::json!({"kind":"synthetic-native-core", "operation":operation, "unit":unit,
            "warmups":5, "samples":100, "min":values[0], "median":values[49], "p95":values[94], "max":values[99], "result":"ok"})
        );
    }
    Ok(())
}

#[test]
#[ignore = "opt-in production-profile contention measurement; run alone"]
fn measure_contended_operation_lock() -> Result<(), &'static str> {
    assert_eq!(std::env::var("GROOT_MEASURE_NATIVE").as_deref(), Ok("1"));
    if cfg!(debug_assertions) {
        return Err("Use cargo test --release");
    }
    let state = AppState::default();
    let mut measurements = NativeMeasurements::default();
    for sample in 0..MEASUREMENT_WARMUPS + MEASUREMENT_SAMPLES {
        let owner = operation_guard(&state).unwrap();
        let released = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let (ready, waiting) = std::sync::mpsc::channel();
            let state_ref = &state;
            let released_ref = &released;
            let worker = scope.spawn(move || {
                let started = Instant::now();
                ready.send(()).unwrap();
                let _guard = operation_guard(state_ref).unwrap();
                assert!(released_ref.load(Ordering::Acquire));
                started.elapsed()
            });
            waiting.recv_timeout(Duration::from_secs(5)).unwrap();
            // Deliberate synthetic contention, not an estimate of a typical
            // wallet operation. Includes scheduling and mutex wake-up time.
            std::thread::sleep(Duration::from_millis(2));
            released.store(true, Ordering::Release);
            drop(owner);
            measurements.record(
                "operation_guard_with_2ms_owner",
                sample,
                worker.join().unwrap(),
            );
        });
    }
    measurements.report("controlled-contention", serde_json::json!({
        "ownerDelayMs": 2, "waiters": 1, "scope": "native guard only; no command admission, IPC or UI"
    }));
    Ok(())
}

#[path = "performance_tests/proposal_phases.rs"]
mod proposal_phases;

#[path = "performance_tests/core_recovery.rs"]
mod core_recovery;

#[path = "performance_tests/ipc_fixture.rs"]
mod ipc_fixture;
