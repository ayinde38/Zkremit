use soroban_sdk::{Env, U256};

// BN254 Modulus
// 21888242871839275222246405745257275088548364400416034343698204186575808495617
// Hex: 0x30644e72e131a029b85045b68181585d97816a916871ca8d3c208c16d87cfd47
pub fn modulus(env: &Env) -> U256 {
    // We can construct this from string for clarity
    U256::from_str(
        env,
        "21888242871839275222246405745257275088548364400416034343698204186575808495617",
    )
}

pub fn add(env: &Env, a: &U256, b: &U256) -> U256 {
    let m = modulus(env);
    let sum = a.add(b);
    sum.rem(&m)
}

pub fn mul(env: &Env, a: &U256, b: &U256) -> U256 {
    let m = modulus(env);
    let prod = a.mul(b);
    prod.rem(&m)
}

pub fn pow5(env: &Env, a: &U256) -> U256 {
    let m = modulus(env);
    let a2 = a.mul(a).rem(&m);
    let a4 = a2.mul(&a2).rem(&m);
    let a5 = a4.mul(a).rem(&m);
    a5
}
