use soroban_sdk::{contracterror, contracttype, Address, BytesN, Env};

/// Number of ledgers in roughly one day (5 second close time).
pub const DAY_IN_LEDGERS: u32 = 17280;

/// Instance storage (admin, pause flag, tree metadata) is bumped to ~30 days.
pub const INSTANCE_BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = INSTANCE_BUMP_AMOUNT - DAY_IN_LEDGERS;

/// Persistent storage (nullifiers, commitments, tree nodes, allowlist) is bumped
/// to ~90 days. Nullifiers in particular must outlive every note they invalidate.
pub const PERSISTENT_BUMP_AMOUNT: u32 = 90 * DAY_IN_LEDGERS;
pub const PERSISTENT_LIFETIME_THRESHOLD: u32 = PERSISTENT_BUMP_AMOUNT - DAY_IN_LEDGERS;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    TreeFull = 1,
    NotInitialized = 2,
    AlreadyInitialized = 3,
    /// Caller is not the admin (or not the pending admin, for `accept_admin`).
    Unauthorized = 4,
    /// The contract is paused; deposits and transfers are blocked.
    ContractPaused = 5,
    /// Asset was never added to the allowlist, or is currently disabled.
    UnsupportedAsset = 6,
    /// Asset is already on the allowlist and enabled.
    AssetAlreadyAllowed = 7,
    /// This nullifier has already been published; the note is spent.
    NullifierAlreadySpent = 8,
    /// This commitment is already present in the Merkle tree.
    CommitmentAlreadyExists = 9,
    /// Amount must be strictly positive.
    InvalidAmount = 10,
    /// `accept_admin` was called with no pending admin proposal outstanding.
    NoPendingAdmin = 11,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Depth,
    NextIndex,
    Root,
    Node(u32, u32),        // (level, index) -> BytesN<32>
    ZeroHash(u32),         // level -> BytesN<32>
    Admin,                 // -> Address
    PendingAdmin,          // -> Address
    Paused,                // -> bool
    Asset(Address),        // -> bool (true = enabled, false = disabled)
    Nullifier(BytesN<32>), // -> () presence means spent
    Commitment(BytesN<32>), // -> u32 leaf index
}

/// Bumps the instance TTL. Call at the top of every state-changing entrypoint.
pub fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
}

// --- Merkle tree metadata -------------------------------------------------

pub fn get_depth(env: &Env) -> Result<u32, Error> {
    env.storage().instance().get(&DataKey::Depth).ok_or(Error::NotInitialized)
}

pub fn set_depth(env: &Env, depth: u32) {
    env.storage().instance().set(&DataKey::Depth, &depth);
}

pub fn get_next_index(env: &Env) -> u32 {
    env.storage().instance().get(&DataKey::NextIndex).unwrap_or(0)
}

pub fn set_next_index(env: &Env, index: u32) {
    env.storage().instance().set(&DataKey::NextIndex, &index);
}

pub fn get_root(env: &Env) -> Result<BytesN<32>, Error> {
    env.storage().instance().get(&DataKey::Root).ok_or(Error::NotInitialized)
}

pub fn set_root(env: &Env, root: &BytesN<32>) {
    env.storage().instance().set(&DataKey::Root, root);
}

pub fn get_node(env: &Env, level: u32, index: u32) -> Option<BytesN<32>> {
    let key = DataKey::Node(level, index);
    let node: Option<BytesN<32>> = env.storage().persistent().get(&key);
    if node.is_some() {
        env.storage().persistent().extend_ttl(
            &key,
            PERSISTENT_LIFETIME_THRESHOLD,
            PERSISTENT_BUMP_AMOUNT,
        );
    }
    node
}

pub fn set_node(env: &Env, level: u32, index: u32, hash: &BytesN<32>) {
    let key = DataKey::Node(level, index);
    env.storage().persistent().set(&key, hash);
    env.storage().persistent().extend_ttl(
        &key,
        PERSISTENT_LIFETIME_THRESHOLD,
        PERSISTENT_BUMP_AMOUNT,
    );
}

pub fn get_zero_hash(env: &Env, level: u32) -> Option<BytesN<32>> {
    env.storage().instance().get(&DataKey::ZeroHash(level))
}

pub fn set_zero_hash(env: &Env, level: u32, hash: &BytesN<32>) {
    env.storage().instance().set(&DataKey::ZeroHash(level), hash);
}

// --- Commitment set -------------------------------------------------------
//
// Tracks every commitment ever inserted so duplicates can be rejected. The
// Merkle tree alone cannot answer "is this commitment present?" cheaply, so the
// set is maintained alongside it.

pub fn is_commitment_known(env: &Env, commitment: &BytesN<32>) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Commitment(commitment.clone()))
}

pub fn get_commitment_index(env: &Env, commitment: &BytesN<32>) -> Option<u32> {
    env.storage()
        .persistent()
        .get(&DataKey::Commitment(commitment.clone()))
}

pub fn set_commitment_index(env: &Env, commitment: &BytesN<32>, index: u32) {
    let key = DataKey::Commitment(commitment.clone());
    env.storage().persistent().set(&key, &index);
    env.storage().persistent().extend_ttl(
        &key,
        PERSISTENT_LIFETIME_THRESHOLD,
        PERSISTENT_BUMP_AMOUNT,
    );
}

// --- Admin ----------------------------------------------------------------

pub fn get_admin(env: &Env) -> Result<Address, Error> {
    env.storage().instance().get(&DataKey::Admin).ok_or(Error::NotInitialized)
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
}

pub fn get_pending_admin(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::PendingAdmin)
}

pub fn set_pending_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::PendingAdmin, admin);
}

pub fn clear_pending_admin(env: &Env) {
    env.storage().instance().remove(&DataKey::PendingAdmin);
}

// --- Pause ----------------------------------------------------------------

pub fn is_paused(env: &Env) -> bool {
    env.storage().instance().get(&DataKey::Paused).unwrap_or(false)
}

pub fn set_paused(env: &Env, paused: bool) {
    env.storage().instance().set(&DataKey::Paused, &paused);
}

// --- Asset allowlist ------------------------------------------------------
//
// A missing entry means the asset was never allowlisted. `false` means it was
// allowlisted and later disabled — deposits are blocked but withdrawals must
// still be permitted so holders can exit (see issue #7).

pub fn get_asset_status(env: &Env, asset: &Address) -> Option<bool> {
    let key = DataKey::Asset(asset.clone());
    let status: Option<bool> = env.storage().persistent().get(&key);
    if status.is_some() {
        env.storage().persistent().extend_ttl(
            &key,
            PERSISTENT_LIFETIME_THRESHOLD,
            PERSISTENT_BUMP_AMOUNT,
        );
    }
    status
}

pub fn set_asset_status(env: &Env, asset: &Address, enabled: bool) {
    let key = DataKey::Asset(asset.clone());
    env.storage().persistent().set(&key, &enabled);
    env.storage().persistent().extend_ttl(
        &key,
        PERSISTENT_LIFETIME_THRESHOLD,
        PERSISTENT_BUMP_AMOUNT,
    );
}

/// True only if the asset is allowlisted *and* currently enabled.
pub fn is_asset_enabled(env: &Env, asset: &Address) -> bool {
    get_asset_status(env, asset).unwrap_or(false)
}

/// True if the asset was ever allowlisted, enabled or not. Withdrawals should
/// use this so a disabled asset can still be unshielded.
pub fn is_asset_known(env: &Env, asset: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Asset(asset.clone()))
}

// --- Nullifier set --------------------------------------------------------

pub fn is_nullifier_spent(env: &Env, nullifier: &BytesN<32>) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Nullifier(nullifier.clone()))
}

pub fn mark_nullifier_spent(env: &Env, nullifier: &BytesN<32>) {
    let key = DataKey::Nullifier(nullifier.clone());
    env.storage().persistent().set(&key, &());
    env.storage().persistent().extend_ttl(
        &key,
        PERSISTENT_LIFETIME_THRESHOLD,
        PERSISTENT_BUMP_AMOUNT,
    );
}
