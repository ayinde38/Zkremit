#![no_std]

use soroban_sdk::{
    contract, contractevent, contractimpl, token, Address, Bytes, BytesN, Env, Vec,
};

pub mod admin;
pub mod field;
pub mod nullifier;
pub mod poseidon;
pub mod poseidon_constants;
mod storage;

use storage::Error;

// --- Events ---------------------------------------------------------------

/// Emitted when a new commitment is inserted into the Merkle tree.
#[contractevent(topics = ["inserted"])]
pub struct CommitmentInserted {
    pub index: u32,
    pub commitment: BytesN<32>,
    pub new_root: BytesN<32>,
}

/// Emitted when funds are shielded into the pool.
#[contractevent(topics = ["deposit"])]
pub struct Deposit {
    pub commitment: BytesN<32>,
    pub leaf_index: u32,
    pub asset: Address,
    pub amount: i128,
}

/// Emitted when a note is retired. Carries only the nullifier — nothing that
/// links it back to a commitment.
#[contractevent(topics = ["nullifier_spent"])]
pub struct NullifierSpent {
    pub nullifier: BytesN<32>,
}

#[contractevent(topics = ["asset_added"])]
pub struct AssetAdded {
    pub asset: Address,
    pub admin: Address,
}

#[contractevent(topics = ["asset_disabled"])]
pub struct AssetDisabled {
    pub asset: Address,
    pub admin: Address,
}

#[contractevent(topics = ["paused"])]
pub struct PoolPaused {
    pub admin: Address,
}

#[contractevent(topics = ["unpaused"])]
pub struct PoolUnpaused {
    pub admin: Address,
}

#[contractevent(topics = ["admin_proposed"])]
pub struct AdminTransferProposed {
    pub current_admin: Address,
    pub pending_admin: Address,
}

#[contractevent(topics = ["admin_accepted"])]
pub struct AdminTransferAccepted {
    pub previous_admin: Address,
    pub new_admin: Address,
}

#[contract]
pub struct NotePoolContract;

#[contractimpl]
impl NotePoolContract {
    /// Initializes the pool: sets the admin, builds an empty Merkle tree of the
    /// given depth, and seeds the asset allowlist. Can only be called once.
    ///
    /// `depth` is not in the signature issue #8 sketches, but the Merkle tree
    /// cannot be constructed without it and the previous `initialize(depth)`
    /// already required it.
    pub fn initialize(
        env: Env,
        admin: Address,
        depth: u32,
        initial_assets: Vec<Address>,
    ) -> Result<(), Error> {
        if env.storage().instance().has(&storage::DataKey::Depth) {
            return Err(Error::AlreadyInitialized);
        }

        storage::extend_instance(&env);

        storage::set_admin(&env, &admin);
        storage::set_paused(&env, false);
        storage::set_depth(&env, depth);
        storage::set_next_index(&env, 0);

        for asset in initial_assets.iter() {
            storage::set_asset_status(&env, &asset, true);
        }

        // Calculate and store zero hashes for all levels.
        // Level 0 zero hash is SHA-256("nothing up my sleeve").
        let mut zero_bytes = Bytes::new(&env);
        zero_bytes.append(&Bytes::from_slice(&env, b"nothing up my sleeve"));

        let mut curr_zero_hash = BytesN::from(env.crypto().sha256(&zero_bytes));
        storage::set_zero_hash(&env, 0, &curr_zero_hash);

        for level in 1..=depth {
            curr_zero_hash = poseidon::hash(&env, &curr_zero_hash, &curr_zero_hash);
            storage::set_zero_hash(&env, level, &curr_zero_hash);
        }

        // Initial root is the zero hash at the highest level (depth).
        storage::set_root(&env, &curr_zero_hash);

        Ok(())
    }

    // --- Shielding --------------------------------------------------------

    /// Shields funds into the pool: pulls `amount` of `asset` from `from` and
    /// inserts `commitment` into the Merkle tree. Returns the new leaf index.
    ///
    /// No ZK proof is required — the depositor is publicly linking their
    /// address to a commitment. Privacy comes from the subsequent shielded
    /// transfer, not from the deposit.
    ///
    /// `from` is not in the signature issue #5 sketches. Soroban has no
    /// implicit `msg.sender`, so the payer must be named explicitly in order to
    /// call `require_auth` on it.
    pub fn deposit(
        env: Env,
        from: Address,
        asset: Address,
        amount: i128,
        commitment: BytesN<32>,
    ) -> Result<u32, Error> {
        from.require_auth();

        storage::extend_instance(&env);

        // Checks.
        admin::require_not_paused(&env)?;
        admin::require_asset_enabled(&env, &asset)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if storage::is_commitment_known(&env, &commitment) {
            return Err(Error::CommitmentAlreadyExists);
        }

        // Effects. Every state change lands before the token call so a
        // malicious asset contract cannot re-enter `deposit` and observe a
        // half-updated tree. Soroban reverts the whole transaction if the
        // transfer below fails, so ordering costs no atomicity.
        let leaf_index = insert_commitment(&env, &commitment)?;
        storage::set_commitment_index(&env, &commitment, leaf_index);

        // Interaction.
        token::TokenClient::new(&env, &asset).transfer(
            &from,
            &env.current_contract_address(),
            &amount,
        );

        Deposit {
            commitment,
            leaf_index,
            asset,
            amount,
        }
        .publish(&env);

        Ok(leaf_index)
    }

    // --- Nullifier set ----------------------------------------------------

    /// Read-only: has this nullifier already been published?
    pub fn is_nullifier_spent(env: Env, nullifier: BytesN<32>) -> bool {
        nullifier::is_spent(&env, &nullifier)
    }

    // --- Admin ------------------------------------------------------------

    /// Adds an asset to the allowlist, or re-enables a disabled one.
    pub fn add_asset(env: Env, caller: Address, asset: Address) -> Result<(), Error> {
        admin::require_admin(&env, &caller)?;
        storage::extend_instance(&env);

        if storage::is_asset_enabled(&env, &asset) {
            return Err(Error::AssetAlreadyAllowed);
        }

        storage::set_asset_status(&env, &asset, true);

        AssetAdded {
            asset,
            admin: caller,
        }
        .publish(&env);
        Ok(())
    }

    /// Disables an asset. Deposits of it are rejected from here on; withdrawals
    /// must remain possible so holders can exit.
    pub fn disable_asset(env: Env, caller: Address, asset: Address) -> Result<(), Error> {
        admin::require_admin(&env, &caller)?;
        storage::extend_instance(&env);

        if !storage::is_asset_known(&env, &asset) {
            return Err(Error::UnsupportedAsset);
        }

        storage::set_asset_status(&env, &asset, false);

        AssetDisabled {
            asset,
            admin: caller,
        }
        .publish(&env);
        Ok(())
    }

    /// Emergency stop. Blocks deposits and shielded transfers; withdrawals stay
    /// open by design.
    pub fn pause(env: Env, caller: Address) -> Result<(), Error> {
        admin::require_admin(&env, &caller)?;
        storage::extend_instance(&env);

        storage::set_paused(&env, true);

        PoolPaused { admin: caller }.publish(&env);
        Ok(())
    }

    /// Lifts an emergency stop.
    pub fn unpause(env: Env, caller: Address) -> Result<(), Error> {
        admin::require_admin(&env, &caller)?;
        storage::extend_instance(&env);

        storage::set_paused(&env, false);

        PoolUnpaused { admin: caller }.publish(&env);
        Ok(())
    }

    /// Step one of ownership transfer: the current admin nominates a successor.
    /// Nothing changes until the successor calls `accept_admin`, so a typo in
    /// `new_admin` cannot strand the contract.
    pub fn transfer_admin(env: Env, caller: Address, new_admin: Address) -> Result<(), Error> {
        admin::require_admin(&env, &caller)?;
        storage::extend_instance(&env);

        storage::set_pending_admin(&env, &new_admin);

        AdminTransferProposed {
            current_admin: caller,
            pending_admin: new_admin,
        }
        .publish(&env);
        Ok(())
    }

    /// Step two of ownership transfer: the nominee claims the role.
    pub fn accept_admin(env: Env, caller: Address) -> Result<(), Error> {
        caller.require_auth();

        let pending = storage::get_pending_admin(&env).ok_or(Error::NoPendingAdmin)?;
        if caller != pending {
            return Err(Error::Unauthorized);
        }

        storage::extend_instance(&env);

        let previous_admin = storage::get_admin(&env)?;
        storage::set_admin(&env, &pending);
        storage::clear_pending_admin(&env);

        AdminTransferAccepted {
            previous_admin,
            new_admin: pending,
        }
        .publish(&env);
        Ok(())
    }

    // --- Views ------------------------------------------------------------

    pub fn get_admin(env: Env) -> Result<Address, Error> {
        storage::get_admin(&env)
    }

    pub fn get_pending_admin(env: Env) -> Option<Address> {
        storage::get_pending_admin(&env)
    }

    pub fn is_paused(env: Env) -> bool {
        storage::is_paused(&env)
    }

    /// True only if the asset is allowlisted *and* enabled — i.e. depositable.
    pub fn is_asset_enabled(env: Env, asset: Address) -> bool {
        storage::is_asset_enabled(&env, &asset)
    }

    /// True if the asset was ever allowlisted, even if since disabled.
    pub fn is_asset_known(env: Env, asset: Address) -> bool {
        storage::is_asset_known(&env, &asset)
    }

    /// Leaf index of a commitment, if it is in the tree.
    pub fn get_commitment_index(env: Env, commitment: BytesN<32>) -> Option<u32> {
        storage::get_commitment_index(&env, &commitment)
    }

    /// Returns the current Merkle root.
    pub fn get_root(env: Env) -> Result<BytesN<32>, Error> {
        storage::get_root(&env)
    }

    /// Returns the Merkle path for a given index.
    pub fn get_path(env: Env, index: u32) -> Result<Vec<BytesN<32>>, Error> {
        let depth = storage::get_depth(&env)?;

        let max_leaves = 1u32.checked_shl(depth).unwrap_or(u32::MAX);
        if index >= max_leaves {
            // Can't get a path beyond max tree capacity
            panic!("Index out of bounds");
        }

        let mut path = Vec::new(&env);
        let mut curr_index = index;

        for level in 0..depth {
            let sibling_index = curr_index ^ 1;
            let sibling_hash = storage::get_node(&env, level, sibling_index)
                .unwrap_or_else(|| storage::get_zero_hash(&env, level).unwrap());
            path.push_back(sibling_hash);
            curr_index /= 2;
        }

        Ok(path)
    }
}

/// Inserts a commitment as the next leaf and recomputes the root.
///
/// Internal by design. It used to be a public entrypoint, which let anyone mint
/// a note without paying for it; `deposit` is now the only way in.
fn insert_commitment(env: &Env, commitment: &BytesN<32>) -> Result<u32, Error> {
    let depth = storage::get_depth(env)?;
    let index = storage::get_next_index(env);

    // Check if tree is full
    let max_leaves = 1u32.checked_shl(depth).unwrap_or(u32::MAX);
    if index >= max_leaves {
        return Err(Error::TreeFull);
    }

    let mut curr_hash = commitment.clone();
    let mut curr_index = index;

    // Store the leaf at level 0
    storage::set_node(env, 0, curr_index, &curr_hash);

    for level in 0..depth {
        let sibling_index = curr_index ^ 1;

        // Get sibling hash from storage, or use zero hash for this level if empty
        let sibling_hash = storage::get_node(env, level, sibling_index)
            .unwrap_or_else(|| storage::get_zero_hash(env, level).unwrap());

        // Hash with Poseidon
        let parent_hash = if curr_index % 2 == 0 {
            poseidon::hash(env, &curr_hash, &sibling_hash)
        } else {
            poseidon::hash(env, &sibling_hash, &curr_hash)
        };

        curr_hash = parent_hash;
        curr_index /= 2;

        // Store the intermediate node
        storage::set_node(env, level + 1, curr_index, &curr_hash);
    }

    // Update root and next index
    storage::set_root(env, &curr_hash);
    storage::set_next_index(env, index + 1);

    CommitmentInserted {
        index,
        commitment: commitment.clone(),
        new_root: curr_hash,
    }
    .publish(env);

    Ok(index)
}

mod test;
