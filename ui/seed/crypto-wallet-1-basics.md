# Crypto wallet — core concepts

A crypto wallet does NOT store coins. Coins live on the blockchain. A wallet stores the KEYS that prove ownership and let you sign transactions. "Not your keys, not your coins."

## Keys and addresses
- **Private key**: a secret number (256-bit for Bitcoin/Ethereum). Whoever has it controls the funds. Never share, never log, never store in plaintext.
- **Public key**: derived from the private key with elliptic-curve math (one-way; you cannot go back to the private key).
- **Address**: a short, shareable identifier derived from the public key by hashing. You receive funds to an address.

Derivation per chain:
- **Bitcoin**: private key → public key (secp256k1) → SHA-256 → RIPEMD-160 → add version byte → Base58Check (legacy) or Bech32 (native segwit, `bc1...`).
- **Ethereum**: private key → public key (secp256k1) → Keccak-256 of the public key → take the last 20 bytes → `0x...` address (with EIP-55 mixed-case checksum).

## Seed phrase (mnemonic) — BIP39
- A wallet is usually generated from a **seed phrase**: 12 or 24 English words that encode the master secret (entropy). 12 words = 128 bits of entropy, 24 words = 256 bits.
- Standard: **BIP39**. Entropy → add checksum → split into 11-bit groups → map each to a word from the 2048-word BIP39 list. The phrase + optional passphrase → PBKDF2-HMAC-SHA512 (2048 rounds) → 512-bit seed.
- The seed phrase IS the backup. Anyone with it has every key. It must be shown to the user to write down, and never sent anywhere.

## HD wallets — BIP32 / BIP44
- **BIP32** (Hierarchical Deterministic): from one seed you deterministically derive a tree of keys, so one backup covers unlimited addresses.
- **Derivation path** (BIP44): `m / purpose' / coin_type' / account' / change / address_index`.
  - Bitcoin (native segwit, BIP84): `m/84'/0'/0'/0/0`
  - Bitcoin (legacy, BIP44): `m/44'/0'/0'/0/0`
  - Ethereum: `m/44'/60'/0'/0/0`
  - `coin_type`: 0 = Bitcoin, 60 = Ethereum (SLIP-44 list). The `'` means "hardened".
- Change the final `address_index` (0,1,2,…) to get fresh addresses from the same seed.

## Wallet categories
- **Non-custodial** (the user holds the keys) vs **custodial** (an exchange holds them). Building a wallet means non-custodial.
- **Hot** (keys on an internet-connected device) vs **cold** (keys kept offline).
- **Hardware wallet**: a dedicated offline device that stores keys and signs transactions internally; the private key never leaves it.
