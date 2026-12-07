# Cryptographic protocols & key management (senior reference)

## Secret sharing & threshold crypto
- **Shamir Secret Sharing (SSS)**: split a secret into n shares, any t reconstruct (polynomial interpolation over a finite field). SLIP-39 standardizes it for seeds. Shares reveal nothing below the threshold.
- **Threshold signatures (TSS) / MPC wallets**: parties jointly hold key shares and co-sign WITHOUT ever reconstructing the private key on one machine. ECDSA-TSS (GG18/GG20, CMP/Lindell) and Schnorr **FROST** are the standards. Eliminates a single point of key compromise — the basis of institutional custody.
- **MuSig2**: multi-party Schnorr key aggregation producing one signature/one on-chain key (privacy + fee savings).
- **Multisig vs MPC**: multisig is on-chain policy (visible, chain-specific); MPC is off-chain crypto (chain-agnostic, private). Know the tradeoffs.

## Commitments, accumulators, trees
- Commitment schemes (Pedersen, hash commitments): hide-then-reveal; Pedersen is additively homomorphic (used in confidential transactions/bulletproofs).
- Merkle trees (membership proofs, light clients), Merkle-Patricia tries (Ethereum state), Verkle trees (vector commitments, smaller proofs), cryptographic accumulators.

## Zero-knowledge proofs
- Prove a statement without revealing the witness. **zk-SNARKs** (Groth16, PLONK, Halo2) — succinct, some need a trusted setup; **zk-STARKs** — no trusted setup, post-quantum-leaning, larger proofs. Used for rollups and privacy coins. Know: circuits/constraints (R1CS/AIR), trusted-setup risks, soundness vs zero-knowledge.

## Key lifecycle & custody
- Generation (on-device TRNG or ceremony) → distribution/backup (SSS/MPC) → usage (sign, never export) → rotation → revocation/destruction (zeroization).
- **HSMs** (PKCS#11, FIPS 140-2/3 level 3+): hardware key custody with non-exportable keys; cloud KMS equivalents.
- **Key ceremonies**: documented, multi-party, audited generation of high-value keys (air-gapped, witnessed, with SSS backups). Dual control & split knowledge.
