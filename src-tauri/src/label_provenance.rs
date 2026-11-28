use bdk_wallet::{
    bitcoin::OutPoint,
    rusqlite::{params, Connection, OptionalExtension},
    KeychainKind, Wallet,
};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use uuid::Uuid;

use crate::privacy_selection::CoinPrivacy;

pub const SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelOrigin {
    Receive,
    Payment,
    #[allow(dead_code)]
    Imported,
}

impl LabelOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Receive => "receive",
            Self::Payment => "payment",
            Self::Imported => "imported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermanentLabelDto {
    pub id: String,
    pub text: String,
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelSuggestionDto {
    pub id: String,
    pub text: String,
    pub assignment_count: u32,
    pub used_for_receive: bool,
    pub used_for_payment: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceState {
    Known,
    Mixed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceSummaryDto {
    pub state: ProvenanceState,
    pub context: String,
    pub labels: Vec<PermanentLabelDto>,
    pub cluster_count: usize,
    pub address_reused: bool,
    pub source_transaction_id: Option<String>,
    pub source_intent_label: Option<PermanentLabelDto>,
    pub source_outpoints: Vec<String>,
}

impl ProvenanceSummaryDto {
    pub fn unknown(context: impl Into<String>) -> Self {
        Self {
            state: ProvenanceState::Unknown,
            context: context.into(),
            labels: Vec::new(),
            cluster_count: 0,
            address_reused: false,
            source_transaction_id: None,
            source_intent_label: None,
            source_outpoints: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceProvenance {
    pub labels: BTreeSet<String>,
    pub clusters: BTreeSet<String>,
    pub unknown: bool,
}

impl SourceProvenance {
    #[cfg(test)]
    pub fn known(label: impl Into<String>, cluster: impl Into<String>) -> Self {
        Self {
            labels: BTreeSet::from([label.into()]),
            clusters: BTreeSet::from([cluster.into()]),
            unknown: false,
        }
    }

    pub fn unknown() -> Self {
        Self {
            labels: BTreeSet::new(),
            clusters: BTreeSet::new(),
            unknown: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedProvenance {
    pub labels: BTreeSet<String>,
    pub clusters: BTreeSet<String>,
    pub state: ProvenanceState,
}

pub fn derive_change_provenance<'a>(
    inputs: impl IntoIterator<Item = &'a SourceProvenance>,
) -> DerivedProvenance {
    let mut labels = BTreeSet::new();
    let mut clusters = BTreeSet::new();
    let mut unknown = false;
    let mut saw_input = false;
    for input in inputs {
        saw_input = true;
        labels.extend(input.labels.iter().cloned());
        clusters.extend(input.clusters.iter().cloned());
        unknown |= input.unknown;
    }
    let state = if !saw_input || unknown {
        ProvenanceState::Unknown
    } else if clusters.len() > 1 {
        ProvenanceState::Mixed
    } else {
        ProvenanceState::Known
    };
    DerivedProvenance {
        labels,
        clusters,
        state,
    }
}

fn normalized_reuse_guard(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn reusable_label_id(
    db: &Connection,
    text: &str,
) -> Result<Option<String>, bdk_wallet::rusqlite::Error> {
    db.query_row(
        "SELECT label_id FROM groot_labels WHERE reuse_guard = ?1",
        params![normalized_reuse_guard(text)],
        |row| row.get(0),
    )
    .optional()
}

pub fn init_schema(db: &Connection) -> Result<(), bdk_wallet::rusqlite::Error> {
    let migration = db.unchecked_transaction()?;
    init_schema_in_transaction(&migration)?;
    migration.commit()
}

fn init_schema_in_transaction(db: &Connection) -> Result<(), bdk_wallet::rusqlite::Error> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS groot_label_schema (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            version INTEGER NOT NULL CHECK(version >= 1)
        );
        CREATE TABLE IF NOT EXISTS groot_labels (
            label_id TEXT PRIMARY KEY,
            text TEXT NOT NULL CHECK(length(trim(text)) BETWEEN 1 AND 48),
            reuse_guard TEXT NOT NULL UNIQUE,
            origin TEXT NOT NULL CHECK(origin IN ('receive','payment','imported')),
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS groot_label_assignments (
            label_id TEXT NOT NULL REFERENCES groot_labels(label_id),
            subject_kind TEXT NOT NULL CHECK(subject_kind IN ('address','transaction_intent','transaction','output')),
            subject_id TEXT NOT NULL,
            assigned_at INTEGER NOT NULL,
            PRIMARY KEY(label_id, subject_kind, subject_id),
            UNIQUE(subject_kind, subject_id)
        );
        CREATE TABLE IF NOT EXISTS groot_additional_label_assignments (
            label_id TEXT NOT NULL REFERENCES groot_labels(label_id),
            subject_kind TEXT NOT NULL CHECK(subject_kind IN ('address','transaction_intent','transaction','output')),
            subject_id TEXT NOT NULL,
            assigned_at INTEGER NOT NULL,
            position INTEGER NOT NULL CHECK(position BETWEEN 1 AND 11),
            PRIMARY KEY(subject_kind, subject_id, position),
            UNIQUE(label_id, subject_kind, subject_id)
        );
        CREATE TABLE IF NOT EXISTS groot_output_lineage (
            outpoint TEXT PRIMARY KEY,
            source_txid TEXT NOT NULL,
            context TEXT NOT NULL CHECK(context IN ('received','change','unknown')),
            provenance_state TEXT NOT NULL CHECK(provenance_state IN ('known','mixed','unknown')),
            address_idx INTEGER,
            address_reused INTEGER NOT NULL DEFAULT 0 CHECK(address_reused IN (0,1))
        );
        CREATE TABLE IF NOT EXISTS groot_transaction_inputs (
            txid TEXT NOT NULL,
            outpoint TEXT NOT NULL,
            PRIMARY KEY(txid, outpoint)
        );
        CREATE TABLE IF NOT EXISTS groot_output_provenance (
            outpoint TEXT NOT NULL REFERENCES groot_output_lineage(outpoint) ON DELETE CASCADE,
            label_id TEXT NOT NULL REFERENCES groot_labels(label_id),
            PRIMARY KEY(outpoint, label_id)
        );
        CREATE TABLE IF NOT EXISTS groot_privacy_clusters (
            cluster_id TEXT PRIMARY KEY,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS groot_output_clusters (
            outpoint TEXT NOT NULL REFERENCES groot_output_lineage(outpoint) ON DELETE CASCADE,
            cluster_id TEXT NOT NULL REFERENCES groot_privacy_clusters(cluster_id),
            PRIMARY KEY(outpoint, cluster_id)
        );
        CREATE TABLE IF NOT EXISTS groot_cluster_links (
            left_cluster_id TEXT NOT NULL REFERENCES groot_privacy_clusters(cluster_id),
            right_cluster_id TEXT NOT NULL REFERENCES groot_privacy_clusters(cluster_id),
            linked_by_txid TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            CHECK(left_cluster_id < right_cluster_id),
            PRIMARY KEY(left_cluster_id, right_cluster_id)
        );",
    )?;
    backfill_existing_labels(db)?;
    db.execute(
        "INSERT INTO groot_label_schema(singleton, version) VALUES(1, ?1)
         ON CONFLICT(singleton) DO UPDATE SET version = MAX(version, excluded.version)",
        params![SCHEMA_VERSION],
    )?;
    Ok(())
}

fn insert_legacy_label(
    db: &Connection,
    label_id: &str,
    text: &str,
    origin: LabelOrigin,
    created_at: u64,
    subject_kind: &str,
    subject_id: &str,
) -> Result<(), bdk_wallet::rusqlite::Error> {
    if db
        .query_row(
            "SELECT 1 FROM groot_label_assignments WHERE subject_kind = ?1 AND subject_id = ?2",
            params![subject_kind, subject_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some()
    {
        return Ok(());
    }
    let base_guard = normalized_reuse_guard(text);
    let guard_owner = db
        .query_row(
            "SELECT label_id FROM groot_labels WHERE reuse_guard = ?1",
            params![base_guard],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let reuse_guard = match guard_owner {
        None => base_guard,
        Some(owner) if owner == label_id => base_guard,
        Some(_) => format!("legacy:{subject_kind}:{subject_id}"),
    };
    db.execute(
        "INSERT OR IGNORE INTO groot_labels(label_id, text, reuse_guard, origin, created_at)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params![label_id, text, reuse_guard, origin.as_str(), created_at],
    )?;
    db.execute(
        "INSERT OR IGNORE INTO groot_label_assignments(label_id, subject_kind, subject_id, assigned_at)
         VALUES(?1, ?2, ?3, ?4)",
        params![label_id, subject_kind, subject_id, created_at],
    )?;
    Ok(())
}

fn backfill_existing_labels(db: &Connection) -> Result<(), bdk_wallet::rusqlite::Error> {
    let addresses = {
        let mut statement = db.prepare("SELECT idx, label, created_at FROM groot_addresses")?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, u64>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    for (index, text, created_at) in addresses {
        insert_legacy_label(
            db,
            &format!("receive-address-{index}"),
            &text,
            LabelOrigin::Receive,
            created_at,
            "address",
            &index.to_string(),
        )?;
    }
    let proposals = {
        let mut statement =
            db.prepare("SELECT proposal_id, label, created_at FROM groot_proposals")?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, u64>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    for (proposal_id, text, created_at) in proposals {
        insert_legacy_label(
            db,
            &format!("payment-proposal-{proposal_id}"),
            &text,
            LabelOrigin::Payment,
            created_at,
            "transaction_intent",
            &proposal_id,
        )?;
    }
    Ok(())
}

pub fn assign_new_label(
    db: &Connection,
    text: &str,
    origin: LabelOrigin,
    subject_kind: &str,
    subject_id: &str,
    created_at: u64,
) -> Result<String, bdk_wallet::rusqlite::Error> {
    if let Some(label_id) = reusable_label_id(db, text)? {
        db.execute(
            "INSERT INTO groot_label_assignments(label_id, subject_kind, subject_id, assigned_at)
             VALUES(?1, ?2, ?3, ?4)",
            params![label_id, subject_kind, subject_id, created_at],
        )?;
        return Ok(label_id);
    }
    let label_id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO groot_labels(label_id, text, reuse_guard, origin, created_at)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params![
            label_id,
            text,
            normalized_reuse_guard(text),
            origin.as_str(),
            created_at
        ],
    )?;
    db.execute(
        "INSERT INTO groot_label_assignments(label_id, subject_kind, subject_id, assigned_at)
         VALUES(?1, ?2, ?3, ?4)",
        params![label_id, subject_kind, subject_id, created_at],
    )?;
    Ok(label_id)
}

pub fn assign_labels(
    db: &Connection,
    texts: &[String],
    origin: LabelOrigin,
    subject_kind: &str,
    subject_id: &str,
    created_at: u64,
) -> Result<Vec<String>, bdk_wallet::rusqlite::Error> {
    let Some((primary, additional)) = texts.split_first() else {
        return Err(bdk_wallet::rusqlite::Error::InvalidQuery);
    };
    let mut label_ids = vec![assign_new_label(
        db,
        primary,
        origin,
        subject_kind,
        subject_id,
        created_at,
    )?];
    for (offset, text) in additional.iter().enumerate() {
        let label_id = if let Some(label_id) = reusable_label_id(db, text)? {
            label_id
        } else {
            let label_id = Uuid::new_v4().to_string();
            db.execute(
                "INSERT INTO groot_labels(label_id, text, reuse_guard, origin, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    label_id,
                    text,
                    normalized_reuse_guard(text),
                    origin.as_str(),
                    created_at
                ],
            )?;
            label_id
        };
        db.execute(
            "INSERT INTO groot_additional_label_assignments(label_id, subject_kind, subject_id, assigned_at, position)
             VALUES(?1, ?2, ?3, ?4, ?5)",
            params![
                label_id,
                subject_kind,
                subject_id,
                created_at,
                (offset + 1) as i64
            ],
        )?;
        label_ids.push(label_id);
    }
    Ok(label_ids)
}

pub fn append_imported_label(
    db: &Connection,
    text: &str,
    subject_kind: &str,
    subject_id: &str,
    created_at: u64,
) -> Result<bool, bdk_wallet::rusqlite::Error> {
    let existing = labels_for_subject(db, subject_kind, subject_id)?;
    let normalized = normalized_reuse_guard(text);
    if existing
        .iter()
        .any(|label| normalized_reuse_guard(&label.text) == normalized)
    {
        return Ok(false);
    }
    if existing.len() >= 12 {
        return Err(bdk_wallet::rusqlite::Error::InvalidQuery);
    }
    if existing.is_empty() {
        assign_new_label(
            db,
            text,
            LabelOrigin::Imported,
            subject_kind,
            subject_id,
            created_at,
        )?;
        return Ok(true);
    }
    let label_id = if let Some(label_id) = reusable_label_id(db, text)? {
        label_id
    } else {
        let label_id = Uuid::new_v4().to_string();
        db.execute(
            "INSERT INTO groot_labels(label_id, text, reuse_guard, origin, created_at)
             VALUES(?1, ?2, ?3, 'imported', ?4)",
            params![label_id, text, normalized, created_at],
        )?;
        label_id
    };
    db.execute(
        "INSERT INTO groot_additional_label_assignments
         (label_id, subject_kind, subject_id, assigned_at, position)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params![
            label_id,
            subject_kind,
            subject_id,
            created_at,
            existing.len() as i64
        ],
    )?;
    Ok(true)
}

#[cfg(test)]
pub fn assign_payment_intent(
    db: &Connection,
    text: &str,
    proposal_id: &str,
    created_at: u64,
    _inherit_existing: bool,
) -> Result<String, bdk_wallet::rusqlite::Error> {
    assign_new_label(
        db,
        text,
        LabelOrigin::Payment,
        "transaction_intent",
        proposal_id,
        created_at,
    )
}

pub fn label_suggestions(
    db: &Connection,
    limit: Option<u32>,
) -> Result<Vec<LabelSuggestionDto>, bdk_wallet::rusqlite::Error> {
    let mut statement = db.prepare(
        "SELECT label.label_id,
                label.text,
                COUNT(*) AS assignment_count,
                MAX(CASE WHEN assignment.subject_kind = 'address' THEN 1 ELSE 0 END),
                MAX(CASE WHEN assignment.subject_kind = 'transaction_intent' THEN 1 ELSE 0 END),
                MAX(assignment.assigned_at) AS last_assigned_at
         FROM groot_labels label
         JOIN (
             SELECT label_id, subject_kind, assigned_at FROM groot_label_assignments
             UNION ALL
             SELECT label_id, subject_kind, assigned_at FROM groot_additional_label_assignments
         ) assignment ON assignment.label_id = label.label_id
         WHERE assignment.subject_kind IN ('address', 'transaction_intent')
         GROUP BY label.label_id, label.text
         ORDER BY last_assigned_at DESC, label.created_at DESC, label.label_id
         LIMIT COALESCE(?1, -1)",
    )?;
    let suggestions = statement
        .query_map(params![limit], |row| {
            Ok(LabelSuggestionDto {
                id: row.get(0)?,
                text: row.get(1)?,
                assignment_count: row.get(2)?,
                used_for_receive: row.get::<_, bool>(3)?,
                used_for_payment: row.get::<_, bool>(4)?,
            })
        })?
        .collect();
    suggestions
}

pub fn label_for_subject(
    db: &Connection,
    subject_kind: &str,
    subject_id: &str,
) -> Result<Option<PermanentLabelDto>, bdk_wallet::rusqlite::Error> {
    Ok(labels_for_subject(db, subject_kind, subject_id)?
        .into_iter()
        .next())
}

pub fn labels_for_subject(
    db: &Connection,
    subject_kind: &str,
    subject_id: &str,
) -> Result<Vec<PermanentLabelDto>, bdk_wallet::rusqlite::Error> {
    let mut statement = db.prepare_cached(
        "SELECT label.label_id, label.text,
                CASE assignment.subject_kind
                  WHEN 'address' THEN 'receive'
                  WHEN 'transaction_intent' THEN 'payment'
                  WHEN 'transaction' THEN 'payment'
                  ELSE label.origin
                END
         FROM (
             SELECT label_id, subject_kind, subject_id, assigned_at, 0 AS assignment_order
             FROM groot_label_assignments
             UNION ALL
             SELECT label_id, subject_kind, subject_id, assigned_at, position AS assignment_order
             FROM groot_additional_label_assignments
         ) assignment
         JOIN groot_labels label ON label.label_id = assignment.label_id
         WHERE assignment.subject_kind = ?1 AND assignment.subject_id = ?2
         ORDER BY assignment.assignment_order, assignment.assigned_at, label.label_id",
    )?;
    let labels = statement
        .query_map(params![subject_kind, subject_id], |row| {
            Ok(PermanentLabelDto {
                id: row.get(0)?,
                text: row.get(1)?,
                origin: row.get(2)?,
            })
        })?
        .collect();
    labels
}

pub fn payment_label_for_txid(
    db: &Connection,
    txid: &str,
) -> Result<Option<PermanentLabelDto>, bdk_wallet::rusqlite::Error> {
    if let Some(label) = label_for_subject(db, "transaction", txid)? {
        return Ok(Some(label));
    }
    db.query_row(
        "SELECT label.label_id, label.text, 'payment'
         FROM groot_proposals proposal
         JOIN groot_label_assignments assignment
           ON assignment.subject_kind = 'transaction_intent'
          AND assignment.subject_id = proposal.proposal_id
         JOIN groot_labels label ON label.label_id = assignment.label_id
         WHERE proposal.txid = ?1 AND proposal.status = 'broadcast'",
        params![txid],
        |row| {
            Ok(PermanentLabelDto {
                id: row.get(0)?,
                text: row.get(1)?,
                origin: row.get(2)?,
            })
        },
    )
    .optional()
}

pub fn payment_label_for_txid_with_context(
    db: &Connection,
    txid: &str,
    context: &SummaryContext<'_>,
) -> Result<Option<PermanentLabelDto>, bdk_wallet::rusqlite::Error> {
    context.require_connection(db)?;
    if let Some(label) = context
        .data
        .subject_labels("transaction", txid)?
        .into_iter()
        .next()
    {
        return Ok(Some(label));
    }
    match context
        .payment_labels
        .get(txid)
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        [] => Ok(None),
        [label] => Ok(Some(read_stored(label)?.clone())),
        // Historical duplicate proposal bindings have no SQL ordering contract.
        // Preserve the original indexed lookup for this exceptional case.
        _ => payment_label_for_txid(db, txid),
    }
}

pub fn bind_broadcast_transaction(
    db: &Connection,
    proposal_id: &str,
    txid: &str,
    assigned_at: u64,
) -> Result<(), bdk_wallet::rusqlite::Error> {
    db.execute(
        "INSERT OR IGNORE INTO groot_label_assignments(label_id, subject_kind, subject_id, assigned_at)
         SELECT label_id, 'transaction', ?2, ?3
         FROM groot_label_assignments
         WHERE subject_kind = 'transaction_intent' AND subject_id = ?1",
        params![proposal_id, txid, assigned_at],
    )?;
    db.execute(
        "INSERT OR IGNORE INTO groot_additional_label_assignments(label_id, subject_kind, subject_id, assigned_at, position)
         SELECT label_id, 'transaction', ?2, ?3, position
         FROM groot_additional_label_assignments
         WHERE subject_kind = 'transaction_intent' AND subject_id = ?1",
        params![proposal_id, txid, assigned_at],
    )?;
    Ok(())
}

fn source_provenance(
    db: &Connection,
    outpoint: &str,
) -> Result<SourceProvenance, bdk_wallet::rusqlite::Error> {
    // One indexed read with separate row kinds avoids both repeated prepares and
    // the labels × clusters fan-out of joining two one-to-many relationships.
    // Missing lineage must still mean unknown, regardless of orphan child rows.
    let mut statement = db.prepare_cached(
        "WITH source AS MATERIALIZED (
           SELECT provenance_state FROM groot_output_lineage WHERE outpoint = ?1
         )
         SELECT 0, provenance_state FROM source
         UNION ALL
         SELECT 1, label_id FROM groot_output_provenance
           WHERE outpoint = ?1 AND EXISTS (SELECT 1 FROM source)
         UNION ALL
         SELECT 2, cluster_id FROM groot_output_clusters
           WHERE outpoint = ?1 AND EXISTS (SELECT 1 FROM source)",
    )?;
    let mut state = None;
    let mut labels = BTreeSet::new();
    let mut clusters = BTreeSet::new();
    for row in statement.query_map(params![outpoint], |row| {
        Ok((row.get::<_, u8>(0)?, row.get::<_, String>(1)?))
    })? {
        let (kind, value) = row?;
        match kind {
            0 => state = Some(value),
            1 => {
                labels.insert(value);
            }
            2 => {
                clusters.insert(value);
            }
            _ => return Err(bdk_wallet::rusqlite::Error::InvalidQuery),
        }
    }
    let Some(state) = state else {
        return Ok(SourceProvenance::unknown());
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

#[cfg(test)]
fn record_cluster_links(
    db: &Connection,
    clusters: &BTreeSet<String>,
    txid: &str,
    created_at: u64,
) -> Result<(), bdk_wallet::rusqlite::Error> {
    let clusters = clusters.iter().collect::<Vec<_>>();
    for (index, left) in clusters.iter().enumerate() {
        for right in clusters.iter().skip(index + 1) {
            let (left, right) = if left < right {
                ((*left).as_str(), (*right).as_str())
            } else {
                ((*right).as_str(), (*left).as_str())
            };
            db.execute(
                "INSERT OR IGNORE INTO groot_cluster_links(left_cluster_id, right_cluster_id, linked_by_txid, created_at)
                 VALUES(?1, ?2, ?3, ?4)",
                params![left, right, txid, created_at],
            )?;
        }
    }
    Ok(())
}

// Bulk reads retain conversion failures at their source key. An unrelated bad
// mapping must not fail a read which never uses that source, and orphan child
// rows still mean unknown until their lineage exists.
#[derive(Debug, Clone)]
enum StoredReadError {
    ColumnType(usize, String, bdk_wallet::rusqlite::types::Type),
    Conversion(usize, bdk_wallet::rusqlite::types::Type, String),
    Integer(usize, i64),
    Invalid,
}

impl StoredReadError {
    fn from_error(error: bdk_wallet::rusqlite::Error) -> Self {
        use bdk_wallet::rusqlite::Error;
        match error {
            Error::InvalidColumnType(index, name, kind) => Self::ColumnType(index, name, kind),
            Error::FromSqlConversionFailure(index, kind, error) => {
                Self::Conversion(index, kind, error.to_string())
            }
            Error::IntegralValueOutOfRange(index, value) => Self::Integer(index, value),
            _ => Self::Invalid,
        }
    }

    fn error(&self) -> bdk_wallet::rusqlite::Error {
        use bdk_wallet::rusqlite::Error;
        match self {
            Self::ColumnType(index, name, kind) => {
                Error::InvalidColumnType(*index, name.clone(), *kind)
            }
            Self::Conversion(index, kind, message) => Error::FromSqlConversionFailure(
                *index,
                *kind,
                Box::new(std::io::Error::other(message.clone())),
            ),
            Self::Integer(index, value) => Error::IntegralValueOutOfRange(*index, *value),
            Self::Invalid => Error::InvalidQuery,
        }
    }
}

type Stored<T> = Result<T, StoredReadError>;

fn stored<T: bdk_wallet::rusqlite::types::FromSql>(
    row: &bdk_wallet::rusqlite::Row<'_>,
    index: usize,
) -> Stored<T> {
    row.get(index).map_err(StoredReadError::from_error)
}

fn read_stored<T>(value: &Stored<T>) -> Result<&T, bdk_wallet::rusqlite::Error> {
    value.as_ref().map_err(StoredReadError::error)
}

#[derive(Clone)]
struct LineageRecord {
    txid: Stored<String>,
    context: Stored<String>,
    state: Stored<String>,
    address_index: Stored<Option<u32>>,
    reused: Stored<bool>,
}

#[derive(Clone)]
struct LabelRecord {
    text: Stored<String>,
    origin: Stored<String>,
    order: usize,
}

#[derive(Default)]
struct ProvenanceData {
    lineage: HashMap<String, LineageRecord>,
    lineage_order: Vec<Stored<String>>,
    labels: HashMap<String, LabelRecord>,
    output_labels: HashMap<String, Stored<BTreeSet<String>>>,
    output_clusters: HashMap<String, Stored<BTreeSet<String>>>,
    assignments: HashMap<(String, String), Vec<Stored<String>>>,
    inputs: HashMap<String, Stored<BTreeSet<String>>>,
    clusters: HashSet<String>,
    links: HashSet<(String, String)>,
    link_error: Option<StoredReadError>,
}

fn stored_sets(
    db: &Connection,
    sql: &str,
) -> Result<HashMap<String, Stored<BTreeSet<String>>>, bdk_wallet::rusqlite::Error> {
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query([])?;
    let mut sets: HashMap<String, Stored<BTreeSet<String>>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let Ok(key) = row.get::<_, String>(0) else {
            continue;
        };
        let values = sets.entry(key).or_insert_with(|| Ok(BTreeSet::new()));
        match (values.as_mut(), stored::<String>(row, 1)) {
            (Ok(values), Ok(value)) => {
                values.insert(value);
            }
            (_, Err(error)) => {
                *values = Err(error);
            }
            (Err(_), Ok(_)) => {}
        }
    }
    Ok(sets)
}

impl ProvenanceData {
    fn load(db: &Connection) -> Result<Self, bdk_wallet::rusqlite::Error> {
        let mut data = Self::default();
        let mut statement = db.prepare("SELECT outpoint, source_txid, context, provenance_state, address_idx, address_reused FROM groot_output_lineage")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let key = stored::<String>(row, 0);
            if let Ok(key) = &key {
                data.lineage.insert(
                    key.clone(),
                    LineageRecord {
                        txid: stored(row, 1),
                        context: stored(row, 2),
                        state: stored(row, 3),
                        address_index: stored(row, 4),
                        reused: stored(row, 5),
                    },
                );
            }
            data.lineage_order.push(key);
        }
        data.output_labels =
            stored_sets(db, "SELECT outpoint, label_id FROM groot_output_provenance")?;
        data.output_clusters =
            stored_sets(db, "SELECT outpoint, cluster_id FROM groot_output_clusters")?;
        data.inputs = stored_sets(db, "SELECT txid, outpoint FROM groot_transaction_inputs")?;
        let mut statement = db.prepare(
            "SELECT label_id, text, origin FROM groot_labels ORDER BY created_at, label_id",
        )?;
        let mut rows = statement.query([])?;
        let mut order = 0;
        while let Some(row) = rows.next()? {
            if let Ok(id) = row.get::<_, String>(0) {
                data.labels.insert(
                    id,
                    LabelRecord {
                        text: stored(row, 1),
                        origin: stored(row, 2),
                        order,
                    },
                );
            }
            order += 1;
        }
        let mut statement = db.prepare(
            "SELECT assignment.subject_kind, assignment.subject_id, label.label_id
             FROM (
               SELECT label_id, subject_kind, subject_id, assigned_at, 0 AS assignment_order FROM groot_label_assignments
               UNION ALL
               SELECT label_id, subject_kind, subject_id, assigned_at, position AS assignment_order FROM groot_additional_label_assignments
             ) assignment JOIN groot_labels label ON label.label_id=assignment.label_id
             ORDER BY assignment.subject_kind, assignment.subject_id, assignment.assignment_order, assignment.assigned_at, label.label_id"
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if let (Ok(kind), Ok(subject)) = (row.get::<_, String>(0), row.get::<_, String>(1)) {
                data.assignments
                    .entry((kind, subject))
                    .or_default()
                    .push(stored(row, 2));
            }
        }
        let mut statement = db.prepare("SELECT cluster_id FROM groot_privacy_clusters")?;
        for id in statement
            .query_map([], |row| row.get::<_, String>(0))?
            .flatten()
        {
            data.clusters.insert(id);
        }
        let mut statement = db.prepare("SELECT left_cluster_id, right_cluster_id FROM groot_cluster_links ORDER BY left_cluster_id, right_cluster_id")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            match (stored::<String>(row, 0), stored::<String>(row, 1)) {
                (Ok(left), Ok(right)) => {
                    data.links.insert((left, right));
                }
                (Err(error), _) | (_, Err(error)) if data.link_error.is_none() => {
                    data.link_error = Some(error);
                }
                _ => {}
            }
        }
        Ok(data)
    }

    fn source(&self, outpoint: &str) -> Result<SourceProvenance, bdk_wallet::rusqlite::Error> {
        let Some(lineage) = self.lineage.get(outpoint) else {
            return Ok(SourceProvenance::unknown());
        };
        let state = read_stored(&lineage.state)?;
        let labels = self
            .output_labels
            .get(outpoint)
            .map(read_stored)
            .transpose()?
            .cloned()
            .unwrap_or_default();
        let clusters = self
            .output_clusters
            .get(outpoint)
            .map(read_stored)
            .transpose()?
            .cloned()
            .unwrap_or_default();
        if clusters.is_empty() || (state != "unknown" && labels.is_empty()) {
            return Err(bdk_wallet::rusqlite::Error::InvalidQuery);
        }
        Ok(SourceProvenance {
            labels,
            clusters,
            unknown: state == "unknown",
        })
    }

    fn label(
        &self,
        id: &str,
        origin: Option<&str>,
    ) -> Result<Option<PermanentLabelDto>, bdk_wallet::rusqlite::Error> {
        self.labels
            .get(id)
            .map(|label| {
                Ok(PermanentLabelDto {
                    id: id.to_owned(),
                    text: read_stored(&label.text)?.clone(),
                    origin: match origin {
                        Some(origin) => origin.to_owned(),
                        None => read_stored(&label.origin)?.clone(),
                    },
                })
            })
            .transpose()
    }

    fn subject_labels(
        &self,
        kind: &str,
        id: &str,
    ) -> Result<Vec<PermanentLabelDto>, bdk_wallet::rusqlite::Error> {
        let origin = match kind {
            "address" => Some("receive"),
            "transaction_intent" | "transaction" => Some("payment"),
            _ => None,
        };
        self.assignments
            .get(&(kind.to_owned(), id.to_owned()))
            .into_iter()
            .flatten()
            .filter_map(|id| match read_stored(id) {
                Ok(id) => self.label(id, origin).transpose(),
                Err(error) => Some(Err(error)),
            })
            .collect()
    }

    fn record_inputs_and_links(
        &mut self,
        db: &Connection,
        transaction: &bdk_wallet::bitcoin::Transaction,
        txid: &str,
        clusters: &BTreeSet<String>,
        created_at: u64,
    ) -> Result<(), bdk_wallet::rusqlite::Error> {
        let clusters = clusters.iter().collect::<Vec<_>>();
        for (index, left) in clusters.iter().enumerate() {
            for right in clusters.iter().skip(index + 1) {
                let pair = ((*left).clone(), (*right).clone());
                if !self.links.contains(&pair) {
                    db.execute("INSERT OR IGNORE INTO groot_cluster_links(left_cluster_id, right_cluster_id, linked_by_txid, created_at) VALUES(?1,?2,?3,?4)", params![pair.0, pair.1, txid, created_at])?;
                    self.links.insert(pair);
                }
            }
        }
        for input in &transaction.input {
            let outpoint = input.previous_output.to_string();
            if !self
                .inputs
                .get(txid)
                .is_some_and(|rows| rows.as_ref().is_ok_and(|rows| rows.contains(&outpoint)))
            {
                db.execute(
                    "INSERT OR IGNORE INTO groot_transaction_inputs(txid, outpoint) VALUES(?1,?2)",
                    params![txid, outpoint],
                )?;
                if let Ok(rows) = self
                    .inputs
                    .entry(txid.to_owned())
                    .or_insert_with(|| Ok(BTreeSet::new()))
                {
                    rows.insert(outpoint);
                }
            }
        }
        Ok(())
    }

    fn materialize(
        &mut self,
        db: &Connection,
        output: OutputMaterialization<'_>,
        reused: bool,
    ) -> Result<(), bdk_wallet::rusqlite::Error> {
        let mut labels = output.provenance.labels.clone();
        labels.extend(
            self.subject_labels("output", output.outpoint)?
                .into_iter()
                .map(|label| label.id),
        );
        let clusters = if output.clusters.is_empty() {
            BTreeSet::from([format!("cluster-{}", output.outpoint)])
        } else {
            output.clusters.clone()
        };
        let state = match output.provenance.state {
            ProvenanceState::Known => "known",
            ProvenanceState::Mixed => "mixed",
            ProvenanceState::Unknown => "unknown",
        };
        let unchanged = self.lineage.get(output.outpoint).is_some_and(|lineage| {
            lineage
                .txid
                .as_ref()
                .is_ok_and(|value| value == output.txid)
                && lineage
                    .context
                    .as_ref()
                    .is_ok_and(|value| value == output.context)
                && lineage.state.as_ref().is_ok_and(|value| value == state)
                && lineage
                    .address_index
                    .as_ref()
                    .is_ok_and(|value| *value == output.address_idx)
                && lineage.reused.as_ref().is_ok_and(|value| *value == reused)
        }) && self
            .output_labels
            .get(output.outpoint)
            .map_or(labels.is_empty(), |value| {
                value.as_ref().is_ok_and(|value| value == &labels)
            })
            && self
                .output_clusters
                .get(output.outpoint)
                .is_some_and(|value| value.as_ref().is_ok_and(|value| value == &clusters))
            && labels.iter().all(|label| self.labels.contains_key(label))
            && clusters
                .iter()
                .all(|cluster| self.clusters.contains(cluster));
        if unchanged {
            return Ok(());
        }
        materialize_output(db, output)?;
        let reused = self
            .lineage
            .get(output.outpoint)
            .map(|row| row.reused.clone())
            .unwrap_or(Ok(false));
        if !self.lineage.contains_key(output.outpoint) {
            self.lineage_order.push(Ok(output.outpoint.to_owned()));
        }
        self.lineage.insert(
            output.outpoint.to_owned(),
            LineageRecord {
                txid: Ok(output.txid.to_owned()),
                context: Ok(output.context.to_owned()),
                state: Ok(state.to_owned()),
                address_index: Ok(output.address_idx),
                reused,
            },
        );
        self.output_labels
            .insert(output.outpoint.to_owned(), Ok(labels));
        self.clusters.extend(clusters.iter().cloned());
        self.output_clusters
            .insert(output.outpoint.to_owned(), Ok(clusters));
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct OutputMaterialization<'a> {
    outpoint: &'a str,
    txid: &'a str,
    context: &'a str,
    address_idx: Option<u32>,
    provenance: &'a DerivedProvenance,
    clusters: &'a BTreeSet<String>,
    created_at: u64,
}

fn materialize_output(
    db: &Connection,
    output: OutputMaterialization<'_>,
) -> Result<(), bdk_wallet::rusqlite::Error> {
    let OutputMaterialization {
        outpoint,
        txid,
        context,
        address_idx,
        provenance,
        clusters,
        created_at,
    } = output;
    let state = match provenance.state {
        ProvenanceState::Known => "known",
        ProvenanceState::Mixed => "mixed",
        ProvenanceState::Unknown => "unknown",
    };
    db.execute(
        "INSERT INTO groot_output_lineage(outpoint, source_txid, context, provenance_state, address_idx)
         VALUES(?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(outpoint) DO UPDATE SET
           source_txid = excluded.source_txid,
           context = excluded.context,
           provenance_state = excluded.provenance_state,
           address_idx = excluded.address_idx",
        params![outpoint, txid, context, state, address_idx],
    )?;
    db.execute(
        "DELETE FROM groot_output_provenance WHERE outpoint = ?1",
        params![outpoint],
    )?;
    let mut effective_labels = provenance.labels.clone();
    effective_labels.extend(
        labels_for_subject(db, "output", outpoint)?
            .into_iter()
            .map(|label| label.id),
    );
    for label_id in &effective_labels {
        db.execute(
            "INSERT INTO groot_output_provenance(outpoint, label_id) VALUES(?1, ?2)",
            params![outpoint, label_id],
        )?;
    }
    db.execute(
        "DELETE FROM groot_output_clusters WHERE outpoint = ?1",
        params![outpoint],
    )?;
    let effective_clusters = if clusters.is_empty() {
        BTreeSet::from([format!("cluster-{outpoint}")])
    } else {
        clusters.clone()
    };
    for cluster_id in effective_clusters {
        db.execute(
            "INSERT OR IGNORE INTO groot_privacy_clusters(cluster_id, created_at) VALUES(?1, ?2)",
            params![cluster_id, created_at],
        )?;
        db.execute(
            "INSERT INTO groot_output_clusters(outpoint, cluster_id) VALUES(?1, ?2)",
            params![outpoint, cluster_id],
        )?;
    }
    Ok(())
}

pub fn reconcile_wallet_outputs(
    wallet: &Wallet,
    db: &Connection,
    created_at: u64,
) -> Result<(), bdk_wallet::rusqlite::Error> {
    let mut data = ProvenanceData::load(db)?;
    let transactions = wallet.transactions().collect::<Vec<_>>();
    let mut dependents = HashMap::<_, BTreeSet<usize>>::new();
    let mut received_addresses = HashSet::new();
    let mut reused_addresses = BTreeSet::new();
    for (index, canonical) in transactions.iter().enumerate() {
        // Count canonical outputs once, including spent receipts. Retained lineage
        // also contains replaced/evicted transactions and is not payment truth.
        for output in &canonical.tx_node.tx.output {
            if let Some((KeychainKind::External, address_index)) =
                wallet.derivation_of_spk(output.script_pubkey.clone())
            {
                if !received_addresses.insert(address_index) {
                    reused_addresses.insert(address_index);
                }
            }
        }
        for input in &canonical.tx_node.tx.input {
            dependents
                .entry(input.previous_output.txid)
                .or_default()
                .insert(index);
        }
    }
    // Preserve the old pass/index order, including append-only cluster evidence
    // produced before a parent's provenance settles. Revisit only consumers of
    // processed parents, and skip materialization when their sources are unchanged.
    // All caches are scoped to this reconciliation; every call visits every tx.
    let mut pending = (0..transactions.len())
        .map(|index| (0, index))
        .collect::<BTreeSet<_>>();
    let mut previous_sources = vec![None; transactions.len()];
    while let Some((pass, index)) = pending.pop_first() {
        let canonical = &transactions[index];
        let transaction = canonical.tx_node.tx.as_ref();
        let txid = transaction.compute_txid().to_string();
        let input_sources = transaction
            .input
            .iter()
            .map(|input| data.source(&input.previous_output.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        if previous_sources[index].as_ref() == Some(&input_sources) {
            continue;
        }
        let derived = derive_change_provenance(&input_sources);
        previous_sources[index] = Some(input_sources);
        data.record_inputs_and_links(db, transaction, &txid, &derived.clusters, created_at)?;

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
                let labels = data.subject_labels("address", &derivation_index.to_string())?;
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
                data.materialize(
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
                    reused_addresses.contains(&derivation_index),
                )?;
            } else {
                data.materialize(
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
                    false,
                )?;
            }
        }
        if let Some(children) = dependents.get(&canonical.tx_node.txid) {
            for &child in children {
                let next_pass = pass + usize::from(child <= index);
                if next_pass <= transactions.len() {
                    pending.insert((next_pass, child));
                }
            }
        }
    }

    refresh_address_reuse(db, &reused_addresses)?;
    Ok(())
}

// Update only derived flags, never remove historical lineage or label evidence.
// A single bound array avoids SQL parameter limits and per-output sibling scans.
const REFRESH_ADDRESS_REUSE_SQL: &str =
    "WITH reused AS MATERIALIZED (
       SELECT CAST(value AS INTEGER) AS address_idx FROM json_each(?1)
     )
     UPDATE groot_output_lineage
     SET address_reused = CASE WHEN address_idx IN (SELECT address_idx FROM reused) THEN 1 ELSE 0 END
     WHERE address_reused <> CASE WHEN address_idx IN (SELECT address_idx FROM reused) THEN 1 ELSE 0 END";

fn refresh_address_reuse(
    db: &Connection,
    reused_addresses: &BTreeSet<u32>,
) -> Result<usize, bdk_wallet::rusqlite::Error> {
    let indices = serde_json::to_string(reused_addresses)
        .map_err(|error| bdk_wallet::rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    db.execute(REFRESH_ADDRESS_REUSE_SQL, params![indices])
}

fn cluster_links(db: &Connection) -> Result<Vec<(String, String)>, bdk_wallet::rusqlite::Error> {
    let mut statement = db.prepare(
        "SELECT left_cluster_id, right_cluster_id FROM groot_cluster_links ORDER BY left_cluster_id, right_cluster_id",
    )?;
    let links = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(links)
}

pub struct SummaryContext<'db> {
    db: &'db Connection,
    data: ProvenanceData,
    canonical_clusters: HashMap<String, String>,
    payment_labels: HashMap<String, Vec<Stored<PermanentLabelDto>>>,
}

impl SummaryContext<'_> {
    fn require_connection(&self, db: &Connection) -> Result<(), bdk_wallet::rusqlite::Error> {
        if !std::ptr::eq(self.db, db) {
            return Err(bdk_wallet::rusqlite::Error::InvalidQuery);
        }
        Ok(())
    }

    fn canonical_cluster(&self, cluster: &str) -> String {
        self.canonical_clusters
            .get(cluster)
            .cloned()
            .unwrap_or_else(|| cluster.to_owned())
    }

    fn cluster_count(&self, clusters: &BTreeSet<String>) -> usize {
        clusters
            .iter()
            .map(|cluster| {
                self.canonical_clusters
                    .get(cluster)
                    .map(String::as_str)
                    .unwrap_or(cluster)
            })
            .collect::<HashSet<_>>()
            .len()
    }
}

pub fn summary_context(db: &Connection) -> Result<SummaryContext<'_>, bdk_wallet::rusqlite::Error> {
    let data = ProvenanceData::load(db)?;
    if let Some(error) = &data.link_error {
        return Err(error.error());
    }
    let mut cluster_links = data.links.iter().cloned().collect::<Vec<_>>();
    cluster_links.sort();
    let mut adjacency = HashMap::<String, Vec<String>>::new();
    for (left, right) in &cluster_links {
        adjacency
            .entry(left.clone())
            .or_default()
            .push(right.clone());
        adjacency
            .entry(right.clone())
            .or_default()
            .push(left.clone());
    }
    let mut canonical_clusters = HashMap::new();
    for start in adjacency.keys() {
        if canonical_clusters.contains_key(start) {
            continue;
        }
        let mut component = BTreeSet::new();
        let mut pending = vec![start.clone()];
        while let Some(cluster) = pending.pop() {
            if !component.insert(cluster.clone()) {
                continue;
            }
            if let Some(neighbors) = adjacency.get(&cluster) {
                pending.extend(neighbors.iter().cloned());
            }
        }
        if let Some(canonical) = component.first().cloned() {
            for cluster in component {
                canonical_clusters.insert(cluster, canonical.clone());
            }
        }
    }
    let mut payment_labels: HashMap<String, Vec<Stored<PermanentLabelDto>>> = HashMap::new();
    let mut statement = db.prepare(
        "SELECT proposal.txid, label.label_id, label.text, 'payment'
         FROM groot_proposals proposal
         JOIN groot_label_assignments assignment ON assignment.subject_kind='transaction_intent' AND assignment.subject_id=proposal.proposal_id
         JOIN groot_labels label ON label.label_id=assignment.label_id
         WHERE proposal.status='broadcast' AND proposal.txid IS NOT NULL"
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if let Ok(txid) = row.get::<_, String>(0) {
            let label = (|| {
                Ok(PermanentLabelDto {
                    id: row.get(1)?,
                    text: row.get(2)?,
                    origin: row.get(3)?,
                })
            })()
            .map_err(StoredReadError::from_error);
            payment_labels.entry(txid).or_default().push(label);
        }
    }
    Ok(SummaryContext {
        db,
        data,
        canonical_clusters,
        payment_labels,
    })
}

#[cfg(test)]
pub fn output_summary(
    db: &Connection,
    outpoint: &str,
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    output_summary_with_context(db, outpoint, &summary_context(db)?)
}

pub fn output_summary_with_context(
    db: &Connection,
    outpoint: &str,
    context: &SummaryContext<'_>,
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    context.require_connection(db)?;
    let Some(lineage) = context.data.lineage.get(outpoint) else {
        return Ok(ProvenanceSummaryDto::unknown("unknown"));
    };
    let presentation = read_stored(&lineage.context)?.clone();
    let state = read_stored(&lineage.state)?;
    let address_reused = *read_stored(&lineage.reused)?;
    let source_transaction_id = read_stored(&lineage.txid)?.clone();
    let mut labels = Vec::new();
    if let Some(ids) = context.data.output_labels.get(outpoint) {
        for id in read_stored(ids)? {
            if let Some(label) = context.data.label(id, Some("receive"))? {
                labels.push(label);
            }
        }
    }
    labels.sort_by_key(|label| context.data.labels.get(&label.id).map(|row| row.order));
    let clusters = context.data.source(outpoint)?.clusters;
    let source_intent_label =
        payment_label_for_txid_with_context(db, &source_transaction_id, context)?;
    let source_outpoints = context
        .data
        .inputs
        .get(&source_transaction_id)
        .map(read_stored)
        .transpose()?
        .map(|inputs| inputs.iter().cloned().collect())
        .unwrap_or_default();
    Ok(ProvenanceSummaryDto {
        state: match state.as_str() {
            "known" => ProvenanceState::Known,
            "mixed" => ProvenanceState::Mixed,
            _ => ProvenanceState::Unknown,
        },
        context: presentation,
        labels,
        cluster_count: context.cluster_count(&clusters),
        address_reused,
        source_transaction_id: Some(source_transaction_id),
        source_intent_label,
        source_outpoints,
    })
}

pub fn funding_summary(
    db: &Connection,
    outpoints: &[String],
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    funding_summary_indexed(db, outpoints, &cluster_links(db)?)
}

pub fn funding_summary_with_context(
    db: &Connection,
    outpoints: &[String],
    context: &SummaryContext<'_>,
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    context.require_connection(db)?;
    let sources = outpoints
        .iter()
        .map(|outpoint| context.data.source(outpoint))
        .collect::<Result<Vec<_>, _>>()?;
    let derived = derive_change_provenance(&sources);
    let labels = derived
        .labels
        .iter()
        .filter_map(|id| context.data.label(id, Some("receive")).transpose())
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ProvenanceSummaryDto {
        state: derived.state,
        context: "funding".to_owned(),
        labels,
        cluster_count: context.cluster_count(&derived.clusters),
        address_reused: outpoints.iter().any(|outpoint| {
            context
                .data
                .lineage
                .get(outpoint)
                .is_some_and(|row| row.reused.as_ref().copied().unwrap_or(false))
        }),
        source_transaction_id: None,
        source_intent_label: None,
        source_outpoints: Vec::new(),
    })
}

fn funding_summary_indexed(
    db: &Connection,
    outpoints: &[String],
    links: &[(String, String)],
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    let sources = outpoints
        .iter()
        .map(|outpoint| source_provenance(db, outpoint))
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
        cluster_count: connected_cluster_count(&derived.clusters, links),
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

pub fn transaction_funding_summary(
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
    funding_summary(db, &outpoints)
}

pub fn transaction_funding_summary_with_context(
    db: &Connection,
    txid: &str,
    context: &SummaryContext<'_>,
) -> Result<ProvenanceSummaryDto, bdk_wallet::rusqlite::Error> {
    context.require_connection(db)?;
    if context.data.inputs.get(txid).is_some_and(Result::is_err) {
        return transaction_funding_summary(db, txid);
    }
    let outpoints = context
        .data
        .inputs
        .get(txid)
        .map(read_stored)
        .transpose()?
        .map(|inputs| inputs.iter().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    funding_summary_with_context(db, &outpoints, context)
}

pub fn coin_privacy_map(
    db: &Connection,
) -> Result<HashMap<String, CoinPrivacy>, bdk_wallet::rusqlite::Error> {
    let context = summary_context(db)?;
    context
        .data
        .lineage_order
        .iter()
        .map(|outpoint| {
            let outpoint = read_stored(outpoint)?;
            let lineage = context
                .data
                .lineage
                .get(outpoint)
                .ok_or(bdk_wallet::rusqlite::Error::InvalidQuery)?;
            let address_reused = *read_stored(&lineage.reused)?;
            let source = context.data.source(outpoint)?;
            Ok((
                outpoint.clone(),
                CoinPrivacy {
                    label_ids: source.labels,
                    cluster_ids: source
                        .clusters
                        .iter()
                        .map(|cluster| context.canonical_cluster(cluster))
                        .collect(),
                    unknown: source.unknown,
                    address_reused,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
fn canonical_cluster_id(cluster_id: &str, links: &[(String, String)]) -> String {
    let mut seen = BTreeSet::from([cluster_id.to_owned()]);
    let mut pending = vec![cluster_id.to_owned()];
    while let Some(current) = pending.pop() {
        for (left, right) in links {
            let neighbour = if left == &current {
                Some(right)
            } else if right == &current {
                Some(left)
            } else {
                None
            };
            if let Some(neighbour) = neighbour {
                if seen.insert(neighbour.clone()) {
                    pending.push(neighbour.clone());
                }
            }
        }
    }
    seen.into_iter()
        .next()
        .unwrap_or_else(|| cluster_id.to_owned())
}

pub fn connected_cluster_count(
    cluster_ids: &BTreeSet<String>,
    links: &[(String, String)],
) -> usize {
    if cluster_ids.is_empty() {
        return 0;
    }
    let mut parent = cluster_ids
        .iter()
        .map(|id| (id.clone(), id.clone()))
        .collect::<HashMap<_, _>>();
    fn root(parent: &mut HashMap<String, String>, id: &str) -> String {
        let next = parent.get(id).cloned().unwrap_or_else(|| id.to_owned());
        if next == id {
            return next;
        }
        let resolved = root(parent, &next);
        parent.insert(id.to_owned(), resolved.clone());
        resolved
    }
    for (left, right) in links {
        if !cluster_ids.contains(left) || !cluster_ids.contains(right) {
            continue;
        }
        let left_root = root(&mut parent, left);
        let right_root = root(&mut parent, right);
        if left_root != right_root {
            parent.insert(right_root, left_root);
        }
    }
    cluster_ids
        .iter()
        .map(|id| root(&mut parent, id))
        .collect::<HashSet<_>>()
        .len()
}

#[cfg(test)]
#[path = "label_provenance/tests.rs"]
mod equivalence_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use bdk_wallet::{
        bitcoin::{
            absolute::LockTime, bip32::Xpriv, hashes::Hash, transaction::Version, Amount, Network,
            OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
        },
        KeychainKind, Wallet,
    };

    fn database() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE groot_addresses(idx INTEGER PRIMARY KEY, label TEXT NOT NULL, created_at INTEGER NOT NULL);
             CREATE TABLE groot_proposals(proposal_id TEXT PRIMARY KEY, label TEXT NOT NULL, created_at INTEGER NOT NULL, txid TEXT, status TEXT);",
        )
        .unwrap();
        db
    }

    #[test]
    fn repeated_label_reads_keep_fresh_transaction_views_and_subject_isolation() {
        for cache_capacity in [0, 16] {
            let mut db = database();
            init_schema(&db).unwrap();
            db.set_prepared_statement_cache_capacity(cache_capacity);
            let read = |db: &Connection, kind: &str, id: &str| {
                labels_for_subject(db, kind, id)
                    .unwrap()
                    .into_iter()
                    .map(|label| (label.text, label.origin))
                    .collect::<Vec<_>>()
            };
            assert!(read(&db, "address", "same-id").is_empty());
            let transaction = db.transaction().unwrap();
            assign_labels(
                &transaction,
                &["First".to_owned(), "Second".to_owned()],
                LabelOrigin::Receive,
                "address",
                "same-id",
                1,
            )
            .unwrap();
            transaction.commit().unwrap();
            let expected = vec![
                ("First".to_owned(), "receive".to_owned()),
                ("Second".to_owned(), "receive".to_owned()),
            ];
            assert_eq!(read(&db, "address", "same-id"), expected);
            assert!(read(&db, "transaction", "same-id").is_empty());
            assign_new_label(
                &db,
                "Payment",
                LabelOrigin::Payment,
                "transaction",
                "same-id",
                2,
            )
            .unwrap();
            assert_eq!(
                read(&db, "transaction", "same-id"),
                vec![("Payment".to_owned(), "payment".to_owned())]
            );
            assert!(read(&db, "address", "other-id").is_empty());
            assert_eq!(read(&db, "address", "same-id"), expected);

            let transaction = db.transaction().unwrap();
            assign_new_label(
                &transaction,
                "Uncommitted",
                LabelOrigin::Receive,
                "address",
                "temporary",
                3,
            )
            .unwrap();
            assert_eq!(read(&transaction, "address", "temporary").len(), 1);
            transaction.rollback().unwrap();
            assert!(read(&db, "address", "temporary").is_empty());

            let other = database();
            init_schema(&other).unwrap();
            assign_new_label(
                &other,
                "Other wallet",
                LabelOrigin::Receive,
                "address",
                "same-id",
                1,
            )
            .unwrap();
            assert_eq!(
                read(&other, "address", "same-id"),
                vec![("Other wallet".to_owned(), "receive".to_owned())]
            );
            assert_eq!(read(&db, "address", "same-id"), expected);

            db.execute_batch("DROP TABLE groot_additional_label_assignments")
                .unwrap();
            assert!(labels_for_subject(&db, "address", "same-id").is_err());
            init_schema(&db).unwrap();
            assert_eq!(
                read(&db, "address", "same-id"),
                vec![("First".to_owned(), "receive".to_owned())]
            );
        }
    }

    #[test]
    fn reconciles_exact_multi_output_receives_and_mixed_change_from_a_real_wallet_graph() {
        let db = database();
        init_schema(&db).unwrap();
        let master = Xpriv::new_master(Network::Regtest, &[7; 32]).unwrap();
        let mut wallet =
            Wallet::create(format!("wpkh({master}/0/*)"), format!("wpkh({master}/1/*)"))
                .network(Network::Regtest)
                .create_wallet_no_persist()
                .unwrap();
        let consulting = wallet.reveal_next_address(KeychainKind::External);
        let gift = wallet.reveal_next_address(KeychainKind::External);
        let change = wallet.reveal_next_address(KeychainKind::Internal);
        for (index, label) in [(consulting.index, "Consulting"), (gift.index, "Gift")] {
            db.execute(
                "INSERT INTO groot_addresses(idx, label, created_at) VALUES(?1, ?2, 1)",
                params![index, label],
            )
            .unwrap();
            assign_new_label(
                &db,
                label,
                LabelOrigin::Receive,
                "address",
                &index.to_string(),
                1,
            )
            .unwrap();
        }
        let funding = Transaction {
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
                    value: Amount::from_sat(30_000),
                    script_pubkey: consulting.address.script_pubkey(),
                },
                TxOut {
                    value: Amount::from_sat(40_000),
                    script_pubkey: gift.address.script_pubkey(),
                },
            ],
        };
        let funding_txid = funding.compute_txid();
        let spend = Transaction {
            version: Version::TWO,
            lock_time: LockTime::ZERO,
            input: vec![
                TxIn {
                    previous_output: OutPoint::new(funding_txid, 0),
                    script_sig: ScriptBuf::new(),
                    sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                    witness: Witness::new(),
                },
                TxIn {
                    previous_output: OutPoint::new(funding_txid, 1),
                    script_sig: ScriptBuf::new(),
                    sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                    witness: Witness::new(),
                },
            ],
            output: vec![TxOut {
                value: Amount::from_sat(69_000),
                script_pubkey: change.address.script_pubkey(),
            }],
        };
        let spend_txid = spend.compute_txid();
        assign_new_label(
            &db,
            "Supplier payment",
            LabelOrigin::Payment,
            "transaction",
            &spend_txid.to_string(),
            2,
        )
        .unwrap();
        wallet.apply_unconfirmed_txs([(funding, 1), (spend, 2)]);

        reconcile_wallet_outputs(&wallet, &db, 3).unwrap();

        let first = output_summary(&db, &format!("{funding_txid}:0")).unwrap();
        let second = output_summary(&db, &format!("{funding_txid}:1")).unwrap();
        let mixed = output_summary(&db, &format!("{spend_txid}:0")).unwrap();
        assert_eq!(first.labels[0].text, "Consulting");
        assert_eq!(second.labels[0].text, "Gift");
        assert_eq!(mixed.context, "change");
        assert_eq!(mixed.state, ProvenanceState::Mixed);
        assert_eq!(mixed.source_transaction_id, Some(spend_txid.to_string()));
        assert_eq!(mixed.source_intent_label.unwrap().text, "Supplier payment");
        assert_eq!(mixed.source_outpoints.len(), 2);
        assert_eq!(
            mixed
                .labels
                .iter()
                .map(|label| label.text.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["Consulting", "Gift"])
        );
    }

    #[test]
    fn corrupted_materialized_mapping_fails_instead_of_claiming_known_provenance() {
        let db = database();
        init_schema(&db).unwrap();
        let label =
            assign_new_label(&db, "Consulting", LabelOrigin::Receive, "address", "0", 1).unwrap();
        let provenance = DerivedProvenance {
            labels: BTreeSet::from([label]),
            clusters: BTreeSet::new(),
            state: ProvenanceState::Known,
        };
        materialize_output(
            &db,
            OutputMaterialization {
                outpoint: "fixture:0",
                txid: "fixture",
                context: "received",
                address_idx: Some(0),
                provenance: &provenance,
                clusters: &BTreeSet::from(["cluster-address-0".to_owned()]),
                created_at: 1,
            },
        )
        .unwrap();
        db.execute(
            "DELETE FROM groot_output_provenance WHERE outpoint = 'fixture:0'",
            [],
        )
        .unwrap();

        assert!(output_summary(&db, "fixture:0").is_err());
    }

    #[test]
    fn single_and_mixed_change_inheritance_never_uses_payment_intent() {
        let consulting = SourceProvenance::known("consulting", "cluster-a");
        let gift = SourceProvenance::known("gift", "cluster-b");
        let single = derive_change_provenance([&consulting]);
        assert_eq!(single.state, ProvenanceState::Known);
        assert_eq!(single.labels, BTreeSet::from(["consulting".to_owned()]));
        let mixed = derive_change_provenance([&consulting, &gift]);
        assert_eq!(mixed.state, ProvenanceState::Mixed);
        assert_eq!(mixed.labels.len(), 2);
        assert!(!mixed.labels.contains("rent"));
    }

    #[test]
    fn multiple_labels_from_one_source_cluster_remain_known() {
        let source = SourceProvenance {
            labels: BTreeSet::from(["consulting".to_owned(), "quarterly".to_owned()]),
            clusters: BTreeSet::from(["cluster-a".to_owned()]),
            unknown: false,
        };
        let derived = derive_change_provenance([&source]);
        assert_eq!(derived.state, ProvenanceState::Known);
        assert_eq!(derived.labels.len(), 2);
    }

    #[test]
    fn unknown_input_makes_change_explicitly_unknown_without_dropping_known_sources() {
        let known = SourceProvenance::known("consulting", "cluster-a");
        let unknown = SourceProvenance::unknown();
        let derived = derive_change_provenance([&known, &unknown]);
        assert_eq!(derived.state, ProvenanceState::Unknown);
        assert!(derived.labels.contains("consulting"));
    }

    #[test]
    fn migration_is_idempotent_and_preserves_duplicate_legacy_text() {
        let db = database();
        db.execute("INSERT INTO groot_addresses VALUES(1, 'Savings', 10)", [])
            .unwrap();
        db.execute("INSERT INTO groot_addresses VALUES(2, 'Savings', 11)", [])
            .unwrap();
        init_schema(&db).unwrap();
        init_schema(&db).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_labels", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_label_assignments", [], |row| {
                row.get::<_, u32>(0)
            })
            .unwrap(),
            2
        );
    }

    #[test]
    fn migration_rolls_back_schema_and_backfill_together() {
        let db = database();
        db.execute(
            "INSERT INTO groot_addresses VALUES(1, ?1, 10)",
            params!["x".repeat(49)],
        )
        .unwrap();

        assert!(init_schema(&db).is_err());
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'groot_labels'",
                [],
                |row| row.get::<_, u32>(0),
            )
            .unwrap(),
            0
        );
    }

    #[test]
    fn normalized_label_text_reuses_one_entity_across_exact_immutable_assignments() {
        let db = database();
        init_schema(&db).unwrap();
        assign_new_label(
            &db,
            "Consulting income",
            LabelOrigin::Receive,
            "address",
            "1",
            10,
        )
        .unwrap();
        let reused = assign_new_label(
            &db,
            " consulting   INCOME ",
            LabelOrigin::Payment,
            "transaction_intent",
            "proposal-1",
            11,
        )
        .unwrap();
        let label = label_for_subject(&db, "address", "1").unwrap().unwrap();
        let payment = label_for_subject(&db, "transaction_intent", "proposal-1")
            .unwrap()
            .unwrap();
        assert_eq!(label.text, "Consulting income");
        assert_eq!(label.origin, "receive");
        assert_eq!(reused, label.id);
        assert_eq!(payment.id, label.id);
        assert_eq!(payment.text, "Consulting income");
        assert_eq!(payment.origin, "payment");
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_labels", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn additional_labels_preserve_primary_compatibility_and_follow_broadcast() {
        let db = database();
        init_schema(&db).unwrap();
        let labels = vec!["Hardware".to_owned(), "Testing".to_owned()];
        assign_labels(
            &db,
            &labels,
            LabelOrigin::Payment,
            "transaction_intent",
            "proposal-1",
            10,
        )
        .unwrap();

        let assigned = labels_for_subject(&db, "transaction_intent", "proposal-1").unwrap();
        assert_eq!(
            assigned
                .iter()
                .map(|label| label.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Hardware", "Testing"]
        );
        assert_eq!(
            label_for_subject(&db, "transaction_intent", "proposal-1")
                .unwrap()
                .unwrap()
                .text,
            "Hardware"
        );
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_label_assignments", [], |row| {
                row.get::<_, u32>(0)
            })
            .unwrap(),
            1
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM groot_additional_label_assignments",
                [],
                |row| row.get::<_, u32>(0)
            )
            .unwrap(),
            1
        );

        bind_broadcast_transaction(&db, "proposal-1", "tx-1", 11).unwrap();
        let broadcast = labels_for_subject(&db, "transaction", "tx-1").unwrap();
        assert_eq!(
            broadcast
                .iter()
                .map(|label| label.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Hardware", "Testing"]
        );
        assert_eq!(label_suggestions(&db, None).unwrap().len(), 2);
    }

    #[test]
    fn acceleration_inherits_payment_intent_without_creating_a_duplicate_label() {
        let db = database();
        init_schema(&db).unwrap();
        let first = assign_payment_intent(&db, "Rent", "proposal-1", 10, false).unwrap();
        let inherited = assign_payment_intent(&db, "Rent", "proposal-2", 11, true).unwrap();
        assert_eq!(first, inherited);
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_labels", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn version_one_catalog_upgrades_additively_and_preserves_every_entity_and_assignment() {
        let db = database();
        init_schema(&db).unwrap();
        db.execute("INSERT INTO groot_addresses VALUES(1, 'Savings', 10)", [])
            .unwrap();
        db.execute(
            "INSERT INTO groot_proposals VALUES('proposal-1', 'Rent', 11, 'tx-1', 'broadcast')",
            [],
        )
        .unwrap();
        let first =
            assign_new_label(&db, "Savings", LabelOrigin::Receive, "address", "1", 10).unwrap();
        assign_payment_intent(&db, "Rent", "proposal-1", 11, false).unwrap();
        let received = DerivedProvenance {
            labels: BTreeSet::from([first.clone()]),
            clusters: BTreeSet::new(),
            state: ProvenanceState::Known,
        };
        materialize_output(
            &db,
            OutputMaterialization {
                outpoint: "tx-0:0",
                txid: "tx-0",
                context: "received",
                address_idx: Some(1),
                provenance: &received,
                clusters: &BTreeSet::from(["cluster-address-1".to_owned()]),
                created_at: 10,
            },
        )
        .unwrap();
        bind_broadcast_transaction(&db, "proposal-1", "tx-1", 12).unwrap();
        db.execute("UPDATE groot_label_schema SET version = 1", [])
            .unwrap();

        init_schema(&db).unwrap();

        assert_eq!(
            db.query_row("SELECT version FROM groot_label_schema", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert_eq!(
            label_for_subject(&db, "address", "1").unwrap().unwrap().id,
            first
        );
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_labels", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM groot_label_assignments", [], |row| {
                row.get::<_, u32>(0)
            })
            .unwrap(),
            3
        );
        assert_eq!(
            db.query_row(
                "SELECT label FROM groot_addresses WHERE idx = 1",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "Savings"
        );
        assert_eq!(
            db.query_row(
                "SELECT label FROM groot_proposals WHERE proposal_id = 'proposal-1'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "Rent"
        );
        let preserved = output_summary(&db, "tx-0:0").unwrap();
        assert_eq!(preserved.labels[0].id, first);
        assert_eq!(preserved.cluster_count, 1);
        assert_eq!(
            payment_label_for_txid(&db, "tx-1").unwrap().unwrap().text,
            "Rent"
        );
    }

    #[test]
    fn suggestions_are_recent_usage_summaries_without_mutating_assignments() {
        let db = database();
        init_schema(&db).unwrap();
        assign_new_label(&db, "Savings", LabelOrigin::Receive, "address", "1", 10).unwrap();
        assign_new_label(
            &db,
            " savings ",
            LabelOrigin::Payment,
            "transaction_intent",
            "proposal-1",
            12,
        )
        .unwrap();
        assign_new_label(&db, "Gift", LabelOrigin::Receive, "address", "2", 11).unwrap();

        let suggestions = label_suggestions(&db, Some(12)).unwrap();
        assert_eq!(suggestions.len(), 2);
        assert_eq!(suggestions[0].text, "Savings");
        assert_eq!(suggestions[0].assignment_count, 2);
        assert!(suggestions[0].used_for_receive);
        assert!(suggestions[0].used_for_payment);
        assert_eq!(suggestions[1].text, "Gift");
    }

    #[test]
    fn suggestions_can_return_complete_history_or_a_recent_limit() {
        let db = database();
        init_schema(&db).unwrap();
        for index in 0..13 {
            assign_new_label(
                &db,
                &format!("Label {index}"),
                LabelOrigin::Receive,
                "address",
                &index.to_string(),
                index,
            )
            .unwrap();
        }

        let recent = label_suggestions(&db, Some(10)).unwrap();
        assert_eq!(recent.len(), 10);
        assert_eq!(recent[0].text, "Label 12");
        assert!(!recent.iter().any(|suggestion| suggestion.text == "Label 0"));

        let complete = label_suggestions(&db, None).unwrap();
        assert_eq!(complete.len(), 13);
        assert_eq!(complete[0].text, "Label 12");
        assert_eq!(complete.last().unwrap().text, "Label 0");
    }

    #[test]
    fn reused_label_groups_provenance_without_hiding_distinct_public_clusters() {
        let db = database();
        init_schema(&db).unwrap();
        let label = assign_new_label(
            &db,
            "Family reserve",
            LabelOrigin::Receive,
            "address",
            "1",
            10,
        )
        .unwrap();
        let reused = assign_new_label(
            &db,
            "family   RESERVE",
            LabelOrigin::Receive,
            "address",
            "2",
            11,
        )
        .unwrap();
        assert_eq!(label, reused);
        let provenance = DerivedProvenance {
            labels: BTreeSet::from([label]),
            clusters: BTreeSet::new(),
            state: ProvenanceState::Known,
        };
        for (outpoint, cluster) in [("one:0", "cluster-one"), ("two:0", "cluster-two")] {
            materialize_output(
                &db,
                OutputMaterialization {
                    outpoint,
                    txid: outpoint.split(':').next().unwrap(),
                    context: "received",
                    address_idx: None,
                    provenance: &provenance,
                    clusters: &BTreeSet::from([cluster.to_owned()]),
                    created_at: 12,
                },
            )
            .unwrap();
        }

        let summary = funding_summary(&db, &["one:0".to_owned(), "two:0".to_owned()]).unwrap();
        assert_eq!(summary.labels.len(), 1);
        assert_eq!(summary.labels[0].text, "Family reserve");
        assert_eq!(summary.cluster_count, 2);
    }

    #[test]
    fn cluster_count_distinguishes_existing_links_from_new_merges() {
        let clusters = BTreeSet::from(["a".to_owned(), "b".to_owned(), "c".to_owned()]);
        assert_eq!(connected_cluster_count(&clusters, &[]), 3);
        assert_eq!(
            connected_cluster_count(&clusters, &[("a".to_owned(), "b".to_owned())]),
            2
        );
    }

    #[test]
    fn linked_clusters_share_a_stable_canonical_identity() {
        let links = vec![
            ("b".to_owned(), "c".to_owned()),
            ("a".to_owned(), "b".to_owned()),
        ];
        assert_eq!(canonical_cluster_id("c", &links), "a");
        assert_eq!(canonical_cluster_id("z", &links), "z");
    }
}
