# Crypto wallet — how to actually build one (Python)

Build and TEST on testnets with fake coins (Bitcoin testnet/signet, Ethereum Sepolia). Never use mainnet with real funds during development.

## Python dependencies (put these in requirements.txt and `pip install -r requirements.txt`)
This is why a wallet script fails with "No module named cryptography" / "No module named eth_account" — the packages aren't installed. Install them.

```
cryptography        # AES encryption of the key store, PBKDF2/scrypt
mnemonic            # BIP39 seed phrases
bip-utils           # BIP32/BIP44 HD derivation for many coins (or use the ones below)
eth-account         # Ethereum keys, addresses, signing
ecdsa               # low-level secp256k1 if needed
requests            # talk to a node / block explorer RPC
```
For Bitcoin specifically, `bitcoinlib` or `bip-utils` handle keys, addresses and transactions.

Always: create the requirements.txt, install it, then RUN the program and fix any import/runtime error before calling the build done.

## Generate a wallet (mnemonic → keys)
```python
from mnemonic import Mnemonic
from bip_utils import Bip39SeedGenerator, Bip44, Bip44Coins, Bip44Changes

mnemo = Mnemonic("english")
phrase = mnemo.generate(strength=128)        # 12 words (256 => 24 words)
seed = Bip39SeedGenerator(phrase).Generate() # optional passphrase arg

# Ethereum account 0, address 0
acct = (Bip44.FromSeed(seed, Bip44Coins.ETHEREUM)
        .Purpose().Coin().Account(0)
        .Change(Bip44Changes.CHAIN_EXT).AddressIndex(0))
priv = acct.PrivateKey().Raw().ToHex()
addr = acct.PublicKey().ToAddress()
```
Show the phrase to the user ONCE to back up; store only the encrypted key store on disk.

## Sign and send (Ethereum example)
```python
from eth_account import Account
from web3 import Web3            # pip install web3
w3 = Web3(Web3.HTTPProvider("https://sepolia.infura.io/v3/<key>"))
acct = Account.from_key(priv)
tx = {"to": to_addr, "value": w3.to_wei(0.001, "ether"),
      "gas": 21000, "maxFeePerGas": w3.to_wei(30,"gwei"),
      "maxPriorityFeePerGas": w3.to_wei(2,"gwei"),
      "nonce": w3.eth.get_transaction_count(acct.address),
      "chainId": 11155111}       # Sepolia
signed = acct.sign_transaction(tx)
w3.eth.send_raw_transaction(signed.rawTransaction)
```

## Transaction models
- **Bitcoin (UTXO)**: you spend unspent outputs; a tx has inputs (previous UTXOs you sign) and outputs; the difference is the miner fee; send change back to your own address.
- **Ethereum (account/nonce)**: each account has a balance and a nonce (counter); each tx needs the right nonce and a gas fee (gas limit × gas price).

## Minimum viable wallet CLI features
create (new seed), restore (from seed phrase), show address, show balance (query a node/explorer), send (build+sign+broadcast), and an encrypted key store with unlock by password.
