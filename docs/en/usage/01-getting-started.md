# 01 Product Getting Started

## 1. What is XPN

XPN is an **offline software package build and deployment management tool** for Linux, C/C++, ROS 2 and embedded Linux software delivery scenarios. It solves the delivery problem after the software has already been built:

- Package source build results or prebuilt artifacts into deterministic offline packages (`.zxp`);
- Assemble multiple packages, exact dependencies, deployment contracts and profiles into self-contained offline media (`.xpse`);
- Verify media integrity/trust policy on the target machine, generate a deployment plan and install to a specified install root;
- Manage installation state, file ledger, ownership and operation history, supporting upgrade, downgrade, repair, remove, linear undo and integrity checks.

XPN is a single-binary offline CLI with no dependency on resident services, databases, networks or cloud accounts.

## 2. Problems it solves

| Problem | XPN's approach |
|---|---|
| Manual tarballs cannot express dependencies/permissions/configuration/provenance | `xpkg.json`, `zxp/4`, Contract, lock, profile pin down metadata and paths/permissions/digests |
| Target machine offline, dependency version drift | `index`/`resolve` pin exactly, `bundle` carries all packages and environment directories |
| Cannot confirm platform/dependencies/conflicts before install | `check`/`plan`/preflight/TrustGate verify before writing |
| State inconsistency after failure | transactions, backups, recovery, linear undo and history |
| Don't know which files are managed by whom | file-ledger + ownership index + `check --installed` |
| Untrusted deliverable provenance | external signature sidecar + TrustGate verification (verified whenever a signature exists; default policy `none`) |

## 3. Applicable and non-applicable scenarios

**Applicable**: offline Linux device software delivery; C/C++ libraries/executables/resource packages/meta packages; ROS 2 colcon artifacts; multiple versions coexisting (scope/build_id); dedicated install-root deployments requiring transactional installation/rollback/integrity.

**Not applicable / out of scope**: online OTA server, online repositories/automatic download, automatic `apt install`, device discovery/clustering/batch management, canary releases, health monitoring, A/B activation and automatic fallback, cross-compilation toolchains, C++ ABI/RPATH fixes, hooks sandbox, 3.x compatibility migration, native Windows support.

**Signature generation is out of product scope**: XPN does not provide `xpn sign`, private keys, signature generation or signing policy generation; this **does not equal removing Verify/TrustGate** — existing media/plan integrity, digests, path/type, member integrity and existing trust material verification are all retained.

## 4. Core workflow

```mermaid
flowchart LR
 A["source/external artifacts + xpkg.json"] --> B["pack → zxp/4"]
 B --> C["index → resolve → contract"]
 C --> D["bundle → xpse/4"]
 D --> E["verify (TrustGate)"]
 E --> F["deploy / plan + apply/install"]
 F --> G["installed-state / file-ledger / ownership / history"]
 G --> H["check / upgrade / remove / undo / history"]
```

1. **Build and media**: `create`/`bump` (optional) → `build` → `pack` → `index` → `resolve` → `contract` → `bundle`;
2. **Verify**: `verify` (media `scope=full`);
3. **Deploy**: one-click `deploy` (verify→plan→apply), or manual `unbundle` → `plan` → `apply`/`install`; `stage`/`strategy` are standalone workspace inspection/export and do not write state;
4. **Manage**: `check --installed`, `list`, `show`, `history list/show/diff`, `remove`, `undo`; upgrades/downgrades are completed by deploying `.xpse` of different versions.

## 5. Next steps

- Installation/build: [02-installation-and-build.md](02-installation-and-build.md)
- Command reference: [03-cli-reference.md](03-cli-reference.md)
- End-to-end tutorials: [04-end-to-end-tutorials.md](04-end-to-end-tutorials.md)
- Troubleshooting: [05-troubleshooting.md](05-troubleshooting.md)
