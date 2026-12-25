<p align="center">
  <img src="docs/art/lakeside.webp" width="100%" alt="A watercolor of a lakeside studio at sunrise, with a red canoe and lights on the far shore.">
</p>

<h1 align="center">Lumen Community</h1>
<p align="center"><strong>Your agents and computers in one place.</strong></p>
<p align="center">
  <a href="#try-the-interface">Preview</a> &nbsp;·&nbsp;
  <a href="#build-for-desktop">Build</a> &nbsp;·&nbsp;
  <a href="docs/RELAY.md">Relay</a> &nbsp;·&nbsp;
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

Start a change with Codex on your desktop, ask Claude Code for a second opinion, then check the diff from your phone. You choose which agent runs and which computer holds the project.

## Try the interface

Explore the Inbox, open a conversation and try the project tools with sample data. From the repository root, use a current Node.js LTS release and npm.

```sh
cd app
npm ci
npm run dev
```

Open the local address printed by Vite. The browser preview uses a simulated engine. For real projects and installed agents, build the desktop app.

## Build for desktop

Install stable Rust, CMake, Clang and the [Tauri prerequisites for your system](https://v2.tauri.app/start/prerequisites/). After installing the app dependencies above, run this from the repository root.

```sh
node scripts/desktop.mjs
```

The script fetches a pinned Cua Driver, checks its checksum and compiles the engine and desktop shell. It prints the executable path. You control when to launch it. Mobile builds require separate platform setup and signing.

> [!TIP]
> Install Community at both ends when pairing devices. Community opens `lumen-community://` links and keeps its engine data in a separate `LumenCommunity` folder. Official Lumen pairing links stay with the official app.

## Explore the workspace

| Start with | What you can do |
| --- | --- |
| **Agents** | Choose an installed agent or use [Prism](https://github.com/nnxdot/prism) with a local or hosted model. |
| **Inbox** | Follow conversations across linked computers and respond when a task needs a decision. |
| **Preview** | Inspect a running project, select an element and send feedback to an agent. |
| **Relay** | Run the [self-hosted transport](docs/RELAY.md) to connect your own machines. |

### What Community includes

This edition follows Lumen Next Build 51 and has its own history and release settings. It includes the client, local engine and relay transport. Hosted accounts, billing, enterprise servers, managed bots, analytics collection services, deployment and signing infrastructure stay outside this repository. Teams is disabled. Some hosted features still have client code but require a service to work.

<details>
<summary><strong>Data folders, service settings and network access</strong></summary>

The application ID is `fyi.nnx.lumen.community`. Use an isolated development environment for testing. Project files, installed agent CLIs, environment variables and system integrations can still be shared with other apps.

- Set `LUMEN_COMMUNITY_HOME` to choose an engine data folder or `LUMEN_COMMUNITY_ENGINE` for an explicit engine path.
- Port and bind overrides use the same `LUMEN_COMMUNITY_` prefix.
- Account services, updates, feedback and analytics have no built-in production destination. Custom builds can set `LUMEN_COMMUNITY_ACCOUNT_SERVICE` and `LUMEN_COMMUNITY_UPDATE_URL` at runtime or build time.
- Update verification keys, feedback and analytics URLs are build-time settings. The desktop preview script clears these settings during compilation. Runtime overrides, model providers and external tools can still connect to the network.

</details>

<details>
<summary><strong>Source map and embedded Prism revision</strong></summary>

- [App](app/) contains the Svelte interface, Tauri shell and Android and iOS projects.
- [Engine](crates/lumen-engine/) runs projects, coding agents and add-ons.
- [Protocol](crates/lumen-proto/), [client](crates/lumen-client/), [relay link](crates/lumen-relay-link/), [TLS](crates/lumen-tls/) and [updater](crates/lumen-update/) handle connections and updates.
- [Cloud scripts](cloud/) prepare user-provided machines. [Fixtures](fixtures/) hold test inputs.

Community includes the [harness](crates/lumen-engine/src/agents/harness/) and [tool adapter](crates/lumen-engine/src/tools/prism.rs) from [Prism e7f4ad4a](https://github.com/nnxdot/prism/tree/e7f4ad4a702e19a1def9606e5126d0c64d978f8f). You can build Community from this checkout alone. Keep the two paths and this revision link together when updating Prism.

</details>

<details>
<summary><strong>Run the local checks</strong></summary>

```sh
cd app
npm ci
npm run check
npm test
npm run build
cd ..
cargo check --locked --tests
cargo test --locked -p lumen-relay -p lumen-proto -p lumen-client -p lumen-update
cargo test --locked -p lumen-engine --lib agents::harness::
```

</details>

## License

Community software and the combined application use [AGPL-3.0-only](LICENSE). The embedded Prism sources retain [Apache-2.0](crates/lumen-engine/PRISM-LICENSE). Lumen branding and original artwork are reserved separately. Read the [asset and third-party notices](ASSETS.md) before redistribution.

[Contributing](CONTRIBUTING.md) · [Report a security issue privately](SECURITY.md)
