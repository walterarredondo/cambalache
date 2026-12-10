use std::path::Path;
use std::sync::{Arc, Mutex};

use cambalache_ahb::{DealLeg as AhbDealLeg, SettlementMode};
use rusqlite::{params, Connection, OptionalExtension};

use crate::config::RetentionMode;
use crate::error::ServerError;
use crate::models::{DealKind, DealState};

/// Fila persistida de usuario en SQLite (`users`).
#[derive(Debug, Clone)]
pub struct UserRow {
    pub address: String,
    pub display_name: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Fila persistida de trato en SQLite (`deals`).
///
/// Jamás incluye columnas para `preimages`, fragmentos **XSS** ni claves privadas (`SRV-DEAL-002`).
#[derive(Debug, Clone)]
pub struct DealRow {
    pub id: String,
    pub kind: DealKind,
    pub settlement_mode: SettlementMode,
    pub title: String,
    pub description: Option<String>,
    pub verification_condition: Option<String>,
    pub party_a: String,
    pub party_b: String,
    pub verifier: Option<String>,
    pub party_b_alias_hint: Option<String>,
    pub verifier_alias_hint: Option<String>,
    pub token_a: String,
    pub amount_a: String,
    pub token_b: String,
    pub amount_b: String,
    pub timelock_duration_secs: u64,
    pub guarantee_extra_secs: u64,
    pub timelock_a: u64,
    pub timelock_b: u64,
    pub hashlock_a: Option<String>,
    pub hashlock_b: Option<String>,
    pub lock_id_a: Option<String>,
    pub lock_id_b: Option<String>,
    pub tx_hash_a: Option<String>,
    pub tx_hash_b: Option<String>,
    pub claim_tx_hash_a: Option<String>,
    pub claim_tx_hash_b: Option<String>,
    pub shares_submitted_a: bool,
    pub shares_submitted_b: bool,
    pub mpc_verified: bool,
    pub state: DealState,
    pub ahb_cluster_ref: Option<String>,
    pub verdict_decision: Option<u8>,
    pub created_at: String,
    pub updated_at: String,
    pub destroyed_at: Option<String>,
}

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    address TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS auth_nonces (
    nonce TEXT PRIMARY KEY NOT NULL,
    domain TEXT NOT NULL,
    uri TEXT NOT NULL,
    chain_id INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    consumed_at INTEGER
);

CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    address TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    FOREIGN KEY(address) REFERENCES users(address) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS deals (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    settlement_mode TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT,
    verification_condition TEXT,
    party_a TEXT NOT NULL,
    party_b TEXT NOT NULL,
    verifier TEXT,
    party_b_alias_hint TEXT,
    verifier_alias_hint TEXT,
    token_a TEXT NOT NULL,
    amount_a TEXT NOT NULL,
    token_b TEXT NOT NULL,
    amount_b TEXT NOT NULL,
    timelock_duration_secs INTEGER NOT NULL,
    guarantee_extra_secs INTEGER NOT NULL,
    timelock_a INTEGER NOT NULL,
    timelock_b INTEGER NOT NULL,
    hashlock_a TEXT,
    hashlock_b TEXT,
    lock_id_a TEXT,
    lock_id_b TEXT,
    tx_hash_a TEXT,
    tx_hash_b TEXT,
    claim_tx_hash_a TEXT,
    claim_tx_hash_b TEXT,
    shares_submitted_a INTEGER NOT NULL DEFAULT 0,
    shares_submitted_b INTEGER NOT NULL DEFAULT 0,
    mpc_verified INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL,
    ahb_cluster_ref TEXT,
    verdict_decision INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    destroyed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_sessions_address ON sessions(address);
CREATE INDEX IF NOT EXISTS idx_deals_party_a ON deals(party_a);
CREATE INDEX IF NOT EXISTS idx_deals_party_b ON deals(party_b);
CREATE INDEX IF NOT EXISTS idx_deals_verifier ON deals(verifier);
"#;

/// Capa SQLite embebida con `PRAGMA secure_delete = ON` para borrado efectivo en modo `ephemeral`.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &str) -> Result<Self, ServerError> {
        let conn = if path == ":memory:" {
            Connection::open_in_memory()?
        } else {
            let p = Path::new(path);
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        ServerError::Internal(format!(
                            "no se pudo crear directorio de base de datos: {e}"
                        ))
                    })?;
                }
            }
            Connection::open(p)?
        };

        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA secure_delete = ON;
             PRAGMA busy_timeout = 5000;",
        )?;

        if path != ":memory:" {
            let _ = conn.execute_batch("PRAGMA journal_mode = WAL;");
        }

        conn.execute_batch(SCHEMA_SQL)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn lock_conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, ServerError> {
        self.conn
            .lock()
            .map_err(|_| ServerError::Internal("bloqueo SQLite envenenado".to_string()))
    }

    pub fn ping(&self) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        let val: i64 = conn.query_row("SELECT 1", [], |row| row.get(0))?;
        if val == 1 {
            Ok(())
        } else {
            Err(ServerError::Internal("SQLite ping inesperado".to_string()))
        }
    }

    pub fn insert_nonce(
        &self,
        nonce: &str,
        domain: &str,
        uri: &str,
        chain_id: u64,
        expires_at: i64,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO auth_nonces (nonce, domain, uri, chain_id, expires_at, consumed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
            params![nonce, domain, uri, chain_id as i64, expires_at],
        )?;
        Ok(())
    }

    /// Consumo atómico único de nonce SIWE (`SRV-AUTH-001`): devuelve `true` exactamente una vez.
    pub fn consume_nonce_atomic(
        &self,
        nonce: &str,
        domain: &str,
        uri: &str,
        chain_id: u64,
        now_unix: i64,
    ) -> Result<bool, ServerError> {
        let conn = self.lock_conn()?;
        let changed = conn.execute(
            "UPDATE auth_nonces
             SET consumed_at = ?1
             WHERE nonce = ?2
               AND domain = ?3
               AND uri = ?4
               AND chain_id = ?5
               AND consumed_at IS NULL
               AND expires_at >= ?1",
            params![now_unix, nonce, domain, uri, chain_id as i64],
        )?;
        Ok(changed == 1)
    }

    pub fn upsert_user(
        &self,
        address: &str,
        default_display_name: &str,
        now_iso: &str,
    ) -> Result<UserRow, ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO users (address, display_name, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(address) DO UPDATE SET updated_at = excluded.updated_at",
            params![address, default_display_name, now_iso],
        )?;
        let row = conn.query_row(
            "SELECT address, display_name, created_at, updated_at FROM users WHERE address = ?1",
            params![address],
            |r| {
                Ok(UserRow {
                    address: r.get(0)?,
                    display_name: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            },
        )?;
        Ok(row)
    }

    pub fn get_user(&self, address: &str) -> Result<Option<UserRow>, ServerError> {
        let conn = self.lock_conn()?;
        let row = conn
            .query_row(
                "SELECT address, display_name, created_at, updated_at FROM users WHERE address = ?1",
                params![address],
                |r| {
                    Ok(UserRow {
                        address: r.get(0)?,
                        display_name: r.get(1)?,
                        created_at: r.get(2)?,
                        updated_at: r.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn update_display_name(
        &self,
        address: &str,
        display_name: &str,
        now_iso: &str,
    ) -> Result<UserRow, ServerError> {
        let conn = self.lock_conn()?;
        let changed = conn.execute(
            "UPDATE users SET display_name = ?1, updated_at = ?2 WHERE address = ?3",
            params![display_name, now_iso, address],
        )?;
        if changed == 0 {
            return Err(ServerError::NotFound("usuario no encontrado".to_string()));
        }
        drop(conn);
        self.get_user(address)?
            .ok_or_else(|| ServerError::NotFound("usuario no encontrado".to_string()))
    }

    pub fn create_session(
        &self,
        token_hash: &str,
        address: &str,
        expires_at: i64,
        created_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO sessions (token_hash, address, expires_at, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![token_hash, address, expires_at, created_at],
        )?;
        Ok(())
    }

    pub fn get_session_user(
        &self,
        token_hash: &str,
        now_unix: i64,
    ) -> Result<Option<UserRow>, ServerError> {
        let conn = self.lock_conn()?;
        let row = conn
            .query_row(
                "SELECT u.address, u.display_name, u.created_at, u.updated_at
                 FROM sessions s
                 INNER JOIN users u ON u.address = s.address
                 WHERE s.token_hash = ?1 AND s.expires_at > ?2",
                params![token_hash, now_unix],
                |r| {
                    Ok(UserRow {
                        address: r.get(0)?,
                        display_name: r.get(1)?,
                        created_at: r.get(2)?,
                        updated_at: r.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn delete_session(&self, token_hash: &str) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash])?;
        Ok(())
    }

    pub fn insert_deal(&self, deal: &DealRow) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO deals (
                id, kind, settlement_mode, title, description, verification_condition,
                party_a, party_b, verifier, party_b_alias_hint, verifier_alias_hint,
                token_a, amount_a, token_b, amount_b,
                timelock_duration_secs, guarantee_extra_secs, timelock_a, timelock_b,
                hashlock_a, hashlock_b, lock_id_a, lock_id_b, tx_hash_a, tx_hash_b,
                claim_tx_hash_a, claim_tx_hash_b,
                shares_submitted_a, shares_submitted_b, mpc_verified,
                state, ahb_cluster_ref, verdict_decision,
                created_at, updated_at, destroyed_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19,
                ?20, ?21, ?22, ?23, ?24, ?25,
                ?26, ?27,
                ?28, ?29, ?30,
                ?31, ?32, ?33,
                ?34, ?35, ?36
            )",
            params![
                deal.id,
                deal.kind.as_str(),
                deal.settlement_mode.as_str(),
                deal.title,
                deal.description,
                deal.verification_condition,
                deal.party_a,
                deal.party_b,
                deal.verifier,
                deal.party_b_alias_hint,
                deal.verifier_alias_hint,
                deal.token_a,
                deal.amount_a,
                deal.token_b,
                deal.amount_b,
                deal.timelock_duration_secs as i64,
                deal.guarantee_extra_secs as i64,
                deal.timelock_a as i64,
                deal.timelock_b as i64,
                deal.hashlock_a,
                deal.hashlock_b,
                deal.lock_id_a,
                deal.lock_id_b,
                deal.tx_hash_a,
                deal.tx_hash_b,
                deal.claim_tx_hash_a,
                deal.claim_tx_hash_b,
                i64::from(deal.shares_submitted_a),
                i64::from(deal.shares_submitted_b),
                i64::from(deal.mpc_verified),
                deal.state.as_str(),
                deal.ahb_cluster_ref,
                deal.verdict_decision.map(i64::from),
                deal.created_at,
                deal.updated_at,
                deal.destroyed_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_deal(&self, deal_id: &str) -> Result<Option<DealRow>, ServerError> {
        let conn = self.lock_conn()?;
        let row = conn
            .query_row(
                "SELECT
                    id, kind, settlement_mode, title, description, verification_condition,
                    party_a, party_b, verifier, party_b_alias_hint, verifier_alias_hint,
                    token_a, amount_a, token_b, amount_b,
                    timelock_duration_secs, guarantee_extra_secs, timelock_a, timelock_b,
                    hashlock_a, hashlock_b, lock_id_a, lock_id_b, tx_hash_a, tx_hash_b,
                    claim_tx_hash_a, claim_tx_hash_b,
                    shares_submitted_a, shares_submitted_b, mpc_verified,
                    state, ahb_cluster_ref, verdict_decision,
                    created_at, updated_at, destroyed_at
                 FROM deals WHERE id = ?1",
                params![deal_id],
                parse_deal_row,
            )
            .optional()?;
        row.transpose()
    }

    pub fn list_deals_for_address(&self, address: &str) -> Result<Vec<DealRow>, ServerError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT
                id, kind, settlement_mode, title, description, verification_condition,
                party_a, party_b, verifier, party_b_alias_hint, verifier_alias_hint,
                token_a, amount_a, token_b, amount_b,
                timelock_duration_secs, guarantee_extra_secs, timelock_a, timelock_b,
                hashlock_a, hashlock_b, lock_id_a, lock_id_b, tx_hash_a, tx_hash_b,
                claim_tx_hash_a, claim_tx_hash_b,
                shares_submitted_a, shares_submitted_b, mpc_verified,
                state, ahb_cluster_ref, verdict_decision,
                created_at, updated_at, destroyed_at
             FROM deals
             WHERE party_a = ?1 OR party_b = ?1 OR verifier = ?1
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![address], parse_deal_row)?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item??);
        }
        Ok(out)
    }

    pub fn update_deal_accepted(
        &self,
        deal_id: &str,
        ahb_cluster_ref: &str,
        timelock_a: u64,
        timelock_b: u64,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE deals
             SET state = ?1, ahb_cluster_ref = ?2, timelock_a = ?3, timelock_b = ?4, updated_at = ?5
             WHERE id = ?6",
            params![
                DealState::AhbReady.as_str(),
                ahb_cluster_ref,
                timelock_a as i64,
                timelock_b as i64,
                updated_at,
                deal_id
            ],
        )?;
        Ok(())
    }

    pub fn update_deal_state(
        &self,
        deal_id: &str,
        state: DealState,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE deals SET state = ?1, updated_at = ?2 WHERE id = ?3",
            params![state.as_str(), updated_at, deal_id],
        )?;
        Ok(())
    }

    pub fn update_deal_share_progress(
        &self,
        deal_id: &str,
        leg: AhbDealLeg,
        hashlock: &str,
        leg_complete: bool,
        new_state: DealState,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        match leg {
            AhbDealLeg::A => {
                conn.execute(
                    "UPDATE deals
                     SET hashlock_a = ?1,
                         shares_submitted_a = CASE WHEN ?2 = 1 THEN 1 ELSE shares_submitted_a END,
                         state = CASE
                             WHEN state IN ('AHB_READY', 'SHARES_PENDING', 'MPC_VERIFYING') THEN ?3
                             ELSE state
                         END,
                         updated_at = ?4
                     WHERE id = ?5",
                    params![
                        hashlock,
                        i64::from(leg_complete),
                        new_state.as_str(),
                        updated_at,
                        deal_id
                    ],
                )?;
            }
            AhbDealLeg::B => {
                conn.execute(
                    "UPDATE deals
                     SET hashlock_b = ?1,
                         shares_submitted_b = CASE WHEN ?2 = 1 THEN 1 ELSE shares_submitted_b END,
                         state = CASE
                             WHEN state IN ('AHB_READY', 'SHARES_PENDING', 'MPC_VERIFYING') THEN ?3
                             ELSE state
                         END,
                         updated_at = ?4
                     WHERE id = ?5",
                    params![
                        hashlock,
                        i64::from(leg_complete),
                        new_state.as_str(),
                        updated_at,
                        deal_id
                    ],
                )?;
            }
        }
        Ok(())
    }

    pub fn mark_deal_mpc_verified(&self, deal_id: &str, updated_at: &str) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE deals
             SET mpc_verified = 1,
                 shares_submitted_a = 1,
                 shares_submitted_b = 1,
                 state = ?1,
                 updated_at = ?2
             WHERE id = ?3 AND state IN ('AHB_READY', 'SHARES_PENDING', 'MPC_VERIFYING')",
            params![DealState::FundingPending.as_str(), updated_at, deal_id],
        )?;
        Ok(())
    }

    pub fn update_deal_htlc(
        &self,
        deal_id: &str,
        leg: AhbDealLeg,
        lock_id: &str,
        tx_hash: &str,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        match leg {
            AhbDealLeg::A => {
                conn.execute(
                    "UPDATE deals SET lock_id_a = ?1, tx_hash_a = ?2, updated_at = ?3 WHERE id = ?4",
                    params![lock_id, tx_hash, updated_at, deal_id],
                )?;
            }
            AhbDealLeg::B => {
                conn.execute(
                    "UPDATE deals SET lock_id_b = ?1, tx_hash_b = ?2, updated_at = ?3 WHERE id = ?4",
                    params![lock_id, tx_hash, updated_at, deal_id],
                )?;
            }
        }
        Ok(())
    }

    pub fn clear_deal_htlc(
        &self,
        deal_id: &str,
        leg: AhbDealLeg,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        match leg {
            AhbDealLeg::A => {
                conn.execute(
                    "UPDATE deals SET lock_id_a = NULL, tx_hash_a = NULL, updated_at = ?1 WHERE id = ?2",
                    params![updated_at, deal_id],
                )?;
            }
            AhbDealLeg::B => {
                conn.execute(
                    "UPDATE deals SET lock_id_b = NULL, tx_hash_b = NULL, updated_at = ?1 WHERE id = ?2",
                    params![updated_at, deal_id],
                )?;
            }
        }
        Ok(())
    }

    pub fn update_deal_verdict(
        &self,
        deal_id: &str,
        decision: u8,
        state: DealState,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE deals
             SET verdict_decision = ?1,
                 state = CASE
                     WHEN state IN ('DELETING_SELF', 'DESTROYED') THEN state
                     ELSE ?2
                 END,
                 updated_at = ?3
             WHERE id = ?4",
            params![i64::from(decision), state.as_str(), updated_at, deal_id],
        )?;
        Ok(())
    }

    pub fn update_deal_claim_tx(
        &self,
        deal_id: &str,
        leg: AhbDealLeg,
        tx_hash: &str,
        updated_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        match leg {
            AhbDealLeg::A => {
                conn.execute(
                    "UPDATE deals SET claim_tx_hash_a = ?1, updated_at = ?2 WHERE id = ?3",
                    params![tx_hash, updated_at, deal_id],
                )?;
            }
            AhbDealLeg::B => {
                conn.execute(
                    "UPDATE deals SET claim_tx_hash_b = ?1, updated_at = ?2 WHERE id = ?3",
                    params![tx_hash, updated_at, deal_id],
                )?;
            }
        }
        Ok(())
    }

    /// Aplica la política `RETENTION_MODE` al confirmarse `AHB_CLUSTER_DESTROYED` (`SRV-DEAL-003`).
    ///
    /// - `ephemeral`: purga a `NULL` `description`, `verification_condition`, `verifier`,
    ///   `verifier_alias_hint`, `hashlock_a`, `hashlock_b` y `ahb_cluster_ref` (con `secure_delete = ON`).
    /// - `minimal`: conserva resumen no sensible del historial limpiando `ahb_cluster_ref`.
    pub fn finalize_deal_destroyed(
        &self,
        deal_id: &str,
        retention_mode: RetentionMode,
        destroyed_at: &str,
    ) -> Result<(), ServerError> {
        let conn = self.lock_conn()?;
        match retention_mode {
            RetentionMode::Ephemeral => {
                conn.execute(
                    "UPDATE deals
                     SET description = NULL,
                         verification_condition = NULL,
                         verifier = NULL,
                         verifier_alias_hint = NULL,
                         hashlock_a = NULL,
                         hashlock_b = NULL,
                         ahb_cluster_ref = NULL,
                         state = ?1,
                         updated_at = ?2,
                         destroyed_at = ?2
                     WHERE id = ?3",
                    params![DealState::Destroyed.as_str(), destroyed_at, deal_id],
                )?;
            }
            RetentionMode::Minimal => {
                conn.execute(
                    "UPDATE deals
                     SET ahb_cluster_ref = NULL,
                         state = ?1,
                         updated_at = ?2,
                         destroyed_at = ?2
                     WHERE id = ?3",
                    params![DealState::Destroyed.as_str(), destroyed_at, deal_id],
                )?;
            }
        }
        Ok(())
    }
}

fn parse_deal_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<DealRow, ServerError>> {
    let kind_str: String = r.get(1)?;
    let mode_str: String = r.get(2)?;
    let state_str: String = r.get(30)?;
    let verdict_raw: Option<i64> = r.get(32)?;

    let parsed = (|| -> Result<DealRow, ServerError> {
        Ok(DealRow {
            id: r.get(0)?,
            kind: DealKind::parse(&kind_str)?,
            settlement_mode: SettlementMode::parse(&mode_str)?,
            title: r.get(3)?,
            description: r.get(4)?,
            verification_condition: r.get(5)?,
            party_a: r.get(6)?,
            party_b: r.get(7)?,
            verifier: r.get(8)?,
            party_b_alias_hint: r.get(9)?,
            verifier_alias_hint: r.get(10)?,
            token_a: r.get(11)?,
            amount_a: r.get(12)?,
            token_b: r.get(13)?,
            amount_b: r.get(14)?,
            timelock_duration_secs: r.get::<_, i64>(15)?.max(0) as u64,
            guarantee_extra_secs: r.get::<_, i64>(16)?.max(0) as u64,
            timelock_a: r.get::<_, i64>(17)?.max(0) as u64,
            timelock_b: r.get::<_, i64>(18)?.max(0) as u64,
            hashlock_a: r.get(19)?,
            hashlock_b: r.get(20)?,
            lock_id_a: r.get(21)?,
            lock_id_b: r.get(22)?,
            tx_hash_a: r.get(23)?,
            tx_hash_b: r.get(24)?,
            claim_tx_hash_a: r.get(25)?,
            claim_tx_hash_b: r.get(26)?,
            shares_submitted_a: r.get::<_, i64>(27)? != 0,
            shares_submitted_b: r.get::<_, i64>(28)? != 0,
            mpc_verified: r.get::<_, i64>(29)? != 0,
            state: DealState::parse(&state_str)?,
            ahb_cluster_ref: r.get(31)?,
            verdict_decision: verdict_raw.and_then(|v| u8::try_from(v).ok()),
            created_at: r.get(33)?,
            updated_at: r.get(34)?,
            destroyed_at: r.get(35)?,
        })
    })();

    Ok(parsed)
}
