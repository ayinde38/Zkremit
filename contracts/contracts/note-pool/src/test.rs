#![cfg(test)]

use super::*;
use soroban_sdk::{testutils::Events, vec, Env, BytesN, IntoVal};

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
    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);

    client.initialize(&3);
    let initial_root = client.get_root();

    let commitment = generate_bytes32(&env, 42);
    let index = client.insert_commitment(&commitment);
    
    assert_eq!(index, 0);

    let new_root = client.get_root();
    assert_ne!(initial_root, new_root);

    // Check events
    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (contract, (topics, data)) = events.last().unwrap();
    assert_eq!(contract, contract_id);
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
    assert_eq!(res.err().unwrap().unwrap().into_val(&env), 1u32.into_val(&env));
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
    let expected_h1 = soroban_sdk::U256::from_str(&env, "18586133768512220936620570745912940619677854269274689475585506675881198879027").to_be_bytes();
    assert_eq!(h1.to_array(), expected_h1.into());

    // Hash 2
    let mut right = [0u8; 32];
    right[31] = 2;
    let right_bytes = BytesN::from_array(&env, &right);
    let h2 = poseidon::hash(&env, &input_bytes, &right_bytes);
    
    // 7853200120776062878684798364095072458815029376092732009249414926327459813530
    let expected_h2 = soroban_sdk::U256::from_str(&env, "7853200120776062878684798364095072458815029376092732009249414926327459813530").to_be_bytes();
    assert_eq!(h2.to_array(), expected_h2.into());
}
