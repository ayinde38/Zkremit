# ZKRemit

> ZK-powered remittance payment links on Stellar. Send money privately, as easily as sharing a link.

## What is ZKRemit?

ZKRemit turns complex ZK-SNARK cryptography into a Venmo/CashApp-like experience for cross-border remittance on the Stellar network.

**The flow:**
1. **Bob (receiver)** generates a payment link — `zkremit.app/pay?to=GB...&amount=50&asset=USDC`
2. **Bob shares the link** via WhatsApp, Telegram, or any messenger
3. **Alice (sender)** clicks the link, pastes her ZK Note
4. The app generates a ZK proof client-side (no server sees anything)
5. A shielded transfer is submitted to the Soroban contract on Stellar
6. Bob receives funds — privately

## How it works (technical)

ZKRemit implements a Zcash-style shielded note pool on Stellar using Soroban smart contracts:

- Notes are commitments: `hash(asset, amount, recipient_pubkey, randomness)`
- Commitments live in an on-chain Merkle tree inside the Soroban contract
- Spending requires a Groth16 ZK proof (generated in-browser via WASM)
- A nullifier prevents double-spends without revealing which note was spent

## Project Structure

```
zkremit/
├── apps/
│   └── web/              # Next.js frontend — payment links & UI
├── packages/
│   ├── contracts/        # Soroban smart contracts (Rust)
│   ├── circuits/         # circom ZK circuits
│   └── sdk/              # TypeScript SDK — wraps ZK + Stellar
├── docs/                 # Architecture & contributor docs
└── scripts/              # Deployment & circuit setup scripts
```

## Tech Stack

| Layer | Technology |
|-------|-----------|
| Blockchain | Stellar (Soroban contracts) |
| ZK Proofs | circom + snarkjs (Groth16) |
| Frontend | Next.js (PWA) |
| SDK | TypeScript |
| Monorepo | Turborepo + pnpm |

## Getting Started

```bash
# Clone the repo
git clone https://github.com/ayinde38/Zkremit
cd Zkremit

# Run the setup script — installs all required tools automatically
bash scripts/setup.sh

# Run the web app in development
pnpm dev
```

The setup script handles everything: Node.js, pnpm, Rust, Stellar CLI, circom, and snarkjs. Works on macOS and Ubuntu/Debian Linux.

See [CONTRIBUTING.md](./CONTRIBUTING.md) to start contributing.

## Network

Currently testing on **Stellar Testnet**. Mainnet launch after audit.

## License

MIT — open source, built by contributors.
