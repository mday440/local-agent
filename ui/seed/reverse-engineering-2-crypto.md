# Reverse engineering applied to crypto (for vetting and defense)

Same scope rule as the method pack: this is for auditing the user's own work and for
inspecting untrusted code BEFORE the user trusts it — not for attacking anyone or extracting
others' secrets.

## Inspect a smart contract before interacting with it
When the user is about to approve, swap on, or send funds to a contract:
1. Get the bytecode: `eth_getCode`. If source is verified on the explorer, read that; if not,
   treat unverified code as higher risk.
2. Decompile / analyze bytecode with open tools: **Panoramix**, **heimdall-rs**,
   `evmdasm`, Dedaub/ethervm-style decompilers. Recover the function selectors (4-byte) and
   see what external calls, `delegatecall`s, owner powers and transfer hooks exist.
3. Red flags to surface to the user: a hidden owner that can mint or pause; `delegatecall`
   to a mutable address (upgradeable rug); `transfer`/`transferFrom` that can revert or tax
   arbitrarily (honeypot); `setApprovalForAll`/allowance pulls; self-destruct; blacklist
   functions; fee that can be set to 100%.
4. Decode the exact call you're being asked to sign (`cast 4byte`/`cast calldata-decode`, or
   an ABI) and show the user the real effect before they approve.

## Verify a build matches its source (tamper check)
- Rebuild from source and compare hashes, or compare the shipped binary's disassembly
  against what the source should produce. Diff dependencies against the lockfile.
- For a downloaded wallet/tool: verify the publisher's signature and the checksum before
  running. A mismatch means do not run it.

## Analyze a suspicious token / airdrop
- Never visit its "claim" site or run its scripts. Inspect the contract statically as above
  in a throwaway environment. Confirm whether `approve`/`transfer` behave normally on a fork
  before the real wallet ever touches it.

## Debug your own wallet / crypto code
- Confirm the RNG path really reaches a CSPRNG (trace it) — a reversed build is how you prove
  there's no weak-seed or backdoor path.
- Verify key material is zeroized and never written to disk/log by watching file and memory
  activity in the sandbox.
- Check that signing uses the library you think it does (constants/symbols) and includes
  nonce/chainId/deadline where required.

## Firmware of the user's own hardware wallet
- `binwalk` to carve the image; identify the MCU/secure element; locate the crypto and
  key-handling routines to confirm the secret path stays inside the secure element and is
  never exposed over USB. This is for the user's own device, to validate its design.

## Hand-off pattern
Reverse engineering usually produces a verdict, not a fix. Code owns any fix; Security owns
the risk call; Guardian owns anything that touched the live machine. Save what you learn
(indicators, red flags, a safe/unsafe verdict) with add_knowledge so the team reuses it.
