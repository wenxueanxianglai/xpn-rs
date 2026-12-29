# xpkg.json 示例 / xpkg.json Examples

## 中文说明

本目录是可直接复制的 `xpkg.json` 源文件示例，中文配套文档见
[`06-xpkg-authoring.md`](../../zh/usage/06-xpkg-authoring.md) 和
[`07-existing-projects.md`](../../zh/usage/07-existing-projects.md)。

| 文件 | 用途 |
|---|---|
| `cmake-shared-library.json` | 现有/新建 CMake 共享库 |
| `cmake-executable.json` | 现有/新建 CMake 可执行程序 |
| `ros2-node.json` | 现有 ROS 2 包（colcon） |
| `precompiled-library.json` | 只有 `payload/` 的预编译库 |
| `resource.json` | 资源包 |
| `meta.json` | 组件聚合和产品入口包 |
| `full-featured.json` | 展示 `build`、`target`、`build_tools`、依赖、`hooks`、`conffiles` 等可选字段 |

这些是**源码侧**的 `xpkg.json`；`arch` 由 `xpn pack --arch <amd64|arm64|all>` 注入，
`build_id`/`build_config_hash` 可由工具派生。示例应符合
[`../../schemas/xpkg.v4.schema.json`](../../schemas/xpkg.v4.schema.json)。

复制示例后至少修改 `name`、`version`、`codename` 和 `description`，并确认 `type`
与实际产物一致。`full-featured.json` 是字段展示示例：使用前需准备
`payload/etc/app.conf`、`hooks/pre_install` 和 `hooks/post_install`，并按实际平台修改
`target` 与依赖。

## English

This directory contains ready-to-copy source-side `xpkg.json` examples. See the English guide in
[`06-xpkg-authoring.md`](../../en/usage/06-xpkg-authoring.md) and
[`07-existing-projects.md`](../../en/usage/07-existing-projects.md).

| File | Purpose |
|---|---|
| `cmake-shared-library.json` | New or existing CMake shared library |
| `cmake-executable.json` | New or existing CMake executable |
| `ros2-node.json` | Existing ROS 2 package (colcon) |
| `precompiled-library.json` | Precompiled library containing only `payload/` |
| `resource.json` | Resource package |
| `meta.json` | Component aggregation / product entry package |
| `full-featured.json` | Demonstrates optional fields such as `build`, `target`, `build_tools`, dependencies, `hooks`, and `conffiles` |

These are **source-side** `xpkg.json` files: `arch` is injected by `xpn pack --arch <amd64|arm64|all>`, and `build_id`/`build_config_hash` can be derived by the tool. Examples validate against [`../../schemas/xpkg.v4.schema.json`](../../schemas/xpkg.v4.schema.json).

After copying an example, change at least `name`, `version`, `codename`, and `description`, and make sure `type` matches the actual artifact. `full-featured.json` showcases fields: before using it, provide `payload/etc/app.conf`, `hooks/pre_install`, and `hooks/post_install`, and adjust `target` and dependencies for your platform.
