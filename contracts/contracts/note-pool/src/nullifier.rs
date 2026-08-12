//! Nullifier set — double-spend prevention.
//!
//! A nullifier is `Poseidon(spending_key, note_randomness)`. It uniquely
//! identifies a spent note without revealing which commitment it corresponds
//! to, which is what lets the pool reject double-spends while keeping the
//! sender private.
//!
//! `spend` is deliberately not a contract entrypoint. Only `transfer` (issue
//! #6) and `withdraw` (issue #7) may retire a nullifier, and only after the
//! accompanying proof has been verified. Exposing it publicly would let anyone
//! burn arbitrary notes.

use soroban_sdk::{BytesN, Env};

use crate::storage::{self, Error};
use crate::NullifierSpent;

/// Read-only check: has this nullifier already been published?
pub fn is_spent(env: &Env, nullifier: &BytesN<32>) -> bool {
    storage::is_nullifier_spent(env, nullifier)
}

/// Marks a nullifier spent, rejecting it if it was already in the set.
///
/// The check and the insert happen in a single host invocation with no
/// intervening external call, so there is no TOCTOU window: a duplicate within
/// the same transaction hits the `is_nullifier_spent` branch, and a duplicate
/// across transactions is caught because Soroban rolls the whole transaction
/// back on error.
///
/// Emits [`NullifierSpent`] on success.
pub fn spend(env: &Env, nullifier: &BytesN<32>) -> Result<(), Error> {
    if storage::is_nullifier_spent(env, nullifier) {
        return Err(Error::NullifierAlreadySpent);
    }

    storage::mark_nullifier_spent(env, nullifier);

    NullifierSpent {
        nullifier: nullifier.clone(),
    }
    .publish(env);

    Ok(())
}
