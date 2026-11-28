# Local Testnet4 on macOS

Mainnet and Testnet4 are separate Bitcoin Core processes and data directories. Groot does not start Testnet4 via its Mainnet managed-node service.

Start the existing local Testnet4 node:

```sh
bitcoind -testnet4 -daemon -server=1 -disablewallet=1 -nosettings -rpcport=48332 -port=48333 -bind=127.0.0.1:48333 -rpcbind=127.0.0.1 -rpcallowip=127.0.0.1
```

Check progress:

```sh
bitcoin-cli -testnet4 getblockchaininfo
bitcoin-cli -testnet4 getconnectioncount
```

Wait for `initialblockdownload` to become `false` before relying on wallet sync. On this Mac, the existing configuration prunes chain data to roughly 10 GB. Testnet4 has a separate `testnet4` subdirectory under `~/Library/Application Support/Bitcoin`. The running Mainnet node uses RPC 8332 and remains separate.

In the accepted desktop Mac build, select **Testnet4 → Settings → Bitcoin Core node → This Mac → Automatic (this Mac)**. Enter the wallet's app PIN/passphrase and choose **Save & test**. Rust reads Core's standard local Testnet4 cookie; do not find, copy or paste RPC credentials. The standard endpoint is fixed to `http://127.0.0.1:48332` in automatic mode. Starting Core and saving the wallet connection remain separate actions.

For a custom Core data directory or port, explicitly choose **Username and password** and use an existing dedicated RPC credential. Mainnet, Signet, mobile and other desktop platforms keep their existing authentication rules. Never put credentials in a URL, logs or public configuration. Existing saved manual connections are not silently converted; choose This Mac or change authentication explicitly. See ADR 0125 and the [minimal Miniscript check](miniscript-desktop-quick-check.md).

Historically, the local RC7 rehearsal copied cookie credentials into the manual form. That recorded source had no automatic Testnet4 support. Do not repeat that workaround in the current macOS flow: new clients read the current cookie after Core restarts.

A pruned node cannot scan from genesis. Use a birthday known to precede this wallet's possible payments and later than the retained prune height, or use an archival node. A profile creation date alone does not establish the birthday of a restored wallet. Never move the birthday forward merely to suppress a pruning error.

Stop only Testnet4:

```sh
bitcoin-cli -testnet4 stop
```

The iPhone cannot reach the Mac's `127.0.0.1`. Phone wallet sync needs a separately configured trusted remote Core endpoint over HTTPS. QR pairing/signature exchange works offline and remains separate mobile work. Tor is retired from this desktop candidate. Do not expose Core RPC directly to the internet or disable transport checks.

Observed 2026-10-19: Mainnet was running and Testnet4 was stopped. Starting the command above opened local RPC successfully; Testnet4 connected to peers, discovered headers and began downloading blocks. This is local node evidence, not completed mobile sync or funded hardware certification.
