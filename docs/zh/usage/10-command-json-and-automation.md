# 10 Command JSON 与自动化

> 本文面向脚本/CI 用户，说明 Command JSON 输入、Raw/Effective、打印默认/生效 JSON、`--json` 结构化输出与退出码。机器可读字段合同见 [../schemas/command.v4.schema.json](../../schemas/command.v4.schema.json)。

## 1. 两种互斥的输入方式

```text
内置默认参数 + CLI → RawCommand → EffectiveCommand → 执行
内置默认参数 + --load FILE → RawCommand → EffectiveCommand → 执行
```

```bash
xpn pack --in /work/app --arch amd64 --out /work/media/dist
xpn pack --load /work/commands/pack.json
```

- `--load` 与全部业务 CLI 参数互斥（包括 `--in`、`--out`、`--dry_run`、目标与策略参数），值相同也拒绝；`--json`、`--verbose`、`--debug` 是显示参数，可以共存；
- `--load` 与 `--print_default_json`、`--print_effective_json` 互斥；`--print_default_json` 与业务参数互斥；
- 输入 JSON 与 CLI 字段名完全相同：去掉 CLI 前导 `--` 即为 JSON 字段（统一 snake_case）；
- JSON 内相对路径相对于 JSON 文件所在目录，CLI 相对路径相对于当前工作目录；
- 未知字段、重复字段、错误类型、非法组合在创建 operation 或输出文件前以退出码 `2` 拒绝。

## 2. 查看默认配置与生效配置

```bash
xpn pack --print_default_json # 完整 Raw 默认模板，不执行
xpn install --print_default_json
xpn pack --in app --arch amd64 --print_effective_json # 合并后冻结为 Effective，不执行
```

- 默认 JSON 是完整 Raw 模板；自动输入使用 `in: null`，不是 `"in": "."`，因此模板移动目录后仍按调用者当前目录执行默认发现；
- 显式 CLI 相对路径以 cwd 为基准，显式 JSON 相对路径以 JSON 文件所在目录为基准；
- 以 `<命令> --print_default_json` 生成的文件可直接修改后交给 `--load`。

## 3. Raw 与 Effective

`effective=false` 或省略表示 Raw Command：字段可省略、路径可相对、`host/auto/null` 可请求默认行为。

`effective=true` 表示冻结命令：

- 本命令全部字段完整列出；可空字段为 `null`，布尔/数组可为 `false`/`[]`；
- 路径为词法规范化的绝对路径，架构与模式不再含 `host`/`auto`；
- 自动发现结果、profile 来源、成功指针与输出路径已固定；
- 加载时只做完整校验，不重新发现、不重新选择默认值，也不减少任何安全检查；
- 不属于当前命令的字段一律拒绝，不插入无关 `null`。

显式模式字段：

| 命令 | 字段 | Raw | Effective |
|---|---|---|---|
| `build`/`pack` | `mode` | `auto`/`project`/`discover` | `project`/`discover` |
| `pack` | `stage_source` | `auto`/`build_pointer`/`external_stage` | `build_pointer`/`external_stage` |
| `index` | `mode` | `auto`/`create`/`merge` | `create`/`merge` |
| `contract`/`bundle` | `profile_mode` | `auto`/`file`/`builtin` | `file`/`builtin` |
| `check`/`deploy` | `profile_mode` | `auto`/`file`/`builtin`/`media` | `file`/`builtin`/`media` |

`build`/`pack` 的发现结果由可重复 `in_project` 固化；`effective=true` 时不得重新扫描项目。`index` 的 `merge` 使用可重复 `in_repo`，此时 `in=null` 且必须显式提供 `out`。`pack` 的 `build_pointer` 要求 `in_build_pointer` 且 `in_stage=null`；`external_stage` 反之。

## 4. 规范文本完全可逆

EffectiveCommand 同时具有规范 argv、规范 CLI 与规范 JSON 表示：规范输出固定字段顺序、数组顺序、数字格式、字符串转义、缩进及末尾换行；规范 JSON 的所有对象键（含 `spec`/`type`/`command`/`effective`）按字典序排列，规范 CLI 业务参数使用相同顺序。

同一命令的规范 CLI 与规范 JSON 可以无损互转，且 `--json`/`--verbose`/`--debug`/`--load`/打印参数属于调用元参数，不进入业务 Command JSON。

## 5. `--json` 输出与自动化

- `--json`：stdout 只输出一个完整 JSON 文档；日志与错误 JSON 写 stderr；
- 所有 JSON 文档带 `spec: "xpn/4"` 与 `type`；命令结果、状态、计划、错误信封的字段约束见 `docs/schemas/` 下对应 `*.v4.schema.json`；
- 错误信封字段：`spec`、`type=error`、`code`、`category`、`command`、`field`、`message`、`retryable`；
- 退出码：`0` 成功/幂等 skip/只读检查通过；`1` 业务失败；`2` 参数或 Command JSON 错误；
- `check`、`list`、`show`、`graph`、`history list/show/diff` 只读且不写状态，可用于自动化断言。

## 6. 自动化示例

```bash
# 1) 生成 Raw 模板并固定输入
xpn deploy --print_default_json > deploy.json
# 编辑 deploy.json：in=media.xpse, install_root=/srv/app/root, json=true

# 2) 冻结为 Effective 以便审计/复现
xpn deploy --in media.xpse --install_root /srv/app/root --json --print_effective_json > deploy.effective.json

# 3) 执行并解析结果
xpn deploy --load deploy.json > result.json
python3 -c 'import json,sys; r=json.load(open("result.json")); print(r["type"], r.get("status"))'

# 4) 只读查询状态
xpn check --installed --install_root /srv/app/root --json
xpn history list --install_root /srv/app/root --json
```

批量/流水线注意：

- `history list/show/diff` 的 JSON `command` 分别为 `history list`、`history show`、`history diff`；
- 重复参数对应 JSON 单数键的数组（例如重复 `--target` 对应 `"target": [...]`），数组整体替换；
- `strategy` 默认策略最多一次，`strategy_for` 可重复但同一实例不得重复；release 三字段必须同时存在或同时缺失，并与 `no_release` 互斥；`work_jobs` 与 `compile_jobs` 均为大于零整数，不接受浮点/字符串；
- 参数错误不会创建 operation，也不会产生输出文件。
