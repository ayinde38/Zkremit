#![no_std]

use soroban_sdk::{contract, contractimpl, contractevent, Bytes, BytesN, Env, Vec};

pub mod poseidon; 
pub mod poseidon_constants;
pub mod field;
mod storage;

use storage::{Error, *};

/// Event emitted when a new commitment is inserted into the Merkle tree.
#[contractevent(topics = ["inserted"])]
pub struct CommitmentInserted {
    pub index: u32,
    pub commitment: BytesN<32>,
    pub new_root: BytesN<32>,
}

#[contract]
pub struct NotePoolContract;

#[contractimpl]
impl NotePoolContract {
    /// Initializes the Merkle tree with a specific depth.
    /// Can only be called once.
    pub fn initialize(env: Env, depth: u32) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Depth) {
            return Err(Error::AlreadyInitialized);
        }

        set_depth(&env, depth);
        set_next_index(&env, 0);

        // Calculate and store zero hashes for all levels.
        // Level 0 zero hash is SHA-256("nothing up my sleeve").
        let mut zero_bytes = Bytes::new(&env);
        zero_bytes.append(&Bytes::from_slice(&env, b"nothing up my sleeve"));
        
        let mut curr_zero_hash = BytesN::from(env.crypto().sha256(&zero_bytes));
        set_zero_hash(&env, 0, &curr_zero_hash);

        for level in 1..=depth {
            curr_zero_hash = poseidon::hash(&env, &curr_zero_hash, &curr_zero_hash);
            set_zero_hash(&env, level, &curr_zero_hash);
        }

        // Initial root is the zero hash at the highest level (depth).
        set_root(&env, &curr_zero_hash);

        Ok(())
    }

    /// Inserts a new commitment (leaf) into the Merkle tree.
    pub fn insert_commitment(env: Env, commitment: BytesN<32>) -> Result<u32, Error> {
        let depth = get_depth(&env)?;
        let index = get_next_index(&env);

        // Check if tree is full
        let max_leaves = 1u32.checked_shl(depth).unwrap_or(u32::MAX);
        if index >= max_leaves {
            return Err(Error::TreeFull);
        }

        let mut curr_hash = commitment.clone();
        let mut curr_index = index;

        // Store the leaf at level 0
        set_node(&env, 0, curr_index, &curr_hash);

        for level in 0..depth {
            let sibling_index = curr_index ^ 1;
            
            // Get sibling hash from storage, or use zero hash for this level if empty
            let sibling_hash = get_node(&env, level, sibling_index).unwrap_or_else(|| {
                get_zero_hash(&env, level).unwrap()
            });

            // Hash with Poseidon (or the mock)
            let parent_hash = if curr_index % 2 == 0 {
                poseidon::hash(&env, &curr_hash, &sibling_hash)
            } else {
                poseidon::hash(&env, &sibling_hash, &curr_hash)
            };

            curr_hash = parent_hash;
            curr_index /= 2;

            // Store the intermediate node
            set_node(&env, level + 1, curr_index, &curr_hash);
        }

        // Update root and next index
        set_root(&env, &curr_hash);
        set_next_index(&env, index + 1);

        // Emit an event
        CommitmentInserted {
            index,
            commitment: commitment.clone(),
            new_root: curr_hash.clone(),
        }
        .publish(&env);

        Ok(index)
    }

    /// Returns the current Merkle root.
    pub fn get_root(env: Env) -> Result<BytesN<32>, Error> {
        get_root(&env)
    }

    /// Returns the Merkle path for a given index.
    pub fn get_path(env: Env, index: u32) -> Result<Vec<BytesN<32>>, Error> {
        let depth = get_depth(&env)?;
        
        let max_leaves = 1u32.checked_shl(depth).unwrap_or(u32::MAX);
        if index >= max_leaves {
            // Can't get a path beyond max tree capacity
            panic!("Index out of bounds");
        }

        let mut path = Vec::new(&env);
        let mut curr_index = index;

        for level in 0..depth {
            let sibling_index = curr_index ^ 1;
            let sibling_hash = get_node(&env, level, sibling_index).unwrap_or_else(|| {
                get_zero_hash(&env, level).unwrap()
            });
            path.push_back(sibling_hash);
            curr_index /= 2;
        }

        Ok(path)
    }
}

mod test;
