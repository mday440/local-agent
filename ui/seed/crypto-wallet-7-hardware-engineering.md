# Hardware wallet engineering (professional)

A real hardware wallet keeps the private key inside a device so the host computer never sees it; the device signs internally and only emits signatures.

## Core architecture
- **Secure Element (SE)**: a tamper-resistant chip (e.g. ST31/ST33, Microchip ATECC608, EAL5+/6+ certified) that stores the seed and performs key ops. The key is generated on-device and is non-extractable.
- **MCU + SE split** (Ledger model): a general MCU runs the UI/USB; the SE holds secrets and signs. Or a **single secure MCU** (Trezor uses a general MCU — cheaper, no SE, relies on PIN + passphrase + firmware).
- **Trusted display + buttons**: the device shows the destination address and amount on its OWN screen and requires a physical button press to approve. This defeats a compromised host swapping the address ("what you see is what you sign").

## Firmware
- Written in C or Rust for the microcontroller; minimal attack surface. Generates the seed with a hardware TRNG, implements BIP32/39/44, ECDSA/Schnorr/EdDSA signing on-device.
- **Secure boot**: firmware is signed by the vendor; the bootloader verifies the signature before running. **Firmware attestation** lets the device prove it runs genuine firmware.
- **PIN**: unlocks the device; stored/verified so it can't be brute-forced; too many wrong tries wipes the SE. Optional **BIP39 passphrase** ("25th word") creates hidden wallets.
- **Anti-tamper**: epoxy, mesh, voltage/clock/temperature glitch detection, side-channel (DPA) countermeasures so signing doesn't leak the key via power/EM.

## Host communication
- USB HID or WebUSB, or Bluetooth (encrypted channel), or fully **air-gapped via QR codes / microSD** (device never physically connects online). Transactions move as **PSBT** (Bitcoin) or signed-tx blobs.
- The host wallet builds the unsigned tx, sends it to the device, the device displays + signs, returns the signature; the host broadcasts.

## Supply chain & trust
- Tamper-evident packaging; the user initializes the device and generates their OWN seed (never use a pre-set seed card — that's a scam). Open-source firmware allows review. Reproducible builds let anyone verify the firmware binary.

## Honest scope note
A plain USB flash drive is storage, not a secure element — it has no on-device signing, no trusted display, no tamper resistance. Software on a USB stick is at best **cold storage** (encrypted keys used on an air-gapped PC), not a true hardware wallet. Building real hardware-wallet security means dedicated hardware + signed firmware, which is a hardware project, not a script. Tell the user this plainly rather than implying a USB stick equals a Ledger.
