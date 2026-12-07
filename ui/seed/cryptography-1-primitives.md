# Advanced cryptographic primitives (senior reference)

## Elliptic curves
- **secp256k1** (Bitcoin/Ethereum): y²=x³+7 over a prime field; 256-bit; ECDSA/Schnorr. Cofactor 1. Watch invalid-curve and small-subgroup attacks when accepting external points — always validate a point is on the curve.
- **Curve25519/ed25519** (X25519 ECDH, Ed25519 EdDSA): Montgomery/twisted-Edwards; designed for safe, fast, constant-time implementations; deterministic nonces built in.
- **NIST P-256/384/521**: FIPS contexts. **BLS12-381**: pairing-friendly, used for BLS signatures and zk systems (Ethereum consensus, zcash).

## Signatures
- **ECDSA**: (r,s); MUST use RFC6979 deterministic k or a CSPRNG; nonce reuse or bias leaks the key (lattice attacks recover d from a few biased nonces). Enforce low-S (malleability).
- **Schnorr (BIP340)**: linear → enables key/signature aggregation (MuSig2), simpler security proofs, batch verification.
- **EdDSA**: deterministic, collision-resilient hashing of the message+nonce; avoids ECDSA's nonce pitfalls.
- **BLS**: short, aggregatable signatures via pairings; great for consensus (aggregate N validators), but pairing checks are costlier and need subgroup checks.

## Hashes, MACs, AEAD, KDFs
- Hashes: SHA-256/512, SHA-3/Keccak, BLAKE2/3. Know collision vs preimage resistance and length-extension (HMAC or SHA-3 avoids it).
- MAC: HMAC; or Poly1305 within AEAD. AEAD: AES-GCM (nonce-misuse fragile — never repeat a nonce under one key), ChaCha20-Poly1305, AES-GCM-SIV (nonce-misuse resistant).
- KDFs: HKDF (extract-then-expand) for key derivation; scrypt/Argon2id/PBKDF2 for passwords (memory-hard preferred).

## Randomness & encoding
- Entropy from the OS CSPRNG (getrandom/urandom/secrets); for hardware, a vetted TRNG with health tests + a DRBG (NIST SP 800-90A/B/C). Never seed a PRNG with time/PID.
- Encodings matter for correctness/security: Base58Check, Bech32/Bech32m (BIP173/350) with error detection; constant-time comparisons for secrets.

## Constant-time discipline
Secret-dependent branches, table lookups, or memory access leak via timing/cache. Use constant-time libraries (libsodium, BearSSL, subtle crates); never compare secrets with early-exit ==.
