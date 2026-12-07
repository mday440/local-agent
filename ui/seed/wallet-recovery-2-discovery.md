# Wallet recovery — local file & clue discovery

Scope: search the user's OWN machines, drives and backups for their OWN wallet data. Read-only
discovery — copy findings out, never modify originals. Not for searching anyone else's files.

## What you're looking for
- **Wallet files**: `wallet.dat` (Bitcoin Core), `*.json` keystore (Ethereum/UTC files,
  MetaMask vault), `default_wallet` / `*.electrum` (Electrum), Exodus/Atomic data dirs,
  `*.kdbx` (if they stored a seed in KeePass), `*.wallet`, `electrum-ltc`, Armory `.wallet`.
- **Seed/password notes**: `.txt`, `.md`, `.rtf`, `.docx`, `.pdf`, screenshots/photos of a
  phrase, a `.png`/`.jpg` of a paper backup, printed metal-backup photos.
- **Partial backups**: old exports, `backup`, `seed`, `recovery`, `phrase`, `mnemonic`,
  `private`, `keystore`, `UTC--` filename fragments.

## Where to look
- Default wallet dirs: `%APPDATA%` (Windows) for Bitcoin, Electrum, Exodus, MetaMask
  (browser extension storage under the Chrome/Brave profile `Local Extension Settings`),
  Ledger Live, Atomic; the user's Documents, Desktop, Downloads; old external/USB drives and
  disk images; cloud-sync folders (Dropbox/Drive/OneDrive) they used at the time; email
  exports; password-manager exports.
- Browser extension vaults: MetaMask's encrypted vault lives in the extension's LevelDB; copy
  the folder read-only and work on the copy.

## How to search (read-only)
- Use list_dir + search_files to sweep folders for the filenames and extensions above.
- Grep text files for markers: BIP-39 words appearing 12/24 in a row, `0x` + 64 hex (a raw
  private key), `xprv`/`xpub`/`zprv`/`ypub` (extended keys), `-----BEGIN`, `"crypto"` +
  `"ciphertext"` (keystore JSON), `KdfParams`, `"cipher":"aes-128-ctr"`.
- For images of a paper backup, use look_at_image to read the phrase off the photo.
- Note **naming habits**: how the user names files, folders and accounts. People reuse the
  same words/dates/patterns — those feed the passphrase-modeling pack.

## Handling
- Always copy a found wallet/keystore to a working folder and operate on the COPY; never edit
  the original. Keep an inventory (path, type, date, what it likely is).
- The moment anything containing a live seed or private key is found, treat the machine as
  needing to be offline for the key-handling steps (see the tools pack). Don't paste a seed or
  private key into any online tool, prompt or log.
- Report what was found and where, and hand the actual key-handling / scripting to the offline
  workflow.
