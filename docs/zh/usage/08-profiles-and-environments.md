# 08 Profile、前缀布局与环境目录

> 本文面向使用者说明 `xprofile.json`、安装根/逻辑前缀物理映射、包级与实例级覆盖、权限条件以及 `environments.json` 环境定义。配置字段约束见本文及 [03-cli-reference.md](03-cli-reference.md)。

## 1. profile 是什么

`xprofile.json` 是部署 profile：定义类型级逻辑前缀布局（`prefix_map`）、默认部署策略（`default_strategy`）与 hooks 超时。它随介质或显式参数进入 `contract`/`xpse`，在目标机 `check`/`deploy` 使用。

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

- 未声明的类型使用 `rootdir`；
- 所有前缀必须等于 `rootdir` 或位于其下，不能包含 `..`、NUL、CR、LF；
- `rootdir` 可以是 `/`，表示逻辑前缀直接位于 `install_root` 下；
- 物理路径统一为 `install_root + logical_prefix`；自定义 `rootdir` 不会从物理路径中被剥离。

例如 `rootdir=/opt/xpn`：

| install_root | resource 前缀 | 实际路径 |
|---|---|---|
| `/`（不受支持，仅说明映射） | `/opt/xpn` | `/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn` | `/tmp/env-a/opt/xpn` |
| `/tmp/env-a` | `/opt/xpn/sdk` | `/tmp/env-a/opt/xpn/sdk` |

目标机写入口默认拒绝 `install_root=/`，必须显式提供专用安装根。

## 2. profile 解析优先级

- `bundle`：显式 `--in_profile` > `media/xprofile.json` > `--profile_mode builtin` > 报错；显式 profile 会原样复制到 `media/xprofile.json`；
- `deploy`/`check`：显式 `--in_profile` > xpse 内嵌 xprofile > `--profile_mode builtin` > 报错；
- 不向上查找 `xprofile.json`，不读取 `XPN_PROFILE` 或 `/etc/xpn/xprofile.json`；
- 再次 `bundle` 已带自定义 xprofile 的介质时复用 `media/xprofile.json`；要换 profile 必须显式 `--in_profile`；
- `--profile_mode` 可取值：`auto`（默认）、`file`、`builtin`；`contract`/`bundle` 不接受 `media`，`check`/`deploy` 的 `media` 要求 xpse 内嵌 xprofile；Effective Command 中不得保留 `auto`。

## 3. 包级与实例级覆盖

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
instance_prefix_map → package_prefix_map → prefix_map → rootdir
```

- 包级覆盖应用于同名包的所有版本、作用域和 `build_id`；
- 实例级覆盖只应用于完整实例 ID；实例 ID 不包含版本，升级后覆盖仍然有效。

查看计划中的实例 ID：

```bash
xpn check --in demo.xpse --install_root "$WORK/installed" --json > plan.json
python3 -c '
import json
for item in json.load(open("plan.json"))["actions"]:
 print(item["instance_id"])
'
```

也可以读取 `xp_lock.json` 的 `resolved[].instance_id` 或 `install_order[]`。同一 zxp 被多个实例复用时，xpse 只保存一份包文件，但路径、文件账、hooks、deb 与恢复记录仍按实例独立。

## 4. 环境目录 `environments.json`

`xpn/4` 使用仓库根 `environments.json` 描述既有 ROS、protobuf 等外部环境；它是扁平映射，不是 xpkg 依赖树，不支持 parent/include 继承。

```json
{
 "spec": "xpn/4",
 "type": "environments",
 "environments": {
 "ros": {
 "name": "ros",
 "root": "/opt/ros/humble",
 "version_kind": "named",
 "probe": {"files": ["/opt/ros/humble/setup.bash"]},
 "install_hint": "安装 ROS 2 Humble"
 }
 }
}
```

- 映射键必须等于定义 `name`；允许空 `environments`，但文件不能省略；
- 单环境 JSON 片段可通过 `xpn index --in_env_dir <目录>` 转换为目录；仓库根文件是后续事实来源，不要同时手工维护内容不同的两份定义；
- 片段导入与 `environments.json` 索引前会做完整结构校验：只允许上表字段及 `spec`/`type`/`source_id`/`provider`/`build_root`/`target_root`（未知字段和拼错的字段名一律拒绝）；`name` 非空且与映射键一致；`root` 省略时默认 `"/"`，显式提供时必须是以 `/` 开头的绝对路径，`build_root`/`target_root` 若提供同样须为绝对路径；`version_kind` 必须为 `named` 或 `semver`（`semver` 必须提供非空 `probe.version_command`）；`probe` 必须显式提供非空对象且字段和值类型合法（`files`/`libraries`/`commands` 为非空字符串数组、`header_symbols` 含 `file` 与 `symbols`），缺失或空 `probe` 会直接拒绝而不再补默认值；`provider` 若提供须为 `system`，`type` 须为 `environment`，`spec` 须为受支持版本，`source_id` 须为非空字符串，`install_hint` 须为字符串，目录字段须为字符串数组。任一片段不合法时报 `E_INDEX_INVALID` 并在错误中给出文件名，且不写出 `environments.json` 或 `xp_index.json`。此外，`preflight`/`plan`/`deploy` 与 `resolve` 读取介质内 `environments.json` 时也会逐条执行定义校验。`environments.v4.schema.json` 的字段白名单也已同步纳入 `install_hint` 和上述 6 个目录字段，运行时校验与 JSON Schema 保持一致。
- `index` 记录 `environments_sha256`，`bundle` 封装合并目录；多仓库合并后键为 `source_id:name`，定义增加 `source_id`；短环境名先按声明 xpkg 的来源仓库解析，跨仓库必须写 `source_id:name`，不存在或有歧义时拒绝。

常用字段：

| 字段 | 说明 |
|---|---|
| `name`/`root` | 本地环境名和默认安装根 |
| `build_root` | 构建机根；缺省回退 `root` |
| `target_root` | 目标机 probe/runtime 根；缺省回退 `root` |
| `version_kind` | `named` 或 `semver` |
| `include_dirs`/`library_dirs` | 构建头文件和链接目录，可为 root 相对路径 |
| `runtime_library_dirs` | 目标运行时库目录 |
| `bin_dirs` | 构建工具 PATH 目录 |
| `cmake_prefixes`/`pkg_config_dirs` | 构建包发现目录；pkg_config 同时设置 `PKG_CONFIG_LIBDIR` |
| `probe` | 至少一项实际探测规则（`files`、`libraries`、`commands`、`header_symbols`、`version_command`） |
| `install_hint` | 失败时的人工处理提示 |

## 5. prerequisites 与 system provider

`xpkg.json` 中：

```json
{
 "prerequisites": {
 "ros": "humble",
 "libprotobuf-dev": ""
 }
}
```

有同名环境定义时执行 probe，否则按 apt/dpkg 包检查，缺失即预检失败，不自动安装。

当依赖需要明确安装根、host/target 分离、构建变量或版本化绑定时，使用 system provider：

```json
{
 "dependencies": {
 "protobuf": {
 "range": "3.21.12",
 "provider": "system",
 "scope": "private",
 "environment": "protobuf-3_21"
 }
 }
}
```

system provider 只生成 environment binding，不复制系统文件，不进入包安装拓扑序；`check`/`install` 使用 `target_root` 再次 probe；system remove 只删除绑定；XPN 不自动安装或卸载系统包。构建时 build 只叠加当前依赖闭包并导出 `XPN_ENV_<依赖名>_ROOT` 等环境变量；`build_tools` 另行声明 host 工具，不进入目标 zxp。

## 6. 权限与安装根

- `install_root` 必须是专用目录，`/` 被拒绝；状态目录位于 `<install_root>/.xpn`，权限 `0700`；
- 写入入口需要 root，或满足 Contract 中全部 uid/gid 等于当前 euid/egid 等非 root 条件；非 root 完整矩阵未承诺；
- 普通用户可执行构建端命令与只读查询（`check`、`list`、`show`、`graph`、`history list/show/diff`）；
- 同一 `install_root` 同一时刻只允许一个 XPN 写进程，锁冲突立即拒绝（`E_LOCK_BUSY`，可重试），不等待、不排队。

更多环境验证示例见 [04-end-to-end-tutorials.md](04-end-to-end-tutorials.md) 第 7、11 节。
