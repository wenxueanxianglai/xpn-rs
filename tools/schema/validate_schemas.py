#!/usr/bin/env python3
"""校验 docs/schemas 与 fixture。

三层：
1. 元模式：每个 schema 通过 Draft 2020-12 元模式检查，$id/spec/type 规则一致。
2. fixture：valid.json 必须通过；invalid-*.json 必须被拒绝。
3. 交叉约束：fixture 的 spec 必须为 xpn/4；对象 type 与 inventory 映射一致。

输出：`$XPN_AUDIT_OUT` 或临时目录（默认 `<tmp>/xpn-audit/schema`）+ 控制台摘要。
退出码非 0 表示失败。
"""
import json
import os
import sys
import tempfile
from pathlib import Path

from jsonschema import Draft202012Validator
from jsonschema.exceptions import SchemaError

ROOT = Path(__file__).resolve().parents[2]
SCHEMAS = ROOT / "docs" / "schemas"
FIXTURES = ROOT / "docs" / "examples" / "schemas"
EVIDENCE = Path(os.environ.get("XPN_AUDIT_OUT", str(Path(tempfile.gettempdir()) / "xpn-audit" / "schema")))

# inventory 中对象 -> type 常量
TYPE_OF = {
    "xpkg": "xpkg", "index": "index", "lock": "lock", "profile": "profile",
    "environments": "environments", "contract": "contract", "media": "media",
    "unbundle-media": "unbundle-media", "stage-manifest": "stage-manifest",
    "artifact-manifest": "artifact-manifest", "plan": "plan",
    "installed-state": "installed-state", "file-ledger": "file-ledger",
    "file-ownership": "file-ownership", "operation": "operation",
    "operation-result": "operation-result", "transaction": "transaction",
    "package-change": "package-change", "binding-change": "binding-change",
    "signature": "signature", "plan-signature": "plan-signature", "trust": "trust",
    "command": "command", "command-record": "command-record",
    "error": "error", "integrity-report": "integrity-report",
    "install-result": "install-result", "apply-result": "apply-result",
    "remove-result": "remove-result", "verify-result": "verify-result",
    "unpack-result": "unpack-result", "installed-list": "installed-list",
    "installed-instance": "installed-instance", "history-list": "history-list",
    "history": "history", "package-diff": "package-diff",
    "dependency-graph": "dependency-graph",
    "bump-result": "bump-result", "create-result": "create-result",
    "action-operation": None,
    "pointer": None, "stage-packages": "stage-packages", "archive-manifest": "archive-manifest",
}

# 无 `spec`/`type` 信封的 JSON 结构合同（豁免 spec 常量检查；type 检查由 TYPE_OF=None 跳过）。
NON_ENVELOPE_SCHEMAS = {"pointer"}


def main():
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    report = {"schemas": {}, "totals": {}}
    failures = []
    total_valid = total_invalid = passed_valid = passed_invalid = 0
    manifest_path = FIXTURES / "manifest.json"
    manifest = {}
    if not manifest_path.is_file():
        failures.append(f"fixture manifest 缺失: {manifest_path}")
    else:
        try:
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            failures.append(f"fixture manifest 非法 JSON: {error}")

    for name in sorted(TYPE_OF):
        schema_path = SCHEMAS / f"{name}.v4.schema.json"
        entry = {"metaschema": "FAIL", "valid": [], "invalid": []}
        if not schema_path.exists():
            failures.append(f"{name}: schema 缺失")
            report["schemas"][name] = entry
            continue
        try:
            schema = json.loads(schema_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            failures.append(f"{name}: schema 非法 JSON: {error}")
            report["schemas"][name] = entry
            continue
        try:
            Draft202012Validator.check_schema(schema)
            entry["metaschema"] = "PASS"
        except SchemaError as error:
            failures.append(f"{name}: 元模式失败 {error.message}")
            report["schemas"][name] = entry
            continue

        # 信封规则
        if name not in NON_ENVELOPE_SCHEMAS and schema.get("properties", {}).get("spec", {}).get("const") != "xpn/4":
            failures.append(f"{name}: spec 不等于 xpn/4")
        if schema.get("additionalProperties") is not False:
            entry["additional_properties"] = schema.get("additionalProperties")
        expected_type = TYPE_OF[name]
        if expected_type is not None:
            const = schema.get("properties", {}).get("type", {}).get("const")
            if const != expected_type:
                failures.append(f"{name}: type const={const!r} 期望 {expected_type!r}")

        validator = Draft202012Validator(schema)
        for item in manifest.get(name, []):
            path = FIXTURES / name / item["file"]
            value = json.loads(path.read_text(encoding="utf-8"))
            errors = sorted(validator.iter_errors(value), key=lambda e: list(e.path))
            valid = not errors
            record = {"file": item["file"], "expected": item["expect"],
                      "result": "valid" if valid else "invalid",
                      "violation": item.get("violation"),
                      "errors": [f"{'/'.join(map(str, e.path)) or '<root>'}: {e.message}"
                                 for e in errors[:5]]}
            if item["expect"] == "valid":
                total_valid += 1
                if valid:
                    passed_valid += 1
                else:
                    failures.append(f"{name}/{item['file']}: 正例被拒绝")
                entry["valid"].append(record)
            else:
                total_invalid += 1
                if not valid:
                    passed_invalid += 1
                else:
                    failures.append(f"{name}/{item['file']}: 负例被接受")
                entry["invalid"].append(record)
        report["schemas"][name] = entry

    # 两种布局都必须具备 Schema 自带基线 inventory.json（缺失或漂移 fail-closed）。
    baseline_path = FIXTURES / "inventory.json"
    baseline_fixtures = None
    if not baseline_path.is_file():
        failures.append(f"schema fixture baseline 缺失: {baseline_path}")
    else:
        try:
            baseline_doc = json.loads(baseline_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            failures.append(f"schema fixture baseline 非法 JSON: {error}")
            baseline_doc = None
        if baseline_doc is not None:
            if not isinstance(baseline_doc, dict) or "schema_fixtures" not in baseline_doc:
                failures.append("schema fixture baseline 缺少 schema_fixtures 键")
            else:
                baseline_fixtures = baseline_doc["schema_fixtures"]
                if not isinstance(baseline_fixtures, dict):
                    failures.append("baseline schema_fixtures 必须是对象")
                    baseline_fixtures = None
                else:
                    actual_fixtures = {
                        name: sorted(f"{item['expect']}:{item['file']}" for item in items)
                        for name, items in manifest.items()
                    }
                    for name in sorted(set(baseline_fixtures) - set(actual_fixtures)):
                        failures.append(f"baseline 缺失对象: {name}")
                    for name in sorted(set(actual_fixtures) - set(baseline_fixtures)):
                        failures.append(f"baseline 未知对象: {name}")
                    for name in sorted(set(baseline_fixtures) & set(actual_fixtures)):
                        for entry in sorted(set(baseline_fixtures[name]) - set(actual_fixtures[name])):
                            failures.append(f"baseline 缺失 ID: {name}:{entry}")
                        for entry in sorted(set(actual_fixtures[name]) - set(baseline_fixtures[name])):
                            failures.append(f"baseline 未知 ID: {name}:{entry}")
                    if sorted(TYPE_OF) != sorted(baseline_fixtures):
                        failures.append("schema 对象清单与 baseline inventory.json 不一致")

    # 存在 tests/ 目录的 monorepo/测试沙箱：继续强制校验 expected-test-inventory.json（fail-closed 语义不变）。
    if (ROOT / "tests").is_dir():
        expected_fixtures = None
        inventory_path = ROOT / "tests" / "expected-test-inventory.json"
        if not inventory_path.is_file():
            failures.append(f"expected-test-inventory.json 缺失: {inventory_path}")
        else:
            try:
                inventory = json.loads(inventory_path.read_text(encoding="utf-8"))
            except (OSError, ValueError) as error:
                failures.append(f"expected-test-inventory.json 非法 JSON: {error}")
                inventory = None
            if inventory is not None:
                if not isinstance(inventory, dict) or "schema_fixtures" not in inventory:
                    failures.append("expected-test-inventory.json 缺少 schema_fixtures 键")
                else:
                    expected_fixtures = inventory.get("schema_fixtures")
                    if not isinstance(expected_fixtures, dict):
                        failures.append("schema_fixtures 必须是对象")
                    else:
                        actual_fixtures = {
                            name: sorted(f"{item['expect']}:{item['file']}" for item in items)
                            for name, items in manifest.items()
                        }
                        for name in sorted(set(expected_fixtures) - set(actual_fixtures)):
                            failures.append(f"schema fixture 缺失对象: {name}")
                        for name in sorted(set(actual_fixtures) - set(expected_fixtures)):
                            failures.append(f"schema fixture 未知对象: {name}")
                        for name in sorted(set(expected_fixtures) & set(actual_fixtures)):
                            expected_set = set(expected_fixtures[name])
                            actual_set = set(actual_fixtures[name])
                            for entry in sorted(expected_set - actual_set):
                                failures.append(f"schema fixture 缺失 ID: {name}:{entry}")
                            for entry in sorted(actual_set - expected_set):
                                failures.append(f"schema fixture 未知 ID: {name}:{entry}")
                        if sorted(TYPE_OF) != sorted(expected_fixtures):
                            failures.append("schema 对象清单与 expected-test-inventory.json 不一致")
        if baseline_fixtures is not None and expected_fixtures is not None:
            if baseline_fixtures != expected_fixtures:
                failures.append("inventory.json 与 expected-test-inventory.json schema_fixtures 不一致")

    expected_schema_files = {f"{name}.v4.schema.json" for name in TYPE_OF}
    actual_schema_files = {path.name for path in SCHEMAS.glob("*.v4.schema.json")}
    for extra_name in sorted(actual_schema_files - expected_schema_files):
        failures.append(f"未注册的额外 schema 文件: {extra_name}")
    for missing_name in sorted(expected_schema_files - actual_schema_files):
        failures.append(f"缺少已注册 schema 文件: {missing_name}")
    report["totals"] = {
        "schema_files": len(TYPE_OF),
        "valid_fixtures": total_valid, "valid_passed": passed_valid,
        "invalid_fixtures": total_invalid, "invalid_rejected": passed_invalid,
        "failures": len(failures),
    }
    (EVIDENCE / "fixture_validation.json").write_text(
        json.dumps({"report": report, "failures": failures}, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8")
    print(json.dumps(report["totals"], indent=2))
    for failure in failures:
        print("FAIL:", failure)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
