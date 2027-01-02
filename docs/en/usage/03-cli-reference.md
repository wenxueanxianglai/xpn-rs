# xpn 4.0.0 Command Reference

> Navigation: [User guide entry](README.md) | This document is the **single authority for CLI parameters, defaults, constraints and exit codes**.
> The current command surface is **26 leaf public operation entries**; product version `4.0.0`, protocol `xpn/4`.
> For command semantics and interface error descriptions see Section 1 of this document and [10-command-json-and-automation.md](10-command-json-and-automation.md);
> For the machine-readable Command JSON contract see [`schemas/command.v4.schema.json`](../../schemas/command.v4.schema.json).
> Parameters and defaults in this document follow the real `xpn <command> --help` / `--print_default_json` / `--print_effective_json`.

## 1. Common parameters and exit codes

All commands support:

| Parameter | Effect |
|---|---|
| `--json` | stdout outputs only one complete JSON document; logs and error JSON are written to stderr |
| `-v/--verbose` | Output actual paths, external commands, effective parameters (stderr) |
| `--debug` | verbose + error location information (stderr) |
| `--load FILE` | Read all business parameters from a flat Command JSON; mutually exclusive with all business parameters and print parameters |
| `--print_default_json` | Output the Raw default template without executing |
| `--print_effective_json` | Output the frozen complete parameters without executing |
| `--effective` | In Command JSON, indicates the input has been frozen (Effective); automatically set to true when the CLI outputs frozen parameters |

Exit codes: `0` success/idempotent skip/read-only check passed; `1` business failure; `2` parameter or Command JSON error.
All JSON documents use `spec: "xpn/4"`. Error envelope fields: `spec`, `type=error`, `code`, `category`, `command`, `field`, `message`, `retryable`.

## 2. Project and build (4)

### create

Generate a project skeleton.

- `--name <name>` (required; starts with a lowercase letter/digit, may contain `._-`; the `--out` directory name must match name)
- `--out <dir>` (default `<cwd>/<name>`)
- `--project_type shared_library|static_library|executable|ros|resource|meta` (default `shared_library`)
- `--codename <name>` (default `dev`)
- `--no_git` (do not run `git init`/`git add`)
- Output: project directory; `--json` outputs `type=create-result`.

### bump

Update the project version.

- `--in <project>` (default cwd)
- `--part patch|minor|major` and `--set <x.y.z>` are mutually exclusive; if neither is specified, the default is `part=patch`
- Output: `--json` outputs `type=bump-result`; also backs up/restores xpkg and ROS `package.xml`.

### build

Compile the project into the stage tree.

- `--in <dir>` (default cwd)
- `--in_project <dir>` (repeatable; frozen project set)
- `--mode auto|project|discover` (default `auto`; auto is determined automatically from xpkg/subprojects under in)
- `--workdir <dir>` (default `in`)
- `--out <dir>` (default `<workdir>/xpn_out`)
- `--work_jobs/-j <n>` (number of package-level workers per dependency level, default `1`, must be > 0)
- `--compile_jobs <n>` (number of parallel compile tasks inside a single package, default `8`, must be > 0; passed to native CMake `--parallel` and colcon `--parallel-workers`, and sets `CMAKE_BUILD_PARALLEL_LEVEL`)
- Output: `--json` outputs an aggregate `type=operation-result` (`outputs.results[]`, including per-package `duration_ms` and total `duration_ms`).

### pack

Package into `.zxp`.

- `--in <project>` (default cwd)
- `--in_project <dir>` (repeatable)
- `--mode auto|project|discover` (default `auto`)
- `--stage_source auto|build_pointer|external_stage` (default `auto`)
- `--in_stage <dir>` (external complete payload root; mutually exclusive with `--in_build_pointer`)
- `--in_build_pointer <file>` (build success pointer)
- `--arch host|amd64|arm64` (default `host`; host resolves to the host architecture)
- `--out <dir>` (default `<in>/xpn_out/dist`)
- Output: `.zxp`; `--json` outputs an aggregate `type=operation-result`.

## 3. Manifest, resolve and media (5)

### index

Generate or merge `xp_index.json`.

- `--in <dist-dir>` (create mode; can automatically discover `xpn_out/dist` upward)
- `--in_repo <dir>` (repeatable; when provided, enters merge mode, and `--in` is not allowed)
- `--in_pack_pointer <file>` (repeatable)
- `--mode auto|create|merge` (default `auto`; auto is decided based on `in_repo`)
- `--out <file>` (create default `<in>/../xp_index.json`, i.e. the media root one level above dist; merge must be explicit)
- `--release_name/--release_version/--release_codename` (all three must be provided together, mutually exclusive with `--no_release`)
- `--no_release` (partial media, does not claim a complete release)
- `--allow_external_deps` (create mode only)
- `--source_id <id>`, `--in_env_dir <dir>`
- Output: `xp_index.json`, `environments.json`; `--json` outputs `operation-result`.

### resolve

Resolve and generate `xp_lock.json`.

- `--in <media-dir>` (can automatically discover the media directory upward)
- `--target <pkg-or-instance-id>` (repeatable; package name, instance ID, or resolve target)
- `--in_index_pointer <file>`
- `--out <file>` (default `<in>/xp_lock.json`)
- Output: `xp_lock.json`; `--json` outputs `operation-result`.

### contract

Generate a deployment contract independent of the target root.

- `--in <media-dir>` (must contain media content such as index/lock)
- `--deployment_id <id>` (required; stable across versions)
- `--created_at <UTC ISO8601>` (optional, or `--created-at`; explicit contract creation time; defaults to current UTC)
- `--in_profile <file>` (explicit xprofile.json)
- `--profile_mode auto|file|builtin` (default `auto`; `media` is not supported for contract)
- `--out <file>` (default `<in>/contract.json`)
- Output: `contract.json` (`type=contract`; directly outputs the contract document).

### bundle

Generate a self-contained `.xpse`.

- `--in <media-dir>`
- `--in_profile <file>`, `--profile_mode auto|file|builtin` (default `auto`; `media` is not supported for bundle)
- `--in_resolve_pointer <file>`
- `--out <file>` (default derived from media/profile)
- Output: `.xpse` + `.xpse.sha256`; `--json` outputs `operation-result`. `contract.json` must already have been generated.

## 4. Check, deploy and media inspection (11)

> `xpn sign` has been completely removed from the current `xpn/4` command surface; all `sign` invocations (including `--help`/`--json`/old parameters) uniformly return CLI unknown command rc2, without reading private keys or generating sidecars. Signature sidecars are generated by an external signer according to `signature.v4` / `plan-signature.v4`, and `verify`/TrustGate continue to validate them.

### verify

Validate media or a plan.

- `--in <xpse|plan.json>` (required)
- `--trust <trust.json>`
- Media: `type=verify-result`, `subject_type=media`, `scope=full`, `status=verified`; the default policy `none`/`optional` allows unsigned media (valid means `verified`); explicit `required` rejects unsigned; when a signature is present it is still verified, and bad signature/untrusted/revoked/expired is rejected; outputs `deployment_id/media_sha256/contract{sha256,digest}/checks`, does not output `sequence` or signature fields.
- Plan: `subject_type=plan`, `scope=structure`, identified by content (not only by extension), verifies structure/self-digest; when a sidecar is present the signature is verified (`plan_signature.mode=required` rejects a missing signature); plan signatures are not an execution gate.
- Output: `verify-result` (complete JSON with `--json`; otherwise status text); on verification failure the exit code is non-zero, stdout outputs a `verify-result` payload with `status=failed` + `error`, and stderr keeps the unified error JSON; sequence/anti-rollback fields are removed.

### check

Read-only feasibility check or local integrity check.

- Mode one: `--in <xpse>` (required form; does not accept a media directory or loose zxp) + `--install_root <root>` (default `/`, but installation at root `/` is unsupported and rejected at entry)
 - Optional: `--in_profile`, `--profile_mode auto|file|builtin|media`, `--strategy tar|deb`, `--strategy_for <instance=tar|deb>`
 - Output: read-only `type=plan` (**does not create state directories/modify files**).
- Mode two: `--installed --install_root <root>` (explicitly required, root `/` rejected; mutually exclusive with `--in`)
 - Output: `type=integrity-report`; reports `ok/missing/modified/size_changed/type_changed/permission_changed/ownership_changed/superseded/pending_recovery` etc.
- Both modes write no state and create no transactions.

### plan

Generate a deployment plan.

- `--plan_command install|remove|undo` (default `install`)
- `--install_root <root>` (default `/`, but installation at root `/` is unsupported and rejected at entry; remove/undo require an explicit dedicated root)
- `--out <file>` (if omitted, output to stdout)
- install mode: `--in <xpse|media-dir>` (required or automatically discover media upward; directly binds the kind/digest of that media, no separate `--media` parameter). Subsequent `stage --media` and `apply/install --media` must use the **same source form** as `plan --in` (xpse or unbundle media dir); xpse and media dir have different binding digests, and mixing them is rejected by the derived consistency check.
- remove mode: `--target <pkg-or-instance>` (required), `--allow_breaking_deps`, `--purge_conffiles`
- undo mode: along the linear action chain, select the most recent active base with `has_effect=true`, and generate a `command=undo` plan; no REDO, no `--to`, no `--operate_id`; supports `--allow_breaking_deps` (recomputes `newly_broken`, which can be authorized and inherited from a committed node in the active chain, otherwise the explicit parameter is required, and if missing returns `E_AUTHORIZATION_REQUIRED` with zero writes)
- Optional for all modes: `--strategy_for <instance=tar|deb>` (repeatable)
- Output: `type=plan` (same shape for install/remove/undo).

### stage

Materialize the stage tree and `stage-manifest` according to the plan/media (does not write target state).

- `--in <plan.json>` (required, install plan)
- `--media <xpse|media-dir>` (required; must match the plan source for re-verification)
- `--out <dir>` (required)
- Output: `stage/` tree, `contract.json`, `stage-manifest.json`; `--json` outputs stage-manifest.
- Does not acquire a state lock, does not write installed-state/file-ledger/history.

### strategy

Generate tar/deb artifacts and `artifact-manifest` from the stage.

- `--in <stage-manifest.json>` (required)
- `--out <dir>` (required)
- `--strategy tar|deb` (default `tar`)
- Output: `artifacts/*.tar.gz|*.deb`, `artifact-manifest.json`; `--json` outputs artifact-manifest.
- Writes only the workspace; does not install or write state.
- Integrity check: validates the stage-manifest self-digest, contract structure/digest and `media.contract_digest`, item-by-item binding between manifest items and contract entries, and the stage tree object set/type/size/digest/link targets; rejects tampering, extra objects, symlink escapes, and path traversal. After verification, streams a copy via a directory fd to a private snapshot before packaging, avoiding replacement races between verification and use.

### deploy

One-step deployment from `.xpse` (verify → plan → apply; within the transaction, tar writes or deb materialization/dpkg are executed according to action.strategy; the standalone `stage`/`strategy` commands are not invoked by this command).

External object boundary (the boundary is XPN-centric): when the first `deploy`/`install` encounters unrecorded existing regular files or existing directories (including type conflicts/non-empty directories), it directly overwrites and takes them over, without backup and without responsibility for restoring or preserving the original files, and only outputs a `[warn]` warning log to stderr; it no longer writes the `external-dirs` marker. `undo`/`transition` recomputation paths remain: fail-closed if an unrecorded object occupies the target path or a managed directory to be deleted contains unrecorded content (`E_TRANSITION_PATH_OCCUPIED`); when transition reuses an unrecorded existing directory it writes the `external-dirs` marker and does not include it in deletion.

Write entry mutual exclusion: only one XPN process is allowed at a time per `install_root`; when a state directory exists, acquires `<install_root>/.xpn/state.lock` (`flock LOCK_EX|LOCK_NB`) before reading/modifying state; on failure it immediately rejects with exit code 1, `E_LOCK_BUSY` (`category=lock`, `retryable=true`) (the message contains "另一个 xpn 进程正在处理此安装根，立即拒绝"), without waiting or modifying any target file/state; different install_roots do not block each other; after SIGKILL the lock is released by the kernel; after acquiring the lock it re-reads and verifies the latest state. `list`/`show`/`history`/`check --installed` are read-only, do not take the lock and do not block, report `pending_operations`/`pending_recovery` when pending, and clearly warn in stderr/text output that "存在未完成操作(需恢复/状态未定)".

Root directory policy (product constraint): system-root installation with `install_root=/` is unsupported; entries such as `deploy`/`install`/`apply`/`plan`/`check`/`remove`/`undo` explicitly reject before creating state, locks, or output, and callers must explicitly provide a dedicated install root. The Command JSON default field value keeps `/` to preserve the frozen parameter surface, but the execution entry rejects that value.

Post-commit warnings: once `transaction.json`'s `committed` is persisted, failure to write the success pointer or clean up staging is treated as success and outputs a warning, without rolling back committed state; subsequent lock-holding commands re-emit the success pointer during the recovery phase. If writing/syncing the commit marker returns an error but the on-disk transaction is already `committed`, the command continues as committed and outputs a warning.

- `--in <xpse>` (required; does not accept a directory or loose zxp)
- `--install_root <root>` (default `/`)
- `--in_profile <file>`, `--profile_mode auto|file|builtin|media` (default `auto`)
- `--strategy tar|deb`, `--strategy_for <instance=tar|deb>` (repeatable)
- `--in_bundle_pointer <file>`
- **There is no `--dry_run` parameter**; use `check --in` or `plan` for read-only checks.
- Output: normal execution produces the deployment result (`--json` outputs the most recent `operation-result`/install result).

### install

Install a single instance according to the plan.

- `--in <plan.json>` (required)
- `--target <instance-id>` (required; the only instance to install in the plan)
- `--media <xpse|media-dir>` (required; TrustGate re-verification)
- **Does not accept `--artifacts`, `--instance`, `--install_root`**; the install root comes only from the plan.
- Output: `type=install-result` (`--json`).

### apply

Execute an already generated deployment plan.

- `--in <plan.json>` (required)
- `--media <xpse|media-dir>` (required for install plans; not needed for remove/undo plans)
- **Does not accept `--artifacts`, `--install_root`**.
- Output: install/remove/undo plans all output `apply-result` (`command=apply`, with remove/undo actions recorded in `actions`); direct `xpn remove` outputs `remove-result`.

### remove

Uninstall an instance and its exclusive private closure. Handles only XPN-managed files (based on the ownership index and ledger); original files overwritten and taken over by the first `deploy`/`install` under the XPN boundary are not backed up and not restored, and unrecorded objects are still not deleted without permission. Write entries share the same non-blocking `install_root` mutex as install/deploy, and conflicts are rejected immediately with zero side effects.

- `--target <pkg-or-instance>` (required)
- `--install_root <root>` (default `/`, but installation at root `/` is unsupported and rejected at entry)
- `--dry_run` (output only the uninstall plan)
- `--allow_breaking_deps`, `--purge_conffiles`
- Output: `--json` is `remove-result` or a dry-run `plan`.

### undo

Undo the most recent active base node with `has_effect=true` along the linear action chain, and recompute the target state from the chain start. There is no REDO: another `undo` continues to undo earlier active bases along the linear chain; lightweight no-op and metadata-only nodes are not Undo targets, while binding-only nodes can be Undone. Managed object drift is reconciled against the target state; old history (missing `archive-manifest.json`/`plan.json`/`action_chain`, or missing/corrupted materials) fails closed; if an unrecorded external object occupies the target path or a managed directory to be deleted contains unrecorded objects, returns `E_TRANSITION_PATH_OCCUPIED` with zero writes (external directories already marked in `external-dirs` are not included in deletion; only managed files inside them are cleaned). Write entries use the same non-blocking `install_root` mutex, and conflicts are rejected immediately with zero side effects.

- `--install_root <root>` (default `/`, but installation at root `/` is unsupported and rejected at entry)
- `--dry_run` (output only the undo plan)
- `--allow_breaking_deps` (recomputes `newly_broken`; if provable by `authorized_affected_instances` of a committed node in the active chain then `inherit:<op_id>`, otherwise it must be passed explicitly; missing returns `E_AUTHORIZATION_REQUIRED` with zero writes)
- 4.x has no `--to` and no `--redo`.
- Output: `--json` is the install/undo result, dry-run is `plan`.

### unbundle / unpack

Extract media or a package.

Common parameters:

- `--in <xpse|zxp>` (required)
- `--out <dir>` (default `<cwd>/<in-stem>`)
- `--layout media|payload` (default `media`)
- `--select <glob>` (repeatable), `--exclude <glob>` (repeatable)
- `--on_missing error|skip` (default `error`)
- `--on_extra ignore|warn|error` (default `warn`)
- `--dirs create|skip` (default `create`)
- `--empty_dirs keep|drop` (default `keep`)
- `--strip_prefix <p>` (repeatable; only the first is used), `--map <from:to>` (repeatable)
- `--mode_source archive|fixed` (default `archive`)
- `--from_profile <file>`, `--from_plan <file>`, `--substitute` (requires from_plan), `--apply_owner` (requires from_plan)
- `--overwrite` (allow atomic replacement of output)
- Filesystems that do not support `renameat2(RENAME_EXCHANGE)` must fail-closed and reject overwrite unpacking, without silently degrading to a plain rename fallback.
- Output: `type=unpack-result`; `unbundle` produces a media dir (containing `media.json`, `source/source.xpse` and sidecars), `unpack` produces package-level content; neither installs or writes state by itself.

## 5. Query and history (8)

### list

- `--install_root <root>` (default `/`; installation at root `/` is unsupported; when the state directory does not exist, read as stateless)
- Output: `type=installed-list` (including `pending_operations`); package-level `codename/description/license/maintainer/source_provenance` are returned with state, and the text output also displays codename, description, and Git commit/branch/dirty. When pending, also outputs a "存在未完成操作(需恢复/状态未定)" warning to stderr, read-only without modifying state.

### show

- `--target <pkg-or-instance>` (required)
- `--install_root <root>` (default `/`)
- Output: `type=installed-instance`; when pending, outputs an unfinished-operations warning to stderr.

### graph

- `--in <index|project>` or `--installed` (mutually exclusive)
- `--install_root <root>` (default `/`)
- `--out_dot <file>`, `--out_png <file>` (PNG requires Graphviz `dot`)
- Output: `type=dependency-graph` or text/DOT/PNG.

### history list / history show / history diff

- `history list`: `--install_root <root>` (default `/`), optional `--actions` and `--json`.
- Default `history list` (L1 view, option A) lists all terminal L1 original command records of the current Epoch in ascending `cmd_seq` order: ordinary `install`/`remove`, every intermediate `undo` (`kind="undo"`, `effect_kind="pop"`), pure no-op (`effect_kind="empty"`), and in-transaction `failed`/`recovered` records; `status` is mapped to `succeeded`/`failed`/`recovered`, and entries carry `effect_kind` and `l2_digest_after`. `running` records are not listed (only reported in the pending warning). After a stack-empty undo atomically retires the whole `.xpn` via tombstone, the list is empty and old Epoch records are no longer kept.
- `history list --actions` (L2 view) lists the current L2 effective action-block stack (bottom to top) and includes `blocks` plus the current `l2_digest` in JSON output; only non-popped push blocks are shown, excluding `undo`, no-op, and failed/recovered records.
- `history show --operate_id <id>`: `--install_root <root>` (default `/`); queries one original command detail by L1 `operate_id`, including intermediate undo and failed/recovered directories; after Epoch retirement old records are not found and the command reports "record not found".
- `history diff --operate_id <id>`: `--install_root <root>` (default `/`).
- Output: `history-list`, `history`, `package-diff`; when a pending transaction is detected, outputs an unfinished-operation (recovery needed/state undetermined) warning to stderr, read-only without modifying state.
- The `history` container itself is not counted among the 26 leaf commands (`list`/`show`/`diff` each count as 1).

## 6. Errors and security boundaries

- `E_USAGE_*` and missing parameter/combination errors: exit code `2`; other business errors: exit code `1`.
- The default signature policy is **`none`**: unsigned media is allowed, and `verify` uniformly outputs `status=verified` for valid media; explicit `required` rejects unsigned; **in any mode, a signature sidecar, if present, must verify successfully** (bad signature, untrusted, revoked, expired rejected); container/digest chain/member integrity is always checked. `sequence`/anti-rollback checks are removed (downgrade is allowed).
- When the default policy is `none`, no `trust.json` is needed; a trust file explicitly configured as `none` requires trusted permissions and audit fields (`acknowledged_by/acknowledged_at/reason`); `required` requires a trusted trust file and public key/keyring.
- The plan signature is optional and is not an execution gate for install/apply; install/apply executing an install plan must pass `--media` to re-verify media and the plan-derived binding.
- Old protocols, old containers, old parameter names, and old signature formats are all rejected.
- Permissions: the build side and read-only queries run as a normal user; `install`/`apply`/`deploy`/`remove`/`undo` require root or satisfying the non-root owner condition (all contract uid/gid equal current euid/egid and the root is writable).
