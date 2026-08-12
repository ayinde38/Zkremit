# NotePool — Contract Architecture

Technical reference for the `note-pool` Soroban contract: storage layout, event
schema, error codes, and measured execution cost.

> **Implementation status.** This document describes the contract as it exists
> today, not the finished protocol. Shielding (`deposit`) works; **unshielding
> does not exist yet**. `transfer` (#6), `withdraw` (#7) and the Groth16
> verifier (#4) are unimplemented, which means funds deposited into the pool
> **cannot currently be removed by anyone, including the admin.** Do not deposit
> anything you are unwilling to lose, on testnet or otherwise.

## Module layout

| File | Responsibility |
|------|----------------|
| `lib.rs` | Contract entrypoints, event definitions, Merkle insertion |
| `storage.rs` | Storage keys, typed accessors, TTL policy, error enum |
| `admin.rs` | Admin authentication, pause guard, allowlist guards |
| `nullifier.rs` | Nullifier set — double-spend prevention |
| `poseidon.rs` | Poseidon hash (BN254, widths 2 and 3) |
| `poseidon_constants.rs` | Round constants and MDS matrices |
| `field.rs` | BN254 scalar field arithmetic |

## Storage layout

All keys are variants of `DataKey` in `storage.rs`.

| Key | Durability | Value | Purpose |
|-----|-----------|-------|---------|
| `Depth` | instance | `u32` | Merkle tree depth, fixed at init |
| `NextIndex` | instance | `u32` | Next free leaf index |
| `Root` | instance | `BytesN<32>` | Current Merkle root |
| `ZeroHash(level)` | instance | `BytesN<32>` | Hash of an empty subtree at `level` |
| `Admin` | instance | `Address` | Current admin |
| `PendingAdmin` | instance | `Address` | Nominated admin, absent when none |
| `Paused` | instance | `bool` | Emergency stop flag |
| `Node(level, index)` | persistent | `BytesN<32>` | Materialised Merkle node |
| `Asset(address)` | persistent | `bool` | `true` = enabled, `false` = disabled, absent = never allowlisted |
| `Nullifier(bytes32)` | persistent | `()` | Presence means the note is spent |
| `Commitment(bytes32)` | persistent | `u32` | Leaf index of an inserted commitment |

### TTL policy

Instance entries are bumped ~30 days on every state-changing call; persistent
entries ~90 days on read and write (`storage.rs` constants).

Nullifier entries are the security-critical case. Soroban *archives* expired
persistent entries rather than deleting them — reading an archived key fails the
transaction and forces a restore, so an expired nullifier cannot silently read
back as "unspent" and enable a double-spend. The aggressive bump is belt and
braces on top of that guarantee.

### Why a separate commitment set

The Merkle tree cannot cheaply answer "is this commitment already present?" —
that would require scanning every leaf. `Commitment(bytes32) -> leaf_index` is
maintained alongside the tree so `deposit` can reject duplicates in O(1), and it
doubles as a lookup for clients that need their leaf index.

## Entrypoints

| Function | Auth | Notes |
|----------|------|-------|
| `initialize(admin, depth, initial_assets)` | none (once only) | Builds the empty tree, seeds the allowlist |
| `deposit(from, asset, amount, commitment)` | `from` | Shields funds; returns leaf index |
| `is_nullifier_spent(nullifier)` | none | Read-only |
| `add_asset(caller, asset)` | admin | Adds or re-enables |
| `disable_asset(caller, asset)` | admin | Blocks deposits, leaves the asset known |
| `pause(caller)` / `unpause(caller)` | admin | Emergency stop |
| `transfer_admin(caller, new_admin)` | admin | Step 1 of ownership transfer |
| `accept_admin(caller)` | pending admin | Step 2 of ownership transfer |
| `get_admin` / `get_pending_admin` / `is_paused` | none | Read-only |
| `is_asset_enabled` / `is_asset_known` | none | Read-only |
| `get_commitment_index(commitment)` | none | Read-only |
| `get_root` / `get_path(index)` | none | Read-only |

### Signature deviations from the issues

Three signatures differ from the sketches in issues #5 and #8, deliberately:

- **`initialize` takes `depth`.** The Merkle tree cannot be built without it.
- **`deposit` takes `from`.** Soroban has no implicit `msg.sender`; the payer
  must be named to call `require_auth` on it.
- **Admin functions take `caller`.** Reading the admin from storage and calling
  `require_auth` on it directly cannot distinguish "unsigned" from "signed by
  the wrong party" — every non-admin call would surface an opaque host auth
  error. Passing the caller makes `Unauthorized` (error 4) reachable, which is
  what issue #8's acceptance criteria require.

### `insert_commitment` is no longer public

It used to be an entrypoint, which let anyone insert a commitment without paying
for it — free notes. It is now a private function, reachable only through
`deposit`.

## Event schema

| Topic | Fields | Emitted by |
|-------|--------|-----------|
| `inserted` | `index: u32`, `commitment: BytesN<32>`, `new_root: BytesN<32>` | any tree insertion |
| `deposit` | `commitment`, `leaf_index: u32`, `asset: Address`, `amount: i128` | `deposit` |
| `nullifier_spent` | `nullifier: BytesN<32>` | `nullifier::spend` |
| `asset_added` | `asset: Address`, `admin: Address` | `add_asset` |
| `asset_disabled` | `asset: Address`, `admin: Address` | `disable_asset` |
| `paused` | `admin: Address` | `pause` |
| `unpaused` | `admin: Address` | `unpause` |
| `admin_proposed` | `current_admin`, `pending_admin` | `transfer_admin` |
| `admin_accepted` | `previous_admin`, `new_admin` | `accept_admin` |

`nullifier_spent` deliberately carries only the nullifier — nothing linking it
to a commitment. When `transfer` (#6) lands, its event must likewise omit the
amount.

## Error codes

| Code | Name | Raised when |
|------|------|-------------|
| 1 | `TreeFull` | Tree has `2^depth` leaves already |
| 2 | `NotInitialized` | Called before `initialize` |
| 3 | `AlreadyInitialized` | Second `initialize` call |
| 4 | `Unauthorized` | Caller authenticated but is not the admin / pending admin |
| 5 | `ContractPaused` | Deposit attempted while paused |
| 6 | `UnsupportedAsset` | Asset not allowlisted, or disabled (deposit); unknown (disable) |
| 7 | `AssetAlreadyAllowed` | `add_asset` on an already-enabled asset |
| 8 | `NullifierAlreadySpent` | Nullifier already in the set |
| 9 | `CommitmentAlreadyExists` | Commitment already in the tree |
| 10 | `InvalidAmount` | Deposit amount `<= 0` |
| 11 | `NoPendingAdmin` | `accept_admin` with no proposal outstanding |

Codes 1–3 predate this work and keep their original discriminants; changing them
would break any client already decoding them.

## Execution cost

Measured with `cargo test bench_execution_costs -- --nocapture` on soroban-sdk
23.5.3. CPU figures are host instruction counts.

| Operation | CPU | Memory |
|-----------|-----|--------|
| `is_nullifier_spent` (miss) | 105,249 | 26,137 |
| `spend_nullifier` (internal) | 91,744 | 23,518 |
| `add_asset` | 291,857 | 66,372 |
| `pause` | 321,915 | 69,864 |
| `unpause` | 322,467 | 70,136 |
| `transfer_admin` | 331,449 | 71,144 |
| `accept_admin` | 355,010 | 73,288 |
| `get_root` | 148,407 | 29,407 |
| `get_path(0)`, depth 20 | 427,124 | 51,509 |

Everything that touches the Merkle tree is dominated by Poseidon — one hash per
level, ~8.9M CPU each:

| Depth | `initialize` CPU | `deposit` CPU | Fits in 100M ledger limit? |
|-------|-----------------|---------------|---------------------------|
| 4 | 35,351,348 | 35,820,209 | yes |
| 8 | 70,633,001 | 71,343,998 | yes |
| 12 | 105,919,701 | 106,928,757 | **no** |
| 16 | 141,212,022 | 142,542,801 | **no** |
| 20 | 176,508,808 | 178,204,152 | **no** |

### This is the binding constraint on the protocol

Soroban's per-transaction CPU budget is 100M instructions. At ~8.9M per level,
**the maximum usable tree depth is 11** — a pool capped at 2,048 notes. A
production shielded pool wants depth 20+ (~1M notes), and `transfer` will need
the same tree work *plus* a Groth16 pairing check on top, inside the same
budget.

The dominant cost is not the field arithmetic itself but re-parsing constants
from hex strings on every round: `poseidon_t` calls `u256_from_hex` for each of
the `t` round constants and each of the `t²` MDS entries, every round, ~65
rounds per hash. Storing the constants as `[u64; 4]` limbs (or `U256` built
once) instead of `&'static str` should cut this by a large factor and is the
first thing to try.

## Known limitations and TODOs

- **No exit path.** `withdraw` (#7) is unimplemented — deposited funds are
  currently unrecoverable. This is the single most important gap.
- **No shielded transfer.** `transfer` (#6) is unimplemented.
- **No proof verification.** The Groth16 verifier (#4) does not exist. Soroban
  exposes BLS12-381 host functions but not BN254, so a BN254 pairing would have
  to be pure guest code — very likely unaffordable within the CPU budget. Either
  the circuits move to BLS12-381 or the verifier waits on BN254 host support.
- **Depth is capped at 11 in practice.** See above.
- **No historical root set.** Only the current root is stored. Issue #6 requires
  the last N roots so concurrent transfers can prove against a slightly stale
  root; that storage does not exist yet.
- **`get_path` panics out of range** instead of returning a typed error, which
  predates this work.
- **`initialize` does not validate `depth`.** A depth ≥ 32 silently saturates
  via `checked_shl(...).unwrap_or(u32::MAX)`.
- **Admin is a single key.** Issue #8 notes it should become a multisig or
  governance contract before mainnet.
