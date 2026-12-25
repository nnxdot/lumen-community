# Lumen Community

Lumen Community brings coding agents, project tools and linked computers together. This edition contains the Lumen Next client and local engine derived from Build 51. It has its own history and release settings. It does not produce official Lumen Stable or Beta builds.

## Contents

- `app/` contains the Svelte UI, Tauri shell and native Android and iOS projects.
- `crates/lumen-engine/` runs local projects, coding agents, Prism and add-ons.
- `crates/lumen-proto/`, `lumen-client`, `lumen-relay-link`, `lumen-tls` and `lumen-update` implement the protocol, pairing, network clients and update verification.
- `crates/lumen-relay/` provides a [self-hosted transport](docs/RELAY.md).
- `cloud/` contains the scripts the app uses to set up user-provided machines.
- `fixtures/` holds test inputs. Tests that require private hosted services or release signing stay upstream.

Hosted accounts, billing, enterprise servers, managed bots, analytics collection, deployment and release signing are outside this repository. Teams stays disabled. Some clients and protocol types for hosted features remain so the app can compile. Those features may be unavailable.

## Prism

Prism has its own [repository](https://github.com/nnxdot/prism) and command-line client. This checkout includes the harness and tool adapter from [Prism e7f4ad4a](https://github.com/nnxdot/prism/tree/e7f4ad4a702e19a1def9606e5126d0c64d978f8f) in `crates/lumen-engine/src/agents/harness/` and `crates/lumen-engine/src/tools/prism.rs`. Building Lumen requires no separate Prism checkout. When updating Prism, review both paths together and update this revision link.

## Local checks

Use stable Rust, a current Node.js LTS with npm and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/). The native engine also needs CMake and Clang for its bundled speech dependency.

```sh
cd app
npm ci
npm run check
npm test
npm run build
cd ..
cargo check --locked --tests
cargo test --locked -p lumen-relay -p lumen-proto -p lumen-client -p lumen-update
```

For the browser UI with sample data, use `npm run dev` in `app/`. To compile a local desktop preview from the repository root after installing npm dependencies, use `node scripts/desktop.mjs`. It stages a pinned, checksum-verified Cua Driver and builds the engine and shell. It does not run the app, create installers, sign releases or publish updates.

The engine defaults to a separate `LumenCommunity` data folder. Use `LUMEN_COMMUNITY_HOME` to override it. The shell uses `LUMEN_COMMUNITY_ENGINE` for an explicit engine path. Port and bind overrides also use the `LUMEN_COMMUNITY_` prefix. Use a disposable development environment for testing. User-provided environment variables, installed agent CLIs, project directories and system integrations may still be shared. Mobile projects require separate platform setup and signing. No official signing credentials are supplied.

## Community defaults

Use Community builds at both ends of pairing. The native app ID is `fyi.nnx.lumen.community`. Pairing codes, prompt links and shortcuts use `lumen-community://`. Official Lumen links and the official web pairing route do not pair a Community client.

Account services, update sources, feedback and analytics have no built-in production destination. Custom builds can supply `LUMEN_COMMUNITY_ACCOUNT_SERVICE` and `LUMEN_COMMUNITY_UPDATE_URL` at build time or runtime. Update verification keys, feedback and analytics URLs are build-time settings under the same prefix. The desktop preview script clears these settings during compilation. Runtime overrides, user-selected model providers and external development tools can still connect to the network.

## License and contributions

Original Community software is licensed under [AGPL-3.0-only](LICENSE). The embedded Prism sources under `crates/lumen-engine/src/agents/harness/` and `crates/lumen-engine/src/tools/prism.rs` retain their [Apache-2.0 license](crates/lumen-engine/PRISM-LICENSE). The combined Community application is distributed under AGPL-3.0-only.

Lumen branding and original artwork are reserved separately. Review [assets and third-party notices](ASSETS.md) before redistribution. See [contributing](CONTRIBUTING.md) and [private reporting](SECURITY.md).
