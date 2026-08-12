# ZKRemit Contracts

Soroban smart contracts for the ZKRemit shielded note pool.

| Contract | Description |
|----------|-------------|
| `note-pool` | Merkle tree of note commitments, nullifier set, asset allowlist, admin controls |

## Quick start

```bash
rustup target add wasm32v1-none          # 1. toolchain
cargo test                               # 2. run the test suite
stellar contract build                   # 3. build the WASM
stellar keys generate deployer --network testnet --fund   # 4. funded identity
stellar contract deploy --wasm target/wasm32v1-none/release/note_pool.wasm \
  --source deployer --network testnet --alias note_pool   # 5. deploy
```

Then initialize it — see [DEPLOYMENT.md](./DEPLOYMENT.md) for the full walkthrough
including how to pick a tree depth and resolve the USDC contract address.

## Documentation

- **[DEPLOYMENT.md](./DEPLOYMENT.md)** — build, deploy and initialize on Testnet
- **[ARCHITECTURE.md](./ARCHITECTURE.md)** — storage layout, events, error codes,
  execution costs
- **[../docs/architecture.md](../docs/architecture.md)** — protocol-level design

## Status

| Component | Issue | State |
|-----------|-------|-------|
| Poseidon hash | #2 | implemented |
| Merkle commitment tree | — | implemented |
| Nullifier set | #3 | implemented |
| Asset allowlist + admin controls | #8 | implemented |
| `deposit` | #5 | implemented |
| Groth16 verifier | #4 | **not started** |
| `transfer` | #6 | **not started** |
| `withdraw` | #7 | **not started** |
| Integration test suite | #9 | **not started** |

> ⚠️ **The pool has no exit.** Without `withdraw` (#7), assets deposited into a
> deployed contract cannot be retrieved by anyone. Use testnet assets only.

Two constraints shape the remaining work, both documented in
[ARCHITECTURE.md](./ARCHITECTURE.md):

- Poseidon costs ~8.9M CPU instructions per tree level, so against Soroban's
  100M per-transaction budget the **maximum usable tree depth is 11**.
- Soroban provides BLS12-381 host functions but **not BN254**, which is what the
  circom circuits target — so the Groth16 verifier (#4) has no cheap path to
  implementation today.

## Project structure

```text
contracts/
├── contracts/
│   └── note-pool/
│       ├── src/
│       │   ├── lib.rs                 # entrypoints and events
│       │   ├── storage.rs             # keys, accessors, errors, TTL policy
│       │   ├── admin.rs               # auth, pause and allowlist guards
│       │   ├── nullifier.rs           # double-spend prevention
│       │   ├── poseidon.rs            # Poseidon hash
│       │   ├── poseidon_constants.rs  # round constants and MDS matrices
│       │   ├── field.rs               # BN254 field arithmetic
│       │   └── test.rs
│       ├── Cargo.toml
│       └── Makefile
├── ARCHITECTURE.md
├── DEPLOYMENT.md
└── Cargo.toml
```

## Deployed contracts

None yet. Add the testnet contract ID here after deploying — see step 7 of
[DEPLOYMENT.md](./DEPLOYMENT.md).

| Network | Contract ID | Depth | Admin |
|---------|-------------|-------|-------|
| Testnet | _not yet deployed_ | — | — |

## Testing

```bash
cargo test                                              # full suite (32 tests)
cargo test bench_execution_costs -- --nocapture         # execution unit costs
```
