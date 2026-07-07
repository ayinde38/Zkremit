use soroban_sdk::{contracterror, contracttype, BytesN, Env};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    TreeFull = 1,
    NotInitialized = 2,
    AlreadyInitialized = 3,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Depth,
    NextIndex,
    Root,
    Node(u32, u32), // (level, index) -> BytesN<32>
    ZeroHash(u32),  // level -> BytesN<32>
}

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
    env.storage().persistent().get(&DataKey::Node(level, index))
}

pub fn set_node(env: &Env, level: u32, index: u32, hash: &BytesN<32>) {
    env.storage().persistent().set(&DataKey::Node(level, index), hash);
}

pub fn get_zero_hash(env: &Env, level: u32) -> Option<BytesN<32>> {
    env.storage().instance().get(&DataKey::ZeroHash(level))
}

pub fn set_zero_hash(env: &Env, level: u32, hash: &BytesN<32>) {
    env.storage().instance().set(&DataKey::ZeroHash(level), hash);
}
