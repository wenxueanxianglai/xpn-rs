# xpn User Manual: Commands, Scenarios, and End-to-End Workflows

> Navigation: [User guide index](README.md) ｜ This document covers task-oriented, executable scenarios.

This document is organized by "the task to accomplish" and also provides a command quick reference. For the exact parameter conventions, see
[`03-cli-reference.md`](03-cli-reference.md); for how to use deployment instances and operation chains, see the subsequent sections of this document.

The current examples uniformly use xpn/4, amd64, and the `xpn` command (written as `/usr/bin/xpn` in examples).

## 1. First understand inputs, outputs, and operation boundaries

xpn manages **already-built artifacts**; it is not responsible for online source repositories, and it does not require a project to use
CMake or colcon.

```text
source + xpkg.json
→ build: generate a neutral stage
→ pack: generate an immutable zxp
→ index: generate a candidate repository
→ resolve: generate an exact instance lock
→ contract: bind deployment_id and profile, generate a deployment contract
→ bundle: bind contract/profile, generate a self-contained xpse
→ check/install: generate a unified instance plan and execute it
→ installed.json + files/ + operations/
→ hotfix / remove / undo (linear undo, no redo)
```

A few concepts that are easy to confuse:

| Name | Meaning |
|---|---|
| zxp | An immutable build artifact of one logical package, not a source package |
| instance_id | A deployment instance of one zxp under a specific scope and build_id |
| xprofile.json | Type, package name, and instance-level deployment rules |
| xp_index.json | Candidate package set; does not represent the final version selection |
| xp_lock.json | Exact instances, zxp, environment bindings, and topological order |
| plan | The unique execution plan (install/remove/undo) derived on the target machine from contract/media + install_root + current state |
| xpse | A self-contained offline medium; can contain multiple zxp from different sources |

`unbundle` and `unpack` only unpack for inspection. install is also responsible for prechecks, policies, hooks, file ledger,
transaction commits, and recovery archives; it is not just a combination of the two unpack commands.

## 2. Installing the xpn tool itself

Build from source:

```bash
cargo build --release
```

Build and install the deb:

```bash
DEB_ARCHES=amd64 bash build_debs.sh
sudo dpkg -i dist/xpn_4.0.0-1_amd64.deb
xpn --version
```

For testing you can also skip installation and specify it directly:

```bash
export XPN_CMD="$PWD/target/release/xpn"
```

When releasing source, first commit all deliverable changes, then use `git archive HEAD` to generate the source archive:

```bash
git status --short
git archive --format=tar.gz --prefix=xpn-4.0.0/ -o /tmp/xpn-4.0.0-source.tar.gz HEAD
sha256sum /tmp/xpn-4.0.0-source.tar.gz
```

`git archive HEAD` only packages files committed to HEAD, excluding `target/`, build artifacts, and other untracked/uncommitted files. It is recommended to extract the final archive, rebuild, and run a minimal smoke workflow once.

For the steps to package the user docs together with the amd64 (and arm64, if present) debs, see [`09-offline-media-and-distribution.md`](09-offline-media-and-distribution.md).

All commands in this document are written as `xpn`.

## 3. Command quick reference

### 3.1 Build and media chain

| Command | Main purpose | Key outputs |
|---|---|---|
| `create` | Create a source project | xpkg.json, CMakeLists, payload and other skeletons |
| `bump` | Bump the project version | Updates xpkg.json; for ROS also syncs package.xml |
| `build` | Compile or publish a prebuilt payload | Successful stage, operation, successful pointer |
| `pack` | Package the stage/payload | zxp, pack operation |
| `index` | Build or merge candidate repositories | xp_index.json, environments.json |
| `resolve` | Resolve the exact instance set | xp_lock.json |
| `bundle` | Bind deployment configuration and package the medium | xpse, xpse.sha256 |
| `contract` | Generate a target-independent deployment contract | contract.json |
| `plan` | Generate a target-specific deployment plan | plan.v4 JSON |
| `apply` | Execute a generated deployment plan | Target tree, file ledger, state |
| `verify` | Verify signatures and trust policies | Verification result |
| `check` | Read-only feasibility check | Success status or plan.v4 JSON |
| `stage` | Materialize a stage tree from plan/media | stage-manifest |
| `strategy` | Generate tar/deb artifacts from a stage | artifact-manifest |
| `install` | Install a single instance according to the unified plan | Product files, state, transaction |
| `apply` | Execute all instances in the plan | Product files, state, transaction |
| `deploy` | One-click deploy: verify → plan → apply | Product files, state, transaction |
| `unbundle` | Expand xpse | Media directory |
| `unpack` | Expand zxp | Package content directory |

### 3.2 Post-installation management

| Command | Purpose |
|---|---|
| `list [--json]` | Current instances, releases, baseline, and deviation state |
| `show --target <package-or-instance>` | Version, policy, prefixes, dependencies, and file list |
| `graph` | Source, candidate, or installed dependency DAG |
| `history list` | Operation history list |
| `history show --operate_id <id>` | Full archive: operation/result/transaction/plan/before/after, etc. |
| `history diff --operate_id <id>` | Instance-level changes in version, policy, paths, and file counts |
| `remove --target <package-or-instance>` | Uninstall an instance and its exclusive private closure |
| `undo` | Reverse the most recent successful operation and create a new forward history entry |

### 3.3 Global flags and structured JSON

```text
-v, --verbose show actual paths, external commands, and effective parameters
--debug verbose + error stack traces
```

All subcommands with business parameters also support:

```text
--load <command.json>
--print_default_json
--print_effective_json
```

`--load` is mutually exclusive with all business parameters and the two print parameters; `--json`, `--verbose`, and `--debug` only control display and can coexist. CLI and flat Command JSON use the same names and are fully interconvertible, but mixing the two inputs is forbidden.

### 3.4 The 4.0.0 deployment chain

```bash
xpn contract --in "$MEDIA" --profile_mode file --in_profile /work/profile.json --out "$MEDIA/contract.json"
xpn plan --in "$MEDIA" --install_root /work/root --out /work/plan.json
xpn apply --in /work/plan.json --media "$MEDIA"
xpn verify --in /work/demo.xpse --trust /etc/xpn/trust.json
xpn install --in /work/plan.json --target 'package:demo#default' --media /work/demo.xpse
xpn apply --in /work/plan.json --media /work/demo.xpse
xpn stage --in /work/plan.json --media /work/demo.xpse --out /work/stage
xpn strategy --in /work/stage/stage-manifest.json --strategy tar --out /work/artifacts
```

4.0.0 only accepts media that contains `contract.json`; `install` only executes the target instance in the plan, `install_root` only comes from the plan; `apply` executes all instances. `plan --plan_command remove` generates a removal plan, and `apply` does not need a medium. `stage`/`strategy` are standalone workspace inspection/export commands (they do not write state and are not read by apply/install); `deploy` has no `--dry_run` (use `check --in` or `plan` for read-only checks). The signature policy comes from `trust.json`/`XPN_TRUST`; when not provided it defaults to `none` (unsigned media that passes verification still outputs `status=verified`, explicit `optional` likewise outputs `status=verified`, explicit `required` rejects unsigned media; if a signature exists it is still verified). `migrate` is removed from the command surface, and 3.x state is always rejected. `sign` has been completely removed from the command surface, and all `sign` invocations return CLI unknown command rc2; signature sidecars are generated by external signers following `signature.v4`/`plan-signature.v4`, and `verify`/TrustGate retain verification.

## 4. Scenario: create, build, and install a single project from scratch

### 4.1 Create a C++ library

```bash
WORK=/tmp/xpn-usage-demo
rm -rf "$WORK"
mkdir -p "$WORK/src"
cd "$WORK/src"

xpn create --name base-lib
xpn build --in base-lib
xpn pack --in base-lib --arch amd64
```

The default is `shared_library`. Other types:

```bash
xpn create --name calc-app --project_type executable
xpn create --name math-lib --project_type static_library
xpn create --name demo-data --project_type resource
xpn create --name demo-core --project_type meta
xpn create --name demo-node --project_type ros
```

create also supports:

```bash
xpn create --name my-lib --out $WORK/src/my-lib --codename stable --no_git
```

The source `xpkg.json` only describes the logical package and does not write an install prefix; arch is injected at pack time, and deployment paths are determined by
xprofile. For the complete rules for writing `xpkg.json`, see [`06-xpkg-authoring.md`](06-xpkg-authoring.md);
if you want to onboard an existing CMake/ROS project instead of creating from scratch, see [`07-existing-projects.md`](07-existing-projects.md).

### 4.2 Install xpse (the minimum installation unit)

```bash
# One-click deploy (all instances)
xpn deploy --in "$WORK/media/demo_kepler_dev-v0.1.0_amd64.xpse" \
 --install_root "$WORK/installed"

# Manual plan + single-instance install
xpn plan --in "$WORK/media/demo_kepler_dev-v0.1.0_amd64.xpse" \
 --install_root "$WORK/installed" --out "$WORK/plan.json"
xpn install --in "$WORK/plan.json" \
 --target package:demo#default --media "$WORK/media/demo_kepler_dev-v0.1.0_amd64.xpse"
```

deploy/check only accept `.xpse`; loose `.zxp` files are not installation units, and media directories (unbundle output) can be used for `plan`/`stage`/`apply --media`, but `check --in` and `deploy --in` still require `.xpse`. install only executes the target instance in the plan, and install_root only comes from the plan. The installation plan always comes from the contract, index, lock, and profile inside the self-contained medium; it does not read local state to fill in dependencies.

### 4.3 Upgrade the version

```bash
xpn bump --in $WORK/src/base-lib --part patch
# or
xpn bump --in $WORK/src/base-lib --set 0.2.0
```

`--part` and `--set` are mutually exclusive. The only version source is xpkg.json; ROS projects also sync package.xml, and both files
are committed through the same publication and rolled back together on failure; upgrading only one of the files is not allowed. package.xml must contain
exactly one `<version>` element; if it is missing or duplicated, it is rejected before any temporary file is written. A ROS project missing package.xml
is likewise rejected before any write; non-ROS projects have no XML and can be bumped normally.

## 5. Scenario: multiple projects and dependencies in the same workspace

Assume `calc-app/xpkg.json` declares:

```json
{
 "dependencies": {
 "base-lib": ">=0.1.0 <0.2.0"
 }
}
```

Run discovery mode at the common source root:

```bash
cd "$WORK/src"
xpn build
xpn pack --arch amd64
```

xpn will:

- recursively discover all xpkg.json files;
- build in dependency topological order;
- overlay only the stage of the dependency closure of the current project;
- save an effective command and operation record for each project;
- pack separately for each project.

xpkg does not replace CMakeLists. The project still needs to declare `find_package`, `target_link_libraries`,
or other build system dependencies itself.

View the DAG:

```bash
xpn graph --in .
xpn graph --in . --out_dot $WORK/source.dot
```

## 6. Scenario: resources, meta, and prebuilt libraries

### 6.1 Resource package

Resource files are written directly into payload:

```bash
mkdir -p "$WORK/src/demo-data/payload/share/demo-data"
echo hello > "$WORK/src/demo-data/payload/share/demo-data/message.txt"
xpn pack --in $WORK/src/demo-data --arch amd64
```

When there is no compiled content but a payload exists, build also atomically publishes a successful stage. Therefore, resource packages can not only be
packed, but can also serve as build dependencies for other projects.

### 6.2 meta integration package

meta is used to describe product composition, common entry points, and common hooks, without copying component files:

```json
{
 "spec": "xpn/4",
 "name": "demo-core",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "meta",
 "dependencies": {
 "base-lib": ">=0.1.0 <0.2.0",
 "calc-app": ">=0.1.0 <0.2.0",
 "demo-data": ">=0.1.0 <0.2.0"
 }
}
```

meta can publish an empty stage, or it can carry a common payload:

```text
demo-core/payload/
├── setup.bash
├── setup.zsh
└── share/demo-core/release.json
```

Uninstalling demo-core does not mean automatically uninstalling all components. Whether components are kept depends on actual reverse dependencies and
exclusive private closure rules.

### 6.3 Third-party prebuilt C++ libraries

Prebuilt libraries do not need CMakeLists, nor do they need external compile commands executed:

```text
foo/
├── xpkg.json
└── payload/
 ├── include/foo/foo.h
 └── lib/
 ├── libfoo.so.1
 └── libfoo.so -> libfoo.so.1
```

```json
{
 "spec": "xpn/4",
 "name": "foo",
 "version": "1.0.0",
 "codename": "stable",
 "type": "xpkg",
 "pkg_type": "shared_library"
}
```

Build and pack directly:

```bash
xpn build --in $WORK/src/foo
xpn pack --in $WORK/src/foo --arch amd64
```

For more package types, dependencies, hooks, and complete field examples, see [`06-xpkg-authoring.md`](06-xpkg-authoring.md) and
[`examples/xpkg/`](../../examples/xpkg).

build preserves relative symbolic links and writes a formal build operation and successful pointer. A project that depends on foo
can then obtain header files, libraries, CMake, and pkg-config search paths through the dependency closure.

If an external installation prefix already exists, you can also bypass build and specify the complete stage directly:

```bash
xpn pack \
 --in "$WORK/src/foo" \
 --stage_source external_stage \
 --in_stage /tmp/foo-install-prefix \
 --arch amd64
```

The entire directory of `--in_stage` is the payload; subdirectories are not automatically extracted.

When choosing between a package provider and a system provider for a third-party library, look at the lifecycle rather than whether it is prebuilt: a standalone zxp is installed, upgraded, removed, and undone by
xpn and always uses a package provider; an existing `/opt/vendor` whose files are not copied
uses a system provider; build tools only use build_tools; apt existence checks only use prerequisites.
If a third-party `.so` is placed directly into a consumer payload, it is merely a vendored file with no independent instance, dependencies, or
undo. Do not manage the same target file with two providers at once, and there is no need to introduce an xpack type.

## 7. Scenario: ROS 2 and colcon

Environment requirements: Ubuntu 22.04, ROS 2 Humble, and colcon.

```bash
xpn create --name demo-node --project_type ros
xpn build --in demo-node
xpn pack --in demo-node --arch amd64
```

ROS uses `colcon build --merge-install --install-base <stage>`. xpn cleans up colcon
workspace overlay entry points and does not treat those files as product entry points. For how to add `xpkg.json` to an existing ROS 2 package,
sync `package.xml` versions, and handle `ament_package`, see [`07-existing-projects.md`](07-existing-projects.md).

Product-level `setup.bash` and `setup.zsh` should be provided explicitly by a meta package, for example:

```bash
export XPN_ROOT="@XPN_PREFIX@"
export AMENT_PREFIX_PATH="$XPN_ROOT/ros/humble${AMENT_PREFIX_PATH:+:$AMENT_PREFIX_PATH}"
export CMAKE_PREFIX_PATH="$XPN_ROOT/ros/humble${CMAKE_PREFIX_PATH:+:$CMAKE_PREFIX_PATH}"
export LD_LIBRARY_PATH="$XPN_ROOT/ros/humble/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$XPN_ROOT/sbin:$PATH"
```

After installation (path = `install_root + rootdir`; the default profile has `rootdir=/opt/xpn`):

```bash
source "$WORK/installed/opt/xpn/setup.bash"
# With a custom rootdir, locate it by the same formula, e.g. rootdir=/kepler → installed/kepler/setup.bash
# For zsh use setup.zsh
```

## 8. Scenario: generate a complete offline medium

After completing build and pack at the source root:

```bash
cd "$WORK/src"
xpn index \
 --release_name demo \
 --release_version 0.1.0 \
 --release_codename dev
xpn resolve
xpn contract --deployment_id demo-app --profile_mode file --in_profile $WORK/kepler.json --out xpn_out/contract.json
xpn bundle --in_profile $WORK/kepler.json
```

Outputs of index/resolve:

```text
xpn_out/
├── dist/*.zxp
├── sources/<source_id>/dist/*.zxp
├── xp_index.json
├── xp_lock.json
├── environments.json
└── successful-*.json
```

Default xpse file name:

```text
<release>_<profile>_<codename>-v<version>_<arch>.xpse
```

release can be derived automatically, but if a unique root has multiple versions it is rejected and an explicit version is required; candidates are never selected by
order. For formal releases it is recommended to specify name/version/codename explicitly.
`--no_release` is for partial media and should not masquerade as a complete product baseline.

bundle requires an existing lock and never implicitly reselects versions. It verifies exact zxp, system bindings, topological order,
architecture, and final path conflicts, and packages only the artifacts selected by the lock.

## 9. Scenario: merge multiple zxp from different directories

First establish an index for each of the two repositories:

```bash
xpn pack --in /repos/vendor-a/src/liba --out /repos/vendor-a/repo/dist --arch amd64
xpn index --in /repos/vendor-a/repo/dist --source_id vendor-a

xpn pack --in /repos/vendor-b/src/libb --out /repos/vendor-b/repo/dist --arch amd64
xpn index --in /repos/vendor-b/repo/dist --source_id vendor-b
```

Merge and generate one xpse:

```bash
xpn index --mode merge \
 --in_repo /repos/vendor-a/repo \
 --in_repo /repos/vendor-b/repo \
 --out /repos/merged/xp_index.json

xpn resolve --in /repos/merged
xpn contract --in /repos/merged --deployment_id merged-app --profile_mode file --in_profile $WORK/kepler.json --out /repos/merged/contract.json
xpn bundle --in /repos/merged --in_profile $WORK/kepler.json
```

Merged package paths:

```text
sources/vendor-a/dist/liba_dev-v0.1.0_amd64.zxp
sources/vendor-b/dist/libb_dev-v0.1.0_amd64.zxp
```

Merging indexes is not simple JSON concatenation; it:

- verifies source_id, package digests, and environment digests;
- preserves pack operation_inputs;
- merges and constrains environment definitions;
- copies different zxp into separate source paths;
- rejects duplicate source_id or same identity with different sha256.

If an app in repository B depends on liba from repository A, repository B should explicitly declare external dependencies when building its candidate set alone:

```bash
xpn index --in /repos/vendor-b/repo/dist \
 --source_id vendor-b \
 --allow_external_deps
```

By default, index still requires dependencies within the repository to be complete. This option cannot be used with the merge command; the merged candidate set must satisfy
all package dependencies, and resolve generates the correct topological order across the cross-repository DAG.

After merging, the original repositories can be deleted, and the xpse can still complete check/install independently.

## 10. Scenario: hotfix and partial media

### 10.1 Target closure hotfix

```bash
xpn resolve --in $WORK/src/xpn_out --target base-lib
xpn contract --in $WORK/src/xpn_out --deployment_id demo-app --profile_mode file --in_profile $WORK/kepler.json --out $WORK/src/xpn_out/contract.json
xpn bundle --in $WORK/src/xpn_out --in_profile $WORK/kepler.json
```

You can also use the full instance ID:

```bash
xpn resolve --in "$WORK/src/xpn_out" \
 --target 'project_a/package:fmt#release-shared-glibc'
```

target outputs only the target and its dependency closure, without inheriting the full release. After installation, the original baseline is retained, and
version deviations or out-of-baseline instances are marked.

### 10.2 Single-package media

```bash
mkdir -p "$WORK/hotfix/dist"
xpn pack --in "$WORK/src/base-lib" --out "$WORK/hotfix/dist" --arch amd64
xpn index --in "$WORK/hotfix/dist" --no_release
xpn resolve --in "$WORK/hotfix" --target base-lib
xpn contract --in "$WORK/hotfix" --deployment_id demo-app --profile_mode file --in_profile "$WORK/kepler.json" --out "$WORK/hotfix/contract.json"
xpn bundle --in "$WORK/hotfix" --in_profile "$WORK/kepler.json"
xpn deploy --in "$WORK/hotfix/"*.xpse --install_root "$WORK/installed"
```

The medium must contain the target and the complete dependency closure; missing dependencies are rejected at the index or resolve stage. A hotfix medium without a release
retains the original baseline and marks version deviations or out-of-baseline instances; for custom layouts, pass a profile consistent with
the original medium explicitly.

## 11. Scenario: deployment profile, package-level and instance-level prefixes

### 11.1 Type-level default layout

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

Undeclared types use rootdir. All prefixes must equal rootdir or be located beneath it, must not contain `..`, and must not
contain NUL, CR, or LF, to avoid corrupting deb control and conffiles. Printable characters such as spaces, single quotes, dollar signs,
and backticks are allowed literally; the Schema and runtime agree.
`rootdir` can be `/`, meaning the logical prefix is placed directly under `install_root`. Physical paths are uniformly
`install_root + logical_prefix`; a custom `rootdir` is no longer stripped from physical paths.

For example, with `rootdir=/opt/xpn`:

| install_root | resource prefix | Actual path |
|---|---|---|
| `/` | `/opt/xpn` | `/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn` | `/tmp/env-a/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn/sdk` | `/tmp/env-a/opt/xpn/sdk` |

Installing a copy must explicitly specify `--install_root`; when omitted it defaults to `/`.
profile rules:
- bundle: explicit `--in_profile` > `media/xprofile.json` > explicit `--profile_mode builtin` > error; an explicit profile is copied verbatim to `media/xprofile.json`;
- deploy/check: explicit `--in_profile` > xprofile embedded in xpse > explicit `--profile_mode builtin` > error;
- `xprofile.json` is no longer searched upward, and `XPN_PROFILE` or `/etc/xpn/xprofile.json` is not read;
- when bundling a medium that already carries a custom xprofile again, `media/xprofile.json` is reused; to change the profile you must explicitly pass `--in_profile`.

### 11.2 Package-level and instance-level overrides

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
instance_prefix_map
→ package_prefix_map
→ prefix_map
→ rootdir
```

Package-level overrides apply to all versions, scopes, and build_id of a package with the same name; instance-level overrides apply only to the full instance ID.
Instance IDs do not contain the version, so overrides remain effective after upgrades.

### 11.3 Obtaining instance IDs

```bash
xpn check --in demo.xpse --install_root $WORK/installed --json > plan.json
python3 -c '
import json
for item in json.load(open("plan.json"))["actions"]:
 print(item["instance_id"])
'
```

You can also read `resolved[].instance_id` or `install_order[]` in `xp_lock.json`.

When the same zxp is reused by multiple instances, the xpse stores only one copy of the package file, but paths, file ledgers, hooks, deb
and recovery records remain independent per instance.

## 12. Scenario: unified instance plan, check, and dry-run

```bash
xpn check --in demo.xpse --install_root $WORK/installed --json
xpn plan --in demo.xpse --install_root $WORK/installed --out plan.json
```

Both output the same plan.v4. Each action contains:

```text
instance_id / name / build_id / version
package.file / package.sha256
logical_prefix / physical_prefix / strategy / paths
action / install_fingerprint
```

system providers only go into logical environment bindings (`.xpn/environment-bindings.json`; observed values such as `detected_version` live in `.xpn/environment-observations.json`) and do not generate zxp install actions.
check/dry-run does not create state, transactions, or staging, and does not automatically recover publication journals in the medium.

A formal install executes the same plan instance by instance and saves the plan as:

```text
.xpn/operations/<operation-id>/plan.json
```

## 13. Scenario: local copies and A/B environments

Explicit copies:

```bash
xpn deploy --in demo.xpse --install_root $WORK/env-a
xpn deploy --in demo.xpse --install_root $WORK/env-b
```

Explicit local copy:

```bash
cd "$WORK"
mkdir -p installed
xpn deploy --in demo.xpse --install_root installed
xpn list --install_root installed
xpn graph --installed --install_root installed
```

The install root is determined solely by `--install_root`; when unspecified, the field defaults to `/`, but `/` is unsupported and rejected at the entry point. `.xpn`, `installed/`
or `var/lib/xpn` are no longer discovered by searching upward. You must explicitly specify a dedicated install root:

```bash
xpn deploy --in demo.xpse --install_root "$WORK/env-a"
```

A tar copy can be installed by a regular user when the profile's `default_owner` and similar uid/gid equal the current user; the default `0:0` or a deb copy requires root. The state directory is fixed at `<install_root>/.xpn`.

## 14. Scenario: tar, deb, and mixed installation

Use deb for everything:

```bash
sudo xpn deploy --in demo.xpse --install_root "$WORK/installed" --strategy deb
```

Per-instance or per-package overrides:

```bash
sudo xpn deploy --in demo.xpse \
 --install_root "$WORK/installed" \
 --strategy tar \
 --strategy_for demo-core=deb
```

Rules:

- `--strategy tar/deb` at most once;
- the same package cannot be overridden repeatedly;
- override targets must exist in the plan;
- tar/deb can be mixed per instance;
- strategy switches, failure recovery, and undo all preserve the old strategy;
- deb Depends are generated from the Contract's same-package dependencies, not filtered by deployment strategy, and include mixed-strategy dependencies; installing into a copy root requires `dpkg --force-depends`, and dependency completeness is managed by prechecks and the state ledger.

View the copy's dpkg state:

```bash
dpkg-query \
 --root="$WORK/installed" \
 --admindir="$WORK/installed/.xpn/dpkg" -l
```

## 15. Scenario: signed media

xpse supports an optional `.xpse.sig` JSON detached signature. The metadata conforms to
`signature.v4.schema.json` and contains at least:

```json
{
 "spec": "xpn/4",
 "type": "signature",
 "subject": {
 "spec": "xpn/4",
 "type": "signature-subject",
 "media_sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
 "deployment_id": "<contract-deployment-id>",
 "key_id": "<keynum-or-fingerprint>",
 "created_at": "2026-01-01T00:00:00Z",
 "revoked": false
 },
 "algorithm": "pgp",
 "signature": "<actual signature text>"
}
```

This sidecar is generated by an external signer; XPN does not provide a `sign` command or private signing generation.

Trust inputs:

| Environment variable | Purpose |
|---|---|
| `XPN_PUBLIC_KEY` | minisign public key text |
| `XPN_KEYRING` | optional GPG offline keyring |
| `XPN_KEY_ID` | restrict accepted signer IDs |

Missing fields, unknown fields, type errors, invalid times, expiration, revocation, untrusted signatures, or media tampering are all
rejected before installation. Unsigned media does not implicitly require a key; sha256 only provides integrity, which is not equal to signature trust.

## 16. Scenario: removal, configuration, and reverse dependencies

```bash
xpn remove --target demo-data --install_root $WORK/installed
```

- by default, the target's exclusive private closure is also deleted;
- shared dependencies are not deleted automatically;
- after deleting files, directories within the package prefix that became empty as a result are cleaned up; the install root itself and shared prefixes under the system root `/` are not deleted;
- if there are reverse dependencies outside the closure, removal is rejected by default;
- `--allow_breaking_deps` allows breaking dependencies but does not cascade-delete the dependents;
- system remove only deletes bindings and does not uninstall external system environments.

`undo` likewise cleans up empty directories; if a directory still has files from other packages or user files, it is kept.

By default, user-modified conffiles are preserved; to completely purge them:

```bash
xpn remove --target demo-data \
 --install_root "$WORK/installed" \
 --purge_conffiles
```

There is currently no `remove --all`. To clear a copy, remove instances one by one in reverse dependency order.

## 17. Scenario: forward recovery, undo, and history

Recover a historical medium:

```bash
xpn deploy --in old-demo.xpse --install_root $WORK/installed
```

This does not modify old history; it creates a new forward operation. Only the instances in the old lock are handled, while other
extra packages are preserved.

Undo the most recent successful operation:

```bash
xpn undo --install_root $WORK/installed
```

undo walks the linear action chain to undo the most recent active instances and system bindings actually modified by a base with `has_effect=true`,
and commits them as new history; there is no REDO, and running undo again continues along the chain to undo an earlier base. Missing/corrupt archive material,
ownership/ledger inconsistencies, or unrecorded external occupancy are rejected fail-closed with zero writes.

View current state and single-instance details:

```bash
xpn list --install_root $WORK/installed
xpn list --json --install_root $WORK/installed
xpn show --target demo-data --install_root $WORK/installed
xpn graph --installed --install_root $WORK/installed
```

View history:

```bash
xpn history list --install_root $WORK/installed
xpn history show --operate_id '<operation-id>' --install_root $WORK/installed
xpn history diff --operate_id '<operation-id>' --install_root $WORK/installed --json
```

Operation archive:

```text
installed/.xpn/operations/<operation-id>/
├── operation.json
├── result.json
├── transaction.json
├── plan.json
├── state.before.json
├── state.after.json
├── input/
└── packages/
```

The operation archive stores `input/source.xpse` and the persisted media directory.

## 18. Scenario: unpack for inspection

```bash
xpn unbundle --in demo.xpse --out $WORK/demo-media
xpn unpack --in "$WORK/demo-media/sources/xpn_out/dist/base-lib_dev-v0.1.0_amd64.zxp" \
 --out "$WORK/base-lib-unpacked"
```

When the target is non-empty it is rejected by default; `--overwrite` first unpacks completely in a temporary directory and verifies it, then atomically swaps and replaces the old output via `renameat2(RENAME_EXCHANGE)`. When the filesystem does not support atomic exchange it fails closed, without silently falling back to a regular rename; if the archive is invalid, unpacking fails, or it is interrupted before the swap, the original directory is kept and the temporary directory for this run is cleaned up. Unpacking does not modify installation state.
For the boundary regarding existing files on the first `deploy`/`install`, see the deploy chapter in [03-cli-reference.md](03-cli-reference.md); that boundary does not apply to `unpack`.

## 19. Scenario: explicitly pinning historical inputs

By default the successful pointer follows the latest successful artifact. To pin a historical branch:

```bash
xpn pack --in_build_pointer build-A-successful.json
xpn index --in_pack_pointer pack-A-successful.json
xpn resolve --in_index_pointer index-A-successful.json
xpn contract --in <media-A-dir> --deployment_id demo-app --out <media-A-dir>/contract.json
xpn bundle --in <media-A-dir> --in_resolve_pointer resolve-A-successful.json
xpn deploy --in demo.xpse --in_bundle_pointer bundle-A-successful.json
```

Once explicitly specified, it does not fall back to the current pointer. Pointer state, operation ID, output digests, and media identity must match.

## 20. Scenario: Command JSON input

View the default configuration:

```bash
xpn pack --print_default_json
xpn install --print_default_json
```

View the configuration after CLI merging, without executing:

```bash
xpn pack --in app --arch amd64 --print_effective_json
```

Execute from JSON:

```json
{
 "spec": "xpn/4",
 "type": "command",
 "command": "install",
 "effective": false,
 "in": "plan.json",
 "media": "demo.xpse",
 "target": "package:demo#default"
}
```

```bash
xpn install --load install.json
```

Rules:

- input JSON and CLI are mutually exclusive, and each is first merged with the default configuration; field names are identical to CLI flags with `--` removed;
- missing spec/type/command are filled in;
- relative paths in JSON are relative to the directory containing the JSON file;
- CLI paths are relative to the current working directory;
- unknown fields, wrong types, and invalid combinations are rejected before creating the operation;
- the effective command and sha256 are recorded in the operation.

## 21. Failure recovery and troubleshooting

Common diagnostics:

```bash
xpn -v build
xpn -v check --in demo.xpse --install_root $WORK/installed
xpn --debug deploy --in demo.xpse --install_root $WORK/installed
```

Common messages:

| Message | How to handle |
|---|---|
| No successful build record | Build first; or explicitly use an external `--in_stage` |
| Workspace is missing a dependency project | Add the project or fix dependencies |
| Lock is held | Another XPN process is already working on the same install_root; this run is rejected immediately with zero side effects; wait for it to finish and retry; after the process dies (including SIGKILL) the kernel automatically releases flock, and the lock file may remain |
| Unfinished publication | check/dry-run rejects; use a formal modifying command to complete recovery |
| Media path conflict | Adjust payload, profile, or instance prefix |
| File conflict | First resolve local tar/deb file ownership; do not overwrite directly |
| Prerequisites not satisfied | Prepare system packages or system environments manually; no automatic apt install |
| Architecture/target mismatch | Use packages matching the target platform; do not rename to fake it |
| sha256/signature mismatch | Recopy the complete medium and sidecar files |
| Backup missing or corrupt | Keep the journal and recovery scene, repair the backup first, do not force-delete |
| Undo conflict | Handle subsequent state, dependency, or system binding changes first |
| Default install root `/` is not writable | Explicitly specify `--install_root`; it does not automatically fall back to a workspace copy |

Build logs are located at:

```text
<workdir>/xpn_out/logs/
```

Transaction recovery covers product files, xpn/dpkg state, policies, environment directories, and operation records. External side effects of hooks on system users,
services, databases, or devices are not guaranteed to be automatically reversed; C++ ABI, ODR, and actual loading still need to be verified by the package producer.

## 22. Disaster recovery and migration

### Local payload deleted or accidentally modified

Use the same zxp/xpse to run deploy again. The idempotency check verifies local files in addition to the install fingerprint: tar checks non-conffiles and symlinks
against the file ledger, and deb uses `dpkg --verify`. An abnormal instance is reported as
`重装(本机文件缺失或变化)` ("reinstall (local files missing or changed)") and will not wrongly report `跳过(相同)` ("skip (identical)"):

```bash
xpn check --in demo.xpse --install_root $WORK/installed --json
xpn deploy --in demo.xpse --install_root $WORK/installed
```

Administrator modifications to conffiles are still handled according to configuration preservation rules; external side effects of hooks are not automatically reversed as a result.

### installed.json lost

When `.xpn` still has data but `installed.json` is missing, list/show/deploy/remove/undo refuse to treat the install root
as an empty root. `history` can still be used to find the most recent succeeded operation with a committed transaction:

```bash
ROOT="$WORK/installed"
xpn history list --install_root $ROOT
xpn history show --operate_id '<operation-id>' --install_root $ROOT
cp "$ROOT/.xpn/operations/<operation-id>/state.after.json" \
 "$ROOT/.xpn/installed.json"
xpn list --install_root $ROOT
xpn deploy --in demo.xpse --install_root $ROOT
```

Only copy when you confirm that the after state of that operation is the desired state; if the state history is also unavailable, explicitly clean the entire corrupted root
and reinstall from media; you cannot delete only part of the ledger to disguise it as an empty root.

### Migrating the install root

Directly using `mv`/`cp` on the entire install root and then continuing to remove, undo, or deploy is not supported. The file ledger and success pointers record the original root
identity, and write operations on a copied root are rejected to avoid mistakenly deleting the old location. The correct procedure is to reinstall from the original medium into a new empty root:

```bash
xpn deploy --in demo.xpse --install_root $WORK/new-root
xpn list --install_root $WORK/new-root
# After verifying the new root, uninstall or deactivate the old root at its original path.
```

If the original medium is lost, you can retrieve `source.xpse` from the `.xpn/operations/<operation-id>/input/` of the corresponding committed
operation. Configuration changes, external service states, and hook side effects need to be migrated separately;
do not overwrite an old root that still has running workloads by reinstalling into a new root.

## 23. Verification entry points

Run the Rust unit tests at the root of this repository (running as root is recommended; some file ownership tests need chown privileges):

```bash
cargo build --release --locked
cargo test --release --locked
sudo cargo test --release --locked
```

Before release, it is recommended to run the end-to-end minimal workflow from earlier in this document once more from the source archive or a clean checkout (`create` → `build` → `pack` → `index` → `resolve` → `contract` → `bundle` → `verify` → `deploy` → `check`), to verify the install, query, and `undo` loop.
