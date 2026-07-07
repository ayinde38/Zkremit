use soroban_sdk::{Bytes, BytesN, Env};

/// Poseidon hash function interface.
/// For the MVP and ZK circuit integration phase, this acts as a placeholder
/// wrapper that uses SHA-256 natively supported by Soroban. Once the proving 
/// system (e.g., BN254) is finalized, this should be replaced with the exact
/// Poseidon implementation over the chosen scalar field.
pub fn hash(env: &Env, left: &BytesN<32>, right: &BytesN<32>) -> BytesN<32> {
    let mut data = Bytes::new(env);
    data.append(&left.clone().into());
    data.append(&right.clone().into());
    
    // Using SHA-256 as a highly-optimized native fallback for MVP.
    env.crypto().sha256(&data)
}
