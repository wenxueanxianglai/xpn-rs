# Onboarding existing CMake / ROS 2 projects to xpn

> Navigation: [User guide index](README.md) | This document is for existing source projects and explains how to add `xpkg.json` without rewriting the build system. For field details, see [`06-xpkg-authoring.md`](06-xpkg-authoring.md); for the CMake and colcon onboarding contract, see this document and [`06-xpkg-authoring.md`](06-xpkg-authoring.md).

xpn does not require projects to switch to a new build system. Onboarding comes down to three steps:

```text
add xpkg.json at the project root
→ keep/complete the existing CMake install or ROS ament_package/install
→ xpn build → pack → index/resolve/bundle → install
```

## 1. General steps

1. Create `xpkg.json` in the project root, alongside `CMakeLists.txt`, `package.xml`, or `payload/`.
2. Choose the correct `pkg_type`: `shared_library`/`static_library` for libraries, `executable` for programs, `ros` for ROS packages, `resource` for pure data, and `meta` for aggregation entry points.
3. Confirm the install rules of the build artifacts: `install(...)` for CMake, `install(...)` + `ament_package` for ROS. Files that are only compiled and not installed do not enter the xpn stage.
4. Run `xpn build` to check the stage, then run `xpn pack`.
5. If you need a full installation, continue with `index`/`resolve`/`bundle`/`install`; if you only deliver the zxp, packing is enough.

`xpkg.json` does not need an install prefix; the deployment location is determined by `xprofile.json`.

## 2. Existing CMake projects

### 2.1 Directory structure

```text
my-project/
├── CMakeLists.txt
├── include/my_project/api.h
├── src/api.cpp
└── xpkg.json # added
```

### 2.2 xpkg.json

Shared library example (copy directly from [`examples/xpkg/cmake-shared-library.json`](../../examples/xpkg/cmake-shared-library.json)):

```json
{
 "spec": "xpn/4",
 "name": "my-project",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "shared_library",
 "description": "My existing CMake library",
 "build_system": "cmake",
 "dependencies": {
 "fmt": ">=9.0.0 <10.0.0"
 }
}
```

For an executable, change `pkg_type` to `executable`; see [`examples/xpkg/cmake-executable.json`](../../examples/xpkg/cmake-executable.json) for an example.

### 2.3 CMake install rules

xpn's CMake adapter runs `cmake --install`, so **only files declared with `install(...)` enter the stage**.

Recommended for a shared library:

```cmake
install(TARGETS my_project
 LIBRARY DESTINATION lib
 ARCHIVE DESTINATION lib
 RUNTIME DESTINATION .)

install(DIRECTORY include/ DESTINATION include)
```

Recommended for an executable:

```cmake
install(TARGETS my_app RUNTIME DESTINATION .)
```

Why executables use `RUNTIME DESTINATION .`: when using the example profile in section 11.1 of [`04-end-to-end-tutorials.md`](04-end-to-end-tutorials.md), the logical prefix of `executable` is `{rootdir}/sbin`, so `my_app` at the stage root lands at `<rootdir>/sbin/my_app`. If an existing project installs to `bin/`, the final path becomes `<rootdir>/sbin/bin/my_app`; in that case, adjust the install destination, or override it explicitly with the profile's `package_prefix_map`/`instance_prefix_map`.

Common migration checks:

- Do not use absolute `DESTINATION` (for example `/usr/lib`); it may escape the stage; use relative directories.
- Headers, CMake config, and pkg-config files must all have `install(...)`, or consumers will not find them.
- Keep `find_package(...)` as is; during build, xpn adds dependency stages from the dependency closure to `CMAKE_PREFIX_PATH`.
- xpkg's `dependencies` should stay consistent with CMake's `find_package`; xpkg is responsible for xpn resolution, and CMake is responsible for build-time lookup.
- When extra CMake arguments are needed, write `cmake_args` instead of modifying the global CMake cache.

### 2.4 Build and pack

```bash
cd my-project
xpn build --in .
xpn pack --in . --arch amd64
```

`xpn build` generates `xpn_out/stage/<name>/<version>/<build_id>/...` and a success pointer; `xpn pack` reads that stage and generates the zxp.

### 2.5 Multi-project workspace

When you already have multiple CMake projects, put each project's `xpkg.json` in its project root and run in the common source root:

```bash
xpn build
xpn pack --arch amd64
xpn graph --in .
```

xpn recursively discovers all `xpkg.json` files, builds them in dependency topological order, and overlays only the current project's dependency stages, without stuffing the whole workspace into one package.

## 3. Existing ROS 2 packages

### 3.1 Directory structure

```text
my_ros_pkg/
├── CMakeLists.txt
├── package.xml
├── src/node.cpp
└── xpkg.json # added, at the same level as package.xml
```

### 3.2 xpkg.json

```json
{
 "spec": "xpn/4",
 "name": "my-ros-pkg",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "ros",
 "description": "Existing ROS 2 package",
 "build_system": "colcon",
 "prerequisites": {
 "ros": "humble"
 },
 "dependencies": {
 "rclcpp": {
 "range": ">=0.0.0",
 "provider": "system",
 "environment": "ros-humble"
 }
 }
}
```

You can copy [`examples/xpkg/ros2-node.json`](../../examples/xpkg/ros2-node.json). `pkg_type: ros` already implies colcon; writing `build_system: colcon` explicitly is clearer.

### 3.3 package.xml and versioning

- The existing `package.xml` continues to serve as the ROS build manifest; xpkg does not replace it.
- `package.xml` must contain exactly one `<version>` element; a missing or duplicate one is rejected before writing.
- `xpn bump --in . --part patch` (or `--set x.y.z`) updates both `xpkg.json` and `package.xml`, committing both in the same release transaction; on failure they are restored together.
- The build dependencies in `package.xml` should stay consistent with the xpn dependencies in xpkg; the former is used by colcon, the latter by xpn resolution and install ordering.

### 3.4 CMakeLists requirements

ROS packages still need `ament_package` and correct `install(...)`:

```cmake
find_package(ament_cmake REQUIRED)
find_package(rclcpp REQUIRED)

add_executable(my_node src/node.cpp)
ament_target_dependencies(my_node rclcpp)
install(TARGETS my_node RUNTIME DESTINATION lib/${PROJECT_NAME})

ament_package
```

xpn uses `colcon build --merge-install --install-base <stage>`; colcon has already performed the install, so `cmake --install` does not need to be run again. After the build, xpn cleans up workspace overlay files such as `setup.bash`, `local_setup.*`, and `.colcon_install_layout`, which are not product-level entry points.

### 3.5 Product setup and meta packages

If you need to give users a unified `setup.bash`/`setup.zsh`, do not put it inside the payload of a regular ROS package. Provide it explicitly with a `meta` package:

```json
{
 "spec": "xpn/4",
 "name": "my-product",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "meta",
 "dependencies": {
 "my-ros-pkg": "^0.1.0"
 }
}
```

The payload of a `meta` package can contain `setup.bash`/`setup.zsh`, using `@XPN_PREFIX@` for relocation at install time. For a complete example, see section 7 of [`04-end-to-end-tutorials.md`](04-end-to-end-tutorials.md).

### 3.6 Build and pack

```bash
cd my_ros_pkg
xpn build --in .
xpn pack --in . --arch amd64
```

In a ROS 2 Humble environment, `xpn build` uses colcon. The ROS/ament overlay is automatically derived from `dependencies` according to the actual variant and topological order and added to `AMENT_PREFIX_PATH`; there is no need to fill in package versions or `build_id` by hand. The full CMake package configuration resolution closure enters `CMAKE_PREFIX_PATH`, so native or precompiled dependencies and their `find_dependency()` can also be resolved. Include and link requirements are provided by the targets exported by the packages, without relying on global `CPATH`/`LIBRARY_PATH` overlays of the full closure.

## 4. Precompiled libraries or external build systems

If the project has no CMakeLists/package.xml and only provides an already-built `payload/`:

```text
foo/
├── xpkg.json
└── payload/
 ├── include/foo/foo.h
 └── lib/libfoo.so
```

Use `pkg_type: shared_library` and `xpn build --in foo`; when there is no build step, build atomically publishes the payload as a success stage. Precompiled packages should also provide a relocatable `fooConfig.cmake` and exported targets in the payload, so that consumers can use `find_package(foo CONFIG REQUIRED)`; when there are transitive dependencies, call `find_dependency()` in the Config. External build systems can also generate a complete stage first, then use:

```bash
xpn pack --in foo --stage_source external_stage --in_stage /tmp/foo-install-prefix --arch amd64
```

See section 6.3 of [`04-end-to-end-tutorials.md`](04-end-to-end-tutorials.md) for details.

## 5. Onboarding acceptance checklist

Before delivery, at least confirm:

```bash
xpn build --in .
xpn pack --in . --arch amd64
xpn index --in xpn_out/dist
xpn resolve --in xpn_out
xpn contract --in xpn_out --deployment_id demo-app --profile_mode file --in_profile /path/to/xprofile.json --out xpn_out/contract.json
xpn bundle --in xpn_out --in_profile /path/to/xprofile.json
xpn check --in <generated>.xpse --install_root /tmp/xpn-smoke
xpn deploy --in <generated>.xpse --install_root /tmp/xpn-smoke
xpn list --install_root /tmp/xpn-smoke
xpn undo --install_root /tmp/xpn-smoke
```

Check each item:

- `xpn_out/stage/...` contains only the files intended for delivery, with no build directories, test artifacts, or absolute paths.
- The zxp generated by `xpn pack` can be unpacked normally by `xpn unpack`, and the `payload/` paths match expectations.
- CMake consumers can find headers, libraries, and `CMakeConfig`/pkg-config files in the stage.
- ROS packages can find `lib/`, `share/`, and `ament` metadata in the colcon stage; the product setup is provided by a meta package.
- After installation, `xpn list` reports the correct version, instance ID, prefix, and file ledger; `undo` can restore it.
- After `xpn bump`, the versions in `xpkg.json` and `package.xml` match (ROS).

## 6. Delivery documentation and deb

For the steps to deliver documentation together with the deb, see [`09-offline-media-and-distribution.md`](09-offline-media-and-distribution.md): `build_debs.sh` generates amd64 debs by default (arm64 can be specified with `DEB_ARCHES=arm64`); that document describes how to package and deliver them together with this documentation and the schemas.
