# 01 产品入门

## 1. XPN 是什么

XPN 是面向 Linux、C/C++、ROS 2 和嵌入式 Linux 软件交付场景的**离线软件包构建与部署管理工具**。它解决软件已经构建完成之后的交付问题：

- 把源码构建结果或预编译产物打包成确定性离线包（`.zxp`）；
- 把多个包、精确依赖、部署契约和 profile 组装成自包含离线介质（`.xpse`）；
- 在目标机上校验介质完整性/信任策略，生成部署计划并安装到指定安装根；
- 管理安装状态、文件账本、所有权与操作历史，支持升级、降级、修复、移除、线性 undo 和完整性检查。

XPN 是单二进制离线 CLI，不依赖常驻服务、数据库、网络或云端账户。

## 2. 解决什么问题

| 问题 | XPN 的做法 |
|---|---|
| 手工 tar 包无法表达依赖/权限/配置/来源 | `xpkg.json`、`zxp/4`、Contract、lock、profile 固化元数据与路径/权限/摘要 |
| 目标机离线、依赖版本漂移 | `index`/`resolve` 精确锁定，`bundle` 携带全部包与环境目录 |
| 安装前无法确认平台/依赖/冲突 | `check`/`plan`/预检/TrustGate 在写入前验证 |
| 失败后状态不一致 | 事务、备份、恢复、线性 undo 与 history |
| 不知道文件归谁管理 | file-ledger + ownership index + `check --installed` |
| 交付物来源不可信 | 外部签名 sidecar + TrustGate 验证（存在签名即验证；默认策略 `none`） |

## 3. 适用与不适用场景

**适用**：离线 Linux 设备软件交付；C/C++ 库/可执行程序/资源包/meta 包；ROS 2 colcon 产物；多版本并存（scope/build_id）；需要事务安装/撤销/完整性的专用安装根部署。

**不适用/不负责**：在线 OTA 服务端、在线仓库/自动下载、自动 `apt install`、设备发现/集群/批量管理、灰度发布、健康监控、A/B 激活与自动切回、交叉编译工具链、C++ ABI/RPATH 修复、hooks 沙箱、3.x 兼容迁移、Windows 原生支持。

**签名生成不在产品范围内**：XPN 不提供 `xpn sign`、私钥、签名生成或签名策略生成；这 **不等于取消 Verify/TrustGate**——现有介质/计划完整性、摘要、路径/类型、成员完整性与已有信任材料验证全部保留。

## 4. 核心工作流程

```mermaid
flowchart LR
 A["源码/外部产物 + xpkg.json"] --> B["pack → zxp/4"]
 B --> C["index → resolve → contract"]
 C --> D["bundle → xpse/4"]
 D --> E["verify (TrustGate)"]
 E --> F["deploy / plan + apply/install"]
 F --> G["installed-state / file-ledger / ownership / history"]
 G --> H["check / upgrade / remove / undo / history"]
```

1. **构建与介质**：`create`/`bump`（可选）→ `build` → `pack` → `index` → `resolve` → `contract` → `bundle`；
2. **验证**：`verify`（介质 `scope=full`）；
3. **部署**：一键 `deploy`（verify→plan→apply），或手动 `unbundle` → `plan` → `apply`/`install`；`stage`/`strategy` 为独立 workspace 检视/导出，不写状态；
4. **管理**：`check --installed`、`list`、`show`、`history list/show/diff`、`remove`、`undo`；升级/降级通过部署不同版本 `.xpse` 完成。

## 5. 下一步

- 安装/构建：[02-installation-and-build.md](02-installation-and-build.md)
- 命令参考：[03-cli-reference.md](03-cli-reference.md)
- 端到端教程：[04-end-to-end-tutorials.md](04-end-to-end-tutorials.md)
- 故障排查：[05-troubleshooting.md](05-troubleshooting.md)
