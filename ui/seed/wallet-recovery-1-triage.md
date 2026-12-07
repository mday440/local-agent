# Wallet recovery — triage & standard diagnostics

## Scope (read first)
This is for recovering the USER'S OWN wallet — a seed or password they once had and have
lost or partly forgotten, or their own backup/keystore file. Recovery works because the
owner supplies what they remember; it is not a way into a wallet you don't own. Do NOT help
access, guess into, or "recover" anyone else's wallet, and do not do blind/mass brute-forcing
of an unknown seed or password (that is both infeasible and not what recovery is). If a
request isn't clearly the user's own wallet, stop and ask.

## First: classify the problem
Before trying anything, work out WHICH problem it is — the fix differs completely:
- **Missing/uncertain word(s)** in a seed phrase.
- **Scrambled word order** (words known, order lost).
- **Wrong/forgotten BIP-39 passphrase** (the "25th word") — the seed is correct but a
  passphrase was added.
- **Encrypted wallet file** (wallet.dat, keystore JSON, Electrum) with a forgotten password.
- **Right seed, wrong derivation path / address type** — funds "missing" but actually under
  a path/account the wallet isn't showing.
Ask the user what they still have and remember, and record it precisely.

## Seed-phrase checks
- **Length**: valid BIP-39 mnemonics are 12, 15, 18, 21 or 24 words (most wallets use 12 or
  24). An odd count means a missing or extra word.
- **Wordlist**: every word must be in the BIP-39 English wordlist (2048 words). Flag any word
  not on it — it's a typo or a misremembered word; the first 4 letters uniquely identify each
  BIP-39 word, which helps correct it.
- **Checksum**: the last word encodes a checksum over the others, so a random guess for a
  missing word usually fails the checksum — only a small set of candidate last words are
  valid. Use this to shrink the search dramatically.

## Derivation paths to try (same seed, different accounts)
If the seed is right but no balance shows, the wallet is probably looking at the wrong path.
Check the standards:
- **BIP-44** (legacy, P2PKH): `m/44'/<coin>'/0'/0/x` — addresses start `1...` (BTC).
- **BIP-49** (nested SegWit, P2SH-P2WPKH): `m/49'/<coin>'/0'/0/x` — `3...`.
- **BIP-84** (native SegWit, bech32 P2WPKH): `m/84'/<coin>'/0'/0/x` — `bc1q...`.
- **BIP-86** (Taproot): `m/86'/<coin>'/0'/0/x` — `bc1p...`.
- coin type: BTC=0, ETH=60 (ETH uses `m/44'/60'/0'/0/x`). Also try the first few accounts
  (`0'`, `1'`, `2'`) and both the external (`/0/`) and change (`/1/`) chains.
Derive the first ~20 addresses per path and check them read-only (see the verification pack).

## What to gather from the user
Known words and their rough positions; anything about a passphrase (did they add one? length,
theme?); the wallet software used (Electrum, MetaMask, Ledger Live, Trezor, Exodus…); the coin;
roughly when it was set up (narrows address types); and any files/backups they still have.
Write it all down — recovery is constraint-solving, and every remembered detail shrinks the work.
