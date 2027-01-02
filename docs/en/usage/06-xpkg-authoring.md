# xpkg.json Authoring Guide

> Navigation: [User guide index](README.md) | This document is for package producers and explains how to write the source-side `xpkg.json`. The full field constraints are defined by [`schemas/xpkg.v4.schema.json`](../../schemas/xpkg.v4.schema.json) and this document; for the onboarding steps for existing CMake/ROS projects, see [`07-existing-projects.md`](07-existing-projects.md).

`xpkg.json` describes a **logical package**: what it is, how it is built, what it depends on, and which hooks and configuration files are needed at install time. It **does not describe the install prefix**; the actual deployment path is decided by the `xprofile.json` used by bundle/install.

## 1. File location and how it is read

- Place one `xpkg.json` in the root directory of each source project, alongside `CMakeLists.txt`, `package.xml`, or `payload/`.
- `xpn build --in <project-dir>` and `xpn pack --in <project-dir>` read this file.
- When you run `xpn build` / `xpn pack` in a source root, xpn recursively discovers all `xpkg.json` files and processes them in dependency topological order.
- The JSON must be strictly valid: no comments, duplicate keys, or unknown fields are allowed; duplicate keys are reported with the field path.
- On the source side, `arch` may be omitted; `xpn pack --arch amd64|arm64` injects `arch` into the packaged `.xpn/xpkg.json`.

## 2. Minimal working file

A minimal file for a CMake shared library:

```json
{
 "spec": "xpn/4",
 "name": "base-lib",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "shared_library"
}
```

Required fields:

| Field | Constraint | Description |
|---|---|---|
| `spec` | fixed `xpn/4` | Protocol version |
| `name` | starts with a lowercase letter or digit, may contain `._-` | Package name; also part of the default zxp file name |
| `version` | strictly `x.y.z` | Logical version; do not write `v1.0` or a two-segment version |
| `codename` | starts with a lowercase letter, may contain digits and `-` | Release codename |
| `type` | fixed `xpkg` | Envelope object type |
| `pkg_type` | see the table below | Package type; determines the default build variant and deployment semantics |

All other fields are optional. Unknown fields are rejected; do not write deployment fields such as `install_prefix` or `prefix`.
`type` is only the protocol envelope and is fixed to `xpkg`; the package type is expressed by the required `pkg_type` field. The old format (where `type` directly held the package type and `pkg_type` was missing) is rejected by the schema and at runtime.

## 3. Choosing pkg_type

| `pkg_type` | Typical source | Default `build_id` | Description |
|---|---|---|---|
| `shared_library` | CMake shared library | `release-shared-glibc` | Headers, `.so`, CMake/pkg-config metadata |
| `static_library` | CMake static library | `release-static-glibc` | Default linkage is static |
| `executable` | CMake executable | `release-shared-glibc` | Installed to the profile's executable prefix |
| `ros` | ROS 2 / colcon package | `release-shared-glibc` | Uses colcon build by default |
| `resource` | Pure data, configuration, scripts | `default` | No compilation; payload is published directly |
| `meta` | Component aggregation, product entry points | `default` | No compilation; usually only provides dependencies and setup files |

`pkg_type` does not directly determine the install directory; deployment paths are determined by the profile's `prefix_map`, `package_prefix_map`, and `instance_prefix_map`.

If the same project needs multiple build variants, you can set `build_id` explicitly, or change `build_type`/`linkage` through `build` so that the default `build_id` is derived to a different value. Do not forge `build_config_hash` by hand; it is normally computed by the tool.

## 4. Build system and build configuration

`build_system` is optional, and its value is `cmake` or `colcon`. When omitted, the inference order is:

1. The explicit `build_system` value;
2. `pkg_type` is `ros` → colcon;
3. The project root has a `CMakeLists.txt` → cmake;
4. Only `payload/` exists or `pkg_type` is `meta` → no build step.

Existing projects are advised to write `build_system` explicitly so that directory structure changes do not change the inference:

```json
{
 "spec": "xpn/4",
 "name": "base-lib",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "shared_library",
 "build_system": "cmake"
}
```

The CMake adapter uses `cmake --install`, so the project must declare delivered files with `install(...)`; `cmake_args` are passed through to the CMake configuration:

```json
"cmake_args": ["-DBUILD_TESTING=OFF", "-DCMAKE_POSITION_INDEPENDENT_CODE=ON"]
```

The colcon adapter uses `colcon build --merge-install --install-base`, and ROS packages must properly declare `install(...)` and `ament_package`. For the onboarding steps for CMake and colcon, see [`07-existing-projects.md`](07-existing-projects.md).

## 5. Dependencies

The string shorthand is equivalent to `package` + `shared`:

```json
{
 "dependencies": {
 "base-lib": ">=0.1.0 <0.2.0",
 "fmt": "^9.0.0"
 }
}
```

The full object form supports provider, scope, system environment, and build selector:

```json
{
 "dependencies": {
 "base-lib": {
 "range": ">=0.1.0 <0.2.0",
 "provider": "package",
 "scope": "private"
 },
 "fmt": {
 "range": ">=9.0.0 <10.0.0",
 "provider": "package",
 "scope": "shared",
 "build": {
 "build_id": "release-shared-glibc",
 "build_type": "release",
 "linkage": "shared"
 }
 },
 "protobuf": {
 "range": "3.21.12",
 "provider": "system",
 "environment": "protobuf-3_21"
 }
 }
}
```

Key points:

- `provider` can only be `package` or `system`.
- `system` must specify `environment` and cannot use a `build` selector at the same time.
- `scope` is `shared` or `private`; private dependencies go into the instance-private path.
- String dependencies can also declare scope via `dependency_scopes`; do not use the object `scope` and `dependency_scopes` for the same dependency at the same time.
- The `build` selector can specify `build_id`, `build_type`, `linkage`, and `features`.
- Version ranges support exact values, `>=`, `>`, `<=`, `<`, `^`, `~`, and the empty string.
- xpkg dependencies drive xpn resolution; CMake `find_package` and ROS `package.xml` still need to declare build dependencies on their own, and both sides should stay consistent.

`prerequisites` are target-machine preconditions, not DAG dependencies, and are not installed automatically:

```json
"prerequisites": {
 "ros": "humble",
 "libfoo": "1.0"
}
```

When an environment definition exists, a probe is executed; otherwise, apt/dpkg package checks are used. Dependencies that need versioned environments or a specific producer should use `provider: system`.

## 6. Common optional fields

| Field | Purpose | Notes |
|---|---|---|
| `description` | Human-readable description, deb Description | Single line, must not contain CR/LF/NUL |
| `license` | License identifier, deb metadata | Single line |
| `maintainer` | Maintainer, deb metadata | Single line |
| `build` | Explicit build configuration: `system`/`build_type`/`linkage`/`features` | Consistent with `build_system` |
| `build_id` | Explicit build variant slug | Starts with a lowercase letter or digit, may contain `-` |
| `build_config_hash` | Build configuration digest | Normally computed by the tool; manual entry is not recommended |
| `target` | Runtime platform constraints | Once used, the schema requires `os`/`os_version`/`arch`/`libc` (`loader`/`cpp_abi` optional) |
| `build_tools` | Host build tools `path`/`version`/`arch` | Only used for building, not included in the target package |
| `cmake_args` | Passed through to CMake / colcon `--cmake-args` | Array of strings |
| `exclude_paths` | Payload paths or directories excluded during pack | Relative forward-slash paths |
| `conffiles` | User configuration regular files | Must be relative paths within the payload |
| `hooks` | Four-phase hooks | Value must be `hooks/<phase>`; files go in the project's `hooks/` |

A complete `target` example:

```json
"target": {
 "os": "ubuntu",
 "os_version": "22.04",
 "arch": "amd64",
 "libc": "glibc",
 "libc_min": "2.35",
 "loader": "/lib64/ld-linux-x86-64.so.2",
 "cpp_abi": "cxx11"
}
```

`target` describes runtime constraints, not a compiler toolchain; the compiler/sysroot is still the responsibility of the project's own build configuration.

`conffiles` must be regular files in the payload and are kept as user configuration after installation; on upgrade, unmodified configuration is preserved, and configuration modified by the user is not overwritten.

The keys of `hooks` can only be `pre_install`, `post_install`, `pre_remove`, `post_remove`:

```json
"hooks": {
 "pre_install": "hooks/pre_install",
 "post_install": "hooks/post_install"
}
```

The corresponding files go under `hooks/` in the project root. Hooks run with the same privileges as xpn and are not sandboxed; they should be idempotent, and external side effects are outside the file-transaction recovery guarantee.

## 7. Complete examples

Ready-to-copy examples are in [`examples/xpkg/`](../../examples/xpkg):

| Example | Scenario |
|---|---|
| [`cmake-shared-library.json`](../../examples/xpkg/cmake-shared-library.json) | CMake shared library |
| [`cmake-executable.json`](../../examples/xpkg/cmake-executable.json) | CMake executable |
| [`ros2-node.json`](../../examples/xpkg/ros2-node.json) | ROS 2 / colcon node |
| [`precompiled-library.json`](../../examples/xpkg/precompiled-library.json) | Precompiled library with only `payload/` |
| [`resource.json`](../../examples/xpkg/resource.json) | Resource package |
| [`meta.json`](../../examples/xpkg/meta.json) | Component aggregation and product entry point |
| [`full-featured.json`](../../examples/xpkg/full-featured.json) | Dependencies, `build`, `target`, `build_tools`, `hooks`, `conffiles` |

For the example index and descriptions, see [`examples/xpkg/README.md`](../../examples/xpkg/README.md).

After copying, at minimum change `name`, `version`, `codename`, and `description`, and confirm that `pkg_type` matches the actual artifact.

## 8. Validation and common errors

Build first, then pack:

```bash
xpn build --in .
xpn pack --in . --arch amd64
```

`xpn build`/`xpn pack` validate `xpkg.json`; you can also validate an example directly against the schema:

```bash
python3 - <<'PY'
import json
from jsonschema import Draft202012Validator
schema = json.load(open("docs/schemas/xpkg.v4.schema.json"))
value = json.load(open("path/to/xpkg.json"))
Draft202012Validator(schema).validate(value)
PY
```

Common errors:

| Error / symptom | Cause |
|---|---|
| `未知项目类型` / `pkg_type` 错误 | `pkg_type` is not one of the 6 enum values |
| `包名非法` / `codename 非法` | Does not follow the lowercase identifier rules |
| `版本必须为 x.y.z` | The version is not three numeric segments |
| `未知字段` | `install_prefix`, `prefix`, or a misspelled field was written |
| `重复 JSON 字段` | The same object contains a duplicate key; locate it by field path |
| `build_system 仅支持 cmake/colcon` | The build system is misspelled or an unsupported value is used |
| `system provider 必须指定 environment` | A system dependency is missing its environment definition |
| `hooks.<phase> 必须指向 hooks/<phase>` | The hooks path is wrong |
| `无构建内容` | There is neither a CMakeLists/package.xml nor a `payload/` (except for meta) |

## 9. Boundary with profiles

`xpkg.json` does not contain an install prefix. The install location is determined by the profile used by bundle/install:

```text
physical path = install_root + logical_prefix + payload relative path
```

Therefore the same zxp can be deployed to different locations under different profiles and different `install_root` values. When authoring `xpkg.json`, you only need to ensure the payload relative paths, `conffiles`, and hooks paths are correct; do not hard-code `/opt/...`.
