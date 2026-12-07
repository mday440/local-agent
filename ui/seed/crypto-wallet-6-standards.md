# Cryptography and wallet standards (professional reference)

## Signature schemes
- **ECDSA on secp256k1**: Bitcoin and Ethereum. Signs a 32-byte hash; signature is (r,s,v). Use low-S (BIP62) to avoid malleability. NEVER reuse the k nonce and use RFC6979 deterministic nonces — a repeated/predictable k leaks the private key.
- **Schnorr (BIP340)**: Bitcoin Taproot — linear signatures, key aggregation (MuSig), better privacy.
- **EdDSA ed25519**: Solana, Monero (variant), many newer chains — fast, deterministic, safer nonce handling.

## Hashing / KDFs
- Bitcoin: SHA-256 (double SHA-256 for tx IDs), RIPEMD-160 for addresses.
- Ethereum: Keccak-256 (not the NIST SHA-3 final). Addresses = last 20 bytes of Keccak-256(pubkey).
- Key stretching for passwords: scrypt, Argon2id, or PBKDF2-HMAC-SHA256 (high iterations). Never a plain hash.
- Randomness: use the OS CSPRNG (os.urandom / getrandom / secrets). Never Math.random, never a custom RNG — weak entropy = stolen funds.

## HD-wallet and signing standards
- **BIP32** HD derivation; **BIP39** mnemonic seed; **BIP44/49/84/86** derivation paths (legacy/p2sh-segwit/native-segwit/taproot); **SLIP-44** coin types; **SLIP-39** Shamir backup (split a seed into shares).
- **BIP174 PSBT** (Partially Signed Bitcoin Transaction): the standard for air-gapped/multisig signing — build unsigned, move to the signer, sign, combine, finalize, broadcast.
- **Ethereum signing**: `personal_sign` (EIP-191) and **EIP-712** typed structured data (what dapps use; show the user the decoded struct, never blind-sign). **Keystore v3** JSON for encrypted key storage.
- **Multisig**: Bitcoin P2SH/P2WSH m-of-n; Ethereum via smart-contract wallets (e.g. Gnosis Safe). Spreads trust so one key compromise isn't fatal.
- **Account abstraction (ERC-4337)**: smart-contract accounts with custom validation, social recovery, gas sponsorship — the modern direction for software wallets.

## Test vectors
BIP32/39/44 ship official test vectors (known mnemonic → known seed → known addresses). Validate your derivation against them before trusting a cent. For Ethereum, cross-check generated addresses against a known library (eth-account) and a testnet explorer.
