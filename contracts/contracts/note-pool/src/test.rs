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
