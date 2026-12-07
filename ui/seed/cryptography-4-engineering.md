# Secure cryptographic engineering (senior practice)

## Library choices (don't hand-roll)
- General: libsodium/NaCl (safe defaults), BoringSSL/OpenSSL (with care), BearSSL (constant-time, small).
- Rust: RustCrypto crates, dalek (curve25519/ed25519/ristretto), k256/p256, ring.
- Python: `cryptography` (pyca), `pynacl`, `coincurve` (libsecp256k1 bindings), `ecdsa` only for non-perf/legacy.
- Bitcoin/Ethereum: libsecp256k1 (the reference secp256k1), eth-account/ethers, bitcoinlib/bip-utils, trezor/ledger firmware crates.

## Secure coding
- Treat keys as radioactive: never log, serialize to disk unencrypted, place in exceptions, or copy needlessly. Zeroize buffers (SecretBox/Zeroizing types). Mark memory non-swappable (mlock) for long-lived secrets where possible.
- Constant-time everything secret-dependent; use the library's `verify`/`ct_eq`.
- Domain separation: distinct hash prefixes/tags per use; include context (chainId, purpose) in signed data.
- Encodings: canonical only; reject non-canonical signatures and malformed points early.

## Standards & certification to know
- NIST FIPS 140-2/3 (module validation), SP 800-90A/B/C (RNG/DRBG/entropy), SP 800-56 (key agreement), SP 800-108 (KDF), CAVP/ACVP (algorithm validation).
- Common Criteria EAL levels (secure elements). PKCS#11 (HSM API), PKCS#8 (key encoding), JOSE/COSE (JWT/CBOR signing), X.509 for PKI.

## Process
- Key ceremonies with dual control, split knowledge, air-gap, and witnessed/recorded steps for high-value keys.
- Crypto-agility: abstract the primitive behind an interface so algorithms can be rotated (toward PQC).
- Independent security audit + responsible disclosure policy for anything custodial. Reproducible builds and signed releases so users can verify firmware/binaries.
- Only test systems you own or are authorized to test; keep offensive techniques pointed at your own code.
