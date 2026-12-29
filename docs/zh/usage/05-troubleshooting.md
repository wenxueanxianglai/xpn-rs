# 05 故障排查

> 先收集诊断信息：`xpn --version`、`xpn --debug <命令> --json`、`xpn history list --install_root <根> --json`、`cat /etc/os-release`、`ldd --version | head -1`。提交问题请附命令、退出码、stdout/stderr，不要附带私钥。

## 1. 参数/命令错误（退出码 2）

- 未知命令、未知参数、互斥参数、缺失必填参数、Command JSON 字段非法：退出码 `2`，错误信封含 `code/category/command/field/message/retryable`。
- 两种业务输入不得混合：CLI 参数与 `--load FILE` 互斥；`--print_default_json` / `--print_effective_json` 与业务参数互斥。
- `install_root=/` 被拒绝：提供专用安装根路径。
- 检查帮助：`xpn <command> --help`；机器可读默认值：`xpn <command> --print_default_json`。

## 2. 文件格式/协议错误

- 只接受 `spec=xpn/4`、`zxp/4`、`xpse/4` 与 38 个 v4 Schema；旧协议/旧容器/旧签名格式/未知字段/重复 JSON key 一律拒绝。
- `xpkg.json` 中 `type` 必须为 `xpkg`，`pkg_type` 必填（`shared_library|static_library|executable|ros|resource|meta`）；`version` 为 `x.y.z`；非法字段/路径/链接直接拒绝。
- 校验 Schema：字段约束以 `docs/schemas/*.v4.schema.json` 为准，可用任意 JSON Schema Draft-07 校验器（如 Python `jsonschema` 库）校验 JSON 文档。

## 3. 依赖解析/索引失败

- `index`：同一身份不同 sha256 冲突、重复/非法路径、非闭合依赖（未允许外部依赖时）会失败；合并仓库要求各输入为单仓库 index 且 `source_id` 唯一。
- `resolve`：无解/版本冲突、同名同版本多变体未指定构建选择器、全局 shared 冲突、依赖环、嵌套 private 均明确报错；按错误给出的实例/约束/来源修正，不要手工改 lock。
- 修改 index/lock 后 `bundle` 校验精确集合与 SHA；删除任一包会导致 bundle 失败。

## 4. Bundle / Verify / TrustGate 失败

- 介质必须包含 `contract.json`；无 contract 的 xpse 不是有效安装介质。
- `verify` 失败常见原因：内部摘要链不匹配（成员/contract/lock/profile/zxp 被修改）、成员缺失/替换、坏签名、密钥不受信、签名过期、key 被撤销、`trust.json` 的 `key_ids` 不含实际签名者、`plan_signature.mode=required` 缺计划签名。
- 默认 `signature.mode=none`：合法无签名介质 verify 输出 `status=verified`；显式 `required` 无签名介质拒绝；**任何模式下存在签名 sidecar 都必须验证通过**。
- `xpn sign`已移除（调用返回未知命令 rc2）；签名 sidecar 必须由外部签名器生成，XPN 只验证。

## 5. 部署失败/状态不一致

- `check --in <xpse> --install_root <root>` / `plan` 只读检查平台/依赖/路径/权限/前置条件；失败时不会写状态。
- 写入口（deploy/install/apply/remove/undo）在同一安装根使用非阻塞 state lock：若另一个 XPN 进程处理该根，立即以 `E_LOCK_BUSY`（rc1，可重试）拒绝、不等待、不修改目标；不要手工删除锁文件，等待后重试由内核释放死亡进程锁。
- 失败事务会按逆序恢复；若备份缺失/损坏，恢复/undo 显式失败并保留档案，不猜测恢复。
- `installed.json` 丢失但 `.xpn` 仍有数据时拒绝当作空根；不要手工重建状态文件。
- 文件被外部修改/删除：`check --installed --install_root <root> --json` 报告 `missing/modified/permission_changed/type_changed/ownership_changed/superseded/pending_recovery`；重新部署/修复该介质可修复受管文件。
- 首次安装遇到未记账既有普通文件/目录按 XPN 边界直接覆盖接管并打印 `[warn]`，不备份、不负责恢复；`remove`/`undo` 仅处理 XPN 管理文件；外部目录标记（`external-dirs`）不纳入删除。
- 安装根迁移/复制后不得继续使用旧路径；按新根重新规划。

## 6. 磁盘空间不足

- XPN 不在预检阶段承诺固定倍数磁盘预留，也不自定义 `E_DISK_SPACE`；当底层写入/fsync/rename 遇到空间不足（ENOSPC）时按事务失败处理：保留旧状态/按恢复流程处理，错误显式返回，不产生静默成功。
- 操作档案与包缓存默认保留；请预留足够空间给 `.xpn/operations/`、`.xpn/package-store/` 与 staging/备份。清理历史需谨慎并遵守操作档案保留要求（按需清理非当前保留范围的归档）。

## 7. Undo/Remove 失败

- remove 默认拒绝删除仍被依赖的实例；需要时显式 `--allow_breaking_deps`（会标记 broken），或先移除反向依赖。
- undo 仅沿线性 Action Chain 撤销最近 active 且 `has_effect=true` 的 base；无 REDO、无 `--to`；UNDO 不执行 hooks；缺少恢复材料的历史节点 fail-closed。
- `plan --plan_command undo` / `apply` 需要当前状态与历史一致；状态变化后重新生成计划；未记账外部对象占用目标路径或待删除受管目录含未记账内容返回 `E_TRANSITION_PATH_OCCUPIED` 零写入。
- 受管 conffile 默认保留；需要删除时显式 `--purge_conffiles`。

## 8. deb 策略失败

- deb 策略依赖 `dpkg`/`dpkg-deb`，通常需要 root；普通用户可使用默认 tar 策略或满足所有权条件。
- deb 依赖缺失/版本不满足属于 dpkg 正常拒绝；检查 Contract 依赖、prerequisites 与目标系统包。不要把 `--force-depends` 当作依赖缺失的修复。
- 统一 DEB 归档包含逻辑前缀祖先目录（如 `opt`、`opt/xpn-deb`），可在干净 root 直接 `dpkg -i`；若旧版本生成的 DEB 缺祖先目录，请使用当前版本重新物化。

## 9. 离线/签名/网络问题

- XPN 不需要联网；`index/resolve/bundle/verify/deploy` 全流程离线运行。构建依赖与系统包需提前准备。
- 没有 trust 配置时默认签名策略 `none`；强制签名需提供 `trust.json` 和对应公钥/密钥环（`XPN_PUBLIC_KEY` / `XPN_KEYRING` / `--trust`）；时间/过期/撤销/白名单按策略校验。
- 若介质由外部签名器签名后重新打包/修改，需重新生成签名 sidecar，否则摘要链/签名验证会失败。
