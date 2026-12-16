# Security review of Magnus Laser

Review date 2026-12-16 on the local `develop` checkout.

## Dependency inventory

The comparison used [OSV-Scanner 2.7.1 in offline mode](https://google.github.io/osv-scanner/usage/offline-mode/) on both the original and updated lockfiles, with the same public npm and crates.io databases. A separate local comparison of published version ranges returned the same counts. Counts are distinct advisory identifiers per file, preferring GHSA aliases. They include build tools, platform-specific packages and maintenance notices. The same advisory can appear in both Cargo files.

| Lockfile | Before | After | GHSA matches before and after |
| --- | ---: | ---: | ---: |
| `client/Magnus-Laser/package-lock.json` | 230 | 0 | 230 → 0 |
| `server/Cargo.lock` | 22 | 0 | 16 → 0 |
| `client/Magnus-Laser/src-tauri/Cargo.lock` | 42 | 0 | 21 → 0 |

This is a version comparison. It cannot establish runtime reachability or the alert status of the remote default branch. The private GitHub Security dashboard, code scanning and secret scanning results were unavailable.

## Desktop dependency fixes

Tauri 2.13.1 and tauri-build 2.8.1 require Rust 1.92 or newer. The client uses its own [Rust toolchain](../client/Magnus-Laser/rust-toolchain.toml). The standalone server can still be built with Rust 1.91.

- GTK 0.19 and WebKitGTK 3.1 now resolve to `glib 0.22.11`. This replaces the affected 0.18.5 release and is above the [first patched version for GHSA-wrw7-89jp-8q8g](https://rustsec.org/advisories/RUSTSEC-2024-0429.html).
- The desktop lockfile no longer includes the unmaintained [proc-macro-error](https://osv.dev/vulnerability/RUSTSEC-2024-0370) and [chrono](https://osv.dev/vulnerability/RUSTSEC-2026-0543) packages.

From `client/Magnus-Laser`, inspect the Linux dependency chain with `cargo tree --locked --manifest-path src-tauri/Cargo.toml --target x86_64-unknown-linux-gnu -i glib`.

## Repeat the audit

The [dependency review workflow](../.github/workflows/dependency-review.yml) checks the three lockfiles when they change and can also be started manually. It verifies the scanner's SHA-256, downloads the two public databases and scans locally on the runner. No project dependency list is uploaded to OSV. A finding fails the job. No advisory exclusions are configured.

## Deployment and data handling

- Upgrade the web frontend and companion service together. The host registration message now needs a single-use token and the public listener only serves signaling. The desktop app uses the same server library. See [the server guide](../server/README.md).
- Treat previous JSON exports as sensitive. They may contain configured AI credentials. Rotate any credentials distributed in backups or earlier frontend builds. New exports only include portable display settings, and restores preserve local keys. IndexedDB still stores credentials locally without application-level encryption.
- Session invitations grant access to shared board data. Only distribute them to trusted players. Display names do not prove identity. Start a new room to invalidate an invitation.
- Check the [repository security dashboard](https://github.com/Khr0mZ/cyber-manager/security) after merging into the default branch. No alerts were dismissed during this review.
