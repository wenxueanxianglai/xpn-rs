# XPN

> Language: [简体中文](README.zh-CN.md) · **English** · Documentation index: [docs/en/README.md](docs/en/README.md)

XPN is an **offline package build and deployment manager** for C/C++, ROS 2, and embedded Linux software delivery on Linux. It packages build outputs and their exact dependencies into portable offline media (`.xpse`), verifies integrity and existing signatures on the target host, builds a deployment plan, installs into a dedicated installation root, and manages installation state, file ledgers, file ownership, and operation history — supporting upgrade, downgrade, reinstall, removal, linear undo, and integrity checks.

Protocol: `xpn/4` · Binary: `xpn` · Single offline CLI, no daemon, database, network, or cloud account required.

## Platform and scope

- **Platform:** Linux x86_64 with glibc (verified on Ubuntu 22.04 and 24.04 amd64, dpkg 1.21.1 / 1.22.6). Native Windows/macOS and non-glibc targets are not supported.
- **In scope:** offline package build and media assembly, dependency resolution, deployment contracts and TrustGate verification, plan/deploy/install/remove/undo, installation state / file ledger / ownership / history, mixed tar and deb materialization, environment binding and prerequisites.
- **Out of scope:** online OTA servers, online package repositories or auto-download, automatic `apt install`, fleet management, canary rollouts, health monitoring, A/B activation and automatic rollback, cross-compilation toolchains, signing key management (`xpn sign` is intentionally not provided), and 3.x migration.
- `install_root=/` is rejected by design. Only one XPN write process may operate on a given installation root at a time.

## Install

### From crates.io

```bash
cargo install xpn --locked
xpn --version    # xpn 4.0.2
```

Toolchain verified with Rust 1.97.0 and 1.100.1 on Linux. Building from source only needs a standard Rust toolchain and a linker; dependencies are pure Rust / crates.io crates (no OpenSSL C library build).

### Debian package (.deb)

Prebuilt `.deb` packages are published with repository releases (built via `bash build_debs.sh` using `cargo-deb`):

```bash
sudo dpkg -i xpn_4.0.2-1_amd64.deb
xpn --version
```

### Runtime system tools

XPN does **not** install system dependencies automatically. Which tools are needed depends on the workflow and strategy:

| Tool | When needed |
|---|---|
| `dpkg`, `dpkg-deb`, `dpkg-query` | `deb` / hybrid materialization strategy |
| `tar` | `tar` strategy and backups |
| `gzip`, `sh` / `bash` | DEB construction and package maintainer / environment scripts |
| `gpg` or `minisign` | Verifying GPG or minisign signature sidecars (with a signature policy that requires them) |
| `cmake` or `colcon` + ROS 2 (e.g. Humble under `/opt/ros/<distro>`) | `xpn build` for CMake or ROS 2 projects |
| `git` | Project creation (`xpn create` unless `--no_git`) and git metadata probes |
| `ldconfig`, `ldd`, `timeout`, `date` | Deployment linking checks, command timeouts, timestamps |
| `dot` (Graphviz) | Optional PNG dependency graph rendering |

XPN reads system configuration from `/etc/os-release` and stores trust/state data by default under `/etc/xpn/trust.json` and `/var/lib/xpn` (overridable via environment variables below).

## Quick start

```bash
xpn create --name demo --project_type resource --no_git --out ./demo
xpn build --in ./demo
xpn pack --in ./demo --out ./media/dist --arch amd64
xpn index --in ./media/dist --release_name demo --release_version 0.1.0 --release_codename dev
xpn resolve --in ./media
xpn contract --in ./media --deployment_id demo-app --profile_mode builtin --out ./media/contract.json
xpn bundle --in ./media --profile_mode builtin --out ./out/demo.xpse
xpn verify --in ./out/demo.xpse --json
xpn deploy --in ./out/demo.xpse --install_root ./installed
xpn check --installed --install_root ./installed --json
xpn history list --install_root ./installed --json
```

Run `xpn --help` or `xpn <command> --help` for all 26 commands and flags. Command envelopes and schemas follow protocol `xpn/4` (43 JSON Schemas).

## Environment variables

| Variable | Purpose | Default |
|---|---|---|
| `XPN_TRUST` | Trust policy file path | `/etc/xpn/trust.json` |
| `XPN_STATE_DIR` | Global state directory | `/var/lib/xpn` |
| `XPN_KEYRING` | GPG keyring path used for signature verification | — |
| `XPN_PUBLIC_KEY` | minisign public key for signature verification | — |
| `XPN_DPKG_ADMINDIR` | Override `dpkg` admin directory | system default |
| `XPN_LANG` | Explicit human-facing message language override (`en` or `zh`). When unset, messages use Chinese if the locale (`LC_ALL` → `LC_MESSAGES` → `LANG`) is Chinese (`zh*`), otherwise English (including `C`/`POSIX` neutral locales). Applies to console logs/prints, `--help` text, and error `message` fields; protocol `code`, enum values, and JSON structure stay unchanged | auto (`en` by default) |

## Documentation

Run `xpn --help` or `xpn <command> --help` for the full CLI reference (26 commands).

- [English documentation index](docs/en/README.md) / [English usage guide](docs/en/usage/README.md) — installation, 26-command CLI reference, end-to-end tutorials, `xpkg`/`xprofile` authoring, offline media, troubleshooting
- [中文 README](README.zh-CN.md) / [中文文档索引](docs/zh/README.md) / [中文使用文档](docs/zh/usage/README.md) — Chinese README and user guide
- [JSON Schemas (`xpn/4`)](docs/schemas/README.md) — protocol JSON Schemas (bilingual README)
- [xpkg configuration examples](docs/examples/xpkg/README.md) — CMake / ROS 2 / resource package metadata examples (bilingual README)

Machine-readable assets embedded in the crate:

- `assets/command.v4.schema.json` — JSON Schema for the command JSON envelope (protocol `xpn/4`)
- `assets/command-record.v4.schema.json` — JSON Schema for L1 `command.json` command records
- `assets/installed-state.v4.schema.json` — JSON Schema for 8-key `installed.json` three-table state
- `assets/history-list.v4.schema.json` — JSON Schema for `history list` envelopes (L1 and `--actions`)
- `assets/environments.v4.schema.json` — JSON Schema for `environments` envelopes and definitions
- `assets/commands/*.json` — default command JSON examples (`build`, `pack`, `index`, `resolve`, `bundle`, `install`)
- `assets/xprofile.json` — built-in default deployment profile (embedded at compile time)

## License

Licensed under either of the Apache License, Version 2.0 (`LICENSE-APACHE`) or the MIT license (`LICENSE-MIT`), at your option.

Third-party license texts are collected in `THIRD_PARTY_NOTICES`.
