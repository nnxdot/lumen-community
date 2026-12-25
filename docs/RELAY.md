# Self-hosted relay

The relay forwards streams between paired clients and hosts. The engine and device authenticate each other. This transport has no hosted account service, database, billing, enterprise administration or push sender. It grants no hosted entitlements.

Build and test it with `cargo test --locked -p lumen-relay`. The `lumen-relay` binary defaults to loopback on port 47640. Use `cargo run --locked -p lumen-relay -- --help` for the supported options.

For remote access, restrict who can reach the listener. This edition has no account admission gate. Use a private network or an access-controlled proxy with WebSocket support. Use TLS for external connections. The relay can terminate TLS with `--tls-cert` and `--tls-key`. Keep private keys outside the checkout. Only trust forwarded addresses from a controlled proxy that overwrites that header. Set `--name` to the hostname used by hosts when a proxy changes the Host header.

The transport still verifies host proofs and applies connection and bandwidth limits. The health endpoint is `/healthz`. Use `--quiet` to suppress connection logs.
