#!/usr/bin/env python3
"""静态对比 Rust 结构字段与 Schema 属性（不做运行时反序列化）。

这是“类型 ↔ Schema”的静态证据；真正的运行时双向验证由
runtime_samples.py 与 schema_to_runtime.py 给出。

用法:
    python3 tools/schema/rust_type_diff.py
输出:
    `$XPN_AUDIT_OUT` 或临时目录（默认 `<tmp>/xpn-audit/schema/rust_type_diff.json`）
"""
import json
import os
import re
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CRATE_DIR = ROOT if (ROOT / "Cargo.toml").is_file() else ROOT / "xpn-rs"
SRC = CRATE_DIR / "src"
SCHEMAS = ROOT / "docs" / "schemas"
EVIDENCE = Path(os.environ.get("XPN_AUDIT_OUT", str(Path(tempfile.gettempdir()) / "xpn-audit" / "schema")))

MAPPING = [
    ("contract", "contract.rs", "Contract", None),
    ("contract", "contract.rs", "PackageSpec", "properties/packages/items"),
    ("contract", "contract.rs", "Entry", "properties/entries/items"),
    ("contract", "contract.rs", "Directory", "properties/directories/items"),
    ("contract", "contract.rs", "HookSpec", "properties/hooks/items"),
    ("xpkg", "xpkg.rs", "Xpkg", None),
    ("profile", "profile.rs", "Profile", None),
    ("profile", "profile.rs", "PermissionRule", "properties/permissions/items"),
    ("installed-state", "command_stream.rs", "InstalledState", None),
    ("installed-state", "command_stream.rs", "PackageFact", "$defs/PackageFact"),
    ("installed-state", "command_stream.rs", "InstalledFileFact", "$defs/InstalledFileFact"),
    ("command-record", "command_stream.rs", "CommandRecord", None),
    ("transaction", "transaction.rs", "TxMeta", None),
    ("signature", "sign.rs", "SignatureEnvelope", None),
    ("signature", "sign.rs", "SignatureSubject", "properties/subject"),
    ("plan-signature", "sign.rs", "PlanSignatureEnvelope", None),
    ("plan-signature", "sign.rs", "PlanSignatureSubject", "properties/subject"),
    ("plan", "deployment_plan.rs", "Plan", None),
]

FIELD_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?([a-zA-Z_][a-zA-Z0-9_]*)\s*:\s*(.+?),\s*$")
RENAME_RE = re.compile(r'#\[serde\(.*rename\s*=\s*"([^"]+)"')


def parse_struct(path, name):
    text = path.read_text(encoding="utf-8")
    match = re.search(rf"(?:pub(?:\([^)]*\))?\s+)?struct {name} \{{", text)
    if not match:
        return None
    index = match.end()
    depth = 1
    body = []
    while index < len(text) and depth:
        char = text[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                break
        body.append(char)
        index += 1
    raw = "".join(body)
    attributes = []
    fields = {}
    for line in raw.splitlines():
        stripped = line.strip()
        if stripped.startswith("#["):
            attributes.append(stripped)
            continue
        field = FIELD_RE.match(line)
        if field:
            field_name, field_type = field.group(1), field.group(2)
            renamed = field_name
            for attribute in attributes:
                rename = RENAME_RE.search(attribute)
                if rename:
                    renamed = rename.group(1)
            optional = any("default" in a for a in attributes)
            fields[renamed] = {
                "rust_name": field_name,
                "type": field_type,
                "optional": optional,
            }
            attributes = []
        elif stripped:
            attributes = []
    return fields


def resolve_pointer(root, pointer):
    node = root
    for part in pointer.split("/") if pointer else []:
        node = node[part]
    return node


def main():
    report = {"mapping": [], "totals": {"checked": 0, "missing_in_schema": 0,
                                        "missing_in_struct": 0, "required_mismatch": 0}}
    for object_name, file_name, struct_name, pointer in MAPPING:
        schema_path = SCHEMAS / f"{object_name}.v4.schema.json"
        fields = parse_struct(SRC / file_name, struct_name)
        entry = {"object": object_name, "struct": f"{file_name}::{struct_name}"}
        if fields is None:
            entry["status"] = "STRUCT_NOT_FOUND"
            report["mapping"].append(entry)
            continue
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
        node = resolve_pointer(schema, pointer)
        properties = node.get("properties", {})
        required = set(node.get("required", []))
        in_schema = set(properties)
        in_struct = set(fields)
        missing_in_schema = sorted(in_struct - in_schema)
        missing_in_struct = sorted(in_schema - in_struct)
        # 结构体字段既无 Option 也无 default，却在 Schema 中非必填 → 语义偏差
        required_mismatch = sorted(
            name for name, meta in fields.items()
            if name in in_schema and not meta["optional"]
            and "Option<" not in meta["type"] and name not in required
        )
        entry.update({
            "status": "CHECKED",
            "pointer": pointer,
            "struct_fields": sorted(in_struct),
            "schema_properties": sorted(in_schema),
            "missing_in_schema": missing_in_schema,
            "missing_in_struct": missing_in_struct,
            "required_but_optional_in_struct": required_mismatch,
        })
        report["mapping"].append(entry)
        report["totals"]["checked"] += 1
        report["totals"]["missing_in_schema"] += len(missing_in_schema)
        report["totals"]["missing_in_struct"] += len(missing_in_struct)
        report["totals"]["required_mismatch"] += len(required_mismatch)
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    (EVIDENCE / "rust_type_diff.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    for entry in report["mapping"]:
        if entry["status"] != "CHECKED":
            print(entry["status"], entry["struct"])
            continue
        print(f"{entry['struct']}: 缺于 schema={entry['missing_in_schema']} "
              f"缺于结构={entry['missing_in_struct']}")
    print(json.dumps(report["totals"], indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
