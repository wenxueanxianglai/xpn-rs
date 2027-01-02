# 08 Profiles, Prefix Layout, and Environment Directory

> This document explains to users `xprofile.json`, the physical mapping between the install root and logical prefixes, package-level and instance-level overrides, permission conditions, and `environments.json` environment definitions. For configuration field constraints, see this document and [03-cli-reference.md](03-cli-reference.md).

## 1. What a profile is

`xprofile.json` is the deployment profile: it defines the type-level logical prefix layout (`prefix_map`), the default deployment strategy (`default_strategy`), and the hooks timeout. It enters `contract`/`xpse` via the media or an explicit parameter, and is used by `check`/`deploy` on the target machine.

```json
{
  "spec": "xpn/4",
  "type": "profile",
  "name": "kepler",
  "rootdir": "/kepler",
  "default_strategy": "tar",
  "prefix_map": {
    "shared_library": "{rootdir}/sdk",
    "static_library": "{rootdir}/sdk",
    "executable": "{rootdir}/sbin",
    "ros": "{rootdir}/ros/humble",
    "resource": "{rootdir}",
    "meta": "{rootdir}"
  },
  "hooks": {"timeout_seconds": 60}
}
```

- Undeclared types use `rootdir`;
- Every prefix must equal `rootdir` or be located beneath it, and must not contain `..`, NUL, CR, or LF;
- `rootdir` may be `/`, which means the logical prefixes are placed directly under `install_root`;
- Physical paths are uniformly `install_root + logical_prefix`; a custom `rootdir` is not stripped from the physical path.

For example, with `rootdir=/opt/xpn`:

| install_root | resource prefix | Actual path |
|---|---|---|
| `/` (unsupported, shown only to illustrate the mapping) | `/opt/xpn` | `/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn` | `/tmp/env-a/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn/sdk` | `/tmp/env-a/opt/xpn/sdk` |

Write entry points on the target machine reject `install_root=/` by default; a dedicated install root must be provided explicitly.

## 2. profile resolution precedence

- `bundle`: explicit `--in_profile` > `media/xprofile.json` > `--profile_mode builtin` > error; an explicit profile is copied verbatim to `media/xprofile.json`;
- `deploy`/`check`: explicit `--in_profile` > xprofile embedded in xpse > `--profile_mode builtin` > error;
- `xprofile.json` is not searched for in parent directories, and neither `XPN_PROFILE` nor `/etc/xpn/xprofile.json` is read;
- When bundling media that already carries a custom xprofile again, `media/xprofile.json` is reused; to change the profile, `--in_profile` must be given explicitly;
- `--profile_mode` accepts: `auto` (default), `file`, `builtin`; `contract`/`bundle` do not accept `media`, `media` for `check`/`deploy` requires an xprofile embedded in xpse; `auto` must not remain in the Effective Command.

## 3. Package-level and instance-level overrides

```json
{
  "package_prefix_map": {
    "base-lib": "{rootdir}/vendor/base",
    "fmt": "{rootdir}/runtime/fmt"
  },
  "instance_prefix_map": {
    "project_a/package:fmt#release-shared-glibc": "{rootdir}/apps/project-a/runtime",
    "project_b/package:fmt#release-shared-glibc": "{rootdir}/apps/project-b/runtime"
  }
}
```

Precedence:

```text
instance_prefix_map → package_prefix_map → prefix_map → rootdir
```

- Package-level overrides apply to all versions, scopes, and `build_id` values of packages with the same name;
- Instance-level overrides apply only to the full instance ID; the instance ID does not include the version, so the override remains effective after an upgrade.

To view the instance IDs in the plan:

```bash
xpn check --in demo.xpse --install_root "$WORK/installed" --json > plan.json
python3 -c '
import json
for item in json.load(open("plan.json"))["actions"]:
 print(item["instance_id"])
'
```

You can also read `resolved[].instance_id` or `install_order[]` from `xp_lock.json`. When the same zxp is reused by multiple instances, xpse stores only one copy of the package file, while paths, file ledger, hooks, deb, and recovery records remain independent per instance.

## 4. Environment directory `environments.json`

`xpn/4` uses the repository-root `environments.json` to describe existing external environments such as ROS and protobuf; it is a flat mapping, not an xpkg dependency tree, and does not support parent/include inheritance.

```json
{
  "spec": "xpn/4",
  "type": "environments",
  "environments": {
    "ros": {
      "name": "ros",
      "root": "/opt/ros/humble",
      "version_kind": "named",
      "probe": {"files": ["/opt/ros/humble/setup.bash"]},
      "install_hint": "Install ROS 2 Humble"
    }
  }
}
```

- The mapping key must equal the definition's `name`; an empty `environments` is allowed, but the file cannot be omitted;
- A single-environment JSON snippet can be converted into a directory via `xpn index --in_env_dir <directory>`; the repository-root file is the subsequent source of truth, so do not manually maintain two definitions with different contents at the same time;
- Fragments and `environments.json` are validated before `index` writes output: only the fields in the table above plus `spec`/`type`/`source_id`/`provider`/`build_root`/`target_root` are allowed (unknown or misspelled fields are rejected); `name` must be non-empty and match the map key; omitted `root` defaults to `"/"`, while an explicit `root` (and any `build_root`/`target_root`) must be an absolute path starting with `/`; `version_kind` must be `named` or `semver` (`semver` requires a non-empty `probe.version_command`); `probe` must be explicitly provided as a non-empty object with valid rule fields and value types (`files`/`libraries`/`commands` arrays of non-empty strings, `header_symbols` with `file` and `symbols`) — missing or empty `probe` is rejected instead of filled with a default; optional `provider` must be `system`, `type` must be `environment`, `spec` must be supported, `source_id` must be a non-empty string, `install_hint` a string, and directory fields string arrays. Any invalid fragment fails with `E_INDEX_INVALID` naming the file, and writes neither `environments.json` nor `xp_index.json`. `preflight`/`plan`/`deploy` and `resolve` also run per-definition checks when reading media `environments.json`. The `environments.v4.schema.json` allowlist has also been aligned to include `install_hint` and the 6 directory fields, so runtime validation and JSON Schema agree.
- `index` records `environments_sha256`, and `bundle` packages the merged directory; after multiple repositories are merged, keys are `source_id:name` and definitions gain `source_id`; short environment names are first resolved against the source repository of the declaring xpkg, cross-repository references must use `source_id:name`, and names that do not exist or are ambiguous are rejected.

Common fields:

| Field | Description |
|---|---|
| `name`/`root` | Local environment name and default install root |
| `build_root` | Build machine root; falls back to `root` when omitted |
| `target_root` | Target machine probe/runtime root; falls back to `root` when omitted |
| `version_kind` | `named` or `semver` |
| `include_dirs`/`library_dirs` | Build header and link directories; may be paths relative to root |
| `runtime_library_dirs` | Target runtime library directories |
| `bin_dirs` | Build tool PATH directories |
| `cmake_prefixes`/`pkg_config_dirs` | Build package discovery directories; pkg_config also sets `PKG_CONFIG_LIBDIR` |
| `probe` | At least one actual probe rule (`files`, `libraries`, `commands`, `header_symbols`, `version_command`) |
| `install_hint` | Manual handling hint on failure |

## 5. prerequisites and system providers

In `xpkg.json`:

```json
{
  "prerequisites": {
    "ros": "humble",
    "libprotobuf-dev": ""
  }
}
```

If an environment definition with the same name exists, its probe is executed; otherwise the apt/dpkg package is checked. If it is missing, the pre-check fails, and nothing is installed automatically.

When a dependency requires an explicit install root, host/target separation, build variables, or versioned binding, use a system provider:

```json
{
  "dependencies": {
    "protobuf": {
      "range": "3.21.12",
      "provider": "system",
      "scope": "private",
      "environment": "protobuf-3_21"
    }
  }
}
```

A system provider only generates an environment binding; it does not copy system files and does not enter the package installation topological order; `check`/`install` probe again using `target_root`; system remove only deletes the binding; XPN does not install or uninstall system packages automatically. During build, build overlays only the current dependency closure and exports environment variables such as `XPN_ENV_<dependency_name>_ROOT`; `build_tools` declares host tools separately and does not enter the target zxp.

## 6. Permissions and the install root

- `install_root` must be a dedicated directory; `/` is rejected; the state directory is located at `<install_root>/.xpn` with permissions `0700`;
- Write entry points require root, or the satisfaction of all non-root conditions in the Contract such as all uid/gid values being equal to the current euid/egid; the full non-root matrix is not guaranteed;
- Regular users can run build-side commands and read-only queries (`check`, `list`, `show`, `graph`, `history list/show/diff`);
- At any given time, only one XPN writer process is allowed per `install_root`; lock conflicts are rejected immediately (`E_LOCK_BUSY`, retryable), without waiting or queueing.

For more environment verification examples, see sections 7 and 11 of [04-end-to-end-tutorials.md](04-end-to-end-tutorials.md).
