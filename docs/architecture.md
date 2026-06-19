# ZKRemit Architecture

## Overview

ZKRemit is a privacy-preserving remittance system built on Stellar. It uses ZK-SNARKs (Groth16) to enable shielded transfers — where the sender's identity and note details are never revealed on-chain.

## The Note Model (Zcash-style)

A **ZK Note** represents a shielded balance:

```
Note = {
  asset:      string,      // e.g. "USDC"
  amount:     u64,         // amount in base units
  pubkey:     [u8; 32],    // recipient's public key
  randomness: [u8; 32],    // random blinding factor
}

Commitment = hash(Note)    // stored on-chain
Nullifier  = hash(Note.privkey, Note.randomness)  // spent marker
```

## On-Chain Components (Soroban)

- **Merkle Tree** — append-only tree of note commitments
- **Nullifier Set** — set of spent nullifiers (prevents double-spend)
- **Groth16 Verifier** — verifies ZK proofs on-chain

## Transfer Flow

```
1. Alice has a Note (asset=USDC, amount=50, pubkey=Alice)
2. Alice wants to pay Bob's payment link (address=Bob, amount=50)
3. Browser generates proof:
     - Alice knows a Note in the Merkle tree
     - Note.amount >= payment amount
     - Nullifier is not already spent
4. SDK submits tx to Soroban NotePool contract
5. Contract:
     - Verifies Groth16 proof
     - Adds nullifier (marks Alice's note spent)
     - Creates new commitment for Bob's note
6. Bob can later "unshield" — reveal and claim to his Stellar address
```

## Payment Link Format

```
zkremit.app/pay?to=<stellar_address>&amount=<amount>&asset=<asset_code>
```

- `to` — Bob's Stellar address (G...)
- `amount` — fixed by Bob, cannot be changed by sender
- `asset` — asset code (e.g. USDC)

## Privacy Guarantees

- Sender identity is never revealed on-chain
- Amount is hidden inside the ZK proof
- Link only reveals receiver address and expected amount (public by design — Bob chose to share it)
- Proof generation is fully client-side — no server involved

## Network

- **Testnet** — Stellar Testnet (development & testing)
- **Mainnet** — Stellar Mainnet (after security audit)
