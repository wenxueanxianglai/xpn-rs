# Schema 开发工具 / Schema Development Tools

本目录是 `xpn/4` v4 协议 JSON Schema 的开发源头工具，直接在独立库根目录运行，不依赖 monorepo 目录。

- **Schema 生成源头**：[`generate_schemas.py`](generate_schemas.py) — 内置全部 43 个 v4 Schema 定义，输出到 `docs/schemas/*.v4.schema.json`。
- **正负例夹具生成**：[`generate_fixtures.py`](generate_fixtures.py) — 输出 `docs/examples/schemas/` 下各目录样例、`manifest.json` 以及夹具基线 `inventory.json`。
- **Schema 与夹具校验**：[`validate_schemas.py`](validate_schemas.py) — 校验 Draft 2020-12 元模式、`spec`/`type` 常量、`additionalProperties`、正负例夹具以及 `inventory.json` 基线一致性。在 monorepo（存在 `tests/` 目录）还会强制交叉核对 `tests/expected-test-inventory.json` 的 `schema_fixtures`。
- **其他辅助工具**：[rust_type_diff.py](rust_type_diff.py)（Rust struct 字段与 Schema 属性静态对比报告）、[runtime_samples.py](runtime_samples.py) 与 [schema_to_runtime.py](schema_to_runtime.py)（用 `xpn` release 二进制对拍样例，支持 `--xpn` 指定二进制；默认查找 `<crate>/target/release/xpn`）。

## Python 依赖 / Python requirements

需要 Python 3.10+ 和 `jsonschema>=4.18`（必须包含 `Draft202012Validator`），以及 `boon` 无关的纯 Python 环境；仓库内 Rust 代码运行时校验使用 `boon` crate，与本工具互不影响。

```bash
python3 -m pip install 'jsonschema>=4.18'
```

## 修改 Schema 的标准流程 / Standard workflow

1. 在 `generate_schemas.py` 中修改或新增 Schema 定义，并同步更新 `validate_schemas.py` 的 `TYPE_OF` 映射。
2. 在 `generate_fixtures.py` 中同步维护对应正例/负例样例。
3. 运行生成器并自检：

   ```bash
   python3 tools/schema/generate_schemas.py
   python3 tools/schema/generate_schemas.py --check
   python3 tools/schema/generate_fixtures.py
   python3 tools/schema/validate_schemas.py
   ```

4. 若改动的 Schema 被 Rust 代码内嵌（位于 `assets/*.v4.schema.json`），把更新后的 `docs/schemas/<name>.v4.schema.json` 拷贝到 `assets/` 对应文件；内嵌资产一致性由 Rust 单元测试强制检查。
5. 运行 `cargo test --locked` 和 `cargo build --release --locked` 验证 crate。
6. 下游 monorepo 通过同步接收 `tools/schema/`、`docs/schemas/` 与 `docs/examples/schemas/`，并在 monorepo 侧更新/核对 `tests/expected-test-inventory.json` 的 `schema_fixtures` 后跑全量 Python 测试。

## 独立库 fail-closed 基线说明

独立库没有 `tests/` 目录时，`validate_schemas.py` 强制要求 `docs/examples/schemas/inventory.json` 存在且与 `manifest.json` 完全一致，同时要求 `docs/schemas/` 下的 `.v4.schema.json` 文件集合与 `TYPE_OF` 注册集合完全相等。缺失基线、夹具漂移或未注册的多余 Schema 文件都会导致非零退出。
