# Wallet security, threat modeling and auditing (defensive)

Goal: protect the user's own keys and funds, and audit the wallet you build for weaknesses. This is defensive security on your own software — not attacking others.

## Key-handling rules (non-negotiable)
- Generate keys with the OS CSPRNG; never log, print, store plaintext, or transmit private keys or seeds.
- Encrypt at rest (scrypt/Argon2 + AES-256-GCM or keystore v3). Keep decrypted keys in memory only as long as needed; zeroize/let them drop promptly.
- Seed backup is offline (paper/metal), created by the user; the app confirms they saved it. Consider SLIP-39 Shamir shares for resilience.
- Confirm destination address + amount + network with the user before every signature. Decode EIP-712 data; never blind-sign.

## Common attacks to design against
- **Clipboard/address-swap malware**: verify the pasted address; show a checksum; display it clearly for the user to confirm.
- **Address poisoning / look-alike addresses**: warn on first-time recipients; show full address, not just the ends.
- **Phishing / fake dapp signing requests**: show exactly what is being signed in human terms.
- **Supply-chain (malicious dependency)**: pin dependency versions, verify hashes, minimize deps, review what a package does before adding it.
- **Side-channel leakage**: use constant-time crypto libraries and deterministic nonces (RFC6979); don't roll your own crypto.
- **Weak randomness / reused nonces**: fatal — always CSPRNG + RFC6979.
- **Phony recovery / "import your seed here" prompts**: a wallet never asks for a seed except during explicit user-initiated restore, locally.

## Auditing your own wallet (checklist)
1. Keys: generated with CSPRNG? never persisted or logged in plaintext? encrypted at rest with a slow KDF?
2. Derivation: matches BIP32/39/44 test vectors? addresses verified against a trusted library and a testnet explorer?
3. Signing: low-S, deterministic nonce, correct chainId (replay protection)? user confirms details?
4. Storage: no secrets in git, logs, temp files, crash dumps, or error messages?
5. Dependencies: pinned, hash-verified, minimal, reviewed?
6. Network: fee estimation sane? nonce/UTXO handling correct? waits for confirmations?
7. Recovery: restore-from-seed works and round-trips to the same addresses?
8. Tested entirely on testnet with no mainnet keys present during development.

## Responsible practice
Only test wallets and systems you own or are authorized to test. Report vulnerabilities you find responsibly. Keep security tooling pointed at your own project.
