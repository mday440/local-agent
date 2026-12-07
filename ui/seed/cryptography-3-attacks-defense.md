# Cryptanalysis awareness & implementation attacks (senior, defensive)

Senior crypto work is mostly about NOT getting broken. Know the failure modes so you design them out. This is defensive knowledge for securing your own systems.

## Implementation pitfalls (where real systems break)
- **Nonce/IV reuse**: ECDSA k reuse or bias → private-key recovery; AES-GCM nonce reuse → forgery + keystream recovery. Use deterministic (RFC6979) or AEAD-SIV.
- **Invalid-curve / small-subgroup attacks**: validate external EC points are on-curve and in the right subgroup before use.
- **Padding/decryption oracles** (CBC, PKCS#1 v1.5): use AEAD and OAEP; never leak why a decryption failed.
- **Length-extension** (raw SHA-2): use HMAC or SHA-3.
- **Signature malleability**: enforce low-S / canonical encodings.
- **Downgrade & confusion**: pin algorithms; reject weak/legacy; domain-separate hashes so a signature for one context can't be replayed in another (chainId/EIP-155 is this idea).

## Side-channel & fault attacks
- Timing, cache, power (SPA/DPA), EM, and fault injection (voltage/clock glitching) can extract keys from non-hardened code/hardware. Defenses: constant-time code, blinding (scalar/message), masking, redundancy + verify-after-sign, sensors that wipe on glitch. Relevant to hardware wallets and HSMs.

## Testing & assurance
- Validate against official **test vectors** (BIP32/39/44, RFC6979, NIST CAVP/ACVP, Wycheproof test suites — Wycheproof specifically targets edge-case bugs).
- **Fuzzing** parsers and signature verifiers; differential testing against a reference library.
- **Formal methods**: tools like HACL*/Fiat-Crypto produce verified constant-time primitives; use verified libraries rather than hand-rolled math.
- Threat-model with STRIDE; get an independent audit for anything holding real value.

## Post-quantum awareness
- Shor's algorithm breaks ECDSA/RSA/ECDH on a large quantum computer; Grover halves symmetric security (use 256-bit symmetric to be safe).
- NIST PQC standards: **ML-KEM (Kyber)** for KEM/encryption, **ML-DSA (Dilithium)** and **SLH-DSA (SPHINCS+, hash-based)** for signatures. Hash-based signatures (XMSS/LMS) are conservative and quantum-safe. Design for crypto-agility so primitives can be swapped.

## Cardinal rule
Don't roll your own crypto. Use vetted, constant-time, well-tested libraries; keep the novel part to protocol composition, and get it reviewed.
