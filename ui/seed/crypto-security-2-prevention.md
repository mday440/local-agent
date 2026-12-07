# Preventing crypto attacks: concrete defenses

Apply these when building or reviewing anything that touches keys, signing or funds. Pair
each defense with the matching attack in the attacks pack.

## Key & seed hygiene (stops key theft)
- Generate keys/seeds with a CSPRNG (`secrets`, `os.urandom`, libsodium) — never `random`,
  never a user string, never a timestamp.
- Keep the seed OFF any internet-connected, general-purpose machine where possible. For a
  real holding, a hardware wallet or an air-gapped signer is the standard.
- Never put a seed or key in: source code, git, logs, screenshots, cloud notes, env files
  committed to a repo, or a prompt to any online service.
- At rest, encrypt keystores with a strong KDF (scrypt/argon2id) and a real passphrase.
- Zeroize key material in memory after use where the language allows; avoid leaving it in
  long-lived variables.
- Verify a destination address on the device that signs, not only on the PC screen
  (defeats clipboard swapping and address poisoning). Check the first AND last characters.

## Safe signing (stops drainers and approval abuse)
- Treat signing a message as powerful as sending funds. Decode what is being signed:
  show the human-readable EIP-712 struct, the token, the amount, the spender, the chain.
- Never blind-sign. If a payload can't be decoded and explained, don't approve it.
- Prefer **exact-amount approvals** over unlimited. Revoke stale allowances (revoke.cash
  pattern: enumerate `Approval`/`ApprovalForAll` and set them to zero).
- Include `chainId`, a `nonce`, and a `deadline` in anything you design that gets signed, so
  a signature can't be replayed on another chain or reused.
- Simulate transactions before sending (eth_call / a fork / Tenderly-style simulation) and
  show the user the predicted balance changes.
- Separate hot (small, spending) from cold (bulk, never-online) wallets.

## Writing safe contracts (if the task involves contracts)
- Checks-Effects-Interactions ordering; add a reentrancy guard on external-call paths.
- Solidity ≥0.8 for checked math; justify every `unchecked{}`.
- Explicit access control (`onlyOwner`/roles); protect initializers and any `selfdestruct`.
- Use time-weighted / multi-source oracles, not a single spot price.
- Pull-over-push for withdrawals. Emit events for every state change.
- Get an independent audit and run the tooling below before mainnet. Never deploy
  unaudited code that custodies funds.

## Supply-chain & build integrity (directly protects the wallet you build)
- Pin exact dependency versions and commit a lockfile (`package-lock.json`,
  `requirements.txt` with hashes / `pip install --require-hashes`, `Cargo.lock`).
- Vet new dependencies: check downloads, maintainer, recent releases, and that the name is
  not a typosquat of a popular package. Prefer well-known, audited libraries
  (`cryptography`, `coincurve`, `ecdsa`, `bip_utils`, OpenZeppelin) over obscure ones.
- Review install scripts (`postinstall`, `setup.py`) of untrusted packages before installing;
  install suspicious ones only in a sandbox/VM first.
- Reproducible builds where possible; publish checksums; verify a downloaded binary's hash
  and signature before running it.
- Never auto-run a token/contract's suggested "claim" site or a random script.

## Runtime / endpoint hardening (protects the user's PC — Guardian's lane too)
- Keep Windows Smart App Control and Defender ON. Keep the OS and wallet software patched.
- Use pinned, trusted RPC endpoints over HTTPS; don't trust balances from an unknown RPC.
- Watch for clipboard-altering and process-injection behavior (Guardian monitors this).
- Back up seeds offline (metal/paper), in more than one place, tested for recovery.

## Incident response (if a key may be exposed)
1. Assume compromise of every key that touched the affected machine.
2. From a known-clean device, move funds to a freshly generated wallet immediately.
3. Revoke all outstanding token approvals for the old address.
4. Rotate related secrets/API keys; rebuild or reimage the suspect machine.
5. Write up what happened and save the lesson so the team hardens against it next time.

## Checklist to run before calling a wallet "done"
Keys from a CSPRNG and never logged/committed · signing is decoded and understood, no blind
sign · approvals are exact-amount and revocable · dependencies pinned and vetted · build
hash verifiable · hot/cold separation · offline backup + tested recovery · threat model
written down (attacks pack) · independent review of any contract.
