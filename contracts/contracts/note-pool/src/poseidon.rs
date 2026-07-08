use soroban_sdk::{Bytes, BytesN, Env, U256};
use crate::field;
use crate::poseidon_constants::{get_constants_t2, get_constants_t3};

/// Full rounds are typically 8 for Poseidon.
const R_F: u32 = 8;
const HALF_R_F: u32 = R_F / 2;

fn u256_from_str(env: &Env, s: &str) -> U256 {
    U256::from_str(env, s)
}

fn poseidon_t(env: &Env, inputs: &[U256], t: usize) -> U256 {
    // 1. Fetch constants
    let (c_strs, m_strs) = match t {
        2 => {
            let (c, m) = get_constants_t2();
            (c, m as &'static [&'static [&'static str]])
        },
        3 => {
            let (c, m) = get_constants_t3();
            (c, m as &'static [&'static [&'static str]])
        },
        _ => panic!("Unsupported width"),
    };

    let mut state = soroban_sdk::Vec::<U256>::new(env);
    for input in inputs {
        state.push_back(input.clone());
    }

    let r_p = c_strs.len() as u32 - R_F;
    let total_rounds = R_F + r_p;

    let mut c_idx = 0;

    for r in 0..total_rounds {
        // AddRoundConstants
        for i in 0..t {
            let s_val = state.get(i as u32).unwrap();
            let c_val = u256_from_str(env, c_strs[c_idx]);
            state.set(i as u32, field::add(env, &s_val, &c_val));
            c_idx += 1;
        }

        // SubWords (S-box)
        for i in 0..t {
            if r < HALF_R_F || r >= HALF_R_F + r_p || i == 0 {
                let s_val = state.get(i as u32).unwrap();
                state.set(i as u32, field::pow5(env, &s_val));
            }
        }

        // MixLayer
        let mut new_state = soroban_sdk::Vec::<U256>::new(env);
        for _ in 0..t {
            new_state.push_back(U256::from_u32(env, 0));
        }

        for i in 0..t {
            let mut sum = U256::from_u32(env, 0);
            for j in 0..t {
                let m_val = u256_from_str(env, m_strs[i][j]);
                let s_val = state.get(j as u32).unwrap();
                let product = field::mul(env, &m_val, &s_val);
                sum = field::add(env, &sum, &product);
            }
            new_state.set(i as u32, sum);
        }
        state = new_state;
    }

    state.get(0).unwrap()
}

pub fn poseidon_hash_1(env: &Env, input: &BytesN<32>) -> BytesN<32> {
    let mut bytes = [0u8; 32];
    input.copy_into_slice(&mut bytes);
    let val = U256::from_be_bytes(env, &bytes);
    let out = poseidon_t(env, &[U256::from_u32(env, 0), val], 2);
    let out_bytes = out.to_be_bytes();
    BytesN::from_array(env, &out_bytes)
}

pub fn hash(env: &Env, left: &BytesN<32>, right: &BytesN<32>) -> BytesN<32> {
    let mut lb = [0u8; 32];
    let mut rb = [0u8; 32];
    left.copy_into_slice(&mut lb);
    right.copy_into_slice(&mut rb);
    
    let l_val = U256::from_be_bytes(env, &lb);
    let r_val = U256::from_be_bytes(env, &rb);
    
    let out = poseidon_t(env, &[U256::from_u32(env, 0), l_val, r_val], 3);
    let out_bytes = out.to_be_bytes();
    BytesN::from_array(env, &out_bytes)
}
