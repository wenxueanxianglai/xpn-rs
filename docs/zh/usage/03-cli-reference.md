# xpn 4.0.0 命令参考

> 导航：[使用文档入口](README.md) ｜ 本文是 **CLI 参数、默认值、约束与退出码的唯一权威**。
> 当前命令面为 **26 个叶子公开操作入口**；产品版本 `4.0.0`，协议 `xpn/4`。
> 命令语义与接口错误说明见本文第 1 节及 [10-command-json-and-automation.md](10-command-json-and-automation.md)；
> 机器可读 Command JSON 合同见 [`schemas/command.v4.schema.json`](../../schemas/command.v4.schema.json)。
> 本文参数与默认值以真实 `xpn <command> --help` / `--print_default_json` / `--print_effective_json` 为准。

## 1. 通用参数与退出码

所有命令支持：

| 参数 | 作用 |
|---|---|
| `--json` | stdout 只输出一个完整 JSON 文档；日志与错误 JSON 写 stderr |
| `-v/--verbose` | 输出实际路径、外部命令、生效参数（stderr） |
| `--debug` | verbose + 错误定位信息（stderr） |
| `--load FILE` | 从扁平 Command JSON 读取全部业务参数；与所有业务参数及打印参数互斥 |
| `--print_default_json` | 输出 Raw 默认模板，不执行 |
| `--print_effective_json` | 输出冻结后的完整参数，不执行 |
| `--effective` | Command JSON 中表示输入已冻结（Effective）；CLI 冻结输出时自动置 true |

退出码：`0` 成功/幂等 skip/只读检查通过；`1` 业务失败；`2` 参数或 Command JSON 错误。
所有 JSON 文档使用 `spec: "xpn/4"`。错误信封字段：`spec`、`type=error`、`code`、`category`、`command`、`field`、`message`、`retryable`。

## 2. 项目与构建（4）

### create

生成项目骨架。

- `--name <name>`（必填；小写字母/数字开头，可含 `._-`；`--out` 目录名必须与 name 一致）
- `--out <dir>`（默认 `<cwd>/<name>`）
- `--project_type shared_library|static_library|executable|ros|resource|meta`（默认 `shared_library`）
- `--codename <name>`（默认 `dev`）
- `--no_git`（不执行 `git init`/`git add`）
- 输出：项目目录；`--json` 输出 `type=create-result`。

### bump

更新项目版本。

- `--in <project>`（默认 cwd）
- `--part patch|minor|major` 与 `--set <x.y.z>` 互斥；均未指定时默认 `part=patch`
- 输出：`--json` 输出 `type=bump-result`；同时备份/恢复 xpkg 与 ROS `package.xml`。

### build

编译项目到 stage 树。

- `--in <dir>`（默认 cwd）
- `--in_project <dir>`（可重复；已冻结项目集合）
- `--mode auto|project|discover`（默认 `auto`；auto 按 in 下 xpkg/子项目自动判定）
- `--workdir <dir>`（默认 `in`）
- `--out <dir>`（默认 `<workdir>/xpn_out`）
- `--work_jobs/-j <n>`（依赖层级包级 worker 数，默认 `1`，必须 > 0）
- `--compile_jobs <n>`（单包内部并行编译任务数，默认 `8`，必须 > 0；传给原生 CMake `--parallel` 和 colcon `--parallel-workers`，并设置 `CMAKE_BUILD_PARALLEL_LEVEL`）
- 输出：`--json` 输出聚合 `type=operation-result`（`outputs.results[]`，含每包 `duration_ms` 和总 `duration_ms`）。

### pack

打包 `.zxp`。

- `--in <project>`（默认 cwd）
- `--in_project <dir>`（可重复）
- `--mode auto|project|discover`（默认 `auto`）
- `--stage_source auto|build_pointer|external_stage`（默认 `auto`）
- `--in_stage <dir>`（外部完整 payload 根；与 `--in_build_pointer` 互斥）
- `--in_build_pointer <file>`（build 成功指针）
- `--arch host|amd64|arm64`（默认 `host`；host 解析为宿主架构）
- `--out <dir>`（默认 `<in>/xpn_out/dist`）
- 输出：`.zxp`；`--json` 输出聚合 `type=operation-result`。

## 3. 清单、解析与介质（5）

### index

生成或合并 `xp_index.json`。

- `--in <dist-dir>`（create 模式；可自动向上发现 `xpn_out/dist`）
- `--in_repo <dir>`（可重复；提供时进入 merge 模式，且不允许 `--in`）
- `--in_pack_pointer <file>`（可重复）
- `--mode auto|create|merge`（默认 `auto`；auto 依 `in_repo` 判定）
- `--out <file>`（create 默认 `<in>/../xp_index.json`，即 dist 父级介质根；merge 必须显式）
- `--release_name/--release_version/--release_codename`（三者必须同时提供，与 `--no_release` 互斥）
- `--no_release`（部分介质，不宣称完整 release）
- `--allow_external_deps`（仅 create 模式）
- `--source_id <id>`、`--in_env_dir <dir>`
- 输出：`xp_index.json`、`environments.json`；`--json` 输出 `operation-result`。

### resolve

解析生成 `xp_lock.json`。

- `--in <media-dir>`（可自动向上发现介质目录）
- `--target <pkg-or-instance-id>`（可重复；包名、实例 ID 或解析目标）
- `--in_index_pointer <file>`
- `--out <file>`（默认 `<in>/xp_lock.json`）
- 输出：`xp_lock.json`；`--json` 输出 `operation-result`。

### contract

生成目标根无关的部署契约。

- `--in <media-dir>`（必须含 index/lock 等介质内容）
- `--deployment_id <id>`（必填；跨版本稳定）
- `--created_at <UTC ISO8601>`（可选，或 `--created-at`；显式契约创建时间；缺省使用当前 UTC）
- `--in_profile <file>`（显式 xprofile.json）
- `--profile_mode auto|file|builtin`（默认 `auto`；`media` 对 contract 不支持）
- `--out <file>`（默认 `<in>/contract.json`）
- 输出：`contract.json`（`type=contract`；直接输出契约文档）。

### bundle

生成自包含 `.xpse`。

- `--in <media-dir>`
- `--in_profile <file>`、`--profile_mode auto|file|builtin`（默认 `auto`；`media` 对 bundle 不支持）
- `--in_resolve_pointer <file>`
- `--out <file>`（默认按介质/profile 推导）
- 输出：`.xpse` + `.xpse.sha256`；`--json` 输出 `operation-result`。必须已生成 `contract.json`。

## 4. 检查、部署与介质检视（11）

> `xpn sign` 已从当前 `xpn/4` 命令面完全移除；所有 `sign` 调用（含 `--help`/`--json`/旧参数）统一返回 CLI 未知命令 rc2，不读取私钥、不生成 sidecar。签名 sidecar 由外部签名器按 `signature.v4` / `plan-signature.v4` 生成，`verify`/TrustGate 继续验证。

### verify

校验介质或计划。

- `--in <xpse|plan.json>`（必填）
- `--trust <trust.json>`
- 介质：`type=verify-result`、`subject_type=media`、`scope=full`、`status=verified`；默认策略 `none`/`optional` 允许无签名介质（合法即 `verified`）；显式 `required` 无签名拒绝；存在签名时仍验证，坏签名/不可信/撤销/过期拒绝； 输出 `deployment_id/media_sha256/contract{sha256,digest}/checks`，不输出 `sequence` 或签名字段。
- 计划：`subject_type=plan`、`scope=structure`，按内容识别（非仅扩展名），验证结构/自摘要；存在 sidecar 时验证签名（`plan_signature.mode=required` 缺签名拒绝）；plan 签名不是执行门禁。
- 输出：`verify-result`（`--json` 时完整 JSON；否则输出 status 文本）；验证失败时退出码非 0，stdout 输出 `status=failed` + `error` 的 `verify-result` 载荷，stderr 保留统一 error JSON； 移除序列/防回滚字段。

### check

只读可行性检查或本地完整性检查。

- 模式一：`--in <xpse>`（必填形式；不接受 media 目录或散装 zxp）+ `--install_root <root>`（默认 `/`，但根 `/` 安装不受支持并在入口拒绝）
 - 可选：`--in_profile`、`--profile_mode auto|file|builtin|media`、`--strategy tar|deb`、`--strategy_for <instance=tar|deb>`
 - 输出：只读 `type=plan`（**不创建状态目录/不改文件**）。
- 模式二：`--installed --install_root <root>`（显式必填，根 `/` 拒绝；与 `--in` 互斥）
 - 输出：`type=integrity-report`；报告 `ok/missing/modified/size_changed/type_changed/permission_changed/ownership_changed/superseded/pending_recovery` 等。
- 两种模式均不写状态、不建事务。

### plan

生成部署计划。

- `--plan_command install|remove|undo`（默认 `install`）
- `--install_root <root>`（默认 `/`，但根 `/` 安装不支持并在入口拒绝；remove/undo 需要显式专用根）
- `--out <file>`（省略则输出到 stdout）
- install 模式：`--in <xpse|media-dir>`（必填或自动向上发现介质；直接绑定该介质的 kind/摘要，无独立 `--media` 参数）。后续 `stage --media`、`apply/install --media` 必须使用与 `plan --in` **相同来源形态**（xpse 或 unbundle media dir）；xpse 与 media dir 的绑定摘要不同，混用会被派生一致性校验拒绝。
- remove 模式：`--target <pkg-or-instance>`（必填）、`--allow_breaking_deps`、`--purge_conffiles`
- undo 模式：沿线性动作链选择最近 active 且 `has_effect=true` 的 base，生成 `command=undo` 计划；无 REDO、无 `--to`、无 `--operate_id`；支持 `--allow_breaking_deps`（重算 `newly_broken`，可由 active chain 已提交节点授权继承，否则需显式参数，缺失返回 `E_AUTHORIZATION_REQUIRED` 零写入）
- 全模式可选：`--strategy_for <instance=tar|deb>`（可重复）
- 输出：`type=plan`（install/remove/undo 同一形状）。

### stage

按计划/介质物化 stage 树与 `stage-manifest`（不写目标状态）。

- `--in <plan.json>`（必填，install 计划）
- `--media <xpse|media-dir>`（必填；必须与 plan 来源一致以便复验）
- `--out <dir>`（必填）
- 输出：`stage/` 树、`contract.json`、`stage-manifest.json`；`--json` 输出 stage-manifest。
- 不获取 state lock、不写 installed-state/file-ledger/history。

### strategy

从 stage 生成 tar/deb artifacts 与 `artifact-manifest`。

- `--in <stage-manifest.json>`（必填）
- `--out <dir>`（必填）
- `--strategy tar|deb`（默认 `tar`）
- 输出：`artifacts/*.tar.gz|*.deb`、`artifact-manifest.json`；`--json` 输出 artifact-manifest。
- 只写 workspace，不安装、不写状态。
- 完整性校验：校验 stage-manifest 自摘要、contract 结构/digest 与 `media.contract_digest`、manifest items 与 contract entries 逐项绑定，以及 stage 树对象集合/类型/大小/摘要/链接目标；拒绝篡改、额外对象、符号链接逃逸与路径越界。校验后以目录 fd 流式复制到私有快照再打包，避免校验与使用间替换竞态。

### deploy

从 `.xpse` 一键部署（verify → plan → apply；事务内按 action.strategy 执行 tar 写入或 deb 物化/dpkg；独立 `stage`/`strategy` 命令不被本命令调用）。

外部对象边界（边界以 XPN 为主）：首次 `deploy`/`install` 遇到未记账既有普通文件或既有目录（含类型冲突/非空目录）时直接覆盖并接管，不备份、不负责恢复或保留原有文件，仅向 stderr 输出 `[warn]` 警告日志；不再写入 `external-dirs` 标记。`undo`/`transition` 重算路径保持：未记账对象占用目标路径或待删除受管目录含未记账内容 fail-closed（`E_TRANSITION_PATH_OCCUPIED`），transition 复用未记账既有目录时写入 `external-dirs` 标记且不纳入删除。

写入口互斥：同一 `install_root` 同时只允许一个 XPN 进程；已有状态目录时在读取/修改状态前获取 `<install_root>/.xpn/state.lock`（`flock LOCK_EX|LOCK_NB`），获取失败立即以退出码 1、`E_LOCK_BUSY`（`category=lock`，`retryable=true`）拒绝（消息含“另一个 xpn 进程正在处理此安装根，立即拒绝”），不等待、不修改任何目标文件/状态；不同 install_root 互不阻塞；SIGKILL 后锁由内核释放；获锁后重新读取并验证最新状态。`list`/`show`/`history`/`check --installed` 只读不取锁、不阻塞，pending 时报告 `pending_operations`/`pending_recovery`，并在 stderr/文本输出中明确警告“存在未完成操作(需恢复/状态未定)”。

根目录策略（产品约束）：`install_root=/` 的系统根安装不受支持；`deploy`/`install`/`apply`/`plan`/`check`/`remove`/`undo` 等入口在创建状态、锁或输出前明确拒绝，调用方必须显式提供专用安装根。Command JSON 默认字段值保留 `/` 以保持冻结参数面，但执行入口会拒绝该值。

提交后警告：一旦 `transaction.json` 的 `committed` 已持久化，成功指针写入或暂存清理失败按成功处理并输出警告，不回滚已提交状态；后续持锁命令在恢复阶段补发成功指针。若提交标记写入/同步返回错误但磁盘事务已是 `committed`，命令按已提交继续并输出警告。

- `--in <xpse>`（必填；不接受目录或散装 zxp）
- `--install_root <root>`（默认 `/`）
- `--in_profile <file>`、`--profile_mode auto|file|builtin|media`（默认 `auto`）
- `--strategy tar|deb`、`--strategy_for <instance=tar|deb>`（可重复）
- `--in_bundle_pointer <file>`
- **没有 `--dry_run` 参数**；只读检查使用 `check --in` 或 `plan`。
- 输出：正式执行为部署结果（`--json` 输出最近 `operation-result`/安装结果）。

### install

按计划安装单个实例。

- `--in <plan.json>`（必填）
- `--target <instance-id>`（必填；plan 中唯一要安装的实例）
- `--media <xpse|media-dir>`（必填；TrustGate 复验）
- **不接受 `--artifacts`、`--instance`、`--install_root`**；安装根只来自 plan。
- 输出：`type=install-result`（`--json`）。

### apply

执行已生成的部署计划。

- `--in <plan.json>`（必填）
- `--media <xpse|media-dir>`（install 计划必填；remove/undo 计划不需要）
- **不接受 `--artifacts`、`--install_root`**。
- 输出：install/remove/undo 计划均输出 `apply-result`（`command=apply`，remove/undo 的 action 记录在 `actions` 中）；直接 `xpn remove` 输出 `remove-result`。

### remove

卸载实例及其独占私有闭包。仅处理 XPN 管理文件（以所有权索引与账本为准）；首次 `deploy`/`install` 已按 XPN 边界覆盖接管的原有文件不备份、不负责恢复，未记账对象仍不擅自删除。写入口与 install/deploy 共享同一非阻塞 `install_root` 互斥锁，冲突立即拒绝零副作用。

- `--target <pkg-or-instance>`（必填）
- `--install_root <root>`（默认 `/`，但根 `/` 安装不支持并在入口拒绝）
- `--dry_run`（只输出卸载计划）
- `--allow_breaking_deps`、`--purge_conffiles`
- 输出：`--json` 为 `remove-result` 或 dry-run 的 `plan`。

### undo

沿线性动作链撤销最近一个 active 且 `has_effect=true` 的 base 节点，并从链起点重算目标状态。不存在 REDO：再次 `undo` 继续沿线性链撤销更早的 active base；轻量 no-op、metadata-only 节点不是 Undo 目标，binding-only 节点可被 Undo。受管对象漂移按目标状态对账；旧历史（缺 `archive-manifest.json`/`plan.json`/`action_chain` 或材料缺失/损坏）fail-closed；未记账外部对象占用目标路径或待删除受管目录含未记账对象返回 `E_TRANSITION_PATH_OCCUPIED` 零写入（已在 `external-dirs` 标记的外部目录不纳入删除，仅清理其内受管文件）。写入口使用同一非阻塞 `install_root` 互斥锁，冲突立即拒绝零副作用。

- `--install_root <root>`（默认 `/`，但根 `/` 安装不支持并在入口拒绝）
- `--dry_run`（只输出撤销计划）
- `--allow_breaking_deps`（重算 `newly_broken`；可由 active chain 已提交节点 `authorized_affected_instances` 证明则 `inherit:<op_id>`，否则必须显式传入；缺失返回 `E_AUTHORIZATION_REQUIRED` 零写入）
- 4.x 无 `--to`、无 `--redo`。
- 输出：`--json` 为安装/撤销结果，dry-run 为 `plan`。

### unbundle / unpack

展开介质或包。

共同参数：

- `--in <xpse|zxp>`（必填）
- `--out <dir>`（默认 `<cwd>/<in-stem>`）
- `--layout media|payload`（默认 `media`）
- `--select <glob>`（可重复）、`--exclude <glob>`（可重复）
- `--on_missing error|skip`（默认 `error`）
- `--on_extra ignore|warn|error`（默认 `warn`）
- `--dirs create|skip`（默认 `create`）
- `--empty_dirs keep|drop`（默认 `keep`）
- `--strip_prefix <p>`（可重复；仅取首个）、`--map <from:to>`（可重复）
- `--mode_source archive|fixed`（默认 `archive`）
- `--from_profile <file>`、`--from_plan <file>`、`--substitute`（需 from_plan）、`--apply_owner`（需 from_plan）
- `--overwrite`（允许原子替换输出）
- 不支持 `renameat2(RENAME_EXCHANGE)` 的文件系统必须 fail-closed 拒绝覆盖解包，不静默降级为普通 rename 回退。
- 输出：`type=unpack-result`；`unbundle` 产出 media dir（含 `media.json`、`source/source.xpse` 及 sidecar），`unpack` 产出包级内容；两者本身不安装、不写状态。

## 5. 查询与历史（8）

### list

- `--install_root <root>`（默认 `/`；根 `/` 安装不受支持，状态目录不存在时按无状态读取）
- 输出：`type=installed-list`（含 `pending_operations`）；包级 `codename/description/license/maintainer/source_provenance` 随状态返回，文本同时显示代号、描述和 Git commit/branch/dirty。pending 时同时向 stderr 输出“存在未完成操作(需恢复/状态未定)”警告，只读不修改状态。

### show

- `--target <pkg-or-instance>`（必填）
- `--install_root <root>`（默认 `/`）
- 输出：`type=installed-instance`；pending 时向 stderr 输出未完成操作警告。

### graph

- `--in <index|project>` 或 `--installed`（互斥）
- `--install_root <root>`（默认 `/`）
- `--out_dot <file>`、`--out_png <file>`（PNG 需 Graphviz `dot`）
- 输出：`type=dependency-graph` 或文本/DOT/PNG。

### history list / history show / history diff

- `history list`：`--install_root <root>`（默认 `/`），可选 `--actions` 与 `--json`。
- 默认 `history list`（L1 视图，方案 A）展示当前 Epoch 的 L1 原始命令终态记录，按 `cmd_seq` 升序：包含普通 `install`/`remove`、所有中间 `undo`（`kind="undo"`、`effect_kind="pop"`）、纯 no-op（`effect_kind="empty"`）以及事务内 `failed`/`recovered` 记录；`status` 映射为 `succeeded`/`failed`/`recovered`，条目含 `effect_kind` 与 `l2_digest_after`。`running` 记录不进入列表（仅在 pending 警告中提示）。完全撤销触发空栈归零后 `.xpn` 被原子墓碑化移除，列表返回空；旧 Epoch 记录不再保留。
- `history list --actions`（L2 视图）展示当前 L2 有效动作块栈（栈底在前、栈顶在后），JSON 输出含 `blocks` 与当前 `l2_digest`；只包含尚未被弹出的 push 块，不包含 `undo`、no-op 或 failed/recovered 记录。
- `history show --operate_id <id>`：`--install_root <root>`（默认 `/`）；按 L1 `operate_id` 查询单条原始命令详情，可查询中间 undo 与 failed/recovered 目录；Epoch 归零后旧记录不可查并返回“记录不存在”。
- `history diff --operate_id <id>`：`--install_root <root>`（默认 `/`）。
- 输出：`history-list`、`history`、`package-diff`；检测到 pending 事务时向 stderr 输出未完成操作（需恢复/状态未定）警告，只读不修改状态。
- `history` 容器本身不计入 26 个 leaf commands（`list`/`show`/`diff` 各计 1）。

## 6. 错误与安全边界

- `E_USAGE_*` 与参数缺失/组合错误：退出码 `2`；其余业务错误：退出码 `1`。
- 默认签名策略为 **`none`**：无签名介质允许，`verify` 对合法介质统一输出 `status=verified`；显式 `required` 无签名拒绝；**任何模式下存在签名 sidecar 都必须验证通过**（坏签名、不可信、撤销、过期拒绝）；容器/摘要链/成员完整性始终校验。 移除 `sequence`/防回滚检查（允许降级）。
- 默认策略 `none` 时不需要 `trust.json`；显式配置 `none` 的 trust 文件需受信权限与审计字段（`acknowledged_by/acknowledged_at/reason`）；`required` 需要受信 trust 与公钥/密钥环。
- plan 签名可选，不作为 install/apply 执行门禁；install/apply 执行 install 计划必须通过 `--media` 复验介质与 plan 派生绑定。
- 旧协议、旧容器、旧参数名和旧签名格式一律拒绝。
- 权限：构建端与只读查询为普通用户；`install`/`apply`/`deploy`/`remove`/`undo` 需要 root 或满足非 root owner 条件（contract 全部 uid/gid 等于当前 euid/egid 且根可写）。
