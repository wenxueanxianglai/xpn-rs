# 02 安装、环境与源码构建

## 1. 平台与环境范围

当前实际验证范围（作为使用与支持说明的唯一依据）：

| 环境 | 状态 |
|---|---|
| Ubuntu 24.04 amd64 Docker（root，dpkg 1.22.6） | 已验证：离线构建、部署、DEB 干净 root 安装/重复安装/remove/purge/reinstall |
| Ubuntu 22.04 amd64 Docker（root，dpkg 1.21.1） | 已验证：离线构建、部署、DEB 干净 root 安装/重复安装/remove/purge/reinstall |
| 其他 Ubuntu amd64 环境 | 未验证，不承诺 |
| arm64（原生或跨架构） | 未验证，不承诺 |
| ROS Jazzy | 未验证，不承诺 |
| 非 Ubuntu 发行版 / 非 glibc | 未验证，不支持承诺 |
| 真实物理设备、断电/内核崩溃、远端 CI | 未验证 |
| Docker 升级路径、SIGKILL 完整矩阵 | 未验证（SIGKILL 仅覆盖测试中列出的场景） |
| WSL | 仅开发验证，不作为发布验证环境 |
| XFS 专项测试 | 未承诺覆盖（豁免项） |

已接受遗留项：`stage packages.json` 未绑定 manifest digest（P3 residual）；`cargo fmt`/`clippy`/panic 等既有质量债未声称消除。

目标机运行要求：Linux x86_64；二进制依赖 glibc（构建环境对应版本）与 libgcc-s1；`dpkg`/`dpkg-deb` 仅 deb 策略需要；`tar` 仅 tar 策略/备份需要；`minisign`/`gpg` 仅在验证对应签名时且存在签名 sidecar 时需要；`cmake`、`colcon`/ROS 2 Humble 按项目构建需求准备。XPN 不自动安装系统依赖。

## 2. 安装工具

### 2.1 从 deb 安装

```bash
sha256sum -c SHA256SUMS # 交付包内校验（存在时）
sudo dpkg -i debs/xpn_4.0.0-1_amd64.deb
xpn --version # 期望：xpn 4.0.0
xpn --help
```

工具自身 deb 安装落点：`/usr/bin/xpn`、`/usr/share/doc/xpn/LICENSE-MIT`、`/usr/share/doc/xpn/LICENSE-APACHE`、`/usr/share/doc/xpn/THIRD_PARTY_NOTICES`。工具 deb 不包含 Schema、示例或完整文档；这些位于源码/交付包的 `docs/` 下。

依赖缺失时 `dpkg -i` 可报 `libc6`/`libgcc-s1` 等依赖问题；在离线目标机需预先准备系统包或使用兼容系统环境。不得用 `--force-depends` 掩盖真实运行依赖。

### 2.2 从源码构建

环境：Linux；Rust/Cargo（Cargo.lock 固定依赖；已验证 Rust 1.97.0 与 1.100.1 工具链）；C/C++ 编译器与 CMake（CMake 场景）；ROS 2 Humble/colcon（ROS 场景）；`cargo-deb`、`dpkg-deb`（构建工具自身 deb，可选）。

```bash
# 在本仓库根目录执行
cargo build --release --locked
./target/release/xpn --version # xpn 4.0.0
```

离线构建（本地存在 vendored 依赖目录时；`target/test-vendor` 不随仓库跟踪）：

```bash
# 在本仓库根目录执行
cargo build --release --locked --offline \
 --config 'source.crates-io.replace-with="vendored-sources"' \
 --config 'source.vendored-sources.directory="target/test-vendor"'
```

产物：`target/release/xpn`（相对本仓库根目录）。

### 2.3 构建工具自身 deb（可选）

```bash
DEB_ARCHES=amd64 bash build_debs.sh
# 产物：dist/xpn_4.0.0-1_amd64.deb
```

注意：`cargo-deb` 工具在 Ubuntu 22.04 环境可能因 GLIBC 2.39 不兼容无法运行；这是构建工具兼容性限制，不影响 XPN 自身 product DEB 物化（由统一 DEB 构造器生成）。Ubuntu 22.04 上可用 XPN 二进制自身构建/部署产品介质；不要将 cargo-deb 失败误写为产品 DEB 失败。

### 2.4 从 crates.io 安装（cargo install）

已发布到 crates.io 后可直接安装 CLI 二进制（包名为 `xpn`，当前仅提供 CLI 二进制，不提供 Rust lib crate）：

```bash
cargo install xpn --locked
xpn --version # 期望：xpn 4.0.0
```

产物落在 Cargo bin 目录（通常为 `~/.cargo/bin/xpn`），需确保该目录在 `PATH` 中。目标平台与运行依赖同 §1 与 §2.1：仅支持 Linux（glibc），`deb` 策略需要 `dpkg`/`dpkg-deb`，签名验证按策略需要 `gpg` 或 `minisign`；cargo 安装不会安装这些系统依赖。

## 3. 环境检查

```bash
uname -m # x86_64
. /etc/os-release && echo "$ID $VERSION_ID"
ldd --version | head -1
dpkg --version | head -1 # deb 策略环境
xpn --version
xpn --help
```

需要验证签名时准备 `trust.json` 与公钥；默认策略 `none` 下无签名合法介质可直接 verify，输出 `status=verified`；显式 `required` 时无签名介质被拒绝；存在签名 sidecar 时任何模式都验证。

## 4. 运行前置与默认策略

- `install_root` 必须是专用目录，`/` 不被支持并拒绝；状态目录在 `<install_root>/.xpn`，状态目录权限 `0700`。
- 普通用户仅可执行构建端与只读查询；写入入口需要 root 或满足 Contract 全部 uid/gid 等于当前 euid/egid 等非 root 条件（当前 non-root 完整矩阵未承诺）。
- 默认签名策略 `none`；无 trust 文件时内置默认 `none`；显式配置 `mode=none` 需要受信 `trust.json` 与审计字段；CLI 无临时绕过开关。
- 常见安装/构建失败见 [05-troubleshooting.md](05-troubleshooting.md)。

## 5. 文档与交付

制作工具 deb、组合交付包与源码归档的方法见 [09-offline-media-and-distribution.md](09-offline-media-and-distribution.md)。
