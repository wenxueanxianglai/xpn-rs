# 文档与 deb 交付包

> 导航：[使用文档入口](README.md) ｜ 本文说明如何把 deb（amd64，可选 arm64）与用户文档、Schema 打成同一个交付包并生成源码归档。

## 1. 构建 deb

在本仓库根目录执行（需要 `cargo-deb` 与 `dpkg-deb`）：

```bash
DEB_ARCHES=amd64 bash build_debs.sh
```

产物：

```text
dist/xpn_4.0.0-1_amd64.deb
# arm64 仅在对应工具链/跨架构环境可用时构建（DEB_ARCHES=arm64 或 "amd64 arm64"）
```

如需改变 Debian revision：

```bash
DEB_REVISION=2 bash build_debs.sh
```

## 2. 组合交付包与源码归档

以下命令只使用系统自带工具和仓库内已存在的文件：

```bash
REL=/tmp/xpn-4.0.0-release
rm -rf "$REL" "$REL.tar.gz"
mkdir -p "$REL/debs"
cp README.md "$REL/"
cp -r docs "$REL/docs"
cp dist/xpn_4.0.0-1_*.deb "$REL/debs/"

(cd "$REL/debs" && sha256sum ./*.deb > SHA256SUMS)
tar -C /tmp -czf "$REL.tar.gz" "$(basename "$REL")"
sha256sum "$REL.tar.gz" > "$REL.tar.gz.sha256"
```

目录结构（`docs/` 内容以本仓库实际跟踪的目录为准）：

```text
xpn-4.0.0-release/
├── README.md
├── debs/
│   ├── xpn_4.0.0-1_amd64.deb
│   └── SHA256SUMS
└── docs/
    ├── zh/usage/
    ├── en/usage/
    ├── schemas/
    └── examples/
```

源码归档直接用 `git archive HEAD` 生成（只包含已提交文件，自动排除 `target/` 和未提交改动）：

```bash
git status --short
git archive --format=tar.gz --prefix=xpn-4.0.0/ -o /tmp/xpn-4.0.0-source.tar.gz HEAD
sha256sum /tmp/xpn-4.0.0-source.tar.gz
```

## 3. 交付前检查

```bash
REL=/tmp/xpn-4.0.0-release
tar -tzf "$REL.tar.gz" | head -40
rm -rf /tmp/xpn-release-check && mkdir -p /tmp/xpn-release-check
tar -xzf "$REL.tar.gz" -C /tmp/xpn-release-check
cd /tmp/xpn-release-check/xpn-4.0.0-release/debs
sha256sum -c SHA256SUMS
for deb in ./*.deb; do dpkg-deb -f "$deb" Package Version Architecture; done
```

可选：在 amd64 主机上用 qemu 检查 arm64 二进制：

```bash
rm -rf /tmp/xpn-arm64-check
mkdir /tmp/xpn-arm64-check
dpkg-deb -x xpn_4.0.0-1_arm64.deb /tmp/xpn-arm64-check
qemu-aarch64-static -L /usr/aarch64-linux-gnu \
 /tmp/xpn-arm64-check/usr/bin/xpn --version
```

## 4. 接收者使用

```bash
# amd64
sudo dpkg -i debs/xpn_4.0.0-1_amd64.deb

# arm64（若交付包含）
sudo dpkg -i debs/xpn_4.0.0-1_arm64.deb
```

文档入口是交付包根目录 `README.md`、中文 `docs/zh/usage/README.md` 与英文 `docs/en/usage/README.md`：

- 第一次使用：[01-getting-started.md](01-getting-started.md)
- 安装与构建：[02-installation-and-build.md](02-installation-and-build.md)
- 完整命令参考：[03-cli-reference.md](03-cli-reference.md)
- 端到端教程（离线介质、安装、升级、撤销）：[04-end-to-end-tutorials.md](04-end-to-end-tutorials.md)
- 编写 `xpkg.json`：[06-xpkg-authoring.md](06-xpkg-authoring.md)
- 接入现有 CMake/ROS 2 项目：[07-existing-projects.md](07-existing-projects.md)
- 协议字段约束与 Schema：[Schema 目录说明](../../schemas/README.md)

## 5. 发布物边界

交付包只包含：

- 已构建的 deb 及其校验和；
- 本仓库已提交的 `README.md` 和完整 `docs/` 目录（`zh/`、`en/`、`schemas/`、`examples/`）；
- 最终压缩包的 SHA-256 校验值。

不包含 `target/` 等编译缓存目录，也不包含未提交的工作区改动。发布前应先把代码与文档修改提交到 Git HEAD，再执行构建、打包和源码归档，确保交付对象与 Git HEAD 一致。
