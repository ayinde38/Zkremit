#[cfg(test)]
extern crate std;

use soroban_sdk::{Bytes, BytesN, Env, U256};
use crate::field;
use crate::poseidon_constants::{get_constants_t2, get_constants_t3};

/// Full rounds are typically 8 for Poseidon.
const R_F: u32 = 8;
const HALF_R_F: u32 = R_F / 2;

fn decode_hex_char(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => panic!("invalid hex char"),
    }
}

fn hex_to_bytes(s: &str) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    let s_bytes = s.as_bytes();
    let start = if s_bytes.len() >= 2 && s_bytes[0] == b'0' && (s_bytes[1] == b'x' || s_bytes[1] == b'X') {
        2
    } else {
        0
    };
    
    let hex_len = s_bytes.len() - start;
    let num_bytes = hex_len / 2;
    let offset = 32 - num_bytes;
    
    for i in 0..num_bytes {
        let h = decode_hex_char(s_bytes[start + 2 * i]);
        let l = decode_hex_char(s_bytes[start + 2 * i + 1]);
        bytes[offset + i] = (h << 4) | l;
    }
    bytes
}

pub fn u256_from_hex(env: &Env, hex_str: &str) -> U256 {
    let bytes = hex_to_bytes(hex_str);
    let bytes_sdk = Bytes::from_slice(env, &bytes);
    U256::from_be_bytes(env, &bytes_sdk)
}

fn get_mds_entry(t: usize, i: usize, j: usize) -> &'static str {
    match t {
        2 => {
            let (_, m) = get_constants_t2();
            m[i][j]
        }
        3 => {
            let (_, m) = get_constants_t3();
            m[i][j]
        }
        _ => panic!("Unsupported width"),
    }
}

fn print_state(env: &Env, label: &str, r: u32, state: &soroban_sdk::Vec<U256>) {
    #[cfg(test)]
    {
        extern crate alloc;
        let mut vals = alloc::vec::Vec::new();
        for i in 0..state.len() {
            let sdk_val = state.get(i).unwrap();
            let guest_val = field::from_sdk(env, &sdk_val);
            vals.push(alloc::format!(
                "0x{:016x}{:016x}{:016x}{:016x}",
                guest_val.0[3],
                guest_val.0[2],
                guest_val.0[1],
                guest_val.0[0]
            ));
        }
        std::println!("ROUND {}: {}: state = {:?}", r, label, vals);
    }
}

fn poseidon_t(env: &Env, inputs: &[U256], t: usize) -> U256 {
    // 1. Fetch constants
    let c_strs = match t {
        2 => get_constants_t2().0,
        3 => get_constants_t3().0,
        _ => panic!("Unsupported width"),
    };

    let mut state = soroban_sdk::Vec::<U256>::new(env);
    for input in inputs {
        state.push_back(input.clone());
    }

    let total_rounds = c_strs.len() as u32 / t as u32;
    let r_p = total_rounds - R_F;

    let mut c_idx = 0;

    for r in 0..total_rounds {
        print_state(env, "before ark", r, &state);
        // AddRoundConstants
        for i in 0..t {
            let s_val = state.get(i as u32).unwrap();
            let c_val = u256_from_hex(env, c_strs[c_idx]);
            state.set(i as u32, field::add(env, &s_val, &c_val));
            c_idx += 1;
        }
        print_state(env, "after ark", r, &state);

        // SubWords (S-box)
        for i in 0..t {
            if r < HALF_R_F || r >= HALF_R_F + r_p || i == 0 {
                let s_val = state.get(i as u32).unwrap();
                state.set(i as u32, field::pow5(env, &s_val));
            }
        }
        print_state(env, "after sbox", r, &state);

        // MixLayer
        let mut new_state = soroban_sdk::Vec::<U256>::new(env);
        for _ in 0..t {
            new_state.push_back(U256::from_u32(env, 0));
        }

        for i in 0..t {
            let mut sum = U256::from_u32(env, 0);
            for j in 0..t {
                let m_val = u256_from_hex(env, get_mds_entry(t, i, j));
                let s_val = state.get(j as u32).unwrap();
                let product = field::mul(env, &m_val, &s_val);
                sum = field::add(env, &sum, &product);
            }
            new_state.set(i as u32, sum);
        }
        state = new_state;
        print_state(env, "after mix", r, &state);
    }

    state.get(0).unwrap()
}

pub fn poseidon_hash_1(env: &Env, input: &BytesN<32>) -> BytesN<32> {
    let mut bytes = [0u8; 32];
    input.copy_into_slice(&mut bytes);
    let val = U256::from_be_bytes(env, &Bytes::from_slice(env, &bytes));
    let out = poseidon_t(env, &[U256::from_u32(env, 0), val], 2);
    let out_bytes = out.to_be_bytes();
    let mut out_array = [0u8; 32];
    out_bytes.copy_into_slice(&mut out_array);
    BytesN::from_array(env, &out_array)
}

pub fn hash(env: &Env, left: &BytesN<32>, right: &BytesN<32>) -> BytesN<32> {
    let mut lb = [0u8; 32];
    let mut rb = [0u8; 32];
    left.copy_into_slice(&mut lb);
    right.copy_into_slice(&mut rb);
    
    let l_val = U256::from_be_bytes(env, &Bytes::from_slice(env, &lb));
    let r_val = U256::from_be_bytes(env, &Bytes::from_slice(env, &rb));
    
    let out = poseidon_t(env, &[U256::from_u32(env, 0), l_val, r_val], 3);
    let out_bytes = out.to_be_bytes();
    let mut out_array = [0u8; 32];
    out_bytes.copy_into_slice(&mut out_array);
    BytesN::from_array(env, &out_array)
}

pub fn poseidon_hash(env: &Env, inputs: &[[u8; 32]]) -> [u8; 32] {
    let len = inputs.len();
    if len == 1 {
        let input_bytes = BytesN::from_array(env, &inputs[0]);
        let hash_res = poseidon_hash_1(env, &input_bytes);
        hash_res.to_array()
    } else if len == 2 {
        let left_bytes = BytesN::from_array(env, &inputs[0]);
        let right_bytes = BytesN::from_array(env, &inputs[1]);
        let hash_res = hash(env, &left_bytes, &right_bytes);
        hash_res.to_array()
    } else {
        panic!("Unsupported width. Poseidon only supports 1 or 2 inputs in this implementation.");
    }
}
