# Contributing to Lumen Community

Use the [local checks](README.md#local-checks) in a disposable environment with sample data. Start a focused branch, explain the change and include a regression test. Record which platforms you checked. For changes to the user interface, test a narrow phone and a desktop with light and dark themes. Only include mock screenshots with synthetic data.

Keep hosted infrastructure, production credentials, signing files, private history and personal machine information out of patches. Avoid proprietary assets. Include provenance and license notices for third-party additions. Use the [private reporting instructions](SECURITY.md) for sensitive issues.

Contribute original Community code under AGPL-3.0-only. Propose changes to the embedded Prism paths in its own repository under Apache-2.0 first. Update both paths, compare them with Prism's verification command, update the revision in README.md and run the embedded harness tests.

```sh
cargo test --locked -p lumen-engine --lib agents::harness::
```

The manual **Native checks** workflow builds and tests on Linux, Windows and macOS. It does not publish artifacts or run on incoming pull requests.
