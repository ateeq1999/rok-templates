// Scaffolded once by rok-data-sqlc; this file is yours. It is never regenerated. See docs/guide/architecture.md.

//! The account flows' cryptography, with no business meaning: password
//! hashing and its policy ([`password`]), the breached-password check
//! ([`breach`]), single-use tokens ([`token`]) and their lifecycle
//! ([`auth_token`]), and the session JWT ([`jwt`]). `shared/auth.rs`
//! checks a caller with them. [`guard`] is the shape of an authorization
//! rule a handler requires by type (`Allowed<G>`); [`webhook`], the shape
//! of a provider's signature check a callback's handler requires by type
//! (`SignedWebhook<V>`).
// rok:module api-keys
//!
//! [`api_key`] checks a caller sending an API key.
// rok:end-module

// rok:module api-keys
pub mod api_key;
// rok:end-module
pub mod auth_token;
pub mod breach;
pub mod guard;
/// The security headers every answer carries, and `CORS_ALLOWED_ORIGINS`.
pub mod headers;
pub mod jwt;
pub mod password;
pub mod token;
/// Two-factor sign-in: TOTP codes, the secret encrypted at rest, and the
/// recovery codes.
pub mod totp;
/// Signed webhooks: a provider's callback, let in by its signature.
pub mod webhook;
