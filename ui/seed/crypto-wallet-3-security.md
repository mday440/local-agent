# Crypto wallet — security (the part that matters most)

A wallet that leaks keys is worse than useless. Treat key handling as the top priority.

## Never do
- Never store a private key or seed phrase in plaintext on disk, in logs, in a database, in source code, or in error messages.
- Never send keys, seeds or the decrypted key store over the network or to any tool/URL.
- Never commit a key store or `.env` with secrets to git.
- Never test with real mainnet funds; use testnets.

## Encrypt keys at rest
- Derive an encryption key from the user's password with a slow KDF: **scrypt** or **PBKDF2-HMAC-SHA256** (high iteration count) or **Argon2**.
- Encrypt the private key / seed with **AES-256-GCM** (authenticated encryption). Store salt, nonce and ciphertext; never the password.
- Ethereum's standard **keystore v3** JSON format does exactly this — you can follow it.

```python
import os, json
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.hazmat.primitives.kdf.scrypt import Scrypt

def encrypt_secret(secret: bytes, password: str) -> dict:
    salt = os.urandom(16)
    key = Scrypt(salt=salt, length=32, n=2**15, r=8, p=1).derive(password.encode())
    nonce = os.urandom(12)
    ct = AESGCM(key).encrypt(nonce, secret, None)
    return {"salt": salt.hex(), "nonce": nonce.hex(), "ct": ct.hex()}
```

## Operational security
- Keep the decrypted key in memory only as long as needed; avoid writing it anywhere.
- Lock the wallet (require the password) after use or a timeout.
- Confirm the destination address and amount with the user before signing.
- Back up = the seed phrase, written offline by the user. Make the user confirm they saved it.

## Threat model to design against
Malware reading files/clipboard, shoulder-surfing, a stolen laptop/drive, a compromised dependency, and the user losing their backup. Encryption at rest + an offline seed backup + address confirmation cover the common cases.
