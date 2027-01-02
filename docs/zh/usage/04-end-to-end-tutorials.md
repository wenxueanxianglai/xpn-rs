# xpn 使用手册：命令、场景与操作闭环

> 导航：[使用文档入口](README.md) ｜ 本文负责按任务组织的可执行场景。

本文按“要完成的任务”组织，同时提供命令速查。参数的精确约定见
[`03-cli-reference.md`](03-cli-reference.md)，部署实例与操作链的使用方法见本文后续章节。

当前示例统一使用 xpn/4、amd64 和 `xpn` 命令（示例写作 `/usr/bin/xpn`）。

## 1. 先理解输入、输出和操作边界

xpn 管理的是**已经构建好的产物**，不负责在线源码仓库，也不规定项目必须使用
CMake 或 colcon。

```text
源码 + xpkg.json
→ build：生成中立 stage
→ pack：生成不可变 zxp
→ index：生成候选仓库
→ resolve：生成精确实例 lock
→ contract：绑定 deployment_id 与 profile，生成部署契约
→ bundle：绑定契约/profile，生成自包含 xpse
→ check/install：生成统一实例计划并执行
→ installed.json + files/ + operations/
→ hotfix / remove / undo（线性撤销，无 redo）
```

几个容易混淆的概念：

| 名称 | 含义 |
|---|---|
| zxp | 一份逻辑包的不可变构建产物，不是源码包 |
| instance_id | 一个 zxp 在特定作用域和 build_id 下的部署实例 |
| xprofile.json | 类型、包名和实例级部署规则 |
| xp_index.json | 候选包集合，不代表最终版本选择 |
| xp_lock.json | 精确实例、zxp、环境绑定和拓扑顺序 |
| plan | 目标机由 contract/介质 + install_root + 当前状态派生的唯一执行计划（install/remove/undo） |
| xpse | 自包含离线介质，可包含多个不同来源的 zxp |

`unbundle` 和 `unpack` 只解包查看。install 还负责预检、策略、hooks、文件账、
事务提交和恢复档案，并不只是两个解包命令的组合。

## 2. 安装 xpn 工具自身

从源码构建：

```bash
cargo build --release
```

构建并安装 deb：

```bash
DEB_ARCHES=amd64 bash build_debs.sh
sudo dpkg -i dist/xpn_4.0.0-1_amd64.deb
xpn --version
```

测试时也可以不安装，直接指定：

```bash
export XPN_CMD="$PWD/target/release/xpn"
```

发布源码时，先提交全部交付修改，再用 `git archive HEAD` 生成源码归档：

```bash
git status --short
git archive --format=tar.gz --prefix=xpn-4.0.0/ -o /tmp/xpn-4.0.0-source.tar.gz HEAD
sha256sum /tmp/xpn-4.0.0-source.tar.gz
```

`git archive HEAD` 只打包已提交到 HEAD 的文件，不包含 `target/`、构建产物或其他未跟踪/未提交文件。建议从最终归档解压重新构建并运行一次最小流程 smoke。

把用户文档与 amd64（若存在则含 arm64）deb 一起打包的步骤见 [`09-offline-media-and-distribution.md`](09-offline-media-and-distribution.md)。

本文的命令均写成 `xpn`。

## 3. 命令速查

### 3.1 构建和介质链

| 命令 | 主要用途 | 关键输出 |
|---|---|---|
| `create` | 创建源码项目 | xpkg.json、CMakeLists、payload 等骨架 |
| `bump` | 升级项目版本 | 更新 xpkg.json；ROS 同步 package.xml |
| `build` | 编译或发布预编译 payload | 成功 stage、operation、successful 指针 |
| `pack` | 将 stage/payload 打包 | zxp、pack operation |
| `index` | 建立或合并候选仓库 | xp_index.json、environments.json |
| `resolve` | 解析精确实例集合 | xp_lock.json |
| `bundle` | 绑定部署配置并封装介质 | xpse、xpse.sha256 |
| `contract` | 生成目标无关的部署契约 | contract.json |
| `plan` | 生成目标相关的部署计划 | plan.v4 JSON |
| `apply` | 执行已生成的部署计划 | 目标树、文件账、状态 |
| `verify` | 校验签名与信任策略 | 验证结果 |
| `check` | 只读可行性检查 | 成功状态或 plan.v4 JSON |
| `stage` | 按 plan/media 物化 stage 树 | stage-manifest |
| `strategy` | 从 stage 生成 tar/deb artifacts | artifact-manifest |
| `install` | 按统一计划安装单个实例 | 产品文件、状态、事务 |
| `apply` | 执行计划全部实例 | 产品文件、状态、事务 |
| `deploy` | verify → plan → apply 一键部署 | 产品文件、状态、事务 |
| `unbundle` | 展开 xpse | 介质目录 |
| `unpack` | 展开 zxp | 包内容目录 |

### 3.2 安装后管理

| 命令 | 用途 |
|---|---|
| `list [--json]` | 当前实例、release、baseline 和偏离状态 |
| `show --target <包或实例>` | 版本、策略、前缀、依赖和文件清单 |
| `graph` | 源码、候选或已安装依赖 DAG |
| `history list` | 操作历史列表 |
| `history show --operate_id <id>` | operation/result/transaction/plan/before/after 等完整档案 |
| `history diff --operate_id <id>` | 实例级版本、策略、路径和文件数变化 |
| `remove --target <包或实例>` | 卸载实例及其独占私有闭包 |
| `undo` | 逆转最近一次成功操作，并生成新的前进历史 |

### 3.3 全局旗标和结构化 JSON

```text
-v, --verbose 显示实际路径、外部命令和生效参数
--debug verbose + 错误堆栈
```

所有含业务参数的子命令还支持：

```text
--load <command.json>
--print_default_json
--print_effective_json
```

`--load` 与所有业务参数及两个打印参数互斥；`--json`、`--verbose`、`--debug` 只控制显示，可以共存。CLI 与扁平 Command JSON 同名且可完整互转，但禁止混合输入。

### 3.4 4.0.0 部署链

```bash
xpn contract --in "$MEDIA" --profile_mode file --in_profile /work/profile.json --out "$MEDIA/contract.json"
xpn plan --in "$MEDIA" --install_root /work/root --out /work/plan.json
xpn apply --in /work/plan.json --media "$MEDIA"
xpn verify --in /work/demo.xpse --trust /etc/xpn/trust.json
xpn install --in /work/plan.json --target 'package:demo#default' --media /work/demo.xpse
xpn apply --in /work/plan.json --media /work/demo.xpse
xpn stage --in /work/plan.json --media /work/demo.xpse --out /work/stage
xpn strategy --in /work/stage/stage-manifest.json --strategy tar --out /work/artifacts
```

4.0.0 只接受带 `contract.json` 的介质；`install` 只执行 plan 中的目标实例，`install_root` 只来自 plan；`apply` 执行全部实例。`plan --plan_command remove` 生成删除计划，`apply` 不需要介质。`stage`/`strategy` 为独立 workspace 检视/导出命令（不写状态、不被 apply/install 读取）；`deploy` 无 `--dry_run`（只读检查用 `check --in` 或 `plan`）。签名策略来自 `trust.json`/`XPN_TRUST`；未提供时默认 `none`（无签名介质验证合法时仍输出 `status=verified`，显式 `optional` 同样输出 `status=verified`，显式 `required` 拒绝无签名；存在签名仍验签）。`migrate` 从命令面删除，3.x 状态一律拒绝。`sign` 已从命令面完全移除，所有 `sign` 调用返回 CLI 未知命令 rc2；签名 sidecar 由外部签名器按 `signature.v4`/`plan-signature.v4` 生成，`verify`/TrustGate 保留验证。

## 4. 场景：从零创建、构建和安装单项目

### 4.1 创建 C++ 库

```bash
WORK=/tmp/xpn-usage-demo
rm -rf "$WORK"
mkdir -p "$WORK/src"
cd "$WORK/src"

xpn create --name base-lib
xpn build --in base-lib
xpn pack --in base-lib --arch amd64
```

默认生成 `shared_library`。其他类型：

```bash
xpn create --name calc-app --project_type executable
xpn create --name math-lib --project_type static_library
xpn create --name demo-data --project_type resource
xpn create --name demo-core --project_type meta
xpn create --name demo-node --project_type ros
```

create 还支持：

```bash
xpn create --name my-lib --out $WORK/src/my-lib --codename stable --no_git
```

源码 `xpkg.json` 只描述逻辑包，不写安装前缀；arch 在 pack 时注入，部署路径由
xprofile 决定。`xpkg.json` 的完整编写规则见 [`06-xpkg-authoring.md`](06-xpkg-authoring.md)；
如果要接入已有 CMake/ROS 项目而不是从零创建，见 [`07-existing-projects.md`](07-existing-projects.md)。

### 4.2 安装 xpse（最小安装单位）

```bash
# 一键部署（全部实例）
xpn deploy --in "$WORK/media/demo_kepler_dev-v0.1.0_amd64.xpse" \
 --install_root "$WORK/installed"

# 手动计划 + 单实例安装
xpn plan --in "$WORK/media/demo_kepler_dev-v0.1.0_amd64.xpse" \
 --install_root "$WORK/installed" --out "$WORK/plan.json"
xpn install --in "$WORK/plan.json" \
 --target package:demo#default --media "$WORK/media/demo_kepler_dev-v0.1.0_amd64.xpse"
```

deploy/check 只接受 `.xpse`；散装 `.zxp` 不是安装单位，媒介目录（unbundle 产物）可用于 `plan`/`stage`/`apply --media`，但 `check --in` 与 `deploy --in` 仍要求 `.xpse`。install 只执行 plan 中的目标实例，install_root 只来自 plan。安装计划始终来自自包含介质内的 contract、index、lock 和 profile，不读取本机状态补齐依赖。

### 4.3 升级版本

```bash
xpn bump --in $WORK/src/base-lib --part patch
# 或
xpn bump --in $WORK/src/base-lib --set 0.2.0
```

`--part` 与 `--set` 互斥。版本源只有 xpkg.json；ROS 项目会同步 package.xml，两个文件
通过同一 publication 提交，失败时一起恢复，不允许只升级其中一个文件。package.xml 必须
恰好包含一个 `<version>` 元素，缺失或重复时在写临时文件前拒绝。ROS 项目缺少 package.xml
也在任何写入前拒绝；非 ROS 项目无 XML 可正常升版。

## 5. 场景：同工作区多项目和依赖

假设 `calc-app/xpkg.json` 声明：

```json
{
 "dependencies": {
 "base-lib": ">=0.1.0 <0.2.0"
 }
}
```

在共同源码根执行发现模式：

```bash
cd "$WORK/src"
xpn build
xpn pack --arch amd64
```

xpn 会：

- 递归发现所有 xpkg.json；
- 按依赖拓扑序构建；
- 只叠加当前项目的依赖闭包 stage；
- 为每个项目保存 effective command 和 operation 记录；
- 按项目分别打包。

xpkg 不替代 CMakeLists。项目仍需自行声明 `find_package`、`target_link_libraries`
或其他构建系统依赖。

查看 DAG：

```bash
xpn graph --in .
xpn graph --in . --out_dot $WORK/source.dot
```

## 6. 场景：资源、meta 和预编译库

### 6.1 资源包

资源文件直接写入 payload：

```bash
mkdir -p "$WORK/src/demo-data/payload/share/demo-data"
echo hello > "$WORK/src/demo-data/payload/share/demo-data/message.txt"
xpn pack --in $WORK/src/demo-data --arch amd64
```

无编译内容但存在 payload 时，build 也会原子发布成功 stage。因此资源包不仅可以
pack，还能作为其他项目的构建依赖。

### 6.2 meta 集成包

meta 用于描述产品组成、公共入口和公共 hooks，不复制组件文件：

```json
{
 "spec": "xpn/4",
 "name": "demo-core",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "meta",
 "dependencies": {
 "base-lib": ">=0.1.0 <0.2.0",
 "calc-app": ">=0.1.0 <0.2.0",
 "demo-data": ">=0.1.0 <0.2.0"
 }
}
```

meta 可以发布空 stage，也可以携带公共 payload：

```text
demo-core/payload/
├── setup.bash
├── setup.zsh
└── share/demo-core/release.json
```

卸载 demo-core 不等于自动卸载所有组件。组件是否继续保留，取决于实际反向依赖和
独占私有闭包规则。

### 6.3 第三方预编译 C++ 库

预编译库不需要 CMakeLists，也不需要执行外部编译命令：

```text
foo/
├── xpkg.json
└── payload/
 ├── include/foo/foo.h
 └── lib/
 ├── libfoo.so.1
 └── libfoo.so -> libfoo.so.1
```

```json
{
 "spec": "xpn/4",
 "name": "foo",
 "version": "1.0.0",
 "codename": "stable",
 "type": "xpkg",
 "pkg_type": "shared_library"
}
```

直接构建并打包：

```bash
xpn build --in $WORK/src/foo
xpn pack --in $WORK/src/foo --arch amd64
```

更多包类型、依赖、hooks 和完整字段示例见 [`06-xpkg-authoring.md`](06-xpkg-authoring.md) 与
[`examples/xpkg/`](../../examples/xpkg)。

build 会保留相对符号链接，并写正式 build operation 和 successful 指针。依赖 foo 的
项目就能通过依赖闭包获得头文件、库、CMake 和 pkg-config 搜索路径。

已有外部安装前缀时，也可以绕过 build，直接指定完整 stage：

```bash
xpn pack \
 --in "$WORK/src/foo" \
 --stage_source external_stage \
 --in_stage /tmp/foo-install-prefix \
 --arch amd64
```

`--in_stage` 的整个目录就是 payload，不会自动截取子目录。

第三方库选择 package 还是 system provider，看生命周期而不是看是否预编译：独立 zxp 由
xpn 安装、升级、卸载和 undo，始终使用 package provider；已有 `/opt/vendor` 且不复制文件时
使用 system provider；仅构建工具用 build_tools，仅 apt 存在性检查用 prerequisites。
若把第三方 `.so` 直接放进消费者 payload，它只是 vendored 文件，没有独立实例、依赖和
undo。不要同时用两种 provider 管理同一目标文件，也不需要引入 xpack 类型。

## 7. 场景：ROS 2 和 colcon

环境要求：Ubuntu 22.04、ROS 2 Humble 和 colcon。

```bash
xpn create --name demo-node --project_type ros
xpn build --in demo-node
xpn pack --in demo-node --arch amd64
```

ROS 使用 `colcon build --merge-install --install-base <stage>`。xpn 会清理 colcon
工作区 overlay 入口，不把这些文件当作产品入口。现有 ROS 2 包如何添加 `xpkg.json`、
同步 `package.xml` 版本和处理 `ament_package` 见 [`07-existing-projects.md`](07-existing-projects.md)。

产品级 `setup.bash` 和 `setup.zsh` 应由 meta 包显式提供，例如：

```bash
export XPN_ROOT="@XPN_PREFIX@"
export AMENT_PREFIX_PATH="$XPN_ROOT/ros/humble${AMENT_PREFIX_PATH:+:$AMENT_PREFIX_PATH}"
export CMAKE_PREFIX_PATH="$XPN_ROOT/ros/humble${CMAKE_PREFIX_PATH:+:$CMAKE_PREFIX_PATH}"
export LD_LIBRARY_PATH="$XPN_ROOT/ros/humble/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$XPN_ROOT/sbin:$PATH"
```

安装后（路径 = `install_root + rootdir`；默认 profile 为 `rootdir=/opt/xpn`）：

```bash
source "$WORK/installed/opt/xpn/setup.bash"
# 自定义 rootdir 时按同样公式定位，例如 rootdir=/kepler → installed/kepler/setup.bash
# zsh 使用 setup.zsh
```

## 8. 场景：生成完整离线介质

在源码根完成 build 和 pack 后：

```bash
cd "$WORK/src"
xpn index \
 --release_name demo \
 --release_version 0.1.0 \
 --release_codename dev
xpn resolve
xpn contract --deployment_id demo-app --profile_mode file --in_profile $WORK/kepler.json --out xpn_out/contract.json
xpn bundle --in_profile $WORK/kepler.json
```

index/resolve 的产物：

```text
xpn_out/
├── dist/*.zxp
├── sources/<source_id>/dist/*.zxp
├── xp_index.json
├── xp_lock.json
├── environments.json
└── successful-*.json
```

默认 xpse 文件名：

```text
<release>_<profile>_<codename>-v<version>_<arch>.xpse
```

release 可以自动推导，但唯一根存在多个版本时会拒绝，要求显式指定版本，绝不按候选
顺序选择。正式发布建议显式指定 name/version/codename。
`--no_release` 用于部分介质，不应冒充完整产品基线。

bundle 要求已有 lock，不会隐式重新选择版本。它会校验精确 zxp、系统绑定、拓扑序、
架构和最终路径冲突，并只封装 lock 选中的产物。

## 9. 场景：合并不同目录中的多个 zxp

两个仓库先分别建立 index：

```bash
xpn pack --in /repos/vendor-a/src/liba --out /repos/vendor-a/repo/dist --arch amd64
xpn index --in /repos/vendor-a/repo/dist --source_id vendor-a

xpn pack --in /repos/vendor-b/src/libb --out /repos/vendor-b/repo/dist --arch amd64
xpn index --in /repos/vendor-b/repo/dist --source_id vendor-b
```

合并并生成一个 xpse：

```bash
xpn index --mode merge \
 --in_repo /repos/vendor-a/repo \
 --in_repo /repos/vendor-b/repo \
 --out /repos/merged/xp_index.json

xpn resolve --in /repos/merged
xpn contract --in /repos/merged --deployment_id merged-app --profile_mode file --in_profile $WORK/kepler.json --out /repos/merged/contract.json
xpn bundle --in /repos/merged --in_profile $WORK/kepler.json
```

合并后的包路径：

```text
sources/vendor-a/dist/liba_dev-v0.1.0_amd64.zxp
sources/vendor-b/dist/libb_dev-v0.1.0_amd64.zxp
```

合并 index 不是简单拼接 JSON，而是：

- 校验 source_id、包摘要和环境摘要；
- 保留 pack operation_inputs；
- 合并并限定环境定义；
- 将不同 zxp 复制到独立 source 路径；
- 拒绝重复 source_id 或同身份不同 sha256。

如果仓库 B 的 app 依赖仓库 A 的 liba，仓库 B 单独建立候选集时应显式声明外部依赖：

```bash
xpn index --in /repos/vendor-b/repo/dist \
 --source_id vendor-b \
 --allow_external_deps
```

默认 index 仍要求本仓库依赖完整。该选项不能用于合并命令；合并后的候选集必须满足
全部 package 依赖，resolve 会按跨仓库 DAG 生成正确拓扑顺序。

合并后原仓库可以删除，xpse 仍能独立完成 check/install。

## 10. 场景：hotfix 与部分介质

### 10.1 目标闭包 hotfix

```bash
xpn resolve --in $WORK/src/xpn_out --target base-lib
xpn contract --in $WORK/src/xpn_out --deployment_id demo-app --profile_mode file --in_profile $WORK/kepler.json --out $WORK/src/xpn_out/contract.json
xpn bundle --in $WORK/src/xpn_out --in_profile $WORK/kepler.json
```

也可以使用完整实例 ID：

```bash
xpn resolve --in "$WORK/src/xpn_out" \
 --target 'project_a/package:fmt#release-shared-glibc'
```

target 只输出目标及依赖闭包，不继承完整 release。安装后保留原 baseline，并标记
版本偏离或基线外实例。

### 10.2 单包介质

```bash
mkdir -p "$WORK/hotfix/dist"
xpn pack --in "$WORK/src/base-lib" --out "$WORK/hotfix/dist" --arch amd64
xpn index --in "$WORK/hotfix/dist" --no_release
xpn resolve --in "$WORK/hotfix" --target base-lib
xpn contract --in "$WORK/hotfix" --deployment_id demo-app --profile_mode file --in_profile "$WORK/kepler.json" --out "$WORK/hotfix/contract.json"
xpn bundle --in "$WORK/hotfix" --in_profile "$WORK/kepler.json"
xpn deploy --in "$WORK/hotfix/"*.xpse --install_root "$WORK/installed"
```

介质必须包含目标及完整依赖闭包，缺依赖在 index 或 resolve 阶段即拒绝。不带 release
的 hotfix 介质保留原 baseline，并标记版本偏离或基线外实例；自定义布局时应显式传入
与原介质一致的 profile。

## 11. 场景：部署 profile、包级和实例级前缀

### 11.1 类型级默认布局

```json
{
 "spec": "xpn/4",
 "type": "profile",
 "name": "kepler",
 "rootdir": "/kepler",
 "default_strategy": "tar",
 "prefix_map": {
 "shared_library": "{rootdir}/sdk",
 "static_library": "{rootdir}/sdk",
 "executable": "{rootdir}/sbin",
 "ros": "{rootdir}/ros/humble",
 "resource": "{rootdir}",
 "meta": "{rootdir}"
 },
 "hooks": {"timeout_seconds": 60}
}
```

未声明的类型使用 rootdir。所有前缀必须等于 rootdir 或位于其下，不能包含 `..`，也不能
包含 NUL、CR 或 LF，避免破坏 deb control 与 conffiles。空格、单引号、美元符号
和反引号等可打印字符按字面值允许，Schema 与运行时一致。
`rootdir` 可以是 `/`，表示逻辑前缀直接位于 `install_root` 下。物理路径统一为
`install_root + logical_prefix`；自定义 `rootdir` 不会再从物理路径中被剥离。

例如 `rootdir=/opt/xpn`：

| install_root | resource 前缀 | 实际路径 |
|---|---|---|
| `/` | `/opt/xpn` | `/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn` | `/tmp/env-a/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn/sdk` | `/tmp/env-a/opt/xpn/sdk` |

副本安装必须显式给 `--install_root`；省略时默认 `/`。
profile 规则：
- bundle：显式 `--in_profile` > `media/xprofile.json` > 显式 `--profile_mode builtin` > 报错；显式 profile 会原样复制到 `media/xprofile.json`；
- deploy/check：显式 `--in_profile` > xpse 内嵌 xprofile > 显式 `--profile_mode builtin` > 报错；
- 不再向上查找 `xprofile.json`，不读取 `XPN_PROFILE` 或 `/etc/xpn/xprofile.json`；
- 再次 bundle 已带自定义 xprofile 的介质时，会复用 `media/xprofile.json`；要换 profile 必须显式传 `--in_profile`。

### 11.2 包级和实例级覆盖

```json
{
 "package_prefix_map": {
 "base-lib": "{rootdir}/vendor/base",
 "fmt": "{rootdir}/runtime/fmt"
 },
 "instance_prefix_map": {
 "project_a/package:fmt#release-shared-glibc": "{rootdir}/apps/project-a/runtime",
 "project_b/package:fmt#release-shared-glibc": "{rootdir}/apps/project-b/runtime"
 }
}
```

优先级：

```text
instance_prefix_map
→ package_prefix_map
→ prefix_map
→ rootdir
```

包级应用于同名包的所有版本、作用域和 build_id；实例级只应用于完整实例 ID。
实例 ID 不包含版本，所以升级后覆盖仍然有效。

### 11.3 获取实例 ID

```bash
xpn check --in demo.xpse --install_root $WORK/installed --json > plan.json
python3 -c '
import json
for item in json.load(open("plan.json"))["actions"]:
 print(item["instance_id"])
'
```

也可以读取 `xp_lock.json` 的 `resolved[].instance_id` 或 `install_order[]`。

同一 zxp 被多个实例复用时，xpse 只保存一份包文件，但路径、文件账、hooks、deb
和恢复记录仍按实例独立。

## 12. 场景：统一实例计划、check 和 dry-run

```bash
xpn check --in demo.xpse --install_root $WORK/installed --json
xpn plan --in demo.xpse --install_root $WORK/installed --out plan.json
```

两者输出同一份 plan.v4。每个 action 包含：

```text
instance_id / name / build_id / version
package.file / package.sha256
logical_prefix / physical_prefix / strategy / paths
action / install_fingerprint
```

system provider 只进入逻辑环境绑定（`.xpn/environment-bindings.json`；`detected_version` 等观测值位于 `.xpn/environment-observations.json`），不生成 zxp 安装 action。
check/dry-run 不创建状态、事务或 staging，也不自动恢复介质中的 publication journal。

正式 install 使用同一计划逐实例执行，并将计划保存为：

```text
.xpn/operations/<operation-id>/plan.json
```

## 13. 场景：本地副本和 A/B 环境

显式副本：

```bash
xpn deploy --in demo.xpse --install_root $WORK/env-a
xpn deploy --in demo.xpse --install_root $WORK/env-b
```

显式本地副本：

```bash
cd "$WORK"
mkdir -p installed
xpn deploy --in demo.xpse --install_root installed
xpn list --install_root installed
xpn graph --installed --install_root installed
```

安装根只由 `--install_root` 决定；未指定时字段默认 `/`，但 `/` 不受支持并在入口拒绝。不再向上发现 `.xpn`、`installed/`
或 `var/lib/xpn`。必须显式指定专用安装根：

```bash
xpn deploy --in demo.xpse --install_root "$WORK/env-a"
```

tar 副本在 profile 的 `default_owner` 等 uid/gid 等于当前用户时可普通用户安装；默认 `0:0` 或 deb 副本需要 root。状态目录固定位于 `<install_root>/.xpn`。

## 14. 场景：tar、deb 和混合安装

全部使用 deb：

```bash
sudo xpn deploy --in demo.xpse --install_root "$WORK/installed" --strategy deb
```

逐实例或按包覆盖：

```bash
sudo xpn deploy --in demo.xpse \
 --install_root "$WORK/installed" \
 --strategy tar \
 --strategy_for demo-core=deb
```

规则：

- `--strategy tar/deb` 最多一次；
- 同一包不能重复覆盖；
- 覆盖目标必须存在于计划；
- tar/deb 可以按实例混用；
- 策略切换、失败恢复和 undo 均保留旧策略；
- deb Depends 按 Contract 同包依赖生成，不按部署策略过滤，包含混合策略依赖；副本根安装需使用 `dpkg --force-depends`，依赖完整性由预检和状态账本管理。

查看副本 dpkg 状态：

```bash
dpkg-query \
 --root="$WORK/installed" \
 --admindir="$WORK/installed/.xpn/dpkg" -l
```

## 15. 场景：签名介质

xpse 支持可选的 `.xpse.sig` JSON 分离签名。元数据符合
`signature.v4.schema.json`，至少包含：

```json
{
 "spec": "xpn/4",
 "type": "signature",
 "subject": {
 "spec": "xpn/4",
 "type": "signature-subject",
 "media_sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
 "deployment_id": "<contract-deployment-id>",
 "key_id": "<keynum-or-fingerprint>",
 "created_at": "2026-01-01T00:00:00Z",
 "revoked": false
 },
 "algorithm": "pgp",
 "signature": "<实际签名文本>"
}
```

该 sidecar 由外部签名器生成；XPN 不提供 `sign` 命令与私有签名生成。

信任输入：

| 环境变量 | 用途 |
|---|---|
| `XPN_PUBLIC_KEY` | minisign 公钥文本 |
| `XPN_KEYRING` | 可选 GPG 离线 keyring |
| `XPN_KEY_ID` | 限制接受的签名者 ID |

字段缺失、未知字段、类型错误、非法时间、过期、撤销、不可信签名或介质篡改均在
安装前拒绝。未签名介质不会隐式要求密钥；sha256 只提供完整性，不等于签名信任。

## 16. 场景：卸载、配置和反向依赖

```bash
xpn remove --target demo-data --install_root $WORK/installed
```

- 默认同时删除目标的独占私有闭包；
- 共享依赖不自动删除；
- 删除文件后会清理包前缀内因此变空的目录；安装根本身和系统根 `/` 下的共享前缀不会被删除；
- 闭包外存在反向依赖时默认拒绝；
- `--allow_breaking_deps` 允许破坏依赖，但不级联删除依赖方；
- system remove 只删除绑定，不卸载外部系统环境。

`undo` 同样会清理空目录；如果目录仍有其他包的文件或用户文件，则保留。

默认保留用户修改过的 conffiles；彻底清除：

```bash
xpn remove --target demo-data \
 --install_root "$WORK/installed" \
 --purge_conffiles
```

当前没有 `remove --all`。需要清空副本时，可按依赖逆序逐个 remove。

## 17. 场景：前进恢复、undo 和历史

恢复历史介质：

```bash
xpn deploy --in old-demo.xpse --install_root $WORK/installed
```

这不是修改旧历史，而是创建一笔新的前进操作。只处理旧 lock 中的实例，保留其他
额外包。

撤销最近一次成功操作：

```bash
xpn undo --install_root $WORK/installed
```

undo 沿线性动作链撤销最近 active 且 `has_effect=true` base 实际修改的实例和系统绑定，
并将其作为新历史提交；不存在 REDO，再次 undo 继续沿链撤销更早 base。归档材料缺失/
损坏、ownership/ledger 不一致或存在未记账外部占用时按 fail-closed 拒绝且零写入。

查看当前状态和单实例详情：

```bash
xpn list --install_root $WORK/installed
xpn list --json --install_root $WORK/installed
xpn show --target demo-data --install_root $WORK/installed
xpn graph --installed --install_root $WORK/installed
```

查看历史：

```bash
xpn history list --install_root $WORK/installed
xpn history show --operate_id '<operation-id>' --install_root $WORK/installed
xpn history diff --operate_id '<operation-id>' --install_root $WORK/installed --json
```

操作档案：

```text
installed/.xpn/operations/<operation-id>/
├── operation.json
├── result.json
├── transaction.json
├── plan.json
├── state.before.json
├── state.after.json
├── input/
└── packages/
```

操作档案保存 `input/source.xpse` 和持久化介质目录。

## 18. 场景：解包查看

```bash
xpn unbundle --in demo.xpse --out $WORK/demo-media
xpn unpack --in "$WORK/demo-media/sources/xpn_out/dist/base-lib_dev-v0.1.0_amd64.zxp" \
 --out "$WORK/base-lib-unpacked"
```

目标非空时默认拒绝；`--overwrite` 会先在临时目录完整解包并校验，成功后通过 `renameat2(RENAME_EXCHANGE)` 原子交换替换旧输出；文件系统不支持原子交换时 fail-closed 拒绝，不静默回退普通 rename，归档无效、解包失败或交换前中断时保留原目录并清理本次临时目录。解包不修改安装状态。
首次 `deploy`/`install` 的既有文件边界见 [03-cli-reference.md](03-cli-reference.md) 的 deploy 章节；该边界不适用于 `unpack`。

## 19. 场景：显式固定历史输入

默认 successful 指针跟随最新成功产物。需要固定历史分支时：

```bash
xpn pack --in_build_pointer build-A-successful.json
xpn index --in_pack_pointer pack-A-successful.json
xpn resolve --in_index_pointer index-A-successful.json
xpn contract --in <media-A-dir> --deployment_id demo-app --out <media-A-dir>/contract.json
xpn bundle --in <media-A-dir> --in_resolve_pointer resolve-A-successful.json
xpn deploy --in demo.xpse --in_bundle_pointer bundle-A-successful.json
```

显式指定后不回退到 current 指针。指针状态、operation ID、输出摘要和介质身份必须匹配。

## 20. 场景：Command JSON 输入

查看默认配置：

```bash
xpn pack --print_default_json
xpn install --print_default_json
```

查看 CLI 合并后的配置但不执行：

```bash
xpn pack --in app --arch amd64 --print_effective_json
```

从 JSON 执行：

```json
{
 "spec": "xpn/4",
 "type": "command",
 "command": "install",
 "effective": false,
 "in": "plan.json",
 "media": "demo.xpse",
 "target": "package:demo#default"
}
```

```bash
xpn install --load install.json
```

规则：

- 输入 JSON 与 CLI 互斥，分别先与默认配置合并；字段名与 CLI 去掉 `--` 后完全相同；
- 缺省 spec/type/command 会补齐；
- JSON 内相对路径相对于 JSON 文件所在目录；
- CLI 路径相对于当前工作目录；
- 未知字段、错误类型、非法组合在创建 operation 前拒绝；
- effective command 和 sha256 会进入 operation 记录。

## 21. 故障恢复和排查

常用诊断：

```bash
xpn -v build
xpn -v check --in demo.xpse --install_root $WORK/installed
xpn --debug deploy --in demo.xpse --install_root $WORK/installed
```

常见提示：

| 提示 | 处理方式 |
|---|---|
| 没有成功 build 记录 | 先 build；或明确使用外部 `--in_stage` |
| 工作区缺少依赖项目 | 补项目或修正 dependencies |
| 锁被占用 | 同一 install_root 已有其他 XPN 进程处理，本次立即拒绝且零副作用；等待其结束后重试；进程死亡（含 SIGKILL）后内核自动释放 flock，锁文件可保留 |
| 未完成 publication | check/dry-run 会拒绝；使用正式修改命令完成恢复 |
| 介质路径冲突 | 调整 payload、profile 或实例前缀 |
| 文件冲突 | 先解决本机 tar/deb 文件所有权，不直接覆盖 |
| 前置项不满足 | 人工准备系统包或 system 环境；不自动 apt install |
| 架构/target 不符 | 使用匹配目标平台的包，不重命名伪造 |
| sha256/签名不符 | 重新复制完整介质和旁挂文件 |
| 备份缺失或损坏 | 保留 journal 和恢复现场，先修复备份，不要强删 |
| 撤销冲突 | 先处理后续状态、依赖或系统绑定变化 |
| 默认安装根 `/` 无写权限 | 显式指定 `--install_root`；不会自动回退到工作区副本 |

构建日志位于：

```text
<workdir>/xpn_out/logs/
```

事务恢复覆盖产品文件、xpn/dpkg 状态、策略、环境目录和操作记录。hooks 对系统用户、
服务、数据库或设备产生的外部副作用不承诺自动逆转；C++ ABI、ODR 和实际加载仍需
包生产者验证。

## 22. 灾难恢复与迁移

### 本机 payload 被删除或意外修改

使用同一个 zxp/xpse 再执行 deploy。幂等检查除安装指纹外还检查本机文件：tar 按文件账
校验非 conffiles 和符号链接，deb 使用 `dpkg --verify`。异常实例显示
`重装(本机文件缺失或变化)`，不会错误地 `跳过(相同)`：

```bash
xpn check --in demo.xpse --install_root $WORK/installed --json
xpn deploy --in demo.xpse --install_root $WORK/installed
```

conffiles 的管理员修改仍按配置保留规则处理；hooks 的外部副作用不会因此自动撤销。

### installed.json 丢失

`.xpn` 仍有数据而 `installed.json` 缺失时，list/show/deploy/remove/undo 会拒绝把安装根
当作空根。`history` 仍可用于查找最近 succeeded 且 transaction committed 的操作：

```bash
ROOT="$WORK/installed"
xpn history list --install_root $ROOT
xpn history show --operate_id '<operation-id>' --install_root $ROOT
cp "$ROOT/.xpn/operations/<operation-id>/state.after.json" \
 "$ROOT/.xpn/installed.json"
xpn list --install_root $ROOT
xpn deploy --in demo.xpse --install_root $ROOT
```

只在确认该操作的 after 就是所需状态时复制；若状态历史也不可用，应显式清理整个损坏根后
用介质重装，不能只删除部分账本来伪装空根。

### 迁移安装根

不支持直接 `mv`/`cp` 整个安装根后继续 remove、undo 或 deploy。文件账和成功指针记录原根
身份，复制根上的写操作会拒绝，避免误删旧位置。正确流程是在新的空根用原介质重装：

```bash
xpn deploy --in demo.xpse --install_root $WORK/new-root
xpn list --install_root $WORK/new-root
# 验证新根后，再按原根路径卸载或停用旧根。
```

原介质丢失时，可从对应 committed 操作的 `.xpn/operations/<operation-id>/input/` 取
`source.xpse`。配置修改、外部服务状态和 hooks 副作用需另行迁移；
不要用新根重装覆盖仍有业务运行的旧根。

## 23. 验证入口

在本仓库根目录运行 Rust 单元测试（建议 root 执行，部分文件属主测试需要 chown 权限）：

```bash
cargo build --release --locked
cargo test --release --locked
sudo cargo test --release --locked
```

发布前建议再从源码归档或干净检出执行一次本文前面的端到端最小流程（`create` → `build` → `pack` → `index` → `resolve` → `contract` → `bundle` → `verify` → `deploy` → `check`），验证安装、查询与 `undo` 闭环。
