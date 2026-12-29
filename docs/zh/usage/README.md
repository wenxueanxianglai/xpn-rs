# XPN 4.0.0 使用文档

> 语言：**简体中文** · [English version](../../en/usage/README.md) · [中文文档索引](../README.md)

> 面向用户的安装、构建、配置、部署、查询和故障排查入口。

> 协议字段约束见 [Schema 目录说明](../../schemas/README.md)，配置示例见 [xpkg 配置示例](../../examples/xpkg/README.md)。

## 阅读路径

| 目标 | 文档 |
|---|---|
| 了解 XPN 是什么、能做什么、不能做什么 | [01-getting-started.md](01-getting-started.md) |
| 安装工具、准备环境、从源码构建/构建 deb | [02-installation-and-build.md](02-installation-and-build.md) |
| 查全部 26 个 CLI 命令、参数、默认值、退出码、示例 | [03-cli-reference.md](03-cli-reference.md) |
| 按步骤完成从创建到部署/升级/移除/撤销/历史的端到端教程 | [04-end-to-end-tutorials.md](04-end-to-end-tutorials.md) |
| 排查参数、格式、依赖、验证、部署、磁盘/权限、状态/Undo、离线问题 | [05-troubleshooting.md](05-troubleshooting.md) |
| 编写 `xpkg.json` | [06-xpkg-authoring.md](06-xpkg-authoring.md) |
| 接入现有 CMake / ROS 2 项目 | [07-existing-projects.md](07-existing-projects.md) |
| 配置 xprofile、前缀布局、权限与环境目录 | [08-profiles-and-environments.md](08-profiles-and-environments.md) |
| 制作离线介质、构建和分发工具 deb/交付包 | [09-offline-media-and-distribution.md](09-offline-media-and-distribution.md) |
| 使用 Command JSON 和结构化输出来自动化 | [10-command-json-and-automation.md](10-command-json-and-automation.md) |

## 快速入口

```bash
# 查看版本与命令树
xpn --version
xpn --help

# 从源码构建/安装后的最小闭环（详见 04-end-to-end-tutorials.md）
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
xpn list --install_root ./installed --json
xpn history list --install_root ./installed --json
xpn remove --target demo --install_root ./installed --json
xpn undo --install_root ./installed --json
```

注意：默认 `install_root=/` 不受支持并在入口拒绝，必须使用专用安装根；写入口可能需要 root 或满足 Contract 所有权条件。默认签名策略为 `none`（合法无签名介质 verify 输出 `status=verified`）；`xpn sign` 命令已移除，签名 sidecar 由外部签名器生成，`verify`/TrustGate 继续验证。
