# Schema 目录说明 / Schema Directory Guide

## 中文说明

> 当前协议：`xpn/4`。本目录 `*.v4.schema.json` 为当前协议的机器可读合同（JSON Schema Draft-07）。

本目录下共 38 个 `*.v4.schema.json` 文件，是 XPN 4.0.0 的协议 Schema。
字段、类型、必填、枚举和 `additionalProperties` 约束以这些文件为准。
所有文件均为 Draft-07 JSON Schema，无外部 `$ref` 依赖，可用任意 JSON Schema Draft-07 校验器（如 Python `jsonschema` 库）离线校验。

- Command JSON 信封 Schema：[`command.v4.schema.json`](command.v4.schema.json)
- `xpkg` 配置 Schema：[`xpkg.v4.schema.json`](xpkg.v4.schema.json)，配置示例见 [`../examples/xpkg/`](../examples/xpkg/README.md)
- 中文使用文档：[中文使用文档](../zh/usage/README.md)

约束：

- Schema 与当前协议版本绑定，4.x 字段增删默认走主版本变更。
- `xpkg.v4.schema.json` 的信封 `type` 固定为 `xpkg`，包类型由必填 `pkg_type` 表示。

## English

> Current protocol: `xpn/4`. The `*.v4.schema.json` files in this directory are the machine-readable contracts of the current protocol (JSON Schema Draft-07).

This directory contains 38 `*.v4.schema.json` files for XPN 4.0.0.
Field names, types, required fields, enums, and `additionalProperties` constraints are defined by these files.
All schemas are Draft-07 with no external `$ref` dependencies, so they can be validated offline with any Draft-07 validator (such as Python's `jsonschema` library).

- Command JSON envelope schema: [`command.v4.schema.json`](command.v4.schema.json)
- `xpkg` configuration schema: [`xpkg.v4.schema.json`](xpkg.v4.schema.json) (examples in [`../examples/xpkg/`](../examples/xpkg/README.md))
- English user guide: [English usage documentation](../en/usage/README.md)

Constraints:

- Schemas are bound to the protocol version; field additions or removals in 4.x follow major-version changes by default.
- The envelope `type` of `xpkg.v4.schema.json` is fixed to `xpkg`; the package kind is specified by the required `pkg_type` field.
