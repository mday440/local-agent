# Cryptocurrency fundamentals (for wallet pros)

## Blockchains
- A blockchain is an append-only ledger replicated across nodes, agreed by consensus. Blocks batch transactions; each block references the previous block's hash (tamper-evident chain).
- **Consensus**: Proof of Work (Bitcoin — miners spend energy) vs Proof of Stake (Ethereum post-Merge — validators stake coins). Consensus decides which transactions are final and prevents double-spends.
- **Finality**: PoW is probabilistic (wait for N confirmations, ~6 for Bitcoin); PoS has faster/explicit finality. Wallets should wait for confirmations before treating funds as settled.

## Accounting models
- **UTXO (Bitcoin, Litecoin)**: balance = sum of Unspent Transaction Outputs you can unlock. A tx consumes whole UTXOs as inputs and creates new outputs; leftover goes to a change address. Fees = inputs − outputs.
- **Account/balance (Ethereum, most EVM chains)**: each account has a balance and a **nonce** (monotonic tx counter). A tx moves value and costs **gas** (gas used × gas price). Nonce must be exact and sequential.

## Networks and tokens
- **Mainnet** = real value. **Testnets** (Bitcoin testnet3/signet, Ethereum Sepolia/Holesky) = free test coins from faucets. Always develop and demo on testnet.
- **Native coin** (BTC, ETH) vs **tokens** (ERC-20 fungible, ERC-721/1155 NFTs) — tokens are smart-contract balances; sending them is a contract call (`transfer`), not a native transfer. A pro wallet handles both, plus **chain IDs** (EIP-155) to prevent replay across chains.
- **RPC/explorers**: wallets talk to a node via JSON-RPC (Ethereum) or to an Electrum/Esplora server (Bitcoin), or read-only via a block explorer API. Prefer the user's own node for privacy.

## Transaction lifecycle
build → sign (with the private key, offline if possible) → broadcast to the network → mempool → mined/validated into a block → confirmations. A wallet must estimate fees (too low = stuck tx; Ethereum uses EIP-1559 base + priority fee), set the right nonce/inputs, and let the user confirm destination + amount before signing.
