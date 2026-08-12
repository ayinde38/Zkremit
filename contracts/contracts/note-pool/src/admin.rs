//! Admin controls and the asset allowlist.
//!
//! A single admin address is set at initialization. Ownership moves in two
//! steps (`transfer_admin` then `accept_admin`) so a typo in the new address
//! cannot brick the contract — the proposal is inert until the new admin
//! actively claims it.

use soroban_sdk::{Address, Env};

use crate::storage::{self, Error};

/// Authenticates `caller` and requires that it is the current admin.
///
/// The caller is passed explicitly rather than reading the admin out of storage
/// and calling `require_auth` on it directly. Both authenticate, but only this
/// form can distinguish "signature missing" from "signed by the wrong party",
/// which is what lets a non-admin call return [`Error::Unauthorized`] instead of
/// an opaque host auth failure.
pub fn require_admin(env: &Env, caller: &Address) -> Result<(), Error> {
    caller.require_auth();

    let admin = storage::get_admin(env)?;
    if *caller != admin {
        return Err(Error::Unauthorized);
    }
    Ok(())
}

/// Rejects the call if the contract is paused.
///
/// Applies to deposits and shielded transfers. Withdrawals must *not* use this
/// guard — an emergency pause has to leave holders a way out of the pool.
pub fn require_not_paused(env: &Env) -> Result<(), Error> {
    if storage::is_paused(env) {
        return Err(Error::ContractPaused);
    }
    Ok(())
}

/// Rejects the call unless the asset is allowlisted and currently enabled.
/// Used by `deposit`.
pub fn require_asset_enabled(env: &Env, asset: &Address) -> Result<(), Error> {
    if !storage::is_asset_enabled(env, asset) {
        return Err(Error::UnsupportedAsset);
    }
    Ok(())
}

/// Rejects the call unless the asset was allowlisted at some point, whether or
/// not it is still enabled. Intended for `withdraw` (issue #7), so that
/// disabling an asset stops new deposits without trapping existing funds.
#[allow(dead_code)] // wired up by withdraw (#7), which is not implemented yet
pub fn require_asset_known(env: &Env, asset: &Address) -> Result<(), Error> {
    if !storage::is_asset_known(env, asset) {
        return Err(Error::UnsupportedAsset);
    }
    Ok(())
}
