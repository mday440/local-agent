# Wallet recovery — read-only balance & address verification

Scope: confirm whether a candidate seed/path matches the user's OWN wallet by checking PUBLIC
addresses only. This never touches or transmits private keys, and it's the safe, online-OK part
of recovery (addresses and balances are public).

## The idea
A seed + derivation path produces a sequence of PUBLIC addresses. You can derive those public
addresses from a candidate WITHOUT exposing the private key, and then look them up on a block
explorer. If a derived address shows the balance/history the user expects, the candidate (seed
+ path + account) is correct — confirmed without ever putting a key online.

## How to verify
1. From a candidate seed+path, derive the first ~20 external and ~20 change public addresses
   (xpub-level derivation; use `bip_utils`/`bitcoinlib`/`eth-account`). Public derivation only —
   you do not need, and must not expose, the private keys to do this.
2. Look up those addresses read-only:
   - Bitcoin: **mempool.space** (or blockstream.info) — address page shows balance + tx history;
     their public APIs (e.g. `https://mempool.space/api/address/<addr>`) return it as JSON.
   - Ethereum: a public explorer / RPC for balance and nonce of the derived address.
   - For xpubs, an explorer that accepts an xpub can scan the whole account at once.
3. A match on expected balance/history confirms the seed, path and account type. No match across
   all standard paths means the seed candidate itself is still wrong — go back to triage.

## Keep it read-only and safe
- Only ever send PUBLIC addresses or an xpub to an explorer — never a seed, private key, WIF or
  passphrase. (An xpub reveals all your addresses to that explorer, a privacy trade-off; use a
  trusted explorer or your own node if that matters.)
- Verification is the one online-safe step. The moment you move from "is this the right wallet?"
  to actually controlling funds, follow the air-gap and move-to-fresh-wallet steps in the tools
  pack.
- Use this to rank candidates too: check the most likely candidate's addresses first so a
  correct guess is confirmed early instead of running the whole search.
