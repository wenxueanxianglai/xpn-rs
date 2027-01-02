# Schema 目录说明 / Schema Directory Guide

## 中文说明

> 当前协议：`xpn/4`。本目录 `*.v4.schema.json` 为当前协议的机器可读合同（JSON Schema Draft 2020-12）。

本目录下共 43 个 `*.v4.schema.json` 文件，是 XPN 4.0.0 的协议 Schema。
字段、类型、必填、枚举和 `additionalProperties` 约束以这些文件为准。
所有文件均为 Draft 2020-12 JSON Schema，无外部 `$ref` 依赖，可用任意 JSON Schema Draft 2020-12 校验器（如 Python `jsonschema` 库）离线校验。

- Command JSON 信封 Schema：[`command.v4.schema.json`](command.v4.schema.json)
- L1 原始命令记录 Schema：[`command-record.v4.schema.json`](command-record.v4.schema.json)
- `xpkg` 配置 Schema：[`xpkg.v4.schema.json`](xpkg.v4.schema.json)，配置示例见 [`../examples/xpkg/`](../examples/xpkg/README.md)
- 中文使用文档：[中文使用文档](../zh/usage/README.md)
- Schema 正负例夹具：[../examples/schemas/](../examples/schemas/manifest.json)
- Schema 生成与校验工具（在独立库本地开发）：[../../tools/schema/README.md](../../tools/schema/README.md)

约束：

- Schema 与当前 `xpn/4` 协议绑定：按铁律 3 直接演进，4.x 内字段直接替换/增删，不提供旧格式兼容或迁移，旧字段与旧形状一律拒绝。
- `xpkg.v4.schema.json` 的信封 `type` 固定为 `xpkg`，包类型由必填 `pkg_type` 表示。
- 除 `pointer.v4.schema.json`（成功指针结构合同，无顶层 `spec`/`type` 信封）外，其余 Schema 均为带 `spec`/`type` 信封的 JSON 对象合同；内部私有状态/日志文件的 Schema 定义在 Rust 源码 `src/internal_schema.rs` 中维护，不占用本对外协议目录。

## English

> Current protocol: `xpn/4`. The `*.v4.schema.json` files in this directory are the machine-readable contracts of the current protocol (JSON Schema Draft 2020-12).

This directory contains 43 `*.v4.schema.json` files for XPN 4.0.0.
Field names, types, required fields, enums, and `additionalProperties` constraints are defined by these files.
All schemas are JSON Schema Draft 2020-12 with no external `$ref` dependencies, so they can be validated offline with any Draft 2020-12 validator (such as Python's `jsonschema` library).

- Command JSON envelope schema: [`command.v4.schema.json`](command.v4.schema.json)
- L1 original command record schema: [`command-record.v4.schema.json`](command-record.v4.schema.json)
- `xpkg` configuration schema: [`xpkg.v4.schema.json`](xpkg.v4.schema.json) (examples in [`../examples/xpkg/`](../examples/xpkg/README.md))
- English user guide: [English usage documentation](../en/usage/README.md)
- Positive/negative schema fixtures: [`../examples/schemas/`](../examples/schemas/manifest.json)
- Schema generator and validator (local development in this repo): [`../../tools/schema/README.md`](../../tools/schema/README.md)

Constraints:

- Schemas evolve in place under the `xpn/4` protocol identifier: fields are replaced or added/removed directly, with no legacy-format compatibility or migration; legacy fields and shapes are rejected.
- The envelope `type` of `xpkg.v4.schema.json` is fixed to `xpkg`; the package kind is specified by the required `pkg_type` field.
- Except for `pointer.v4.schema.json` (the success-pointer structure contract, which has no top-level `spec`/`type` envelope), all schemas are enveloped JSON object contracts. Schemas for internal private state/journal files live in `src/internal_schema.rs` and are not part of this external protocol catalog.
