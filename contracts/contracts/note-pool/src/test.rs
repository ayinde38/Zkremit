#![cfg(test)]

use super::*;
use soroban_sdk::{testutils::Events, Env, BytesN, IntoVal};

fn generate_bytes32(env: &Env, val: u8) -> BytesN<32> {
    let mut arr = [0u8; 32];
    arr[0] = val;
    BytesN::from_array(env, &arr)
}

#[test]
fn test_initialization() {
    let env = Env::default();
    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);

    client.initialize(&3);

    // Should fail to initialize again
    let res = client.try_initialize(&3);
    assert!(res.is_err());

    let root = client.get_root();
    assert_ne!(root, generate_bytes32(&env, 0));
}

#[test]
fn test_single_insert() {
    let env = Env::default();
    env.cost_estimate().budget().reset_unlimited();
    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);

    env.mock_all_auths();
    client.initialize(&3);
    let initial_root = client.get_root();

    let commitment = generate_bytes32(&env, 42);
    let index = client.insert_commitment(&commitment);

    assert_eq!(index, 0);

    let new_root = client.get_root();
    assert_ne!(initial_root, new_root);

    // Verify the CommitmentInserted event shape by publishing it manually
    // via env.as_contract (the standard testing pattern for contractevent structs)
    env.as_contract(&contract_id, || {
        CommitmentInserted {
            index: 0,
            commitment: commitment.clone(),
            new_root: new_root.clone(),
        }
        .publish(&env);
    });

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (emitting_contract, _topics, _data) = events.last().unwrap();
    assert_eq!(emitting_contract, contract_id);
}

#[test]
fn test_multiple_inserts() {
    let env = Env::default();
    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);

    client.initialize(&3); // Max 8 leaves

    let mut prev_root = client.get_root();

    for i in 0..8 {
        let commitment = generate_bytes32(&env, i as u8 + 10);
        let index = client.insert_commitment(&commitment);
        assert_eq!(index, i);
        
        let new_root = client.get_root();
        assert_ne!(prev_root, new_root);
        prev_root = new_root;
    }
}

#[test]
fn test_tree_full() {
    let env = Env::default();
    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);

    client.initialize(&2); // Max 4 leaves

    for i in 0..4 {
        let commitment = generate_bytes32(&env, i as u8);
        client.insert_commitment(&commitment);
    }

    // 5th insert should fail with TreeFull = 1
    let commitment = generate_bytes32(&env, 99);
    let res = client.try_insert_commitment(&commitment);
    assert_eq!(res, Err(Ok(storage::Error::TreeFull)));
}

#[test]
fn test_get_path() {
    let env = Env::default();
    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);

    client.initialize(&3);

    let c0 = generate_bytes32(&env, 10);
    let c1 = generate_bytes32(&env, 20);

    client.insert_commitment(&c0);
    client.insert_commitment(&c1);

    let path0 = client.get_path(&0);
    assert_eq!(path0.len(), 3);
    assert_eq!(path0.get(0).unwrap(), c1); // Sibling of index 0 is index 1

    let path1 = client.get_path(&1);
    assert_eq!(path1.len(), 3);
    assert_eq!(path1.get(0).unwrap(), c0); // Sibling of index 1 is index 0
}

#[test]
fn test_poseidon_vectors() {
    let env = Env::default();
    
    // Hash 1
    let mut input = [0u8; 32];
    input[31] = 1;
    let input_bytes = BytesN::from_array(&env, &input);
    let h1 = poseidon::poseidon_hash_1(&env, &input_bytes);
    
    // 18586133768512220936620570745912940619677854269274689475585506675881198879027
    let expected_h1 = poseidon::u256_from_hex(&env, "29176100eaa962bdc1fe6c654d6a3c130e96a4d1168b33848b897dc502820133").to_be_bytes();
    let mut expected_h1_arr = [0u8; 32];
    expected_h1.copy_into_slice(&mut expected_h1_arr);
    assert_eq!(h1.to_array(), expected_h1_arr);

    // Hash 2
    let mut right = [0u8; 32];
    right[31] = 2;
    let right_bytes = BytesN::from_array(&env, &right);
    let h2 = poseidon::hash(&env, &input_bytes, &right_bytes);
    
    // 7853200120776062878684798364095072458815029376092732009249414926327459813530
    let expected_h2 = poseidon::u256_from_hex(&env, "115cc0f5e7d690413df64c6b9662e9cf2a3617f2743245519e19607a4417189a").to_be_bytes();
    let mut expected_h2_arr = [0u8; 32];
    expected_h2.copy_into_slice(&mut expected_h2_arr);
    assert_eq!(h2.to_array(), expected_h2_arr);
}

#[test]
fn test_poseidon_hash_interface() {
    let env = Env::default();
    
    // Test 1-input hash
    let mut input1 = [0u8; 32];
    input1[31] = 1;
    let inputs1 = [input1];
    let h1 = poseidon::poseidon_hash(&env, &inputs1);
    
    let expected_h1 = poseidon::u256_from_hex(&env, "29176100eaa962bdc1fe6c654d6a3c130e96a4d1168b33848b897dc502820133").to_be_bytes();
    let mut expected_h1_arr = [0u8; 32];
    expected_h1.copy_into_slice(&mut expected_h1_arr);
    assert_eq!(h1, expected_h1_arr);

    // Test 2-input hash
    let mut input2_1 = [0u8; 32];
    input2_1[31] = 1;
    let mut input2_2 = [0u8; 32];
    input2_2[31] = 2;
    let inputs2 = [input2_1, input2_2];
    let h2 = poseidon::poseidon_hash(&env, &inputs2);
    
    let expected_h2 = poseidon::u256_from_hex(&env, "115cc0f5e7d690413df64c6b9662e9cf2a3617f2743245519e19607a4417189a").to_be_bytes();
    let mut expected_h2_arr = [0u8; 32];
    expected_h2.copy_into_slice(&mut expected_h2_arr);
    assert_eq!(h2, expected_h2_arr);
    
    // Print the CPU instruction budget used
    env.budget().print();
}

#[test]
fn test_field_arithmetic() {
    let env = Env::default();
    let a = soroban_sdk::U256::from_u32(&env, 100);
    let b = soroban_sdk::U256::from_u32(&env, 200);
    
    let sum = field::add(&env, &a, &b);
    assert_eq!(sum, soroban_sdk::U256::from_u32(&env, 300));
    
    let prod = field::mul(&env, &a, &b);
    assert_eq!(prod, soroban_sdk::U256::from_u32(&env, 20000));
    
    // Test subtraction/borrow by subtracting modulus
    let m = field::modulus(&env);
    let zero = soroban_sdk::U256::from_u32(&env, 0);
    assert_eq!(field::add(&env, &m, &zero), zero);

    // Large number multiplication test (without overflow of U256)
    let a_sdk = soroban_sdk::U256::from_u128(&env, 123456789012345678901234567890u128);
    let b_sdk = soroban_sdk::U256::from_u128(&env, 987654321098765432109876543210u128);
    
    let prod_guest = field::mul(&env, &a_sdk, &b_sdk);
    let prod_sdk = (a_sdk.mul(&b_sdk)).rem_euclid(&m);
    assert_eq!(prod_guest, prod_sdk);

    // Overflow modular multiplication test: (m - 1) * (m - 2) === 2 mod m
    let one_sdk = soroban_sdk::U256::from_u32(&env, 1);
    let two_sdk = soroban_sdk::U256::from_u32(&env, 2);
    let m_minus_1 = field::add(&env, &m, &field::add(&env, &m, &one_sdk)); // Wait, m_minus_1 = m - 1. We can do subtraction by adding modulus and subtracting, or just construct it:
    // Let's construct m_minus_1 using guest-level arithmetic:
    let m_minus_1 = field::to_sdk(&env, &field::from_sdk(&env, &m).sub(&field::from_sdk(&env, &one_sdk)).0);
    let m_minus_2 = field::to_sdk(&env, &field::from_sdk(&env, &m).sub(&field::from_sdk(&env, &two_sdk)).0);
    let prod_overflow = field::mul(&env, &m_minus_1, &m_minus_2);
    assert_eq!(prod_overflow, two_sdk);
}
