# Lumen Community

Private staging snapshot of the Lumen Next client and local engine, derived from Build 51. This repository has its own history. It does not produce official Stable or Beta releases.

## Contents

- `app/` contains the Svelte UI, Tauri shell and native Android and iOS projects.
- `crates/lumen-engine/` runs local projects, coding agents, Prism and add-ons.
- `crates/lumen-proto/`, `lumen-client`, `lumen-relay-link`, `lumen-tls` and `lumen-update` implement the protocol, pairing, network clients and update verification.
- `crates/lumen-relay/` provides a [self-hosted transport](docs/RELAY.md).
- `cloud/` contains the scripts the app uses to set up user-provided machines.
- `fixtures/` holds test inputs. Tests that require private hosted services or release signing stay upstream.

Hosted accounts, billing, enterprise servers, managed bots, analytics collection, deployment and release signing are outside this repository. Teams stays disabled. Some clients and protocol types for hosted features remain so the app can compile. Those features may be unavailable.

## Prism

Prism has its own [private repository](https://github.com/nnxdot/prism) and command-line client. This checkout includes the harness and tool adapter from [Prism f2f2e54a](https://github.com/nnxdot/prism/tree/f2f2e54adc3455a8fbe446303d0b659698e68ae9) in `crates/lumen-engine/src/agents/harness/` and `crates/lumen-engine/src/tools/prism.rs`. Building Lumen requires no separate Prism checkout. When updating Prism, review both paths together and update this revision link.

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

The desktop preview uses a community app identifier and defaults to a separate engine data folder. Use a disposable development environment for testing. User-provided environment variables, installed agent CLIs, project directories and system integrations may still be shared. Mobile projects require separate platform setup and signing. No official signing credentials are supplied.

## Rights and reporting

This staging repository has no public software license yet. Keep it private. See [asset notices](ASSETS.md) for original branding and third-party content. Report sensitive issues privately to the maintainers. Do not include credentials, real chat exports, pairing codes or personal screenshots in reports.
