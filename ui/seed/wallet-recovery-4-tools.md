# Wallet recovery — offline tool orchestration

Scope: run recovery for the USER'S OWN wallet, offline, with their own fragments. The air-gap
rule below is not optional — the moment real key material or candidates are involved, the
machine goes offline.

## The air-gap workflow (do this in order)
1. Do all triage, discovery and candidate modeling first (earlier packs) — while still online
   is fine, as long as no real seed/key/password is entered anywhere.
2. Prepare the tool and inputs (install the tool, write the token file / mask / config,
   stage a COPY of the wallet or keystore).
3. **Disconnect from the internet** (unplug/disable Wi-Fi) before entering or testing any real
   seed, passphrase, private key or keystore password.
4. Run the recovery offline. Verify a hit's address read-only only AFTER, or on a separate
   clean device (see the verification pack) — never by pasting the key online.
5. When done, move the recovered funds to a fresh wallet (the old secret is now exposed on a
   general-purpose machine), then securely wipe working copies.

## Established tools (open source, for self-recovery)
- **BTCRecover** (`btcrecover.py` and `seedrecover.py`): the standard. `seedrecover.py` fixes
  seed problems — missing/extra words, wrong word, scrambled order, wrong passphrase, wrong
  derivation path — by trying constrained variations. `btcrecover.py` recovers wallet/keystore
  **passwords** using a token file + typo/mask rules. Supports Bitcoin Core, Electrum,
  MetaMask/Ethereum keystores, Blockchain.com, and more.
- **Custom Python**: for an unusual wallet, use `bip_utils` / `mnemonic` / `bitcoinlib` /
  `eth-account` to derive addresses from candidate seeds+paths and compare against a known
  address. Write it to a file and run it (never multi-line through `python -c`).

## What the agent produces
Generate the exact commands and the config/token/mask files for the user to run — e.g. the
`seedrecover.py` invocation with the known words and positions, or a `btcrecover.py` token
file plus the `--typos`/`--mask` flags that match the modeled pattern, or a small Python script
that enumerates the bounded candidate set and checks derived addresses. Explain each flag.
Check with `dev_env`/install what's missing (clone BTCRecover, `pip install` its requirements).

## Rules
- Only the user's own wallet; only their own remembered fragments. No mass/blind brute force.
- Never enter real secrets while online; never send seeds, keys, candidates or keystores off
  the machine or into any online service or prompt.
- Estimate runtime before launching; if the keyspace is hopeless, tighten the model with the
  user rather than starting a run that can't finish.
