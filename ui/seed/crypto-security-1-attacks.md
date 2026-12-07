# Crypto attacks: how they work (so you can prevent them)

This is defensive knowledge for protecting the user's own wallets, funds, code and
machine. Understand each attack well enough to design against it. Nothing here is for
attacking other people or systems — it exists to stop these from happening to the user.

## Where funds actually get stolen
Most losses are NOT broken cryptography. They are stolen keys, tricked signatures, and
malicious code. Design around these first.

### 1. Key / seed theft
- **Infostealer malware** (clipboard hijackers, Redline/Lumma-style stealers) scans disk,
  browser storage and memory for seed phrases, keystore files and wallet data.
- **Clipboard swapping**: malware replaces a copied destination address with the
  attacker's. The user pastes it and sends funds to the wrong place.
- **Fake wallet apps / malicious browser extensions** that exfiltrate the seed on import.
- **Seed entered or stored digitally**: screenshots, notes apps, cloud backups, email.

### 2. Signature / approval abuse (you keep your key, but authorize theft)
- **Wallet drainers**: a malicious dApp asks you to sign a transaction or message that,
  once signed, moves your tokens or grants spending rights. The site looks legitimate.
- **Unlimited ERC-20 `approve`**: granting a contract an unlimited allowance; a malicious
  or later-compromised contract then `transferFrom`s everything.
- **`permit` / `permit2` / EIP-2612 signatures**: an off-chain signature that authorizes a
  transfer. Victims think "signing a message is harmless" — it is not.
- **`setApprovalForAll`** for NFTs: one signature hands over a whole collection.
- **Blind signing** on hardware wallets: approving an opaque payload you can't read.
- **Address poisoning**: attacker sends a $0 transfer from a look-alike address so it
  appears in your history; you later copy it as the destination.

### 3. Smart-contract exploits (relevant when you write or interact with contracts)
- **Reentrancy**: a called contract calls back in before state is updated (the classic DAO
  bug). Prevented by checks-effects-interactions and reentrancy guards.
- **Integer overflow/underflow**: unchecked math (pre-Solidity 0.8 or in `unchecked{}`).
- **Access control gaps**: missing `onlyOwner`, unprotected `init`, public `selfdestruct`.
- **Oracle / price manipulation**: flash-loan-driven price moves against a spot-price oracle.
- **Signature replay**: a valid signature reused on another chain or a second time (no
  nonce / no `chainId` in the signed data).
- **Front-running / MEV**: your pending transaction is observed and exploited in the mempool.

### 4. Supply-chain and dev-machine attacks (directly relevant to building a wallet)
- **Malicious dependencies**: a typosquatted or hijacked npm/pip package that steals keys or
  env vars at install or runtime (e.g. the event-stream and ua-parser-js incidents).
- **Compromised build/release**: a tampered binary or installer that differs from source.
- **Leaked secrets**: private keys, mnemonics or API keys committed to git or pasted into
  logs, issues or a model prompt.
- **Malicious "test" contracts/tokens**: an airdropped token whose `transfer` reverts or
  whose contract drains on approval.

### 5. Network / endpoint
- **Phishing**: fake exchange/wallet login pages; fake "support" asking for the seed.
- **Fake RPC endpoints** that lie about balances or swap transaction data.
- **Man-in-the-middle** on an untrusted network altering an unverified download.

## The one rule that prevents most of it
A private key or seed that has only ever existed offline, and a signature the user actually
understood before approving, defeats the majority of real-world crypto theft. Everything in
the prevention pack builds on that.
