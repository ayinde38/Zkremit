#![cfg(test)]

extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Events},
    token, Address, BytesN, Env, Vec,
};

fn generate_bytes32(env: &Env, val: u8) -> BytesN<32> {
    let mut arr = [0u8; 32];
    arr[0] = val;
    BytesN::from_array(env, &arr)
}

/// Registers the pool with `admin` as admin and one allowlisted asset.
/// Returns (env, contract_id, admin, asset, asset_issuer).
fn setup(depth: u32) -> (Env, Address, Address, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let asset = env.register_stellar_asset_contract_v2(issuer.clone()).address();

    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);
    client.initialize(&admin, &depth, &Vec::from_array(&env, [asset.clone()]));

    (env, contract_id, admin, asset, issuer)
}

fn fund(env: &Env, asset: &Address, to: &Address, amount: i128) {
    token::StellarAssetClient::new(env, asset).mint(to, &amount);
}

fn balance(env: &Env, asset: &Address, of: &Address) -> i128 {
    token::TokenClient::new(env, asset).balance(of)
}

// =========================================================================
// Initialization (issue #8)
// =========================================================================

#[test]
fn test_initialization() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.is_paused(), false);
    assert_eq!(client.is_asset_enabled(&asset), true);
    assert_eq!(client.get_pending_admin(), None);
    assert_ne!(client.get_root(), generate_bytes32(&env, 0));
}

#[test]
fn test_double_initialize_rejected() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let res = client.try_initialize(&admin, &3, &Vec::from_array(&env, [asset]));
    assert_eq!(res, Err(Ok(Error::AlreadyInitialized)));
}

#[test]
fn test_initialize_seeds_multiple_assets() {
    let env = Env::default();
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let a1 = env.register_stellar_asset_contract_v2(issuer.clone()).address();
    let a2 = env.register_stellar_asset_contract_v2(issuer).address();

    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);
    client.initialize(&admin, &3, &Vec::from_array(&env, [a1.clone(), a2.clone()]));

    assert!(client.is_asset_enabled(&a1));
    assert!(client.is_asset_enabled(&a2));
}

// =========================================================================
// Merkle tree (pre-existing behaviour, now driven through the internal fn)
// =========================================================================

#[test]
fn test_single_insert() {
    let (env, contract_id, _, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let initial_root = client.get_root();
    let commitment = generate_bytes32(&env, 42);

    let index = env
        .as_contract(&contract_id, || insert_commitment(&env, &commitment))
        .unwrap();
    assert_eq!(index, 0);

    // Read events straight after the insert: `events().all()` reflects the most
    // recent invocation, so any later call would clear the CommitmentInserted.
    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (emitting_contract, _, _) = events.last().unwrap();
    assert_eq!(emitting_contract, contract_id);

    assert_ne!(initial_root, client.get_root());
}

#[test]
fn test_multiple_inserts() {
    let (env, contract_id, _, _, _) = setup(3); // max 8 leaves
    let client = NotePoolContractClient::new(&env, &contract_id);

    let mut prev_root = client.get_root();

    for i in 0..8u32 {
        let commitment = generate_bytes32(&env, i as u8 + 10);
        let index = env
            .as_contract(&contract_id, || insert_commitment(&env, &commitment))
            .unwrap();
        assert_eq!(index, i);

        let new_root = client.get_root();
        assert_ne!(prev_root, new_root);
        prev_root = new_root;
    }
}

#[test]
fn test_tree_full() {
    let (env, contract_id, _, _, _) = setup(2); // max 4 leaves

    for i in 0..4u8 {
        let commitment = generate_bytes32(&env, i);
        env.as_contract(&contract_id, || insert_commitment(&env, &commitment))
            .unwrap();
    }

    let commitment = generate_bytes32(&env, 99);
    let res = env.as_contract(&contract_id, || insert_commitment(&env, &commitment));
    assert_eq!(res, Err(Error::TreeFull));
}

#[test]
fn test_get_path() {
    let (env, contract_id, _, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let c0 = generate_bytes32(&env, 10);
    let c1 = generate_bytes32(&env, 20);

    env.as_contract(&contract_id, || insert_commitment(&env, &c0)).unwrap();
    env.as_contract(&contract_id, || insert_commitment(&env, &c1)).unwrap();

    let path0 = client.get_path(&0);
    assert_eq!(path0.len(), 3);
    assert_eq!(path0.get(0).unwrap(), c1); // Sibling of index 0 is index 1

    let path1 = client.get_path(&1);
    assert_eq!(path1.len(), 3);
    assert_eq!(path1.get(0).unwrap(), c0); // Sibling of index 1 is index 0
}

// =========================================================================
// Nullifier set (issue #3)
// =========================================================================

#[test]
fn test_fresh_nullifier_accepted() {
    let (env, contract_id, _, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let n = generate_bytes32(&env, 1);
    assert_eq!(client.is_nullifier_spent(&n), false);

    env.as_contract(&contract_id, || nullifier::spend(&env, &n)).unwrap();

    assert_eq!(client.is_nullifier_spent(&n), true);
}

#[test]
fn test_duplicate_nullifier_rejected() {
    let (env, contract_id, _, _, _) = setup(3);

    let n = generate_bytes32(&env, 7);

    env.as_contract(&contract_id, || nullifier::spend(&env, &n)).unwrap();

    let res = env.as_contract(&contract_id, || nullifier::spend(&env, &n));
    assert_eq!(res, Err(Error::NullifierAlreadySpent));
}

#[test]
fn test_multiple_nullifiers_tracked_independently() {
    let (env, contract_id, _, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let a = generate_bytes32(&env, 1);
    let b = generate_bytes32(&env, 2);
    let c = generate_bytes32(&env, 3);

    env.as_contract(&contract_id, || nullifier::spend(&env, &a)).unwrap();
    env.as_contract(&contract_id, || nullifier::spend(&env, &c)).unwrap();

    assert_eq!(client.is_nullifier_spent(&a), true);
    assert_eq!(client.is_nullifier_spent(&b), false);
    assert_eq!(client.is_nullifier_spent(&c), true);

    // Spending the untouched one still works, and does not disturb the others.
    env.as_contract(&contract_id, || nullifier::spend(&env, &b)).unwrap();
    assert_eq!(client.is_nullifier_spent(&a), true);
    assert_eq!(client.is_nullifier_spent(&b), true);
}

#[test]
fn test_nullifier_spent_emits_event() {
    let (env, contract_id, _, _, _) = setup(3);

    let n = generate_bytes32(&env, 55);
    env.as_contract(&contract_id, || nullifier::spend(&env, &n)).unwrap();

    let events = env.events().all();
    let (emitting_contract, _, _) = events.last().unwrap();
    assert_eq!(emitting_contract, contract_id);
}

// =========================================================================
// Deposit (issue #5)
// =========================================================================

#[test]
fn test_valid_deposit() {
    let (env, contract_id, _, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    fund(&env, &asset, &user, 1_000);

    let initial_root = client.get_root();
    let commitment = generate_bytes32(&env, 42);

    let index = client.deposit(&user, &asset, &400, &commitment);

    assert_eq!(index, 0);
    assert_eq!(balance(&env, &asset, &user), 600);
    assert_eq!(balance(&env, &asset, &contract_id), 400);
    assert_ne!(client.get_root(), initial_root);
    assert_eq!(client.get_commitment_index(&commitment), Some(0));
}

#[test]
fn test_deposit_duplicate_commitment_rejected() {
    let (env, contract_id, _, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    fund(&env, &asset, &user, 1_000);

    let commitment = generate_bytes32(&env, 42);
    client.deposit(&user, &asset, &400, &commitment);

    let root_after_first = client.get_root();
    let res = client.try_deposit(&user, &asset, &100, &commitment);

    assert_eq!(res, Err(Ok(Error::CommitmentAlreadyExists)));
    // No partial state: balances and root are untouched by the failed call.
    assert_eq!(balance(&env, &asset, &user), 600);
    assert_eq!(client.get_root(), root_after_first);
}

#[test]
fn test_deposit_unsupported_asset_rejected() {
    let (env, contract_id, _, _, issuer) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let other = env.register_stellar_asset_contract_v2(issuer).address();
    let user = Address::generate(&env);
    fund(&env, &other, &user, 1_000);

    let res = client.try_deposit(&user, &other, &100, &generate_bytes32(&env, 1));

    assert_eq!(res, Err(Ok(Error::UnsupportedAsset)));
    assert_eq!(balance(&env, &other, &user), 1_000);
}

#[test]
fn test_deposit_zero_amount_rejected() {
    let (env, contract_id, _, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    fund(&env, &asset, &user, 1_000);

    let res = client.try_deposit(&user, &asset, &0, &generate_bytes32(&env, 1));
    assert_eq!(res, Err(Ok(Error::InvalidAmount)));

    let res = client.try_deposit(&user, &asset, &-5, &generate_bytes32(&env, 2));
    assert_eq!(res, Err(Ok(Error::InvalidAmount)));

    assert_eq!(balance(&env, &asset, &user), 1_000);
}

#[test]
fn test_deposit_rejected_when_paused() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    fund(&env, &asset, &user, 1_000);

    client.pause(&admin);

    let res = client.try_deposit(&user, &asset, &100, &generate_bytes32(&env, 1));
    assert_eq!(res, Err(Ok(Error::ContractPaused)));
    assert_eq!(balance(&env, &asset, &user), 1_000);

    // ...and works again once unpaused.
    client.unpause(&admin);
    client.deposit(&user, &asset, &100, &generate_bytes32(&env, 1));
    assert_eq!(balance(&env, &asset, &user), 900);
}

#[test]
fn test_deposit_rejected_for_disabled_asset() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    fund(&env, &asset, &user, 1_000);

    client.disable_asset(&admin, &asset);

    let res = client.try_deposit(&user, &asset, &100, &generate_bytes32(&env, 1));
    assert_eq!(res, Err(Ok(Error::UnsupportedAsset)));

    // The asset is still *known*, so withdrawals (#7) will be able to exit it.
    assert_eq!(client.is_asset_known(&asset), true);
    assert_eq!(client.is_asset_enabled(&asset), false);
}

#[test]
fn test_deposit_fills_tree_then_rejects() {
    let (env, contract_id, _, asset, _) = setup(2); // max 4 leaves
    let client = NotePoolContractClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    fund(&env, &asset, &user, 1_000);

    for i in 0..4u8 {
        client.deposit(&user, &asset, &10, &generate_bytes32(&env, i + 1));
    }

    let res = client.try_deposit(&user, &asset, &10, &generate_bytes32(&env, 99));
    assert_eq!(res, Err(Ok(Error::TreeFull)));
    assert_eq!(balance(&env, &asset, &user), 960);
}

// =========================================================================
// Admin controls and allowlist (issue #8)
// =========================================================================

#[test]
fn test_add_asset() {
    let (env, contract_id, admin, _, issuer) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let new_asset = env.register_stellar_asset_contract_v2(issuer).address();
    assert_eq!(client.is_asset_enabled(&new_asset), false);

    client.add_asset(&admin, &new_asset);
    assert_eq!(client.is_asset_enabled(&new_asset), true);
}

#[test]
fn test_add_already_allowed_asset_rejected() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let res = client.try_add_asset(&admin, &asset);
    assert_eq!(res, Err(Ok(Error::AssetAlreadyAllowed)));
}

#[test]
fn test_disable_then_readd_asset() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    client.disable_asset(&admin, &asset);
    assert_eq!(client.is_asset_enabled(&asset), false);

    client.add_asset(&admin, &asset);
    assert_eq!(client.is_asset_enabled(&asset), true);
}

#[test]
fn test_disable_unknown_asset_rejected() {
    let (env, contract_id, admin, _, issuer) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let unknown = env.register_stellar_asset_contract_v2(issuer).address();
    let res = client.try_disable_asset(&admin, &unknown);
    assert_eq!(res, Err(Ok(Error::UnsupportedAsset)));
}

#[test]
fn test_pause_unpause() {
    let (env, contract_id, admin, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);
    client.pause(&admin);
    assert_eq!(client.is_paused(), true);
    client.unpause(&admin);
    assert_eq!(client.is_paused(), false);
}

#[test]
fn test_non_admin_rejected_on_every_admin_fn() {
    let (env, contract_id, _, asset, issuer) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let intruder = Address::generate(&env);
    let other_asset = env.register_stellar_asset_contract_v2(issuer).address();

    assert_eq!(
        client.try_add_asset(&intruder, &other_asset),
        Err(Ok(Error::Unauthorized))
    );
    assert_eq!(
        client.try_disable_asset(&intruder, &asset),
        Err(Ok(Error::Unauthorized))
    );
    assert_eq!(client.try_pause(&intruder), Err(Ok(Error::Unauthorized)));
    assert_eq!(client.try_unpause(&intruder), Err(Ok(Error::Unauthorized)));
    assert_eq!(
        client.try_transfer_admin(&intruder, &intruder),
        Err(Ok(Error::Unauthorized))
    );

    // Nothing changed.
    assert_eq!(client.is_paused(), false);
    assert_eq!(client.is_asset_enabled(&asset), true);
}

#[test]
fn test_two_step_admin_transfer() {
    let (env, contract_id, admin, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let new_admin = Address::generate(&env);

    client.transfer_admin(&admin, &new_admin);

    // Proposal alone changes nothing.
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));

    client.accept_admin(&new_admin);

    assert_eq!(client.get_admin(), new_admin);
    assert_eq!(client.get_pending_admin(), None);

    // The old admin has lost its powers; the new one has them.
    assert_eq!(client.try_pause(&admin), Err(Ok(Error::Unauthorized)));
    client.pause(&new_admin);
    assert_eq!(client.is_paused(), true);
}

#[test]
fn test_accept_admin_by_wrong_address_rejected() {
    let (env, contract_id, admin, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let new_admin = Address::generate(&env);
    let intruder = Address::generate(&env);

    client.transfer_admin(&admin, &new_admin);

    assert_eq!(
        client.try_accept_admin(&intruder),
        Err(Ok(Error::Unauthorized))
    );
    assert_eq!(client.get_admin(), admin);
}

#[test]
fn test_accept_admin_without_proposal_rejected() {
    let (env, contract_id, _, _, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    let someone = Address::generate(&env);
    assert_eq!(
        client.try_accept_admin(&someone),
        Err(Ok(Error::NoPendingAdmin))
    );
}

#[test]
fn test_admin_actions_emit_events() {
    let (env, contract_id, admin, asset, _) = setup(3);
    let client = NotePoolContractClient::new(&env, &contract_id);

    // `events().all()` is scoped to the latest invocation, so each admin action
    // is checked immediately rather than counted cumulatively.
    client.pause(&admin);
    let events = env.events().all();
    assert_eq!(events.len(), 1);
    assert_eq!(events.last().unwrap().0, contract_id);

    client.unpause(&admin);
    let events = env.events().all();
    assert_eq!(events.len(), 1);
    assert_eq!(events.last().unwrap().0, contract_id);

    client.disable_asset(&admin, &asset);
    let events = env.events().all();
    assert_eq!(events.len(), 1);
    assert_eq!(events.last().unwrap().0, contract_id);
}

// =========================================================================
// Cost measurement
// =========================================================================

/// Measures CPU instructions and memory per entrypoint so ARCHITECTURE.md can
/// quote real numbers instead of guesses. Run with:
///   cargo test bench_execution_costs -- --nocapture
#[test]
fn bench_execution_costs() {
    let env = Env::default();
    env.mock_all_auths();
    env.cost_estimate().budget().reset_unlimited();

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let asset = env.register_stellar_asset_contract_v2(issuer).address();
    let user = Address::generate(&env);

    let contract_id = env.register(NotePoolContract, ());
    let client = NotePoolContractClient::new(&env, &contract_id);
    fund(&env, &asset, &user, 1_000_000);

    macro_rules! measure {
        ($label:expr, $body:expr) => {{
            env.cost_estimate().budget().reset_unlimited();
            let out = $body;
            std::println!(
                "{:<28} cpu={:>12}  mem={:>10}",
                $label,
                env.cost_estimate().budget().cpu_instruction_cost(),
                env.cost_estimate().budget().memory_bytes_cost()
            );
            out
        }};
    }

    measure!("initialize(depth=20)", {
        client.initialize(&admin, &20, &Vec::from_array(&env, [asset.clone()]))
    });
    measure!("deposit (first leaf)", {
        client.deposit(&user, &asset, &100, &generate_bytes32(&env, 1))
    });
    measure!("deposit (second leaf)", {
        client.deposit(&user, &asset, &100, &generate_bytes32(&env, 2))
    });

    // Deposit cost is linear in tree depth (one Poseidon per level). Sweep the
    // depths so DEPLOYMENT.md can say which ones actually fit in a ledger.
    for depth in [4u32, 8, 12, 16, 20] {
        let env = Env::default();
        env.mock_all_auths();
        env.cost_estimate().budget().reset_unlimited();

        let admin = Address::generate(&env);
        let issuer = Address::generate(&env);
        let asset = env.register_stellar_asset_contract_v2(issuer).address();
        let user = Address::generate(&env);
        let contract_id = env.register(NotePoolContract, ());
        let client = NotePoolContractClient::new(&env, &contract_id);
        token::StellarAssetClient::new(&env, &asset).mint(&user, &1_000_000);

        env.cost_estimate().budget().reset_unlimited();
        client.initialize(&admin, &depth, &Vec::from_array(&env, [asset.clone()]));
        let init_cpu = env.cost_estimate().budget().cpu_instruction_cost();

        env.cost_estimate().budget().reset_unlimited();
        client.deposit(&user, &asset, &100, &generate_bytes32(&env, 1));
        let dep_cpu = env.cost_estimate().budget().cpu_instruction_cost();

        std::println!(
            "depth={:<3} initialize cpu={:>12}   deposit cpu={:>12}  ({} of 100M limit)",
            depth,
            init_cpu,
            dep_cpu,
            if dep_cpu > 100_000_000 { "OVER" } else { "under" }
        );
    }

    measure!("is_nullifier_spent (miss)", {
        client.is_nullifier_spent(&generate_bytes32(&env, 9))
    });
    measure!("spend_nullifier (internal)", {
        env.as_contract(&contract_id, || {
            nullifier::spend(&env, &generate_bytes32(&env, 9))
        })
        .unwrap()
    });
    measure!("add_asset", {
        let a = env.register_stellar_asset_contract_v2(admin.clone()).address();
        client.add_asset(&admin, &a)
    });
    measure!("pause", { client.pause(&admin) });
    measure!("unpause", { client.unpause(&admin) });
    measure!("transfer_admin", {
        client.transfer_admin(&admin, &user)
    });
    measure!("accept_admin", { client.accept_admin(&user) });
    measure!("get_root", { client.get_root() });
    measure!("get_path(0), depth=20", { client.get_path(&0) });
}

// =========================================================================
// Poseidon (issue #2, pre-existing)
// =========================================================================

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
    let m_minus_1 = field::to_sdk(&env, &field::from_sdk(&env, &m).sub(&field::from_sdk(&env, &one_sdk)).0);
    let m_minus_2 = field::to_sdk(&env, &field::from_sdk(&env, &m).sub(&field::from_sdk(&env, &two_sdk)).0);
    let prod_overflow = field::mul(&env, &m_minus_1, &m_minus_2);
    assert_eq!(prod_overflow, two_sdk);
}
