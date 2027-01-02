# xpkg.json 编写指南

> 导航：[使用文档入口](README.md) ｜ 本文面向包生产者，说明如何编写源码侧的 `xpkg.json`。字段的完整约束以 [`schemas/xpkg.v4.schema.json`](../../schemas/xpkg.v4.schema.json) 和本文为准；现有 CMake/ROS 项目的接入步骤见 [`07-existing-projects.md`](07-existing-projects.md)。

`xpkg.json` 描述一个**逻辑包**：它是什么、如何构建、依赖什么、安装时需要哪些钩子和配置文件。它**不描述安装前缀**；实际部署路径由 bundle/install 使用的 `xprofile.json` 决定。

## 1. 文件位置和读取方式

- 每个源码项目根目录放一个 `xpkg.json`，与 `CMakeLists.txt`、`package.xml` 或 `payload/` 同级。
- `xpn build --in <项目目录>`、`xpn pack --in <项目目录>` 读取该文件。
- 在源码根执行 `xpn build` / `xpn pack` 时，xpn 会递归发现所有 `xpkg.json`，按依赖拓扑序处理。
- JSON 必须严格合法：不允许注释、重复 key 或未知字段；重复 key 会以字段路径报错。
- 源码侧可以省略 `arch`；`xpn pack --arch amd64|arm64` 会把 `arch` 注入包内 `.xpn/xpkg.json`。

## 2. 最小可用文件

一个 CMake 共享库的最小文件：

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

必填字段：

| 字段 | 约束 | 说明 |
|---|---|---|
| `spec` | 固定 `xpn/4` | 协议版本 |
| `name` | 小写字母/数字开头，可含 `._-` | 包名；也是默认 zxp 文件名的一部分 |
| `version` | 严格 `x.y.z` | 逻辑版本；不要写 `v1.0` 或两段版本 |
| `codename` | 小写字母开头，可含数字和 `-` | 发布代号 |
| `type` | 固定 `xpkg` | 信封对象类型 |
| `pkg_type` | 见下表 | 包类型，决定默认构建变体和部署语义 |

其余字段都可选。未知字段会被拒绝，不要写 `install_prefix`、`prefix` 之类的部署字段。
`type` 只作协议信封，固定为 `xpkg`；包类型由必填字段 `pkg_type` 表示。旧格式（`type` 直接写包类型、缺少 `pkg_type`）会被 Schema 与运行时拒绝。

## 3. 选择 pkg_type

| `pkg_type` | 典型来源 | 默认 `build_id` | 说明 |
|---|---|---|---|
| `shared_library` | CMake 共享库 | `release-shared-glibc` | 头文件、`.so`、CMake/pkg-config 元数据 |
| `static_library` | CMake 静态库 | `release-static-glibc` | 默认 linkage 为 static |
| `executable` | CMake 可执行程序 | `release-shared-glibc` | 安装到 profile 的可执行前缀 |
| `ros` | ROS 2 / colcon 包 | `release-shared-glibc` | 默认使用 colcon 构建 |
| `resource` | 纯数据、配置、脚本 | `default` | 不做编译；payload 直接发布 |
| `meta` | 组件聚合、产品入口 | `default` | 不编译；通常只提供依赖和 setup 文件 |

`pkg_type` 不直接决定安装目录；部署路径由 profile 的 `prefix_map`、`package_prefix_map` 和 `instance_prefix_map` 决定。

如果同一项目需要多个构建变体，可显式设置 `build_id`，或通过 `build` 改变 `build_type`/`linkage`，让默认 `build_id` 派生为不同值。不要手工伪造 `build_config_hash`；通常由工具计算。

## 4. 构建系统和构建配置

`build_system` 可选，值为 `cmake` 或 `colcon`。省略时的推断顺序：

1. `build_system` 显式值；
2. `pkg_type` 为 `ros` → colcon；
3. 项目根有 `CMakeLists.txt` → cmake；
4. 只有 `payload/` 或 `pkg_type` 为 `meta` → 无编译步骤。

建议现有项目显式写 `build_system`，避免目录结构变化导致推断改变：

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

CMake 适配器使用 `cmake --install`，因此项目必须用 `install(...)` 声明交付文件；`cmake_args` 会透传给 CMake 配置：

```json
"cmake_args": ["-DBUILD_TESTING=OFF", "-DCMAKE_POSITION_INDEPENDENT_CODE=ON"]
```

colcon 适配器使用 `colcon build --merge-install --install-base`，ROS 包必须正确声明 `install(...)` 和 `ament_package`。CMake 与 colcon 的接入步骤见 [`07-existing-projects.md`](07-existing-projects.md)。

## 5. 依赖

字符串简写等价于 `package` + `shared`：

```json
{
 "dependencies": {
 "base-lib": ">=0.1.0 <0.2.0",
 "fmt": "^9.0.0"
 }
}
```

完整对象形式支持 provider、scope、system 环境和 build selector：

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

要点：

- `provider` 只能是 `package` 或 `system`。
- `system` 必须指定 `environment`，且不能同时使用 `build` selector。
- `scope` 为 `shared` 或 `private`；私有依赖会进入实例私有路径。
- 字符串依赖也可以用 `dependency_scopes` 声明 scope；不要同时对同一依赖使用对象 `scope` 和 `dependency_scopes`。
- `build` selector 可指定 `build_id`、`build_type`、`linkage` 和 `features`。
- 版本范围支持精确值、`>=`、`>`、`<=`、`<`、`^`、`~` 和空字符串。
- xpkg 的依赖驱动 xpn 的解析；CMake `find_package`、ROS `package.xml` 仍要自行声明构建依赖，两边应保持一致。

`prerequisites` 是目标机前置条件，不是 DAG 依赖，也不会自动安装：

```json
"prerequisites": {
 "ros": "humble",
 "libfoo": "1.0"
}
```

有环境定义时执行 probe，否则按 apt/dpkg 包检查。需要版本化环境或特定生产者的依赖应使用 `provider: system`。

## 6. 常用可选字段

| 字段 | 用途 | 注意 |
|---|---|---|
| `description` | 人类可读描述、deb Description | 单行，不能含 CR/LF/NUL |
| `license` | 许可证标识，deb 元数据 | 单行 |
| `maintainer` | 维护者，deb 元数据 | 单行 |
| `build` | 显式构建配置：`system`/`build_type`/`linkage`/`features` | 与 `build_system` 一致 |
| `build_id` | 显式构建变体 slug | 小写字母/数字开头，可含 `-` |
| `build_config_hash` | 构建配置摘要 | 通常由工具计算，不建议手写 |
| `target` | 运行时平台约束 | 一旦使用，Schema 要求 `os`/`os_version`/`arch`/`libc`（`loader`/`cpp_abi` 可选） |
| `build_tools` | host 构建工具 `path`/`version`/`arch` | 只参与构建，不进入目标包 |
| `cmake_args` | 透传给 CMake / colcon `--cmake-args` | 字符串数组 |
| `exclude_paths` | pack 时排除的 payload 路径或目录 | 相对正斜杠路径 |
| `conffiles` | 用户配置普通文件 | 必须是 payload 中的相对路径 |
| `hooks` | 四阶段钩子 | 值必须为 `hooks/<phase>`，文件放在项目 `hooks/` |

`target` 的完整示例：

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

`target` 描述运行约束，不是编译器 toolchain；编译器/sysroot 仍由项目自己的构建配置负责。

`conffiles` 必须是 payload 中的普通文件，安装后作为用户配置保留；升级时未修改的配置会被保留，用户修改过的配置不会被覆盖。

`hooks` 的键只能是 `pre_install`、`post_install`、`pre_remove`、`post_remove`：

```json
"hooks": {
 "pre_install": "hooks/pre_install",
 "post_install": "hooks/post_install"
}
```

对应文件放在项目根的 `hooks/` 下。hooks 以 xpn 相同权限执行，不是沙箱；应幂等，外部副作用不在文件事务恢复保证内。

## 7. 完整示例

可直接复制的示例在 [`examples/xpkg/`](../../examples/xpkg)：

| 示例 | 场景 |
|---|---|
| [`cmake-shared-library.json`](../../examples/xpkg/cmake-shared-library.json) | CMake 共享库 |
| [`cmake-executable.json`](../../examples/xpkg/cmake-executable.json) | CMake 可执行程序 |
| [`ros2-node.json`](../../examples/xpkg/ros2-node.json) | ROS 2 / colcon 节点 |
| [`precompiled-library.json`](../../examples/xpkg/precompiled-library.json) | 只有 `payload/` 的预编译库 |
| [`resource.json`](../../examples/xpkg/resource.json) | 资源包 |
| [`meta.json`](../../examples/xpkg/meta.json) | 组件聚合和产品入口 |
| [`full-featured.json`](../../examples/xpkg/full-featured.json) | 依赖、`build`、`target`、`build_tools`、`hooks`、`conffiles` |

示例索引与说明见 [`examples/xpkg/README.md`](../../examples/xpkg/README.md)。

复制后至少修改 `name`、`version`、`codename` 和 `description`，并确认 `pkg_type` 与实际产物一致。

## 8. 校验和常见错误

先构建，再打包：

```bash
xpn build --in .
xpn pack --in . --arch amd64
```

`xpn build`/`xpn pack` 会校验 `xpkg.json`；也可以直接用 Schema 校验示例：

```bash
python3 - <<'PY'
import json
from jsonschema import Draft202012Validator
schema = json.load(open("docs/schemas/xpkg.v4.schema.json"))
value = json.load(open("path/to/xpkg.json"))
Draft202012Validator(schema).validate(value)
PY
```

常见错误：

| 错误 | 原因 |
|---|---|
| `未知项目类型` / `pkg_type` 错误 | `pkg_type` 不在 6 个枚举值内 |
| `包名非法` / `codename 非法` | 不符合小写标识符规则 |
| `版本必须为 x.y.z` | 版本不是三段数字 |
| `未知字段` | 写了 `install_prefix`、`prefix` 或拼错字段 |
| `重复 JSON 字段` | 同一对象出现重复 key；用字段路径定位 |
| `build_system 仅支持 cmake/colcon` | 构建系统拼写错误或使用了未支持的值 |
| `system provider 必须指定 environment` | system 依赖缺少环境定义 |
| `hooks.<phase> 必须指向 hooks/<phase>` | hooks 路径写错 |
| `无构建内容` | 既没有 CMakeLists/package.xml，也没有 `payload/`（meta 除外） |

## 9. 与 profile 的边界

`xpkg.json` 不写安装前缀。安装位置由 bundle/install 的 profile 决定：

```text
物理路径 = install_root + logical_prefix + payload 相对路径
```

因此同一个 zxp 可以在不同 profile、不同 `install_root` 下部署到不同位置。编写 `xpkg.json` 时只需保证 payload 相对路径、`conffiles`、hooks 路径正确，不要写死 `/opt/...`。
