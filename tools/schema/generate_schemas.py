#!/usr/bin/env python3
"""生成 docs/schemas/*.v4.schema.json。

本脚本自带全部 43 个 v4 Schema 的字段定义，不依赖外部设计文档路径即可独立运行。
协议字段背景见 DATA/IF 设计说明；设计未定义的子结构以 $comment 标记
`NOT_SPECIFIED_BY_DESIGN`，并在字段差异中注明。

用法:
    python3 tools/schema/generate_schemas.py            # 写文件
    python3 tools/schema/generate_schemas.py --check    # 只校验已写文件与生成结果一致
"""
import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "schemas"

DRAFT = "https://json-schema.org/draft/2020-12/schema"
BASE = "https://xpn.local/schema/"

SHA = {"type": "string", "pattern": "^[0-9a-f]{64}$"}
SHA_PREFIXED = {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"}
UTC = {"type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$"}
INSTANCE = {"type": "string", "minLength": 1}
NAME = {"type": "string", "pattern": "^[a-z0-9][a-z0-9._-]*$"}
VERSION = {"type": "string", "pattern": "^[0-9]+\\.[0-9]+\\.[0-9]+$"}
BUILD_ID = {"type": "string", "pattern": "^[a-z0-9][a-z0-9-]*$"}
SEMVER = {"type": "string", "pattern": "^(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)$"}
PACKAGE_INSTANCE = {
    "type": "string",
    "pattern": "^(?:[a-z0-9][a-z0-9._-]*/)?package:[a-z0-9][a-z0-9._-]*#[a-z0-9][a-z0-9-]*$",
}
SYSTEM_INSTANCE_PATTERN = "^(?:[a-z0-9][a-z0-9._-]*/)?system:[a-z0-9][a-z0-9._-]*$"
ABS_PATH = {"type": "string", "pattern": "^/"}
NONEMPTY = {"type": "string", "minLength": 1}
MODE = {"type": "integer", "minimum": 0, "maximum": 4095}
UID = {"type": "integer", "minimum": 0, "maximum": 4294967294}
UID_NO_MAX = {"type": "integer", "minimum": 0}
STR28 = {"type": "string", "pattern": "^[^\\n\\r]*$"}

PKG_TYPES = ["shared_library", "static_library", "executable", "ros", "resource", "meta"]
STRATEGIES = ["tar", "deb"]
ARCHES = ["amd64", "arm64"]
ARCHES_STRICT = ["amd64", "arm64"]
# 2026-12-13 owner-approved 4.0.x erratum: control characters never belong in
# package/profile text or paths (runtime already rejects them).
SAFE_TEXT = {"type": "string", "pattern": "^[^\\u0000-\\u001f\\u007f]*$"}
SAFE_NONEMPTY = {"type": "string", "minLength": 1, "pattern": "^[^\\u0000-\\u001f\\u007f]*$"}
# Canonical profile prefix: {rootdir} or / absolute, no //, trailing /, .. or control chars.
# Lookaround-free (allOf + not) so both Python re and boon/Rust linear regex support it.
SAFE_PREFIX = {
    "type": "string",
    "allOf": [
        {"pattern": "^(?:\\{rootdir\\}(?:/[^\\u0000-\\u001f\\u007f/]+)*|/[^\\u0000-\\u001f\\u007f]+)$"},
        {"not": {"pattern": "//"}},
        {"not": {"pattern": "/$"}},
        {"not": {"pattern": "(?:^|/)\\.\\.(?:/|$)"}},
    ],
}
TRIGGERS = ["pre_stage", "post_stage", "pre_commit", "post_commit", "post_install", "pre_remove", "post_remove"]

NOT_SPECIFIED = (
    "该字段在规范中仅定义容器类型，未限定成员结构；"
    "本 Schema 仅约束其容器类型，不虚构成员字段。"
)


def ref(name):
    return {"$ref": f"#/$defs/{name}"}


def envelope(file_name, type_const, title, required, properties, defs=None, all_of=None,
             extra=False, comment=None, type_schema=None, description=None):
    body = {
        "$id": BASE + file_name,
        "$schema": DRAFT,
        "title": title,
        "type": "object",
        "additionalProperties": True if extra else False,
        "required": ["spec", "type"] + required,
        "properties": {
            "spec": {"const": "xpn/4"},
            "type": type_schema or {"const": type_const},
            **properties,
        },
    }
    if comment:
        body["$comment"] = comment
    if defs:
        body["$defs"] = defs
    if all_of:
        body["allOf"] = all_of
    if description is not None:
        body["description"] = description
    return body


def object_schema(required, properties, extra=False):
    body = {"type": "object", "additionalProperties": False, "required": required, "properties": properties}
    if extra:
        body["additionalProperties"] = True
    return body


# ---------------------------------------------------------------- defs
RESOLVED_DEP = {
    "type": "object",
    "additionalProperties": False,
    "required": ["name", "range"],
    "properties": {"name": NONEMPTY, "range": {"type": "string"}},
}

PLAN_ENTRY = object_schema(
    ["path", "physical", "kind", "mode", "uid", "gid", "mtime", "substitute"],
    {
        "path": NONEMPTY,
        "physical": ABS_PATH,
        "kind": {"enum": ["file", "link", "dir"]},
        "mode": MODE,
        "uid": UID_NO_MAX,
        "gid": UID_NO_MAX,
        "sha256_final": SHA,
        "size_final": {"type": "integer", "minimum": 0},
        "mtime": {"type": "integer"},
        "substitute": {"type": "boolean"},
        "target": NONEMPTY,
    },
    extra=True,
)
# owner-approved 4.0.0 erratum: file carries digests; link only target; dir is an
# explicit directory entry that must not carry file/link payload fields.
PLAN_ENTRY["allOf"] = [
    {
        "if": {"properties": {"kind": {"const": "file"}}, "required": ["kind"]},
        "then": {"required": ["sha256_final", "size_final"]},
    },
    {
        "if": {"properties": {"kind": {"const": "link"}}, "required": ["kind"]},
        "then": {
            "required": ["target"],
            "not": {"anyOf": [{"required": ["sha256_final"]}, {"required": ["size_final"]}]},
        },
    },
    {
        "if": {"properties": {"kind": {"const": "dir"}}, "required": ["kind"]},
        "then": {
            "not": {"anyOf": [
                {"required": ["sha256_final"]},
                {"required": ["size_final"]},
                {"required": ["target"]},
            ]},
        },
    },
]

PLAN_DIRECTORY = object_schema(
    ["physical", "mode", "uid", "gid", "empty"],
    {
        "physical": ABS_PATH,
        "mode": MODE,
        "uid": UID_NO_MAX,
        "gid": UID_NO_MAX,
        "empty": {"type": "boolean"},
    },
)

HOOK_SPEC = object_schema(
    ["instance_id", "trigger", "member", "sha256", "timeout", "failure", "cwd", "env",
     "purity", "outputs", "order", "idempotent", "exclusive"],
    {
        "instance_id": INSTANCE,
        "trigger": {"enum": TRIGGERS},
        "member": {"type": "string", "pattern": "^hooks/"},
        "sha256": SHA,
        "timeout": {"type": "integer", "minimum": 1},
        "failure": {"enum": ["fail", "warn"]},
        "cwd": ABS_PATH,
        "env": object_schema(["inherit"], {
            "inherit": {"type": "boolean"},
            "set": {"type": "object", "additionalProperties": {"type": "string"}},
        }),
        "purity": {"enum": ["pure", "bounded", "impure"]},
        "outputs": {"type": "array", "items": NONEMPTY},
        "order": {"type": "integer"},
        "idempotent": {"type": "boolean"},
        "exclusive": {"type": "boolean"},
    },
)

# MVP-OD-15 erratum: contract hooks use the target-independent `instance_root`
# symbol (OD-01); plan hooks keep absolute cwd.
CONTRACT_HOOK_SPEC = {
    **HOOK_SPEC,
    "properties": {
        **HOOK_SPEC["properties"],
        "cwd": {"type": "string", "pattern": "^(?:/.*|instance_root)$"},
    },
}

SOURCE_PROVENANCE = object_schema(["type", "dirty"], {
    "type": {"const": "git"},
    "commit": {"type": ["string", "null"], "pattern": "^[0-9a-f]{40}$"},
    "branch": {"type": ["string", "null"]},
    "dirty": {"type": "boolean"},
})
PACKAGE_METADATA = {
    "codename": NAME,
    "description": {"type": ["string", "null"]},
    "license": {"type": ["string", "null"]},
    "maintainer": {"type": ["string", "null"]},
    "source_provenance": SOURCE_PROVENANCE,
}

PKG_INFO = object_schema(
    ["name", "provider", "source_id", "version", "codename", "build_id", "build_config_hash", "as",
     "sha256", "package_file", "dependencies", "prerequisites", "installed_at", "status",
     "install_fingerprint", "operation_id", "ledger_sha256"],
    {
        **PACKAGE_METADATA,
        "name": NAME,
        "provider": {"enum": ["package", "system"]},
        "scope": {"type": "string"},
        "source_id": NONEMPTY,
        "version": VERSION,
        "build_id": BUILD_ID,
        "build_config_hash": SHA,
        "build_config": {"type": "object", "$comment": NOT_SPECIFIED},
        "as": {"enum": STRATEGIES},
        "sha256": SHA,
        "package_file": NONEMPTY,
        "dependencies": {"type": "object", "additionalProperties": RESOLVED_DEP},
        "prerequisites": {"type": "object", "additionalProperties": {"type": "string"}},
        "installed_at": UTC,
        "status": {"enum": ["installed", "reinstalling", "removing", "broken"]},
        "install_fingerprint": SHA,
        "operation_id": NONEMPTY,
        "ledger_sha256": SHA,
    },
)

# REQ-016-01 S1: runtime validate_binding_value (state.rs) constraints.
BINDING = object_schema(
    ["environment", "provider", "root", "target_root", "expected_version",
     "definition_sha256", "definition"],
    {
        "instance_id": NONEMPTY,
        "name": NONEMPTY,
        "provider": {"const": "system"},
        "scope": {"type": ["string", "null"]},
        "source_id": NONEMPTY,
        "environment": NONEMPTY,
        "root": ABS_PATH,
        "build_root": ABS_PATH,
        "target_root": ABS_PATH,
        "expected_version": {"type": "string"},
        "definition_sha256": SHA,
        "definition": {
            **object_schema(["version_kind"], {"version_kind": {"enum": ["named", "semver"]}}, extra=True),
            "description": "Environment definition; runtime requires version_kind named/semver and preserves remaining fields.",
        },
        "detected_version": SEMVER,
    },
)
BINDING["allOf"] = [
    {"if": {"properties": {"definition": {"properties": {"version_kind": {"const": "semver"}},
                                          "required": ["version_kind"]}},
                            "required": ["definition"]},
     "then": {"required": ["detected_version"]}},
    {"if": {"properties": {"definition": {"properties": {"version_kind": {"const": "named"}},
                                          "required": ["version_kind"]}},
                            "required": ["definition"]},
     "then": {"not": {"required": ["detected_version"]}}},
]

EXTERNAL_EFFECT = object_schema(
    ["kind", "instance_id", "trigger", "paths", "rolled_back"],
    {
        "kind": NONEMPTY,
        "instance_id": INSTANCE,
        "trigger": {"enum": TRIGGERS},
        "paths": {"type": "array", "items": ABS_PATH},
        "rolled_back": {"const": False},
        "detail": {"type": "string", "$comment": NOT_SPECIFIED},
    },
)

# ================================================================ 构建端


def xpkg():
    dep_object = {
        **object_schema(["range", "provider"], {
            "range": {"type": "string"},
            "provider": {"enum": ["package", "system"]},
            "scope": {"enum": ["shared", "private"]},
            "environment": NONEMPTY,
            "build": object_schema([], {
                "build_id": BUILD_ID,
                "build_type": {"enum": ["debug", "release", "relwithdebinfo", "minsize"]},
                "linkage": {"enum": ["shared", "static"]},
                "features": {"type": "object"},
            }),
        }),
        "allOf": [
            {"if": {"properties": {"provider": {"const": "system"}}, "required": ["provider"]},
             "then": {"required": ["environment"]}},
            {"if": {"properties": {"provider": {"const": "package"}}, "required": ["provider"]},
             "then": {"not": {"required": ["environment"]}}},
        ],
    }
    dep = {"oneOf": [{"type": "string"}, dep_object]}
    build = object_schema(["system", "build_type", "linkage"], {
        "system": {"enum": ["cmake", "colcon"]},
        "build_type": {"enum": ["debug", "release"]},
        "linkage": {"enum": ["shared", "static"]},
        # AD-040 deferred to 5.0 (owner MVP-OD-15); 4.0.x runtime emits an object.
        "features": {"type": "object"},
        "ros": object_schema(["distribution"], {
            "distribution": {"type": "string", "pattern": "^[a-z][a-z0-9_]*$"},
        }),
    })
    build["allOf"] = [{
        "if": {"properties": {"system": {"const": "colcon"}}, "required": ["system"]},
        "then": {"required": ["ros"]},
    }]
    target = object_schema(["os", "os_version", "arch", "libc"], {
        "os": {"type": "string"},
        "os_version": {"type": "string"},
        "arch": {"enum": ARCHES},
        "libc": {"enum": ["glibc", "musl"]},
        "libc_min": {"type": "string"},
        "loader": ABS_PATH,
        "cpp_abi": {"type": "string"},
    })
    props = {
        "name": NAME,
        "version": VERSION,
        "codename": NAME,
        "pkg_type": {"enum": PKG_TYPES},
        "arch": {"enum": ARCHES},
        "description": {**STR28, **SAFE_TEXT},
        "license": {**STR28, **SAFE_TEXT},
        "maintainer": {**STR28, **SAFE_TEXT},
        "source_provenance": SOURCE_PROVENANCE,
        "build_system": {"enum": ["cmake", "colcon"]},
        "build_id": BUILD_ID,
        "build": build,
        "build_config_hash": SHA,
        "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$", "description": "C-DEC-04 D15: 64-hex ROS build environment sha256; optional on source xpkg.json before build, required on packed chain by validate_xpkg_build_environment"},
        "target": target,
        "build_tools": {
            "type": "object",
            "additionalProperties": object_schema(["path", "version", "arch"], {
                "path": NONEMPTY, "version": NONEMPTY, "arch": NONEMPTY,
            }),
        },
        "cmake_args": {"type": "array", "items": STR28},
        "exclude_paths": {"type": "array", "items": NONEMPTY},
        "dependencies": {"type": "object", "additionalProperties": dep},
        "dependency_scopes": {
            "type": "object",
            "additionalProperties": {"enum": ["shared", "private"]},
        },
        "prerequisites": {"type": "object", "propertyNames": SAFE_NONEMPTY,
                          "additionalProperties": {"type": "string"}},
        "conffiles": {"type": "array", "items": SAFE_NONEMPTY},
        "hooks": {"type": "object", "additionalProperties": NONEMPTY},
        "directories": {"type": "array", "items": SAFE_NONEMPTY},
    }
    schema = envelope("xpkg.v4.schema.json", "xpkg", "xpn package metadata (xpkg.json)",
                      ["name", "version", "codename", "pkg_type"], props)
    return schema


def pointer_object():
    # Non-envelope pointer shape shared by workspace action pointers, embedded/archived
    # bundle pointers, install success pointers, and xp_index.json operation_inputs items.
    record = object_schema(
        ["spec", "type", "operate_id", "status", "stage", "input", "output", "error"],
        {
            "spec": {"const": "xpn/4"},
            "type": NONEMPTY,
            "operate_id": NONEMPTY,
            "status": {"const": "succeeded"},
            "stage": {"const": "finished"},
            "input": {"type": "object"},
            "output": {"type": "object"},
            "error": {"type": "null"},
        },
    )
    return {
        "type": "object",
        "additionalProperties": False,
        "required": ["operate_id", "operation", "record", "status", "output"],
        "properties": {
            "operate_id": NONEMPTY,
            "operation": NONEMPTY,
            "status": {"const": "succeeded"},
            "record": record,
            "output": {"type": "object"},
            "parent_operate_id": {"type": ["string", "null"]},
        },
    }


def index():
    index_entry = object_schema(
        ["name", "version", "codename", "arch", "build_id", "build_config_hash",
         "source_id", "dependencies", "dependency_scopes", "prerequisites",
         "pkg_type", "file", "sha256", "size"],
        {
            **PACKAGE_METADATA,
            "name": NAME,
            "version": VERSION,
            "codename": NAME,
            "arch": {"enum": ARCHES},
            "build_id": BUILD_ID,
            "build_config_hash": SHA,
            "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$", "description": "C-DEC-04 D15: ROS build environment sha256"},
            "build_config": {"type": "object", "$comment": NOT_SPECIFIED},
            "source_id": NONEMPTY,
            "dependencies": {"type": "object"},
            "dependency_scopes": {"type": "object", "additionalProperties": {"enum": ["shared", "private"]}},
            "prerequisites": {"type": "object", "additionalProperties": {"type": "string"}},
            "conffiles": {"type": "array", "items": NONEMPTY},
            "directories": {"type": "array", "items": NONEMPTY},
            "hooks": {"type": "object", "additionalProperties": NONEMPTY},
            "target": {"type": "object", "$comment": NOT_SPECIFIED},
            "pkg_type": {"enum": PKG_TYPES},
            "file": NONEMPTY,
            "sha256": SHA,
            "size": {"type": "integer", "minimum": 0},
        },
    )
    index_entry["allOf"] = [{
        "if": {"properties": {"pkg_type": {"const": "ros"}}, "required": ["pkg_type"]},
        "then": {
            "required": ["build_environment_sha256"],
            "properties": {"build_environment_sha256": {"type": "string", "pattern": "^[0-9a-f]{64}$"}},
        },
    }]
    source = {
        **object_schema([], {
            "source_id": NONEMPTY,
            "index_sha256": {"type": "string", "pattern": "^(self|[0-9a-f]{64})$"},
            "id": NONEMPTY, "path": NONEMPTY,
            "environments_sha256": {"type": "string", "pattern": "^(self|[0-9a-f]{64})$"},
        }),
        "anyOf": [{"required": ["source_id"]}, {"required": ["id"]}],
    }
    release = object_schema(["name", "version", "codename"], {
        "name": NAME, "version": VERSION, "codename": NAME,
    })
    return envelope(
        "index.v4.schema.json", "index", "xpn offline repository index (xp_index.json)",
        ["sources", "packages"],
        {
            "sources": {"type": "array", "items": source},
            "packages": {"type": "array", "items": index_entry},
            "release": release,
            "operation_inputs": {"type": "array", "items": pointer_object()},
        },
    )


def lock():
    resolved = object_schema(
        ["instance_id", "name", "source_id", "version", "codename", "build_id", "arch",
         "build_config_hash", "file", "sha256"],
        {
            **PACKAGE_METADATA,
            "instance_id": INSTANCE,
            "name": NAME,
            "scope": {"type": ["string", "null"]},
            "source_id": NONEMPTY,
            "version": VERSION,
            "build_id": BUILD_ID,
            "arch": {"enum": ARCHES_STRICT},
            "build_config_hash": SHA,
            "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
            "file": NONEMPTY,
            "sha256": SHA,
        },
    )
    binding = object_schema(
        ["instance_id", "environment", "definition_sha256", "expected_version"],
        {
            "instance_id": INSTANCE,
            "environment": NONEMPTY,
            "definition_sha256": SHA,
            "expected_version": {"type": "string"},
            "provider": {"const": "system"},
            "name": NONEMPTY,
            "source_id": NONEMPTY,
            "scope": {"type": ["string", "null"]},
            "build_root": ABS_PATH,
            "root": ABS_PATH,
            "target_root": ABS_PATH,
            "definition": {"type": "object"},
        },
    )
    return envelope(
        "lock.v4.schema.json", "lock", "xpn resolved lock (xp_lock.json)",
        ["resolved", "environment_bindings", "install_order"],
        {
            "resolved": {"type": "array", "items": resolved},
            "environment_bindings": {"type": "array", "items": binding},
            "install_order": {"type": "array", "items": INSTANCE},
            "release": {"type": "object", "$comment": NOT_SPECIFIED},
            "index_operation": {"type": "object", "$comment": NOT_SPECIFIED},
            "policy": {"type": "object", "$comment": NOT_SPECIFIED},
        },
    )


def profile():
    owner = object_schema(["uid", "gid"], {"uid": UID, "gid": UID})
    match = object_schema([], {
        "path": NONEMPTY,
        "pkg_type": {"enum": PKG_TYPES},
        "name": NAME,
        "instance": INSTANCE,
    })
    permission = object_schema(["match"], {
        "match": match,
        "mode": {"type": "string", "pattern": "^[0-7]{3,4}$"},
        "uid": UID,
        "gid": UID,
        "recursive": {"type": "boolean"},
        "allow_special_bits": {"type": "boolean"},
    })
    return envelope(
        "profile.v4.schema.json", "profile", "xpn layout profile (xprofile.json)",
        ["name", "rootdir", "default_strategy"],
        {
            "name": NAME,
            "rootdir": {"type": "string", "pattern": "^/[^\\u0000-\\u001f\\u007f]*$"},
            "default_strategy": {"enum": STRATEGIES},
            "prefix_map": {"type": "object", "additionalProperties": SAFE_PREFIX},
            "package_prefix_map": {"type": "object", "additionalProperties": SAFE_PREFIX},
            "instance_prefix_map": {"type": "object", "additionalProperties": SAFE_PREFIX},
            "hooks": object_schema([], {"timeout_seconds": {"type": "integer", "minimum": 1, "maximum": 3600}}),
            "default_owner": owner,
            "permissions": {"type": "array", "items": permission},
        },
    )


def environments():
    header_symbols = object_schema(["file", "symbols"], {
        "file": NONEMPTY,
        "symbols": {"type": "array", "items": NONEMPTY},
    })
    probe = object_schema([], {
        "files": {"type": "array", "items": NONEMPTY},
        "libraries": {"type": "array", "items": NONEMPTY},
        "commands": {"type": "array", "items": NONEMPTY},
        "header_symbols": header_symbols,
        "version_command": NONEMPTY,
    })
    env_dir_list = {"type": "array", "items": NONEMPTY}
    env = object_schema(["name", "root", "version_kind", "probe"], {
        "spec": {"const": "xpn/4"},
        "type": {"const": "environment"},
        "name": NONEMPTY,
        "provider": {"const": "system"},
        "source_id": NONEMPTY,
        "root": ABS_PATH,
        "build_root": ABS_PATH,
        "target_root": ABS_PATH,
        "version_kind": {"enum": ["named", "semver"]},
        "probe": probe,
        "install_hint": {"type": "string"},
        "include_dirs": dict(env_dir_list),
        "library_dirs": dict(env_dir_list),
        "runtime_library_dirs": dict(env_dir_list),
        "bin_dirs": dict(env_dir_list),
        "cmake_prefixes": dict(env_dir_list),
        "pkg_config_dirs": dict(env_dir_list),
    })
    return envelope(
        "environments.v4.schema.json", "environments", "xpn environment catalog",
        ["environments"],
        {"environments": {"type": "object", "additionalProperties": env}},
    )


def contract():
    profile_ref = object_schema(["name", "sha256"], {"name": NAME, "sha256": SHA})
    lock_ref = object_schema(["sha256"], {"sha256": SHA})
    package = object_schema(
        ["instance_id", "name", "version", "codename", "build_id", "source_id", "build_config_hash",
         "file", "sha256", "arch", "pkg_type", "logical_prefix", "strategy",
         "dependencies", "prerequisites", "conffiles"],
        {
            **PACKAGE_METADATA,
            "instance_id": INSTANCE,
            "name": NAME,
            "version": VERSION,
            "build_id": BUILD_ID,
            "source_id": NONEMPTY,
            "build_config_hash": SHA,
            "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$", "description": "C-DEC-04 D15: ROS build environment sha256 (required for ROS, absent for non-ROS)"},
            "file": NONEMPTY,
            "sha256": SHA,
            "arch": {"enum": ARCHES_STRICT},
            "pkg_type": {"enum": PKG_TYPES},
            "logical_prefix": ABS_PATH,
            "strategy": {"enum": STRATEGIES},
            "dependencies": {"type": "object", "additionalProperties": RESOLVED_DEP},
            "prerequisites": {"type": "object", "additionalProperties": {"type": "string"}},
            "conffiles": {"type": "array", "items": NONEMPTY},
        },
    )
    package["allOf"] = [{
        "if": {"properties": {"pkg_type": {"const": "ros"}}, "required": ["pkg_type"]},
        "then": {
            "required": ["build_environment_sha256"],
            "properties": {"build_environment_sha256": {"type": "string", "pattern": "^[0-9a-f]{64}$"}},
        },
    }]
    entry = {**object_schema(
        ["instance_id", "path", "kind", "mode", "uid", "gid", "mtime", "substitute", "source"],
        {
            "instance_id": INSTANCE,
            "path": NONEMPTY,
            "kind": {"enum": ["file", "link"]},
            "mode": MODE,
            "uid": UID,
            "gid": UID,
            "size_staged": {"type": "integer", "minimum": 0},
            "size_final": {"type": "integer", "minimum": 0},
            "sha256_staged": SHA,
            "sha256_final": SHA,
            "mtime": {"type": "integer"},
            "substitute": {"type": "boolean"},
            "source": object_schema(["package", "member"], {"package": NONEMPTY, "member": NONEMPTY}),
            "target": NONEMPTY,
        },
    ), "allOf": [
            {"if": {"properties": {"kind": {"const": "file"}}, "required": ["kind"]},
             "then": {"required": ["sha256_final"]}},
            {"if": {"properties": {"kind": {"const": "link"}}, "required": ["kind"]},
             "then": {"required": ["target"]}},
    ]}
    directory = object_schema(["instance_id", "path", "mode", "uid", "gid"], {
        "instance_id": INSTANCE, "path": NONEMPTY, "mode": MODE, "uid": UID, "gid": UID,
    })
    conffile = object_schema(["instance_id", "path"], {"instance_id": INSTANCE, "path": NONEMPTY})
    return envelope(
        "contract.v4.schema.json", "contract", "xpn deployment contract",
        ["deployment_id", "profile", "lock", "packages", "entries", "directories", "hooks",
         "hook_order", "conffiles", "digest", "tool_version", "created_at"],
        {
            "deployment_id": {"type": "string", "minLength": 1, "pattern": "^[A-Za-z0-9._:-]+$"},
            "profile": profile_ref,
            "lock": lock_ref,
            "tool_version": NONEMPTY,
            "created_at": UTC,
            "packages": {"type": "array", "items": package},
            "entries": {"type": "array", "items": entry},
            "directories": {"type": "array", "items": directory},
            "hooks": {"type": "array", "items": CONTRACT_HOOK_SPEC},
            "hook_order": {"enum": ["per_instance", "global_phases"]},
            "conffiles": {"type": "array", "items": conffile},
            "digest": SHA_PREFIXED,
        },
    )


def media():
    package = object_schema(["instance_id", "file", "sha256", "size"], {
        "instance_id": INSTANCE, "file": NONEMPTY, "sha256": SHA,
        "size": {"type": "integer", "minimum": 0},
    })
    ref_obj = lambda fields: object_schema(fields, {f: (SHA if f == "sha256" else SHA_PREFIXED) for f in fields})
    return envelope(
        "media.v4.schema.json", "media", "xpse media manifest (media.json)",
        ["created_at", "tool_version", "profile", "lock", "index", "contract", "packages"],
        {
            "created_at": UTC,
            "tool_version": NONEMPTY,
            "profile": object_schema(["name", "sha256"], {"name": NAME, "sha256": SHA}),
            "lock": ref_obj(["sha256"]),
            "index": ref_obj(["sha256"]),
            "contract": ref_obj(["sha256", "digest"]),
            "packages": {"type": "array", "items": package},
        },
    )


def unbundle_media():
    package = object_schema(["instance_id", "file", "sha256", "size"], {
        "instance_id": INSTANCE, "file": NONEMPTY, "sha256": SHA,
        "size": {"type": "integer", "minimum": 0},
    })
    source = object_schema(["kind", "sha256", "file", "signature_file", "sha256_file"], {
        "kind": {"const": "xpse"},
        "sha256": SHA,
        "file": {"const": "source/source.xpse"},
        "signature_file": {"const": "source/source.xpse.sig"},
        "sha256_file": {"const": "source/source.xpse.sha256"},
    })
    return envelope(
        "unbundle-media.v4.schema.json", "unbundle-media",
        "unbundled media directory manifest",
        ["kind", "created_at", "source", "profile", "lock", "index", "contract",
         "deployment_id", "packages"],
        {
            "kind": {"const": "dir"},
            "created_at": UTC,
            "source": source,
            "profile": object_schema(["name", "sha256"], {"name": NAME, "sha256": SHA}),
            "lock": object_schema(["sha256"], {"sha256": SHA}),
            "index": object_schema(["sha256"], {"sha256": SHA}),
            "contract": object_schema(["sha256", "digest"], {"sha256": SHA, "digest": SHA_PREFIXED}),
            "deployment_id": NONEMPTY,
            "packages": {"type": "array", "items": package},
            "signature": {"type": "object", "$comment": NOT_SPECIFIED},
        },
    )


def stage_manifest():
    item = object_schema(
        ["instance_id", "path", "physical", "kind", "mode", "uid", "gid", "sha256", "size",
         "source"],
        {
            "instance_id": INSTANCE,
            "path": NONEMPTY,
            "physical": ABS_PATH,
            "kind": {"enum": ["file", "link", "dir"]},
            "mode": MODE,
            "uid": UID_NO_MAX,
            "gid": UID_NO_MAX,
            "sha256": SHA,
            "size": {"type": "integer", "minimum": 0},
            "target": NONEMPTY,
            "source": object_schema(["package", "member"], {"package": NONEMPTY, "member": NONEMPTY}),
        },
    )
    return envelope(
        "stage-manifest.v4.schema.json", "stage-manifest",
        "stage output manifest",
        ["plan_digest", "media", "state_revision", "state_sha256", "created_at",
         "tool_version", "items", "manifest_sha256"],
        {
            "plan_digest": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"},
            "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$", "description": 'D15/OC-003-F5: ROS/colcon builds require 64-hex canonical build_environment_sha256 binding environment policy/distribution/base/dependency-derived ordered overlays+stage/system digest/tools/whitelist; null/absent for non-ROS builds'},
            "media": object_schema(["kind", "sha256", "contract_sha256", "contract_digest"], {
                "kind": {"enum": ["xpse", "dir"]}, "sha256": SHA, "contract_sha256": SHA, "contract_digest": SHA_PREFIXED,
            }),
            "state_revision": {"type": "integer", "minimum": 0},
            "state_sha256": SHA,
            "created_at": UTC,
            "tool_version": NONEMPTY,
            "items": {"type": "array", "items": item},
            "manifest_sha256": SHA,
        },
        description='XPN 4.0.0 stage manifest: plan_digest, Contract raw byte sha256 + semantic digest, build_environment_sha256 for ROS builds.',
    )


def artifact_manifest():
    entry = object_schema(["layer", "path", "kind", "mode", "uid", "gid", "size", "sha256", "target"], {
        "layer": {"enum": ["data", "control"]},
        "path": NONEMPTY,
        "kind": {"enum": ["file", "directory", "symlink", "hardlink"]},
        "mode": MODE,
        "uid": UID,
        "gid": UID,
        "size": {"type": "integer", "minimum": 0},
        "sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
        "target": {"type": ["string", "null"]},
    })
    item = object_schema(["instance_id", "strategy", "artifact", "sha256", "size", "entries"], {
        "instance_id": INSTANCE,
        "strategy": {"enum": STRATEGIES},
        "artifact": ABS_PATH,
        "sha256": SHA,
        "size": {"type": "integer", "minimum": 0},
        "package_name": NONEMPTY,
        "entries": {"type": "array", "items": entry, "description": 'OC-003-F4: sorted by layer(data before control) then path Unicode code point; readback entries bound into manifest_sha256'},
    })
    return envelope(
        "artifact-manifest.v4.schema.json", "artifact-manifest",
        "strategy output artifact manifest",
        ["plan_digest", "stage_manifest_sha256", "contract", "created_at", "items",
         "manifest_sha256"],
        {
            "plan_digest": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"},
            "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$", "description": "C-DEC-04 D15: ROS build environment sha256"},
            "stage_manifest_sha256": SHA,
            "contract": object_schema(["sha256", "digest"], {"sha256": SHA, "digest": SHA_PREFIXED}),
            "created_at": UTC,
            "items": {"type": "array", "items": item},
            "manifest_sha256": SHA,
        },
        description='XPN 4.0.0 artifact manifest (D13/OC-003-F4/D08): items[].entries array with layer; plan_digest replaces plan_sha256.',
    )

def plan():
    platform = object_schema(["arch", "os", "os_version", "libc"], {
        "arch": {"enum": ARCHES_STRICT},
        "os": {"const": "linux"},
        "os_version": NONEMPTY,
        "libc": {"const": "glibc"},
        "libc_min": {"type": "string"},
    })
    path_pre = object_schema(["path", "kind", "expected"], {
        "path": NONEMPTY,
        "kind": {"enum": ["absent", "file", "dir", "link"]},
        "expected": NONEMPTY,
    })
    preconditions = object_schema(["state_revision", "state_sha256", "paths"], {
        "state_revision": {"type": "integer", "minimum": 0},
        "state_sha256": SHA,
        "paths": {"type": "array", "items": path_pre},
    })
    action_pre = object_schema(["instance_present", "instance_state_sha256", "paths"], {
        "instance_present": {"type": "boolean"},
        "instance_state_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
        "paths": {"type": "array", "items": path_pre},
    })
    conffile = object_schema(["physical", "action"], {
        "physical": ABS_PATH,
        "action": {"enum": ["keep", "replace", "install", "purge"]},
        "new": NONEMPTY,
    })
    action = object_schema(
        ["instance_id", "name", "version", "codename", "build_id", "action", "reason", "strategy",
         "logical_prefix", "physical_prefix", "preconditions",
         "dependencies", "entries", "directories", "remove", "keep", "conffiles", "hooks"],
        {
            **PACKAGE_METADATA,
            "instance_id": INSTANCE,
            "name": NAME,
            "version": VERSION,
            "build_id": BUILD_ID,
            "build_environment_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$", "description": "C-DEC-04 D15: ROS build environment sha256"},
            "action": {"enum": ["install", "upgrade", "downgrade", "reinstall", "skip",
                                "remove", "restore"]},
            "reason": {"enum": ["new", "version", "content", "layout", "strategy",
                                "integrity", "dependency", "explicit", "interrupted"]},
            "strategy": {"enum": STRATEGIES},
            "logical_prefix": ABS_PATH,
            "physical_prefix": ABS_PATH,
            "install_fingerprint": SHA,
            "preconditions": action_pre,
            "dependencies": {"type": "object", "additionalProperties": RESOLVED_DEP},
            "entries": {"type": "array", "items": ref("PlanEntry")},
            "directories": {"type": "array", "items": ref("PlanDirectory")},
            "remove": {"type": "array", "items": ABS_PATH},
            "keep": {"type": "array", "items": ABS_PATH},
            "conffiles": {"type": "array", "items": conffile},
            "hooks": {"type": "array", "items": ref("HookSpec")},
        },
    )
    action["allOf"] = [
        {"if": {"properties": {"action": {"enum": ["install", "upgrade", "downgrade", "reinstall", "skip"]}},
                "required": ["action"]},
         "then": {"required": ["install_fingerprint"]}},
        {"if": {"properties": {"action": {"enum": ["remove", "restore"]}},
                "required": ["action"]},
         "then": {"not": {"required": ["install_fingerprint"]}}},
        {"if": {"properties": {"action": {"const": "install"}}, "required": ["action"]},
         "then": {"properties": {"reason": {"const": "new"}}}},
        {"if": {"properties": {"action": {"enum": ["upgrade", "downgrade"]}}, "required": ["action"]},
         "then": {"properties": {"reason": {"const": "version"}}}},
        {"if": {"properties": {"action": {"const": "reinstall"}}, "required": ["action"]},
         "then": {"properties": {"reason": {"enum": ["content", "layout", "strategy", "integrity", "dependency"]}}}},
        {"if": {"properties": {"action": {"enum": ["skip", "remove"]}}, "required": ["action"]},
         "then": {"properties": {"reason": {"const": "explicit"}}}},
    ]
    notice = object_schema(["level", "code", "message"], {
        "level": {"enum": ["info", "warning", "error"]},
        "code": NONEMPTY,
        "message": NONEMPTY,
    })
    release = object_schema(["name", "version", "codename", "profile"],
                            {"name": NONEMPTY, "version": VERSION, "codename": NAME, "profile": NONEMPTY})
    profile = object_schema(["name", "sha256", "rootdir", "default_strategy"], {
        "name": NAME, "sha256": SHA, "rootdir": ABS_PATH, "default_strategy": {"enum": STRATEGIES},
    })
    return envelope(
        "plan.v4.schema.json", "plan", "xpn deployment plan",
        ["command", "plan_id", "tool_version", "install_root", "platform",
         "preconditions", "actions", "hooks", "environment_bindings", "notices",
         "plan_digest", "derived_from_created_at"],
        {
            "command": {"enum": ["install", "remove", "undo"]},
            "plan_id": NONEMPTY,
            "derived_from_created_at": {"type": ["string", "null"], "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$"},
            "tool_version": NONEMPTY,
            "install_root": ABS_PATH,
            "platform": platform,
            "contract": object_schema(["sha256", "digest"], {"sha256": SHA, "digest": SHA_PREFIXED}),
            "deployment_id": NONEMPTY,
            "media": object_schema(["kind"], {
                "kind": {"enum": ["xpse", "dir"]},
                "sha256": SHA,
                "deployment_id": NONEMPTY,
                "file": NONEMPTY,
            }),
            "preconditions": preconditions,
            "actions": {"type": "array", "items": action},
            "hooks": {"type": "array", "items": ref("HookSpec")},
            # undo 计划的既有投影：对象映射（install/remove）或 binding 数组（undo）。
            "environment_bindings": {"type": ["object", "array"]},
            # undo 计划的来源 operation。M1/M2 已冻结的命令输出字段。
            "source_operate_id": NONEMPTY,
            # remove 计划的目标实例（目标 + 私有闭包的根）。
            "target": NONEMPTY,
            "notices": {"type": "array", "items": notice},
            "plan_digest": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"},
        },
        defs={"PlanEntry": PLAN_ENTRY, "PlanDirectory": PLAN_DIRECTORY, "HookSpec": HOOK_SPEC,
              "Binding": BINDING},
        description='XPN 4.0.0 Plan: P-DEC-06 removed generated_at; V-DEC-04 removed sequence/media_sequence/trust_digest anti-rollback; plan_digest is canonical content digest; command/action/field conditions match runtime Plan::validate (REQ-016-01 S1).',
        all_of=[
            {"if": {"properties": {"command": {"const": "install"}}, "required": ["command"]},
             "then": {
                 "required": ["contract", "deployment_id", "media"],
                 "properties": {
                     "derived_from_created_at": {"type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$"},
                     "environment_bindings": {"type": "object", "additionalProperties": ref("Binding")},
                     "actions": {"items": {"properties": {"action": {
                         "enum": ["install", "upgrade", "downgrade", "reinstall", "skip"]}}}},
                 },
             }},
            {"if": {"properties": {"command": {"enum": ["remove", "undo"]}}, "required": ["command"]},
             "then": {
                 "not": {"anyOf": [{"required": ["media"]}, {"required": ["contract"]}]},
                 "properties": {"derived_from_created_at": {"type": "null"}},
             }},
            {"if": {"properties": {"command": {"const": "remove"}}, "required": ["command"]},
             "then": {
                 "required": ["target"],
                 "properties": {"actions": {"items": {"properties": {"action": {"const": "remove"}}}}},
             }},
            {"if": {"properties": {"command": {"enum": ["install", "undo"]}}, "required": ["command"]},
             "then": {"not": {"required": ["target"]}}},
            {"if": {"properties": {"command": {"const": "undo"}}, "required": ["command"]},
             "then": {
                 "required": ["source_operate_id"],
                 "properties": {"actions": {"items": {"properties": {"action": {"const": "restore"}}}}},
             }},
            {"if": {"properties": {"command": {"enum": ["install", "remove"]}}, "required": ["command"]},
             "then": {"not": {"required": ["source_operate_id"]}}},
        ],
    )


def installed_state():
    package_fact = object_schema(
        ["name", "version", "codename", "build_id", "package_sha256", "provider",
         "scope", "source_id", "as", "dependencies", "prerequisites", "origin_cmd_seq"],
        {
            "name": NONEMPTY,
            "version": NONEMPTY,
            "codename": NONEMPTY,
            "build_id": NONEMPTY,
            "package_sha256": SHA,
            "provider": {"enum": ["package", "system"]},
            "scope": {"type": "string"},
            "source_id": NONEMPTY,
            "as": {"enum": STRATEGIES},
            "dependencies": {"type": "object", "additionalProperties": RESOLVED_DEP},
            "prerequisites": {"type": "object", "additionalProperties": {"type": "string"}},
            "deb_name": {"type": "string"},
            "origin_cmd_seq": {"type": "integer", "minimum": 1},
        },
    )
    installed_file_fact = object_schema(
        ["package_id", "kind", "sha256", "size", "mode", "uid", "gid", "target", "conffile"],
        {
            "package_id": NONEMPTY,
            "kind": {"enum": ["file", "link", "dir"]},
            "sha256": SHA,
            "size": {"type": "integer", "minimum": 0},
            "mode": MODE,
            "uid": UID,
            "gid": UID,
            "target": {"type": ["string", "null"]},
            "conffile": {"type": "boolean"},
        },
    )
    return envelope(
        "installed-state.v4.schema.json", "installed-state", "installed state (installed.json)",
        ["root", "generation", "source_l2_digest", "packages", "package_files",
         "installed_files"],
        {
            "root": ABS_PATH,
            "generation": {"type": "integer", "minimum": 0},
            "source_l2_digest": SHA_PREFIXED,
            "packages": {"type": "object", "additionalProperties": ref("PackageFact")},
            "package_files": {
                "type": "object",
                "additionalProperties": {
                    "type": "array",
                    "items": {"type": "string", "pattern": "^/"},
                },
            },
            "installed_files": {
                "type": "object",
                "additionalProperties": ref("InstalledFileFact"),
            },
        },
        defs={"PackageFact": package_fact, "InstalledFileFact": installed_file_fact},
    )


def file_ledger():
    file_entry = object_schema(["sha256", "size", "mode", "uid", "gid", "mtime", "kind"], {
        "sha256": SHA,
        "size": {"type": "integer", "minimum": 0},
        "mode": MODE,
        "uid": UID_NO_MAX,
        "gid": UID_NO_MAX,
        "mtime": {"type": "integer"},
        "kind": {"enum": ["file", "link"]},
    })
    conffile = object_schema(["sha256_initial", "sha256_current", "mode", "uid", "gid",
                              "state", "action_on_remove"], {
        "sha256_initial": SHA,
        "sha256_current": SHA,
        "mode": MODE,
        "uid": UID_NO_MAX,
        "gid": UID_NO_MAX,
        "state": {"enum": ["pristine", "modified", "missing"]},
        "action_on_remove": {"enum": ["keep", "purge"]},
    })
    directory = object_schema(["path", "mode", "uid", "gid"], {
        "path": NONEMPTY, "mode": MODE, "uid": UID_NO_MAX, "gid": UID_NO_MAX,
    })
    return envelope(
        "file-ledger.v4.schema.json", "file-ledger", "single instance file ledger",
        ["instance_id", "root", "logical_prefix", "physical_prefix", "manager", "files",
         "links", "conffiles", "directories", "operation_id", "ledger_sha256"],
        {
            "instance_id": INSTANCE,
            "root": ABS_PATH,
            "logical_prefix": ABS_PATH,
            "physical_prefix": ABS_PATH,
            "manager": {"enum": STRATEGIES},
            "deb_name": NONEMPTY,
            "files": {"type": "object", "additionalProperties": file_entry},
            "links": {"type": "object", "additionalProperties": {"type": "string"}},
            "conffiles": {"type": "object", "additionalProperties": conffile},
            "directories": {"type": "array", "items": directory},
            "operation_id": NONEMPTY,
            "ledger_sha256": SHA,
        },
    )


def file_ownership():
    owner = object_schema(["owners", "kind", "sha256", "mode", "uid", "gid", "shared"], {
        "owners": {"type": "array", "items": PACKAGE_INSTANCE, "minItems": 1, "maxItems": 1,
                   "uniqueItems": True},
        "kind": {"enum": ["file", "link", "dir"]},
        "sha256": SHA,
        "mode": MODE,
        "uid": UID_NO_MAX,
        "gid": UID_NO_MAX,
        "shared": {"const": False},
    })
    return envelope(
        "file-ownership.v4.schema.json", "file-ownership", "physical path ownership index",
        ["paths"],
        {"paths": {"type": "object", "additionalProperties": owner}},
    )


def operation():
    # Tombstone-history model: pid is present on live records and omitted on
    # tombstone-derived history operation objects; kind includes fallback "operation".
    return envelope(
        "operation.v4.schema.json", "operation", "operation identity",
        ["operate_id", "history_seq", "kind", "status", "stage"],
        {
            "operate_id": NONEMPTY,
            "history_seq": {"type": "integer", "minimum": 0},
            "kind": {"enum": ["install", "remove", "undo", "noop", "verify", "plan", "operation"]},
            "status": {"enum": ["running", "succeeded", "failed", "recovered"]},
            "stage": {"enum": ["captured", "preflight", "execute", "commit", "finished"]},
            "pid": {"type": "integer", "minimum": 0},
            "command": {"type": "object"},
            "command_sha256": SHA,
            "signature": {"type": "object"},
            "media_sha256": SHA,
            "deployment_id": NONEMPTY,
            "parent_operate_id": NONEMPTY,
            "source": {"type": ["object", "string", "null"]},
        },
    )


def action_operation():
    # Workspace Action journal (action.rs): build/pack/index/resolve/bundle operations.
    # Distinct from state-database operation.v4 (type="operation", tombstone-history model).
    err = object_schema(["code", "category", "message"], {
        "code": NONEMPTY, "category": NONEMPTY, "message": NONEMPTY,
        "field": {"type": ["string", "null"]}, "detail": {"type": ["string", "null"]},
        "retryable": {"type": "boolean"},
    })
    return envelope(
        "action-operation.v4.schema.json", "build-operation", "workspace action operation journal",
        ["operate_id", "status", "stage", "input", "error"],
        {
            "operate_id": NONEMPTY,
            "status": {"enum": ["running", "succeeded", "failed"]},
            "stage": {"enum": ["captured", "execute", "finished"]},
            "input": {"type": ["object", "null"]},
            "output": {"type": "object"},
            "error": {"oneOf": [err, {"type": "null"}]},
        },
        type_schema={"enum": [
            "build-operation", "pack-operation", "index-operation",
            "resolve-operation", "bundle-operation",
        ]},
    )


def operation_result():
    error = object_schema(["code", "category", "message"], {
        "code": NONEMPTY, "category": NONEMPTY, "message": NONEMPTY,
        "field": {"type": ["string", "null"]}, "detail": {"type": ["string", "null"]},
        "retryable": {"type": "boolean"},
    })
    dpkg_state = object_schema(["instance_id", "state"], {
        "instance_id": INSTANCE, "state": {"enum": ["ok", "half_configured", "failed"]},
    })
    return envelope(
        "operation-result.v4.schema.json", "operation-result", "operation result",
        ["operate_id", "command", "status", "stage", "outputs"],
        {
            "operate_id": NONEMPTY,
            "command": NONEMPTY,
            "status": {"enum": ["success", "success_with_warnings", "failed", "recovered"]},
            "stage": {"enum": ["captured", "preflight", "execute", "commit", "finished"]},
            "command_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
            "plan_digest": {"type": ["string", "null"], "pattern": "^sha256:[0-9a-f]{64}$"},
            "plan_file_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
            "outputs": {"type": "object"},
            "recovery": {"type": "object", "$comment": NOT_SPECIFIED},
            "error": {"oneOf": [error, {"type": "null"}]},
            "external_effects": {"type": "array", "items": EXTERNAL_EFFECT},
            "parents": {"type": "array", "items": object_schema(
                ["operate_id"], {"operate_id": NONEMPTY})},
            "dpkg_state": dpkg_state,
        },
        description='XPN 4.0.0 operation-result (D08): carries plan_digest + plan_file_sha256 (archived plan.json file bytes SHA), no plan_sha256/input_plan_file_sha256.',
    )


def transaction():
    # MVP-OD-15 erratum: runtime transaction.json is the minimal crash-recovery
    # record {spec,type,status,completed,inflight}; operation identity lives in
    # operation.json.
    return envelope(
        "transaction.v4.schema.json", "transaction", "transaction metadata",
        ["status", "completed"],
        {
            "status": {"enum": ["applying", "recovering", "committed", "recovered"]},
            "completed": {"type": "array", "items": INSTANCE},
            "inflight": {"type": ["string", "null"]},
        },
    )


def package_change():
    return envelope(
        "package-change.v4.schema.json", "package-change", "per instance recovery record",
        ["instance_id", "provider", "build_id", "action", "new_strategy", "new_root",
         "new_prefix", "new_files", "backup_hashes"],
        {
            "instance_id": INSTANCE,
            "provider": {"enum": ["package", "system"]},
            "build_id": BUILD_ID,
            "action": {"enum": ["install", "upgrade", "downgrade", "reinstall", "remove",
                                "restore", "卸载", "撤销"]},
            "new_strategy": {"enum": STRATEGIES},
            "new_root": ABS_PATH,
            "new_prefix": ABS_PATH,
            "new_files": {"type": "object"},
            "old_info": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "old_files": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "backup_dir": {"type": ["string", "null"], "pattern": "^/"},
            "backup_hashes": {"type": "object", "additionalProperties": SHA},
            "old_deb": {"type": ["string", "null"], "pattern": "^/"},
            "new_deb": {"type": ["string", "null"], "pattern": "^/"},
            "external_effects": {"type": "array", "items": EXTERNAL_EFFECT},
        },
    )


def binding_change():
    return envelope(
        "binding-change.v4.schema.json", "binding-change", "system binding change",
        ["instance_id", "old_binding", "new_binding"],
        {
            "instance_id": INSTANCE,
            "provider": {"enum": ["package", "system"]},
            "old_binding": {"type": ["object", "null"]},
            "new_binding": {"type": ["object", "null"]},
        },
    )


def signature():
    subject = object_schema(
        ["spec", "type", "media_sha256", "deployment_id", "key_id", "created_at",
         "revoked"],
        {
            "spec": {"const": "xpn/4"},
            "type": {"const": "signature-subject"},
            "media_sha256": SHA,
            "deployment_id": NONEMPTY,
            "key_id": NONEMPTY,
            "created_at": UTC,
            "expires_at": UTC,
            "revoked": {"type": "boolean"},
        },
    )
    return envelope(
        "signature.v4.schema.json", "signature", "media signature envelope",
        ["subject", "algorithm", "signature"],
        {
            "subject": subject,
            "algorithm": {"enum": ["minisign", "pgp"]},
            "signature": {"type": "string", "minLength": 1},
        },
    )


def plan_signature():
    subject = object_schema(
        ["spec", "type", "plan_digest", "install_root", "deployment_id", "state_revision",
         "state_sha256", "key_id", "created_at", "revoked"],
        {
            "spec": {"const": "xpn/4"},
            "type": {"const": "plan-signature-subject"},
            "plan_digest": {"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"},
            "install_root": ABS_PATH,
            "deployment_id": NONEMPTY,
            "state_revision": {"type": "integer", "minimum": 0},
            "state_sha256": SHA,
            "key_id": NONEMPTY,
            "created_at": UTC,
            "expires_at": UTC,
            "revoked": {"type": "boolean"},
        },
    )
    return envelope(
        "plan-signature.v4.schema.json", "plan-signature", "plan signature envelope",
        ["subject", "algorithm", "signature"],
        {
            "subject": subject,
            "algorithm": {"enum": ["minisign", "pgp"]},
            "signature": {"type": "string", "minLength": 1},
        },
        description='XPN 4.0.0 plan signature (D08/D11): plan signature subject uses plan_digest (sha256:<64hex>).',
    )


def trust():
    policy = object_schema([], {
        "mode": {"enum": ["required", "optional", "none"]},
        "key_ids": {"type": "array", "items": NONEMPTY},
        "max_age_days": {"type": "integer", "minimum": 1},
        "algorithms": {"type": "array", "items": {"enum": ["minisign", "pgp"]}},
    })
    return envelope(
        "trust.v4.schema.json", "trust", "device trust policy (trust.json)",
        ["signature"],
        {
            "signature": policy,
            "plan_signature": policy,
            "acknowledged_by": NONEMPTY,
            "acknowledged_at": UTC,
            "reason": NONEMPTY,
            "revoked_key_ids": {"type": "array", "items": NONEMPTY},
        },
        all_of=[
            {"if": {"properties": {"signature": {"properties": {"mode": {"const": "none"}},
                                                "required": ["mode"]}},
                                   "required": ["signature"]},
             "then": {"required": ["acknowledged_by", "acknowledged_at", "reason"]}},
            {"if": {"properties": {"plan_signature": {"properties": {"mode": {"const": "none"}},
                                                      "required": ["mode"]}},
                                   "required": ["plan_signature"]},
             "then": {"required": ["acknowledged_by", "acknowledged_at", "reason"]}},
        ],
    )


# ================================================================ 接口与输出对象

LEAF_COMMANDS = [
    "create", "bump", "build", "pack", "index", "resolve", "contract", "bundle",
    "verify", "check", "plan", "stage", "strategy", "install", "apply",
    "deploy", "remove", "undo", "list", "show", "graph", "unbundle", "unpack",
    "history list", "history show", "history diff",
]


def l2_block_schema():
    action = object_schema(["instance_id", "action", "version", "strategy"], {
        "instance_id": NONEMPTY,
        "action": {"enum": ["install", "remove"]},
        "version": NONEMPTY,
        "strategy": {"enum": STRATEGIES},
    })
    return object_schema(
        ["block_id", "origin_cmd_seq", "origin_operate_id", "kind", "actions",
         "target_instances", "metadata", "input_sha256"],
        {
            "block_id": NONEMPTY,
            "origin_cmd_seq": {"type": "integer", "minimum": 1},
            "origin_operate_id": NONEMPTY,
            "kind": {"enum": ["install", "remove"]},
            "actions": {"type": "array", "items": action},
            "target_instances": {"type": "array", "items": NONEMPTY},
            "metadata": {"type": "object"},
            "input_sha256": SHA,
        },
    )


def command_record():
    return envelope(
        "command-record.v4.schema.json", "command-record", "xpn L1 original command record",
        ["cmd_seq", "operate_id", "transaction_id", "command", "status", "effect_kind",
         "l2_block", "l2_digest_after", "state_digest_after", "created_at"],
        {
            "cmd_seq": {"type": "integer", "minimum": 1},
            "operate_id": NONEMPTY,
            "transaction_id": NONEMPTY,
            "command": {"type": "object"},
            "status": {"enum": ["running", "committed", "failed", "recovered"]},
            "effect_kind": {"enum": ["push", "empty", "pop", "none"]},
            "l2_block": {"anyOf": [ref("L2Block"), {"type": "null"}]},
            "l2_digest_after": {"anyOf": [SHA_PREFIXED, {"type": "null"}]},
            "state_digest_after": {"anyOf": [SHA_PREFIXED, {"type": "null"}]},
            "created_at": UTC,
        },
        defs={"L2Block": l2_block_schema()},
    )


COMMAND_FIELDS = {
    "create": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("codename", "string", False, "\"\\\"dev\\\"\"", True, None, None),
        ("name", "string", False, "\"null\"", True, None, None),
        ("no_git", "bool", False, "\"false\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("project_type", "enum", False, "\"\\\"shared_library\\\"\"", True, ['shared_library', 'static_library', 'executable', 'ros', 'resource', 'meta'], ['shared_library', 'static_library', 'executable', 'ros', 'resource', 'meta']),
    ],
    "bump": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("part", "enum", False, "\"null\"", True, ['patch', 'minor', 'major'], ['patch', 'minor', 'major']),
        ("set", "string", False, "\"null\"", False, None, None),
    ],
    "build": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_project", "path", True, "\"[]\"", False, None, None),
        ("work_jobs", "integer", False, "\"null\"", False, None, None),
        ("compile_jobs", "integer", False, "\"null\"", False, None, None),
        ("mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'project', 'discover'], ['project', 'discover']),
        ("out", "path", False, "\"null\"", False, None, None),
        ("workdir", "path", False, "\"null\"", False, None, None),
    ],
    "pack": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("arch", "enum", False, "\"\\\"host\\\"\"", True, ['host', 'amd64', 'arm64'], ['amd64', 'arm64']),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_build_pointer", "path", False, "\"null\"", False, None, None),
        ("in_project", "path", True, "\"[]\"", False, None, None),
        ("in_stage", "path", False, "\"null\"", False, None, None),
        ("mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'project', 'discover'], ['project', 'discover']),
        ("out", "path", False, "\"null\"", False, None, None),
        ("stage_source", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'build_pointer', 'external_stage'], ['build_pointer', 'external_stage']),
    ],
    "index": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("allow_external_deps", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_env_dir", "path", False, "\"null\"", False, None, None),
        ("in_pack_pointer", "path", True, "\"[]\"", False, None, None),
        ("in_repo", "path", True, "\"[]\"", False, None, None),
        ("mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'create', 'merge'], ['create', 'merge']),
        ("no_release", "bool", False, "\"false\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("release_codename", "string", False, "\"null\"", False, None, None),
        ("release_name", "string", False, "\"null\"", False, None, None),
        ("release_version", "string", False, "\"null\"", False, None, None),
        ("source_id", "string", False, "\"null\"", False, None, None),
    ],
    "resolve": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_index_pointer", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("target", "string", True, "\"[]\"", False, None, None),
    ],
    "contract": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("deployment_id", "string", False, "\"null\"", True, None, None),
        ("created_at", "string", False, "\"null\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_profile", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("profile_mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'file', 'builtin', 'media'], ['file', 'builtin', 'media']),
    ],
    "bundle": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_profile", "path", False, "\"null\"", False, None, None),
        ("in_resolve_pointer", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("profile_mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'file', 'builtin', 'media'], ['file', 'builtin', 'media']),
    ],
    "verify": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("trust", "path", False, "\"null\"", False, None, None),
    ],
    "check": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("installed", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_profile", "path", False, "\"null\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
        ("profile_mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'file', 'builtin', 'media'], ['file', 'builtin', 'media']),
        ("strategy", "enum", False, "\"null\"", True, ['tar', 'deb'], ['tar', 'deb']),
        ("strategy_for", "string", True, "\"[]\"", False, None, None),
    ],
    "plan": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("plan_command", "enum", False, "\"\\\"install\\\"\"", True, ['install', 'remove', 'undo'], ['install', 'remove', 'undo']),
        ("in", "path", False, "\"null\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("strategy_for", "string", True, "\"[]\"", False, None, None),
        ("target", "string", False, "\"null\"", False, None, None),
        ("allow_breaking_deps", "bool", False, "\"false\"", False, None, None),
        ("purge_conffiles", "bool", False, "\"false\"", False, None, None),
    ],
    "stage": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("media", "path", False, "\"null\"", True, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
    ],
    "strategy": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("strategy", "enum", False, "\"\\\"tar\\\"\"", True, ['tar', 'deb'], ['tar', 'deb']),
    ],
    "install": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("media", "path", False, "\"null\"", True, None, None),
        ("target", "string", False, "\"null\"", True, None, None),
    ],
    "apply": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("allow_breaking_deps", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("media", "path", False, "\"null\"", False, None, None),
    ],
    "deploy": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("in_bundle_pointer", "path", False, "\"null\"", False, None, None),
        ("in_profile", "path", False, "\"null\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
        ("profile_mode", "enum", False, "\"\\\"auto\\\"\"", True, ['auto', 'file', 'builtin', 'media'], ['file', 'builtin', 'media']),
        ("strategy", "enum", False, "\"null\"", True, ['tar', 'deb'], ['tar', 'deb']),
        ("strategy_for", "string", True, "\"[]\"", False, None, None),
    ],
    "remove": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("allow_breaking_deps", "bool", False, "\"false\"", False, None, None),
        ("dry_run", "bool", False, "\"false\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
        ("purge_conffiles", "bool", False, "\"false\"", False, None, None),
        ("target", "string", False, "\"null\"", True, None, None),
    ],
    "undo": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("dry_run", "bool", False, "\"false\"", False, None, None),
        ("allow_breaking_deps", "bool", False, "\"false\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
    ],
    "list": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
    ],
    "show": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
        ("target", "string", False, "\"null\"", True, None, None),
    ],
    "graph": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("installed", "bool", False, "\"false\"", False, None, None),
        ("out_dot", "path", False, "\"null\"", False, None, None),
        ("out_png", "path", False, "\"null\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
    ],
    "unbundle": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("layout", "enum", False, "\"\\\"media\\\"\"", True, ['media', 'payload'], ['media', 'payload']),
        ("select", "string", True, "\"[]\"", False, None, None),
        ("exclude", "string", True, "\"[]\"", False, None, None),
        ("on_missing", "enum", False, "\"\\\"error\\\"\"", True, ['error', 'skip'], ['error', 'skip']),
        ("on_extra", "enum", False, "\"\\\"warn\\\"\"", True, ['ignore', 'warn', 'error'], ['ignore', 'warn', 'error']),
        ("dirs", "enum", False, "\"\\\"create\\\"\"", True, ['create', 'skip'], ['create', 'skip']),
        ("empty_dirs", "enum", False, "\"\\\"keep\\\"\"", True, ['keep', 'drop'], ['keep', 'drop']),
        ("strip_prefix", "string", True, "\"[]\"", False, None, None),
        ("map", "string", True, "\"[]\"", False, None, None),
        ("mode_source", "enum", False, "\"\\\"archive\\\"\"", True, ['archive', 'fixed'], ['archive', 'fixed']),
        ("from_profile", "path", False, "\"null\"", False, None, None),
        ("from_plan", "path", False, "\"null\"", False, None, None),
        ("substitute", "bool", False, "\"false\"", False, None, None),
        ("apply_owner", "bool", False, "\"false\"", False, None, None),
        ("overwrite", "bool", False, "\"false\"", False, None, None),
    ],
    "unpack": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("in", "path", False, "\"null\"", False, None, None),
        ("out", "path", False, "\"null\"", False, None, None),
        ("layout", "enum", False, "\"\\\"media\\\"\"", True, ['media', 'payload'], ['media', 'payload']),
        ("select", "string", True, "\"[]\"", False, None, None),
        ("exclude", "string", True, "\"[]\"", False, None, None),
        ("on_missing", "enum", False, "\"\\\"error\\\"\"", True, ['error', 'skip'], ['error', 'skip']),
        ("on_extra", "enum", False, "\"\\\"warn\\\"\"", True, ['ignore', 'warn', 'error'], ['ignore', 'warn', 'error']),
        ("dirs", "enum", False, "\"\\\"create\\\"\"", True, ['create', 'skip'], ['create', 'skip']),
        ("empty_dirs", "enum", False, "\"\\\"keep\\\"\"", True, ['keep', 'drop'], ['keep', 'drop']),
        ("strip_prefix", "string", True, "\"[]\"", False, None, None),
        ("map", "string", True, "\"[]\"", False, None, None),
        ("mode_source", "enum", False, "\"\\\"archive\\\"\"", True, ['archive', 'fixed'], ['archive', 'fixed']),
        ("from_profile", "path", False, "\"null\"", False, None, None),
        ("from_plan", "path", False, "\"null\"", False, None, None),
        ("substitute", "bool", False, "\"false\"", False, None, None),
        ("apply_owner", "bool", False, "\"false\"", False, None, None),
        ("overwrite", "bool", False, "\"false\"", False, None, None),
    ],
    "history list": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
        ("actions", "bool", False, "\"false\"", False, None, None),
    ],
    "history show": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("operate_id", "string", False, "\"null\"", True, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
    ],
    "history diff": [
        ("effective", "bool", False, "\"false\"", False, None, None),
        ("operate_id", "string", False, "\"null\"", True, None, None),
        ("install_root", "path", False, "\"null\"", False, None, None),
    ],
}


def _command_field_schema(kind, is_list, default, raw, eff):
    if kind == "bool":
        return {"type": "boolean"}
    if kind == "integer":
        return {"type": ["integer", "null"], "minimum": 1}
    if kind == "enum":
        vals = sorted(set(raw or []) | set(eff or []))
        if default == '"null"':
            return {"type": ["string", "null"], "enum": vals + [None]}
        return {"type": "string", "enum": vals}
    if is_list:
        return {"type": "array", "items": {"type": "string"}}
    if default != '"null"':
        return {"type": "string"}
    return {"type": ["string", "null"]}


def command():
    branches = []
    for name in LEAF_COMMANDS:
        props = {"command": {"const": name}}
        eff_props = {}
        field_names = []
        for fname, kind, is_list, default, _required, raw, eff in COMMAND_FIELDS[name]:
            props[fname] = _command_field_schema(kind, is_list, default, raw, eff)
            field_names.append(fname)
            if kind == "enum" and raw != eff:
                e_vals = sorted(set(eff or []))
                if default == '"null"':
                    e_vals.append(None)
                eff_props[fname] = {"enum": e_vals}
        branches.append({
            "properties": props,
            "required": ["command"],
            "if": {"properties": {"effective": {"const": True}}, "required": ["effective"]},
            "then": {"required": field_names, "properties": eff_props},
        })
    schema = envelope(
        "command.v4.schema.json", "command", "command JSON input",
        ["command"],
        {
            "command": {"enum": LEAF_COMMANDS},
            "effective": {"type": "boolean"},
            "actions": {"type": "boolean", "default": False},
        },
        extra=True,
        comment=(
            "按子命令在 oneOf 分支约束全部业务字段类型与枚举；effective=true 时通过 if/then 要求完整字段"
            "并收窄枚举；相对路径绝对化、实例 ID 与跨字段约束由运行时 finalize/validate_frozen 执行。"
        ),
    )
    schema["oneOf"] = branches
    return schema

def error():
    schema = envelope(
        "error.v4.schema.json", "error", "structured error envelope",
        ["code", "category", "message", "retryable"],
        {
            "code": NONEMPTY,
            "category": NONEMPTY,
            "command": {"type": ["string", "null"]},
            "field": {"type": ["string", "null"]},
            "message": NONEMPTY,
            "detail": {"type": ["string", "null"]},
            "retryable": {"type": "boolean"},
        },
    )
    schema["allOf"] = [
        {
            "if": {"properties": {"code": {"const": "E_LOCK_BUSY"}}, "required": ["code"]},
            "then": {"properties": {"retryable": {"const": True}}, "required": ["retryable"]},
        },
        {
            "if": {"properties": {"code": {"not": {"const": "E_LOCK_BUSY"}}}, "required": ["code"]},
            "then": {"properties": {"retryable": {"const": False}}, "required": ["retryable"]},
        },
    ]
    return schema


def integrity_report():
    item = object_schema(["instance", "path", "kind", "expected", "actual", "status"], {
        "instance": INSTANCE,
        "path": ABS_PATH,
        "kind": {"enum": ["file", "link", "dir"]},
        "expected": {"type": ["string", "null"]},
        "actual": {"type": ["string", "null"]},
        "status": NONEMPTY,
    })
    return envelope(
        "integrity-report.v4.schema.json", "integrity-report",
        "local integrity report (check --installed)",
        ["install_root", "revision", "items", "summary"],
        {
            "install_root": ABS_PATH,
            "revision": {"type": "integer", "minimum": 0},
            "items": {"type": "array", "items": item},
            "summary": {"type": "object", "$comment": NOT_SPECIFIED},
        },
    )


def install_result():
    return envelope(
        "install-result.v4.schema.json", "install-result", "single instance install result",
        ["command", "instance_id", "artifact", "strategy", "action", "revision",
         "external_effects", "outputs"],
        {
            "command": {"const": "install"},
            "instance_id": INSTANCE,
            "artifact": ABS_PATH,
            "strategy": {"enum": STRATEGIES},
            "action": {"enum": ["install", "upgrade", "downgrade", "reinstall", "skip"]},
            "revision": {"type": "integer", "minimum": 0},
            "external_effects": {"type": "array", "items": EXTERNAL_EFFECT},
            "outputs": object_schema(["duration_ms"], {
                "duration_ms": {"type": "integer", "minimum": 0},
            }),
        },
    )


def apply_result():
    return envelope(
        "apply-result.v4.schema.json", "apply-result", "apply result",
        ["command", "install_root", "revision", "actions", "external_effects", "warnings", "outputs"],
        {
            "command": {"const": "apply"},
            "install_root": ABS_PATH,
            "revision": {"type": "integer", "minimum": 0},
            "actions": {"type": "array", "items": {"type": "object", "$comment": NOT_SPECIFIED}},
            "external_effects": {"type": "array", "items": EXTERNAL_EFFECT},
            "warnings": {"type": "array", "items": {"type": "string"}},
            "outputs": object_schema(["duration_ms"], {
                "duration_ms": {"type": "integer", "minimum": 0},
            }),
        },
    )


def remove_result():
    return envelope(
        "remove-result.v4.schema.json", "remove-result", "remove result",
        ["command", "install_root", "revision", "removed", "kept", "external_effects", "outputs"],
        {
            "command": {"const": "remove"},
            "install_root": ABS_PATH,
            "revision": {"type": "integer", "minimum": 0},
            "removed": {"type": "array", "items": INSTANCE},
            "kept": {"type": "array", "items": ABS_PATH},
            "external_effects": {"type": "array", "items": EXTERNAL_EFFECT},
            "outputs": object_schema(["duration_ms"], {
                "duration_ms": {"type": "integer", "minimum": 0},
            }),
        },
    )


def verify_result():
    return envelope(
        "verify-result.v4.schema.json", "verify-result",
        "verify result (XPN 4.0.0 target contract)",
        ["subject_type", "scope", "status", "checks"],
        {
            "subject_type": {"enum": ["media", "plan"]},
            "scope": {"enum": ["full", "structure"]},
            "status": {"enum": ["verified", "failed"]},
            "deployment_id": NONEMPTY,
            "media_sha256": SHA,
            "contract": object_schema(["sha256", "digest"], {"sha256": SHA, "digest": SHA_PREFIXED}),
            "plan_digest": SHA_PREFIXED,
            "checks": object_schema(["structure", "content", "contract", "packages", "manifest", "path"], {k: {"type": "boolean"} for k in ["structure", "content", "contract", "packages", "manifest", "path"]}),
            "error": {"type": "object", "additionalProperties": True},
        },
        all_of=[
            {"if": {"properties": {"subject_type": {"const": "media"}, "status": {"const": "verified"}},
                    "required": ["subject_type", "status"]},
             "then": {"required": ["deployment_id", "media_sha256", "contract"],
                      "properties": {"scope": {"const": "full"}}}},
            {"if": {"properties": {"subject_type": {"const": "plan"}, "status": {"const": "verified"}},
                    "required": ["subject_type", "status"]},
             "then": {"required": ["plan_digest"],
                      "properties": {"scope": {"const": "structure"}}}},
            {"if": {"properties": {"status": {"const": "failed"}}, "required": ["status"]},
             "then": {"required": ["error"]}},
        ],
        description="V-DEC-02: positive target verification result; read-only; no sequence/signature fields.",
    )


def unpack_result():
    return envelope(
        "unpack-result.v4.schema.json", "unpack-result", "unpack/unbundle result",
        ["command", "in", "out", "files", "links", "warnings"],
        {
            "command": {"enum": ["unbundle", "unpack"]},
            "in": ABS_PATH,
            "out": ABS_PATH,
            "files": {"type": "array", "items": NONEMPTY},
            "links": {"type": "array", "items": NONEMPTY},
            "warnings": {"type": "array", "items": {"type": "string"}},
        },
    )


def installed_list():
    return envelope(
        "installed-list.v4.schema.json", "installed-list", "installed package list",
        ["command", "install_root", "revision", "baseline", "packages",
         "environment_bindings", "pending_operations"],
        {
            "command": {"const": "list"},
            "install_root": ABS_PATH,
            "revision": {"type": "integer", "minimum": 0},
            "release": {"type": "object", "$comment": NOT_SPECIFIED},
            "baseline": {"type": "object", "additionalProperties": VERSION},
            "packages": {"type": "array", "items": ref("PkgInfo")},
            "environment_bindings": {"type": "array", "items": {"type": "object", "$comment": NOT_SPECIFIED}},
            "pending_operations": {"type": "array", "items": NONEMPTY},
        },
        defs={"PkgInfo": PKG_INFO},
    )


def installed_instance():
    props = dict(PKG_INFO["properties"])
    props.update({
        "instance_id": INSTANCE,
        "ledger": {"type": "object", "$comment": NOT_SPECIFIED},
        "reverse_dependencies": {"type": "array", "items": INSTANCE},
        "files": {"type": "array", "items": ABS_PATH},
        "deb": {"type": ["object", "null"]},
    })
    required = ["instance_id"] + PKG_INFO["required"] + ["ledger", "reverse_dependencies", "files"]
    return envelope(
        "installed-instance.v4.schema.json", "installed-instance", "installed instance detail",
        required, props,
    )


def history_list():
    item = object_schema(
        ["spec", "type", "operate_id", "history_seq", "kind", "status", "effect_kind",
         "l2_digest_after"],
        {
            "spec": {"const": "xpn/4"},
            "type": {"const": "operation-summary"},
            "operate_id": NONEMPTY,
            "history_seq": {"type": "integer", "minimum": 1},
            "kind": {"enum": ["install", "remove", "undo", "noop", "verify", "plan", "operation"]},
            "status": {"enum": ["succeeded", "failed", "recovered"]},
            "effect_kind": {"enum": ["push", "empty", "pop", "none"]},
            "l2_digest_after": {"anyOf": [SHA_PREFIXED, {"type": "null"}]},
        },
    )
    return envelope(
        "history-list.v4.schema.json", "history-list", "operation history list",
        ["operations"],
        {
            "operations": {"type": "array", "items": item},
            "blocks": {"type": "array", "items": l2_block_schema()},
            "l2_digest": SHA_PREFIXED,
        },
    )


def history():
    # MVP-OD-15 erratum: runtime exposes before/after snapshots and the input
    # directory path; state_before/state_after remain accepted aliases.
    return envelope(
        "history.v4.schema.json", "history", "operation history detail",
        ["operation", "result", "packages", "bindings"],
        {
            "operate_id": NONEMPTY,
            "operation": {"type": "object", "$comment": NOT_SPECIFIED},
            "result": {"type": "object", "$comment": NOT_SPECIFIED},
            "transaction": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "plan": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "before": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "after": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "state_before": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "state_after": {"type": ["object", "null"], "$comment": NOT_SPECIFIED},
            "packages": {"type": "array", "items": {"type": "object", "$comment": NOT_SPECIFIED}},
            "bindings": {"type": "array", "items": {"type": "object", "$comment": NOT_SPECIFIED}},
            "input": {"type": ["string", "object"], "$comment": NOT_SPECIFIED},
        },
    )


def package_diff():
    # MVP-OD-15 erratum: runtime emits one item per package/binding with
    # before/after version, strategy, prefix and file counts.
    item = object_schema(
        ["instance_id", "provider", "action", "old_version", "new_version",
         "old_build_id", "new_build_id", "old_strategy", "new_strategy",
         "old_prefix", "new_prefix", "old_file_count", "new_file_count", "backup_dir"],
        {
            "spec": {"const": "xpn/4"},
            "type": {"const": "package-diff"},
            "instance_id": INSTANCE,
            "provider": {"enum": ["package", "system"]},
            "action": {"type": "string"},
            "old_version": {"type": ["string", "null"]},
            "new_version": {"type": ["string", "null"]},
            "old_build_id": {"type": ["string", "null"]},
            "new_build_id": {"type": ["string", "null"]},
            "old_strategy": {"type": ["string", "null"], "enum": [*STRATEGIES, None]},
            "new_strategy": {"type": ["string", "null"], "enum": [*STRATEGIES, None]},
            "old_prefix": {"type": ["string", "null"]},
            "new_prefix": {"type": ["string", "null"]},
            "old_file_count": {"type": "integer", "minimum": 0},
            "new_file_count": {"type": "integer", "minimum": 0},
            "backup_dir": {"type": ["string", "null"]},
        },
    )
    return envelope(
        "package-diff.v4.schema.json", "package-diff", "package diff between operations",
        ["items"],
        {"items": {"type": "array", "items": item}},
    )


def dependency_graph():
    return envelope(
        "dependency-graph.v4.schema.json", "dependency-graph", "dependency graph",
        ["nodes", "edges", "order"],
        {
            "nodes": {"type": "array", "items": {"type": "object", "$comment": NOT_SPECIFIED}},
            "edges": {"type": "array", "items": {"type": "object", "$comment": NOT_SPECIFIED}},
            "order": {"type": "array", "items": INSTANCE},
            "dot": ABS_PATH,
            "png": ABS_PATH,
        },
    )


def bump_result():
    return envelope(
        "bump-result.v4.schema.json", "bump-result", "bump-result",
        ["status", "outputs"],
        {
            "status": {"enum": ["success", "failed"]},
            "outputs": {"type": "object"},
        },
    )


def create_result():
    return envelope(
        "create-result.v4.schema.json", "create-result", "create-result",
        ["status", "outputs"],
        {
            "status": {"enum": ["success", "failed"]},
            "outputs": {"type": "object"},
        },
    )


def pointer():
    body = pointer_object()
    body["$id"] = BASE + "pointer.v4.schema.json"
    body["$schema"] = DRAFT
    body["title"] = "action success pointer"
    return body


def stage_packages():
    keys = ("name", "version", "arch", "codename", "maintainer", "description", "pkg_type")
    deb_meta = object_schema(list(keys), {k: {"type": "string"} for k in keys})
    return envelope(
        "stage-packages.v4.schema.json", "stage-packages", "stage packages metadata",
        ["probe_names", "packages"],
        {
            "probe_names": {"type": "array", "items": {"type": "string"}},
            "packages": {"type": "object", "additionalProperties": deb_meta},
        },
    )


def archive_manifest():
    return envelope(
        "archive-manifest.v4.schema.json", "archive-manifest", "operation archive manifest",
        ["operate_id", "plan_digest", "materials"],
        {
            "operate_id": NONEMPTY,
            "plan_digest": NONEMPTY,
            "plan_sha256": SHA,
            "contract_sha256": SHA,
            "contract_digest": SHA_PREFIXED,
            "profile_sha256": SHA,
            "lock_sha256": SHA,
            "environments_sha256": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
            "scope": {"type": ["string", "null"]},
            "media": {"type": ["object", "null"]},
            "packages": {"type": "array", "items": {"type": "object"}},
            "contracts": {"type": "array", "items": {"type": "object"}},
            "materials": {"type": "object"},
        },
    )


BUILDERS = {
    "xpkg": xpkg,
    "index": index,
    "lock": lock,
    "profile": profile,
    "environments": environments,
    "contract": contract,
    "media": media,
    "unbundle-media": unbundle_media,
    "stage-manifest": stage_manifest,
    "artifact-manifest": artifact_manifest,
    "plan": plan,
    "installed-state": installed_state,
    "file-ledger": file_ledger,
    "file-ownership": file_ownership,
    "operation": operation,
    "action-operation": action_operation,
    "pointer": pointer,
    "stage-packages": stage_packages,
    "archive-manifest": archive_manifest,
    "operation-result": operation_result,
    "transaction": transaction,
    "package-change": package_change,
    "binding-change": binding_change,
    "signature": signature,
    "plan-signature": plan_signature,
    "trust": trust,
    "command": command,
    "command-record": command_record,
    "error": error,
    "integrity-report": integrity_report,
    "install-result": install_result,
    "apply-result": apply_result,
    "remove-result": remove_result,
    "verify-result": verify_result,
    "unpack-result": unpack_result,
    "installed-list": installed_list,
    "installed-instance": installed_instance,
    "history-list": history_list,
    "history": history,
    "package-diff": package_diff,
    "dependency-graph": dependency_graph,
    "bump-result": bump_result,
    "create-result": create_result,
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    mismatches = []
    # D08/D13/D15 阶段冻结的 5 个 schema 以单空格缩进发布；保留其原始字节格式，
    # 仅对内容与格式做校验，避免无意义地改写已验证合同文件。
    indents = {
        "artifact-manifest": 1, "operation-result": 1, "plan-signature": 1,
        "stage-manifest": 1, "verify-result": 1,
    }
    for name, builder in sorted(BUILDERS.items()):
        path = OUT / f"{name}.v4.schema.json"
        text = json.dumps(builder(), indent=indents.get(name, 2), ensure_ascii=False, sort_keys=True) + "\n"
        if args.check:
            current = path.read_text(encoding="utf-8") if path.exists() else ""
            if current != text:
                mismatches.append(path.name)
        else:
            path.write_text(text, encoding="utf-8", newline="\r\n")
    if args.check:
        if mismatches:
            print("schema 与生成器不一致: " + ", ".join(mismatches))
            return 1
        print(f"schema 与生成器一致: {len(BUILDERS)} 个")
        return 0
    print(f"已生成 {len(BUILDERS)} 个 schema 到 {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
