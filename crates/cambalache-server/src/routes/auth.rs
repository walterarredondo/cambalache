use alloy::primitives::Address;
use axum::extract::{FromRequestParts, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use cambalache_htlc::parse_evm_address;
use chrono::Utc;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

use crate::db::UserRow;
use crate::error::ServerError;
use crate::models::{
    AuthNonceResponse, AuthenticatedUser, UpdateProfileRequest, VerifySiweRequest,
};
use crate::siwe::{parse_siwe_message, verify_siwe_signature, SIWE_HUMAN_STATEMENT};
use crate::state::{shorten_address, AppState};

/// Nombre exacto de la cookie de sesión (`SRV-AUTH-001`).
pub const SESSION_COOKIE_NAME: &str = "cambalache_session";

/// Sesión autenticada extraída desde la cookie `HttpOnly` validada contra SQLite.
#[derive(Debug, Clone)]
pub struct AuthenticatedSession {
    pub address: Address,
    pub user: UserRow,
    pub token_hash: String,
}

impl FromRequestParts<AppState> for AuthenticatedSession {
    type Rejection = ServerError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = extract_session_cookie(&parts.headers).ok_or_else(|| {
            ServerError::Unauthorized("sesión requerida para acceder a este recurso".to_string())
        })?;
        let token_hash = hash_session_token(&token);
        let now_unix = Utc::now().timestamp();

        let user = state
            .db
            .get_session_user(&token_hash, now_unix)?
            .ok_or_else(|| {
                ServerError::Unauthorized("sesión inválida o expirada".to_string())
            })?;

        let address = parse_evm_address(&user.address)?;
        if !state.config.is_wallet_allowed(address) {
            return Err(ServerError::Forbidden(
                "tu billetera ya no está autorizada en este servidor".to_string(),
            ));
        }

        Ok(Self {
            address,
            user,
            token_hash,
        })
    }
}

/// `POST /api/v1/auth/nonce` — Genera nonce CSPRNG de 16 bytes (TTL 300 s, un solo uso) (`SRV-AUTH-001`).
pub async fn post_nonce(
    State(state): State<AppState>,
) -> Result<Json<AuthNonceResponse>, ServerError> {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    let nonce = hex::encode(bytes);

    let uri = normalized_origin(&state.config.app_origin);
    let expires_at = Utc::now().timestamp() + state.config.nonce_ttl_secs as i64;

    state.db.insert_nonce(
        &nonce,
        &state.config.siwe_domain,
        &uri,
        state.config.chain_id,
        expires_at,
    )?;

    Ok(Json(AuthNonceResponse {
        nonce,
        domain: state.config.siwe_domain.clone(),
        uri,
        chain_id: state.config.chain_id,
        statement: SIWE_HUMAN_STATEMENT.to_string(),
    }))
}

/// `POST /api/v1/auth/verify` — Verifica EIP-4361 / EIP-191, consume nonce atómicamente y emite cookie (`SRV-AUTH-001`, `SRV-AUTH-002`).
pub async fn post_verify(
    State(state): State<AppState>,
    Json(req): Json<VerifySiweRequest>,
) -> Result<impl IntoResponse, ServerError> {
    let parsed = parse_siwe_message(&req.message)?;
    let expected_uri = normalized_origin(&state.config.app_origin);

    if parsed.domain != state.config.siwe_domain {
        return Err(ServerError::Unauthorized(format!(
            "dominio SIWE inválido: se esperaba '{}'",
            state.config.siwe_domain
        )));
    }
    if normalized_origin(&parsed.uri) != expected_uri {
        return Err(ServerError::Unauthorized(
            "URI del mensaje SIWE no coincide con el origen del servidor".to_string(),
        ));
    }
    if parsed.chain_id != state.config.chain_id {
        return Err(ServerError::Unauthorized(format!(
            "Chain ID SIWE inválido: se esperaba {}",
            state.config.chain_id
        )));
    }

    let now = Utc::now();
    if let Some(exp) = parsed.expiration_time {
        if exp <= now {
            return Err(ServerError::Unauthorized(
                "el mensaje SIWE ha expirado".to_string(),
            ));
        }
    }
    if let Some(nbf) = parsed.not_before {
        if nbf > now {
            return Err(ServerError::Unauthorized(
                "el mensaje SIWE aún no es válido".to_string(),
            ));
        }
    }

    // Verificar criptográficamente la firma EIP-191 antes de consumir el nonce
    verify_siwe_signature(&req.message, &req.signature, parsed.address)?;

    // Verificar allowlist comunitaria (`SRV-AUTH-002`)
    if !state.config.is_wallet_allowed(parsed.address) {
        return Err(ServerError::Forbidden(
            "tu billetera no pertenece a la lista autorizada (ALLOWED_WALLETS) de este servidor"
                .to_string(),
        ));
    }

    // Consumo atómico único anti-replay (`SRV-AUTH-001`)
    let now_unix = now.timestamp();
    let consumed = state.db.consume_nonce_atomic(
        &parsed.nonce,
        &state.config.siwe_domain,
        &expected_uri,
        state.config.chain_id,
        now_unix,
    )?;
    if !consumed {
        return Err(ServerError::Unauthorized(
            "nonce SIWE inválido, expirado o ya utilizado".to_string(),
        ));
    }

    let checksum_addr = parsed.address.to_checksum(None);
    let default_alias = shorten_address(&checksum_addr);
    let now_iso = now.to_rfc3339();
    let user = state
        .db
        .upsert_user(&checksum_addr, &default_alias, &now_iso)?;

    // Crear token opaco de 256 bits guardado solo por su hash SHA-256 en SQLite
    let mut raw_token = [0u8; 32];
    OsRng.fill_bytes(&mut raw_token);
    let token_hex = hex::encode(raw_token);
    let token_hash = hash_session_token(&token_hex);

    let session_expires_at = now_unix + state.config.session_ttl_secs as i64;
    state
        .db
        .create_session(&token_hash, &checksum_addr, session_expires_at, &now_iso)?;

    let cookie = build_session_cookie(
        &token_hex,
        state.config.session_ttl_secs,
        state.config.is_https(),
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        SET_COOKIE,
        HeaderValue::from_str(&cookie)
            .map_err(|_| ServerError::Internal("no se pudo construir cabecera Set-Cookie".to_string()))?,
    );

    Ok((
        StatusCode::OK,
        headers,
        Json(user_row_to_dto(&user)),
    ))
}

/// `GET /api/v1/auth/me` — Devuelve el usuario autenticado actual (`SRV-AUTH-001`).
pub async fn get_me(session: AuthenticatedSession) -> Json<AuthenticatedUser> {
    Json(user_row_to_dto(&session.user))
}

/// `PATCH /api/v1/auth/profile` — Actualiza el alias humano UTF-8 limpio (máx. 40 caracteres) (`SRV-AUTH-001`).
pub async fn patch_profile(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<AuthenticatedUser>, ServerError> {
    let cleaned = sanitize_display_name(&req.display_name)?;
    let now_iso = Utc::now().to_rfc3339();
    let updated = state
        .db
        .update_display_name(&session.user.address, &cleaned, &now_iso)?;
    Ok(Json(user_row_to_dto(&updated)))
}

/// `POST /api/v1/auth/logout` — Revoca la sesión en SQLite y expira la cookie (`SRV-AUTH-001`).
pub async fn post_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ServerError> {
    if let Some(token) = extract_session_cookie(&headers) {
        let token_hash = hash_session_token(&token);
        state.db.delete_session(&token_hash)?;
    }

    let expired_cookie = build_expired_cookie(state.config.is_https());
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        SET_COOKIE,
        HeaderValue::from_str(&expired_cookie)
            .map_err(|_| ServerError::Internal("no se pudo expirar cookie".to_string()))?,
    );

    Ok((StatusCode::NO_CONTENT, resp_headers))
}

pub fn hash_session_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(digest)
}

fn extract_session_cookie(headers: &HeaderMap) -> Option<String> {
    for value in headers.get_all(COOKIE) {
        let Ok(raw) = value.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let trimmed = pair.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
                let cleaned = val.trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

fn build_session_cookie(token: &str, max_age_secs: u64, secure: bool) -> String {
    if secure {
        format!(
            "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age_secs}; Secure"
        )
    } else {
        format!(
            "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age_secs}"
        )
    }
}

fn build_expired_cookie(secure: bool) -> String {
    if secure {
        format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0; Secure")
    } else {
        format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0")
    }
}

fn sanitize_display_name(raw: &str) -> Result<String, ServerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ServerError::BadRequest(
            "el alias no puede estar vacío".to_string(),
        ));
    }
    if trimmed.chars().count() > 40 {
        return Err(ServerError::BadRequest(
            "el alias debe tener como máximo 40 caracteres".to_string(),
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ServerError::BadRequest(
            "el alias contiene caracteres de control no permitidos".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn normalized_origin(raw: &str) -> String {
    raw.trim().trim_end_matches('/').to_string()
}

fn user_row_to_dto(row: &UserRow) -> AuthenticatedUser {
    AuthenticatedUser {
        address: row.address.clone(),
        display_name: row.display_name.clone(),
        created_at: row.created_at.clone(),
    }
}
