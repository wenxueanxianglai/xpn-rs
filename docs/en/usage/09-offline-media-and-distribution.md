# Documentation and deb Delivery Bundle

> Navigation: [User guide index](README.md) | This document explains how to package debs (amd64, optionally arm64) together with user documentation and schemas into a single delivery bundle and generate a source archive.

## 1. Building the deb

Run from the root of this repository (requires `cargo-deb` and `dpkg-deb`):

```bash
DEB_ARCHES=amd64 bash build_debs.sh
```

Artifacts:

```text
dist/xpn_4.0.0-1_amd64.deb
# arm64 is built only when the corresponding toolchain/cross-architecture environment is available (DEB_ARCHES=arm64 or "amd64 arm64")
```

To change the Debian revision:

```bash
DEB_REVISION=2 bash build_debs.sh
```

## 2. Assembling the delivery bundle and source archive

The following commands use only tools shipped with the system and files already present in the repository:

```bash
REL=/tmp/xpn-4.0.0-release
rm -rf "$REL" "$REL.tar.gz"
mkdir -p "$REL/debs"
cp README.md "$REL/"
cp -r docs "$REL/docs"
cp dist/xpn_4.0.0-1_*.deb "$REL/debs/"

(cd "$REL/debs" && sha256sum ./*.deb > SHA256SUMS)
tar -C /tmp -czf "$REL.tar.gz" "$(basename "$REL")"
sha256sum "$REL.tar.gz" > "$REL.tar.gz.sha256"
```

Directory structure (the contents of `docs/` follow the directories actually tracked by this repository):

```text
xpn-4.0.0-release/
├── README.md
├── debs/
│   ├── xpn_4.0.0-1_amd64.deb
│   └── SHA256SUMS
└── docs/
    ├── zh/usage/
    ├── en/usage/
    ├── schemas/
    └── examples/
```

The source archive is generated directly with `git archive HEAD` (contains only committed files, automatically excluding `target/` and uncommitted changes):

```bash
git status --short
git archive --format=tar.gz --prefix=xpn-4.0.0/ -o /tmp/xpn-4.0.0-source.tar.gz HEAD
sha256sum /tmp/xpn-4.0.0-source.tar.gz
```

## 3. Pre-delivery checks

```bash
REL=/tmp/xpn-4.0.0-release
tar -tzf "$REL.tar.gz" | head -40
rm -rf /tmp/xpn-release-check && mkdir -p /tmp/xpn-release-check
tar -xzf "$REL.tar.gz" -C /tmp/xpn-release-check
cd /tmp/xpn-release-check/xpn-4.0.0-release/debs
sha256sum -c SHA256SUMS
for deb in ./*.deb; do dpkg-deb -f "$deb" Package Version Architecture; done
```

Optional: check the arm64 binary with qemu on an amd64 host:

```bash
rm -rf /tmp/xpn-arm64-check
mkdir /tmp/xpn-arm64-check
dpkg-deb -x xpn_4.0.0-1_arm64.deb /tmp/xpn-arm64-check
qemu-aarch64-static -L /usr/aarch64-linux-gnu \
 /tmp/xpn-arm64-check/usr/bin/xpn --version
```

## 4. For recipients

```bash
# amd64
sudo dpkg -i debs/xpn_4.0.0-1_amd64.deb

# arm64 (if included in the delivery)
sudo dpkg -i debs/xpn_4.0.0-1_arm64.deb
```

The documentation entry points are `README.md` in the delivery bundle root, plus `docs/en/usage/README.md` (English) and `docs/zh/usage/README.md` (Chinese):

- First-time use: [01-getting-started.md](01-getting-started.md)
- Installation and building: [02-installation-and-build.md](02-installation-and-build.md)
- Complete command reference: [03-cli-reference.md](03-cli-reference.md)
- End-to-end tutorials (offline media, installation, upgrade, removal): [04-end-to-end-tutorials.md](04-end-to-end-tutorials.md)
- Authoring `xpkg.json`: [06-xpkg-authoring.md](06-xpkg-authoring.md)
- Integrating existing CMake/ROS 2 projects: [07-existing-projects.md](07-existing-projects.md)
- Protocol field constraints and schemas: [Schema directory reference](../../schemas/README.md)

## 5. Release artifact scope

The delivery bundle contains only:

- the built debs and their checksums;
- the committed `README.md` and full `docs/` directory (`zh/`, `en/`, `schemas/`, `examples/`) of this repository;
- the SHA-256 checksum of the final archive.

It does not include build cache directories such as `target/`, nor uncommitted working-tree changes. Before releasing, commit code and documentation changes to Git HEAD first, then run the build, packaging, and source-archive steps so that the delivered objects match Git HEAD.
