# Deploying NotePool to Stellar Testnet

Step-by-step guide to building, deploying and initializing the `note-pool`
contract. Everything here targets **Testnet**. No mainnet values appear in this
document, and none should be added until the contract has been audited.

> **Read this first.** `withdraw` is not implemented (issue #7), and neither is
> `transfer` (#6) or the Groth16 verifier (#4). Once you deposit an asset into a
> deployed pool, **there is no way to get it out** — not for you, not for the
> admin. Deploy this to experiment with shielding and admin controls only, and
> fund it exclusively with testnet assets you do not care about.

## 1. Prerequisites

| Tool | Version | Check |
|------|---------|-------|
| Rust | 1.81+ | `rustc --version` |
| `wasm32v1-none` target | — | `rustup target list --installed` |
| Stellar CLI | 22+ | `stellar --version` |

```bash
rustup target add wasm32v1-none
cargo install --locked stellar-cli
```

The repository's `scripts/setup.sh` installs all of the above plus the Node
toolchain, if you would rather not do it by hand.

### Configure the testnet network

```bash
stellar network add testnet \
  --rpc-url https://soroban-testnet.stellar.org \
  --network-passphrase "Test SDF Network ; September 2015"
```

### Create and fund a deployer identity

```bash
stellar keys generate deployer --network testnet --fund
stellar keys address deployer     # note this down — it becomes the admin
```

## 2. Build the WASM

From the `contracts/` directory:

```bash
stellar contract build
ls -l target/wasm32v1-none/release/note_pool.wasm
```

`make build` does the same thing. Run the tests too, while you are here:

```bash
cargo test
```

## 3. Trusted setup for the Groth16 verifying key

**Not applicable yet.** The verifier (issue #4) is unimplemented, so the
contract holds no verifying key and `initialize` takes no setup artefact. When
#4 lands, this section covers running the circuit's trusted setup with `snarkjs`
and passing the resulting verifying key to the contract.

Nothing in the current deployment depends on it — skip to step 4.

## 4. Deploy

```bash
stellar contract deploy \
  --wasm target/wasm32v1-none/release/note_pool.wasm \
  --source deployer \
  --network testnet \
  --alias note_pool
```

The command prints the contract ID (`C...`). Record it — step 6 covers where.

## 5. Initialize

`initialize` takes the admin address, the Merkle tree depth, and the initial
asset allowlist. It can only be called once.

### Choosing a depth

**Do not use depth 12 or higher.** Every insertion costs one Poseidon hash per
level (~8.9M CPU instructions), and Soroban's per-transaction budget is 100M:

| Depth | Capacity | `deposit` CPU | Deployable? |
|-------|----------|---------------|-------------|
| 4 | 16 notes | ~35.8M | yes |
| 8 | 256 notes | ~71.3M | yes |
| 11 | 2,048 notes | ~98M | yes, no headroom |
| 12+ | — | >100M | **no — deposits will fail** |

Use **8** unless you have a reason not to. See ARCHITECTURE.md for the full cost
table and the optimisation that would lift this ceiling.

### Finding the testnet USDC contract ID

The allowlist takes *contract* addresses, not asset codes. Derive the Stellar
Asset Contract ID for the classic asset:

```bash
stellar contract id asset \
  --asset USDC:<TESTNET_USDC_ISSUER> \
  --network testnet
```

Substitute the issuer for the testnet USDC you actually intend to use — confirm
it from your own testnet account's trustlines or from Circle's testnet
documentation rather than copying an issuer from a guide. If you only need
something to shield during testing, deploy your own token instead:

```bash
stellar contract asset deploy --asset TEST:$(stellar keys address deployer) --source deployer --network testnet
```

### Run initialize

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source deployer \
  --network testnet \
  -- initialize \
  --admin $(stellar keys address deployer) \
  --depth 8 \
  --initial_assets '["<ASSET_CONTRACT_ID>"]'
```

A second call returns error 3 (`AlreadyInitialized`).

## 6. Verify the deployment

```bash
CID=<CONTRACT_ID>

# Admin was set
stellar contract invoke --id $CID --source deployer --network testnet -- get_admin

# Not paused
stellar contract invoke --id $CID --source deployer --network testnet -- is_paused

# Asset is depositable
stellar contract invoke --id $CID --source deployer --network testnet \
  -- is_asset_enabled --asset <ASSET_CONTRACT_ID>

# Root exists and is the all-empty root
stellar contract invoke --id $CID --source deployer --network testnet -- get_root
```

Expected: your deployer address, `false`, `true`, and a non-zero 32-byte root.
If `get_root` returns error 2 (`NotInitialized`), step 5 did not take effect.

### Optional: a real deposit

```bash
stellar contract invoke --id $CID --source deployer --network testnet \
  -- deposit \
  --from $(stellar keys address deployer) \
  --asset <ASSET_CONTRACT_ID> \
  --amount 1000000 \
  --commitment 0101010101010101010101010101010101010101010101010101010101010101
```

Returns the leaf index (`0` for the first). `get_root` should now differ. Recall
the warning at the top: those funds are not recoverable.

## 7. Record the contract ID

Once deployed, add the ID to `contracts/README.md` under "Deployed contracts"
and open a PR, so other contributors point at the same instance. Include the
network, the depth used, the allowlisted assets, and the admin address.

## Troubleshooting

| Symptom | Cause |
|---------|-------|
| `ExceededLimit` / budget error on deposit | Tree depth ≥ 12. Redeploy with depth ≤ 11. |
| Error 2 (`NotInitialized`) | `initialize` never ran, or ran against a different contract ID. |
| Error 6 (`UnsupportedAsset`) | Asset not in the allowlist, or disabled. Check `is_asset_enabled`. |
| Error 4 (`Unauthorized`) | `caller` is not the admin. Admin functions take the caller explicitly. |
| Error 1 (`TreeFull`) | `2^depth` leaves used. Redeploy with a larger depth. |
| `transfer` / `withdraw` not found | Correct — they are unimplemented (#6, #7). |
