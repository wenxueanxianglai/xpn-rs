# XPN

> 语言：**简体中文** · [English](README.md) · 中文文档索引：[docs/zh/README.md](docs/zh/README.md) · 英文文档索引：[docs/en/README.md](docs/en/README.md)

XPN 是面向 Linux 上 C/C++、ROS 2 与嵌入式 Linux 软件交付的**离线软件包构建与部署管理工具**。它把软件构建产物与精确依赖打包为可移植的离线介质（`.xpse`），在目标主机上校验完整性与既有签名、生成部署计划并安装到专用安装根，同时管理安装状态、文件账本、文件所有权与操作历史，支持升级、降级、重装、移除、线性 undo 与完整性检查。

协议：`xpn/4` · 二进制：`xpn` · 单一离线 CLI，无需守护进程、数据库、网络或云端账号。

## 平台与范围

- **平台：** Linux x86_64（glibc，已在 Ubuntu 22.04 与 24.04 amd64、dpkg 1.21.1 / 1.22.6 上验证）。不支持 Windows/macOS 原生运行及非 glibc 目标。
- **范围内：** 离线包构建与介质组装、依赖解析、部署契约与 TrustGate 验证、plan/deploy/install/remove/undo、安装状态/文件账本/所有权/历史、tar 与 deb 混合策略物化、环境绑定与前置条件检查。
- **范围外：** 在线 OTA 服务端、在线软件仓库或自动下载、自动 `apt install`、设备/集群批量管理、灰度发布、健康监控、A/B 激活与自动回退、交叉编译工具链、签名密钥管理（刻意不提供 `xpn sign`），以及 3.x 版本迁移。
- 按设计拒绝 `install_root=/`；同一安装根同一时刻只允许一个 XPN 写进程运行。

## 安装

### 从 crates.io 安装

```bash
cargo install xpn --locked
xpn --version    # xpn 4.0.2
```

工具链已在 Linux 上使用 Rust 1.97.0 与 1.100.1 验证。从源码构建只需要标准 Rust 工具链和链接器；依赖均为纯 Rust / crates.io crate（无需编译 OpenSSL C 库）。

### Debian 包（.deb）

预构建的 `.deb` 包随仓库 Release 发布（使用 `bash build_debs.sh` 通过 `cargo-deb` 构建）：

```bash
sudo dpkg -i xpn_4.0.2-1_amd64.deb
xpn --version
```

### 运行时系统工具依赖

XPN **不会**自动安装系统依赖。所需工具取决于具体工作流与策略：

| 工具 | 何时需要 |
|---|---|
| `dpkg`、`dpkg-deb`、`dpkg-query` | `deb` / 混合物化策略 |
| `tar` | `tar` 策略与备份 |
| `gzip`、`sh` / `bash` | DEB 构造及包维护者脚本 / 环境脚本 |
| `gpg` 或 `minisign` | 验证对应的 GPG 或 minisign 签名 sidecar（签名策略要求或存在 sidecar 时） |
| `cmake` 或 `colcon` + ROS 2（如 `/opt/ros/<distro>` 下的 Humble） | `xpn build` 构建 CMake 或 ROS 2 项目 |
| `git` | 创建项目（`xpn create` 未指定 `--no_git`）及 git 元数据探测 |
| `ldconfig`、`ldd`、`timeout`、`date` | 部署链接检查、命令超时控制、时间戳 |
| `dot`（Graphviz） | 可选的 PNG 依赖图渲染 |

XPN 从 `/etc/os-release` 读取系统配置，默认将信任与状态数据存放在 `/etc/xpn/trust.json` 和 `/var/lib/xpn`（可通过下表环境变量覆盖）。

## 快速开始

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

运行 `xpn --help` 或 `xpn <command> --help` 查看全部 26 个命令与参数。命令信封与 Schema 遵循 `xpn/4` 协议（43 个 JSON Schema）。

## 环境变量

| 变量 | 用途 | 默认值 |
|---|---|---|
| `XPN_TRUST` | 信任策略文件路径 | `/etc/xpn/trust.json` |
| `XPN_STATE_DIR` | 全局状态目录 | `/var/lib/xpn` |
| `XPN_KEYRING` | 验签使用的 GPG keyring 路径 | — |
| `XPN_PUBLIC_KEY` | minisign 验签公钥 | — |
| `XPN_DPKG_ADMINDIR` | 覆盖 `dpkg` admin 目录 | 系统默认 |
| `XPN_LANG` | 人类可读消息语言显式覆盖（`zh` 或 `en`）。未设置时按 locale（`LC_ALL` → `LC_MESSAGES` → `LANG`）自动判断：locale 为中文（`zh*`）时用中文，其余情况（含 `C`/`POSIX` 中性 locale 和未设置 locale）默认英文。作用于终端日志/打印、`--help` 文案及错误的 `message` 字段；协议 `code`、枚举值与 JSON 结构不变 | 自动（默认 `en`） |

## 文档

完整的 CLI 说明可运行 `xpn --help` 或 `xpn <command> --help` 查看（共 26 个命令）。

- [中文文档索引](docs/zh/README.md) ／ [中文使用文档](docs/zh/usage/README.md) — 安装、26 个 CLI 命令参考、端到端教程、`xpkg`/`xprofile` 编写、离线介质与故障排查
- [English documentation](docs/en/README.md) ／ [English usage guide](docs/en/usage/README.md) — English user guide, CLI reference, tutorials, and troubleshooting
- [JSON Schemas（`xpn/4`）](docs/schemas/README.md) — 协议 JSON Schema（中英双语说明）
- [xpkg 配置示例](docs/examples/xpkg/README.md) — CMake / ROS 2 / 资源包的元数据示例（中英双语说明）

内嵌在 crate 中的机器可读资产：

- `assets/command.v4.schema.json` — 命令 JSON 信封的 JSON Schema（`xpn/4` 协议）
- `assets/command-record.v4.schema.json` — L1 `command.json` 原始命令记录 JSON Schema
- `assets/installed-state.v4.schema.json` — 8 键三表 `installed.json` 状态 JSON Schema
- `assets/history-list.v4.schema.json` — `history list` 信封（L1 与 `--actions`）JSON Schema
- `assets/environments.v4.schema.json` — `environments` 信封与定义 JSON Schema
- `assets/commands/*.json` — 默认命令 JSON 示例（`build`、`pack`、`index`、`resolve`、`bundle`、`install`）
- `assets/xprofile.json` — 内置默认部署 profile（编译期内嵌）

## 许可证

本软件采用 Apache License, Version 2.0（`LICENSE-APACHE`）或 MIT 许可证（`LICENSE-MIT`）双许可，您可任选其一使用。

第三方许可证文本汇总在 `THIRD_PARTY_NOTICES` 中。
