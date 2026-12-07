# Hardware / USB crypto wallet — specifics

A "hardware wallet on a USB drive" means the keys are generated and used on a device that stays offline, and only signed transactions leave it. A plain USB stick is NOT a secure element, so be honest about the security level: storing an encrypted key store on a USB drive is a *cold storage* wallet, not a tamper-proof hardware wallet like a Ledger/Trezor (those use a dedicated secure-element chip).

## Realistic USB cold-wallet design
- Generate the seed on an offline machine; write only the **encrypted** key store to the USB drive.
- The USB holds: the encrypted key store, the wallet app/CLI, and a README. It must NOT hold the plaintext key or the seed phrase.
- To send funds: plug in the USB on an offline (air-gapped) machine, unlock with the password, build and sign the transaction there, save the **signed transaction** to a file, then broadcast that file from an online machine. Keys never touch the online machine.
- The seed phrase is backed up on paper by the user, separately from the USB.

## If targeting real hardware-wallet security
- A true hardware wallet needs a **secure element** (e.g. ST31/ATECC) that stores the seed and signs internally; the host never sees the private key.
- The device shows the address/amount on its own screen for the user to confirm (prevents a compromised host from swapping the address).
- Firmware is signed and verified on boot; a PIN unlocks the device; too many wrong PINs wipes it.
- These require dedicated hardware and firmware (C/Rust on the microcontroller) — far beyond a USB-stick script. State this limit clearly to the user instead of pretending a USB stick is a secure element.

## Build target note
When the mission says to build "on D:" (the USB drive), create the wallet files on D:\ using full paths (D:\\Wallet\\...), with the encrypted key store and a README there — not in the app workspace on C:.
