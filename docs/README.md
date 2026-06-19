# ZKRemit — Full Project Documentation

## Table of Contents

1. [What is ZKRemit?](#what-is-zkremit)
2. [The Problem We Are Solving](#the-problem-we-are-solving)
3. [Vision & Ambition](#vision--ambition)
4. [How It Works](#how-it-works)
5. [The ZK Note System](#the-zk-note-system)
6. [Privacy Guarantees](#privacy-guarantees)
7. [Technical Architecture](#technical-architecture)
8. [Payment Link Design](#payment-link-design)
9. [Tech Stack & Why](#tech-stack--why)
10. [Project Structure](#project-structure)
11. [Roadmap](#roadmap)
12. [Security Model](#security-model)
13. [Open Source & Contributing](#open-source--contributing)

---

## What is ZKRemit?

ZKRemit is a privacy-preserving remittance protocol built on the Stellar blockchain. It allows anyone to send money across borders privately, using zero-knowledge proofs — without exposing their identity, wallet balance, or transaction history on-chain.

The core product is a **Payment Link** system. The receiver generates a simple link and shares it over WhatsApp, Telegram, or any messenger. The sender clicks the link, pastes their ZK Note, and the app handles all the cryptographic complexity invisibly. To the user it feels like Venmo. Under the hood it is closer to Zcash.

---

## The Problem We Are Solving

### Remittance is broken for billions of people

Over 800 million people rely on remittances. The global average fee for sending money internationally is still around 6–7%. For a migrant worker sending $200 home, that is $14 gone before their family sees a cent. Services like Western Union and MoneyGram still dominate corridors in Africa, Southeast Asia, and Latin America — corridors where people have the fewest alternatives and the highest fees.

Crypto was supposed to fix this. Stellar in particular was built for this exact use case — fast, cheap, cross-border payments. And it has made real progress. But there is a new problem that crypto introduced:

### Public blockchains expose everything

Every transaction on Stellar is public. If Alice sends money to Bob, anyone can see:
- Alice's wallet address
- Bob's wallet address
- The exact amount
- The timestamp
- Every other transaction both of them have ever made

For remittance, this is a serious problem. Families receiving money from abroad can become targets. Workers sending remittances may not want their employers or governments to see their financial activity. Privacy is not just a preference — for many users in the corridors where remittance matters most, it is a safety requirement.

### ZKRemit solves both problems

- Built on Stellar: near-zero fees, 3–5 second finality, USDC support built in
- ZK-SNARK shielded transfers: sender, amount, and note details are cryptographically hidden on-chain
- Payment links: no crypto UX complexity — just a link, paste a note, done

---

## Vision & Ambition

ZKRemit's goal is to become the privacy layer for remittance on Stellar — and eventually the default way people send money to family abroad when privacy matters.

### Short term
- Launch a working payment link system on Stellar Testnet
- Prove that Groth16 ZK proofs can be verified inside a Soroban smart contract
- Build an SDK contributors can use to build on top of ZKRemit

### Medium term
- Mainnet launch with USDC on Stellar
- Mobile-friendly PWA so payment links work seamlessly from WhatsApp
- Multi-asset support (XLM, other Stellar-native assets)
- Shielded wallet — users can hold a shielded balance, not just pass-through transfers

### Long term
- ZKRemit as a protocol, not just an app — other wallets and apps can integrate the SDK
- Cross-chain bridges (send shielded from Stellar, receive on another chain)
- Privacy-preserving compliance tools — prove you are not on a sanctions list without revealing your identity (ZK identity proofs)
- Become the Zcash of the Stellar ecosystem — the trusted privacy primitive

### Why Stellar specifically?

Stellar was designed for financial inclusion. Its consensus mechanism (SCP) is energy efficient. Transaction fees are fractions of a cent. USDC is a first-class citizen. The Soroban smart contract platform (launched 2024) brings programmability comparable to Ethereum — but with Stellar's speed and cost profile. For a remittance privacy protocol, there is no better foundation.

---

## How It Works

### The Remittance Flow

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│  1. Bob (receiver) opens ZKRemit                           │
│     → Enters: amount=50, asset=USDC                        │
│     → App generates payment link:                          │
│       zkremit.app/pay?to=GB...&amount=50&asset=USDC        │
│     → Bob copies link, sends to Alice via WhatsApp         │
│                                                             │
│  2. Alice (sender) clicks the link                         │
│     → ZKRemit interface opens, pre-filled:                 │
│       "Send 50 USDC to Bob"                                │
│     → Alice pastes her ZK Note                             │
│                                                             │
│  3. Browser generates ZK proof (client-side, WASM)        │
│     → Proves: Alice has a valid note worth >= 50 USDC      │
│     → Without revealing: which note, Alice's address,      │
│       or her remaining balance                             │
│                                                             │
│  4. SDK submits shielded transfer to Soroban contract      │
│     → Contract verifies the proof on-chain                 │
│     → Marks Alice's note as spent (nullifier)              │
│     → Creates new commitment for Bob                       │
│                                                             │
│  5. Bob's ZKRemit wallet shows a new shielded note         │
│     → Bob can hold it shielded or unshield to his          │
│       Stellar address whenever he wants                    │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### What happens on-chain

Only two things are written to the Stellar blockchain:
1. A **nullifier** — proves Alice's note was spent, without identifying it
2. A **commitment** — a hash of Bob's new note, without revealing its contents

No addresses. No amounts. No links between sender and receiver. On-chain, it looks like two unrelated hashes were written.

---

## The ZK Note System

A ZK Note is how ZKRemit represents shielded balances. It is inspired by Zcash's Sapling note model, adapted for Stellar.

### Note Structure

```
Note {
  asset:      String,     // e.g. "USDC" — what asset this note represents
  amount:     u64,        // amount in base units (e.g. 50_000_000 for 50 USDC)
  pubkey:     [u8; 32],   // owner's public key (derived from their spending key)
  randomness: [u8; 32],   // random blinding factor — makes the commitment unpredictable
}
```

### Commitment

The commitment is what goes on-chain:

```
commitment = Poseidon(asset, amount, pubkey, randomness)
```

Poseidon is a ZK-friendly hash function — cheap to compute inside a circuit. The commitment hides all the note contents but can be verified in a proof.

### Nullifier

When a note is spent, a nullifier is published:

```
nullifier = Poseidon(spending_key, randomness)
```

The nullifier proves the note was spent without revealing which commitment it corresponds to. The contract stores all used nullifiers and rejects any proof that tries to reuse one.

### Note Storage

The note itself is never stored on-chain. It lives in the user's browser (localStorage) or can be exported as an encrypted string. The user is responsible for keeping their notes safe — if lost, the shielded balance is unrecoverable (same as losing a private key).

---

## Privacy Guarantees

| Property | Guaranteed? | Notes |
|----------|-------------|-------|
| Sender address hidden | ✅ | Never appears on-chain |
| Transfer amount hidden | ✅ | Hidden inside ZK proof |
| Receiver address hidden | ⚠️ | Receiver's address is in the payment link — publicly shared by Bob's choice |
| Transaction graph hidden | ✅ | No on-chain link between sender and receiver |
| Note contents hidden | ✅ | Only commitment hash on-chain |
| Double-spend prevention | ✅ | Nullifier enforced on-chain |
| Proof generation server-free | ✅ | Fully client-side WASM |

The one caveat: Bob's address is in the payment link because Bob chose to share it. That is by design — it is what makes the UX simple. For users who need stronger receiver privacy, future versions will support stealth addresses.

---

## Technical Architecture

### Layers

```
┌──────────────────────────────────────┐
│           Frontend (Next.js)         │  Payment links, wallet UI, proof UX
├──────────────────────────────────────┤
│           SDK (TypeScript)           │  Note management, proof gen, Stellar tx
├──────────────────────────────────────┤
│         ZK Circuits (circom)         │  Groth16 transfer circuit
├──────────────────────────────────────┤
│      Soroban Contract (Rust)         │  Merkle tree, nullifiers, proof verifier
├──────────────────────────────────────┤
│         Stellar Blockchain           │  Consensus, finality, asset settlement
└──────────────────────────────────────┘
```

### Soroban Contract (NotePool)

The NotePool contract is the heart of ZKRemit. It maintains:

- **Merkle Tree** — an append-only Merkle tree of note commitments. New commitments are inserted at leaves. The Merkle root is used in ZK proofs to prove membership.
- **Nullifier Set** — a set of all spent nullifiers. Every spend checks this set first.
- **Groth16 Verifier** — on-chain verification of the ZK proof. The verifying key is embedded in the contract at deploy time.

Key contract functions:
- `deposit(asset, amount)` — shield funds, create a commitment
- `transfer(proof, nullifier, new_commitment)` — shielded transfer, the core function
- `withdraw(proof, nullifier, recipient)` — unshield funds to a Stellar address

### ZK Circuit (circom)

The transfer circuit proves:
1. The sender knows a note (preimage of a commitment) in the Merkle tree
2. The note's amount is sufficient for the transfer
3. The nullifier is correctly derived from the spending key and randomness
4. The new commitment (for the receiver) is correctly formed

The circuit is compiled to a Groth16 proof system. The proving key is large and downloaded once by the browser. The verifying key is small and lives in the Soroban contract.

### SDK

The SDK is a TypeScript package that abstracts all the complexity:
- `generateNote()` — creates a new ZK Note
- `generatePaymentLink(address, amount, asset)` — builds the payment link URL
- `parsePaymentLink(url)` — parses a link back into parameters
- `proveTransfer(note, recipient, amount)` — runs the circuit and generates a proof
- `submitTransfer(proof, ...)` — builds and submits the Stellar transaction
- `unshield(note, stellarAddress)` — withdraws a shielded note to a plain Stellar address

---

## Payment Link Design

### URL Format

```
zkremit.app/pay?to=<stellar_address>&amount=<amount>&asset=<asset_code>
```

- `to` — Bob's Stellar address (starts with G)
- `amount` — the amount Bob is requesting, fixed, cannot be changed by the sender
- `asset` — asset code, e.g. USDC

### Why the amount is fixed by the receiver

This is a deliberate UX decision. The payment link is a remittance request — Bob is saying "send me exactly 50 USDC." Allowing the sender to change the amount would make it a generic payment tool, not a remittance request. Fixed amounts also simplify the ZK circuit (amount is a public input from the link, not something the sender can manipulate).

### Future: multi-asset

The `asset` parameter is designed to be extensible. Initially only USDC is supported. Adding a new asset requires:
1. Deploying a new NotePool contract instance for that asset (or upgrading to a multi-asset pool)
2. Updating the SDK asset registry
3. Frontend already handles the `asset` param

---

## Tech Stack & Why

### Stellar + Soroban
Stellar is purpose-built for cross-border payments — low fees, fast finality, USDC native support. Soroban (Stellar's smart contract platform) gives us the programmability to run on-chain proof verification without the gas cost cliff of Ethereum.

### circom + snarkjs (Groth16)
circom is the most contributor-friendly ZK circuit language. snarkjs generates WASM binaries that run entirely in the browser — no server needed for proof generation. Groth16 proofs are small (200 bytes) and fast to verify on-chain, making them ideal for Soroban.

### Next.js
Payment links are fundamentally URL-driven. Next.js App Router handles this naturally with dynamic routes. It supports PWA configuration for mobile (important — most users will open payment links on their phone from WhatsApp). Server Components allow fast initial page loads even on slow mobile connections.

### TypeScript throughout
Consistency across frontend and SDK. Type safety on Note structures and proof inputs catches bugs before they become fund-loss bugs.

### Turborepo + pnpm
Monorepo tooling that lets the circuits, contracts, SDK, and frontend share types and utilities without duplicating code. Turborepo's caching makes CI fast for contributors.

---

## Project Structure

```
zkremit/
├── apps/
│   └── web/              # Next.js frontend
├── packages/
│   ├── contracts/        # Soroban smart contracts (Rust)
│   ├── circuits/         # circom ZK circuits
│   └── sdk/              # TypeScript SDK
├── docs/                 # This documentation
└── scripts/              # Deployment & circuit setup
```

---

## Roadmap

### Phase 1 — Testnet Foundation
- [ ] NotePool Soroban contract (deposit, transfer, withdraw)
- [ ] Transfer ZK circuit (circom + Groth16)
- [ ] Groth16 verifier inside Soroban
- [ ] TypeScript SDK (core functions)
- [ ] Payment link frontend (generate + pay pages)
- [ ] Deploy to Stellar Testnet

### Phase 2 — UX & Mainnet
- [ ] PWA support (WhatsApp link opens work on mobile)
- [ ] Freighter wallet integration
- [ ] Note backup & restore (encrypted export)
- [ ] Security audit
- [ ] Mainnet launch with USDC

### Phase 3 — Protocol Expansion
- [ ] Multi-asset support
- [ ] Shielded wallet balance view
- [ ] Stealth addresses (stronger receiver privacy)
- [ ] SDK published to npm for third-party integrations
- [ ] ZK identity proofs (compliance without deanonymization)

---

## Security Model

### Trusted Setup
Groth16 requires a trusted setup ceremony (Powers of Tau). For testnet, we use the Hermez Phase 1 ceremony (widely used, publicly verified). Before mainnet, ZKRemit will run its own Phase 2 ceremony with community participation.

### Contract Security
- The NotePool contract is the critical component — it holds shielded funds
- The nullifier set prevents double-spends
- The Merkle tree is append-only — commitments cannot be altered or removed
- The verifying key is immutable after deployment

### Client-Side Proof Generation
Proof generation happens entirely in the browser. No server ever sees the user's note, spending key, or randomness. This is a core privacy guarantee.

### Note Loss
If a user loses their ZK Note (e.g. clears browser storage), the shielded funds are unrecoverable. This is a known tradeoff of the note model. We will provide encrypted backup options to mitigate this.

---

## Open Source & Contributing

ZKRemit is fully open source (MIT license) and built by contributors. Every layer of the stack is open — circuits, contracts, SDK, and frontend.

See [CONTRIBUTING.md](../CONTRIBUTING.md) to get started.

### Good first issues for contributors
- Frontend: payment link UI components
- SDK: note serialization / deserialization
- Docs: explainer guides for ZK concepts used in ZKRemit
- Circuits: writing test cases for the transfer circuit

### For ZK contributors
The circuits are the most critical and specialized part of the codebase. If you have circom or ZK experience, this is where your contribution will have the most impact. See `packages/circuits/README.md` for setup.

### For Rust/Soroban contributors
The NotePool contract needs a Groth16 verifier implemented in Rust for Soroban. This is novel work — there are not many Groth16 verifiers written for Soroban yet. See `packages/contracts/README.md` for setup.
