//! 内部私有落盘 JSON 的 boon JSON Schema 注册表。
//!
//! 与对外协议目录 `docs/schemas/*.v4.schema.json` 分离：本模块只覆盖状态库、事务目录、
//! 工作区发布日志与包内元数据等由 xpn 自写自读的内部文件，统一走 `crate::schema` 的
//! Schema 校验与 `Schema -> struct` 流水线。

use crate::schema::CompiledSchema;
use serde_json::{json, Value};
use std::sync::OnceLock;

macro_rules! internal_schema {
    ($fn_name:ident, $file:literal, $schema:expr) => {
        pub(crate) fn $fn_name() -> &'static CompiledSchema {
            static SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
            SCHEMA.get_or_init(|| {
                crate::schema::compile_value(
                    concat!("https://xpn.local/internal-schema/", $file),
                    $schema,
                )
            })
        }
    };
}

internal_schema!(action_stream, "action-stream.schema.json", {
    let action = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["instance_id", "action", "version", "strategy"],
        "properties": {
            "instance_id": {"type": "string", "minLength": 1},
            "action": {"type": "string", "minLength": 1},
            "version": {"type": "string", "minLength": 1},
            "strategy": {"type": "string", "minLength": 1},
        },
    });
    let block = json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "block_id", "origin_cmd_seq", "origin_operate_id", "kind",
            "actions", "target_instances", "metadata", "input_sha256"
        ],
        "properties": {
            "block_id": {"type": "string", "minLength": 1},
            "origin_cmd_seq": {"type": "integer", "minimum": 0},
            "origin_operate_id": {"type": "string", "minLength": 1},
            "kind": {"type": "string", "minLength": 1},
            "actions": {"type": "array", "items": action},
            "target_instances": {"type": "array", "items": {"type": "string"}},
            "metadata": {},
            "input_sha256": {"type": "string"},
        },
    });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["format_version", "blocks", "l2_digest"],
        "properties": {
            "format_version": {"type": "integer", "minimum": 0},
            "blocks": {"type": "array", "items": block},
            "l2_digest": {"type": "string"},
        },
    })
});

fn provenance_object_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["type", "dirty"],
        "properties": {
            "type": {"const": "git"},
            "commit": {"type": ["string", "null"], "pattern": "^[0-9a-f]{40}$"},
            "branch": {"type": ["string", "null"]},
            "dirty": {"type": "boolean"},
        },
    })
}

internal_schema!(source_provenance, "source-provenance.schema.json", provenance_object_schema());

internal_schema!(state_dto, "state-dto.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["generation", "next_history_seq", "baseline", "strategy_history", "packages", "environment_bindings", "pending_operations"],
        "properties": {
            "root": {"type": ["string", "null"]},
            "generation": {"type": "integer", "minimum": 0},
            "updated_at": {"type": ["string", "null"]},
            "next_history_seq": {"type": "integer", "minimum": 0},
            "release": {"type": ["object", "null"]},
            "profile": {"type": ["object", "null"]},
            "baseline": {"type": "object", "additionalProperties": {"type": "string"}},
            "strategy_history": {
                "type": "object",
                "additionalProperties": {
                    "type": "object",
                    "additionalProperties": {"type": "string"},
                },
            },
            "packages": {"type": "object"},
            "environment_bindings": {"type": "object"},
            "pending_operations": {"type": "array", "items": {"type": "string"}},
        },
    })
});

internal_schema!(state_meta, "state-meta.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [],
        "properties": {
            "release": {"type": ["object", "null"]},
            "profile": {"type": ["object", "null"]},
            "baseline": {"type": "object", "additionalProperties": {"type": "string"}},
            "strategy_history": {
                "type": "object",
                "additionalProperties": {
                    "type": "object",
                    "additionalProperties": {"type": "string"},
                },
            },
            "updated_at": {"type": ["string", "null"]},
            "next_history_seq": {"type": "integer", "minimum": 0},
            "pkg_extra": {
                "type": "object",
                "additionalProperties": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": [],
                    "properties": {
                        "description": {"type": "string"},
                        "license": {"type": "string"},
                        "maintainer": {"type": "string"},
                        "source_provenance": {"type": ["object", "null"], "additionalProperties": false, "required": ["type", "dirty"], "properties": {"type": {"const": "git"}, "commit": {"type": ["string", "null"], "pattern": "^[0-9a-f]{40}$"}, "branch": {"type": ["string", "null"]}, "dirty": {"type": "boolean"}}},
                        "scope": {"type": ["string", "null"]},
                        "source_id": {"type": ["string", "null"]},
                        "build_config_hash": {"type": "string"},
                        "build_config": {},
                        "package_file": {"type": "string"},
                        "installed_at": {"type": "string"},
                        "install_fingerprint": {"type": "string"},
                        "operation_id": {"type": "string"},
                        "ledger_sha256": {"type": "string"},
                    },
                },
            },
            "environment_bindings": {"type": "object"},
            "observations": {"type": "object"},
        },
    })
});

internal_schema!(environment_bindings, "environment-bindings.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": {"type": "object"},
    })
});

internal_schema!(environment_observations, "environment-observations.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["version", "observations"],
        "properties": {
            "version": {"type": "integer", "minimum": 1, "maximum": 1},
            "observations": {
                "type": "object",
                "additionalProperties": {"type": "object"},
            },
        },
    })
});

internal_schema!(overwrites, "overwrites.schema.json", {
    json!({
        "type": "array",
        "items": {
            "type": "object",
            "additionalProperties": false,
            "required": ["path", "kind", "mode", "uid", "gid", "mtime", "managed_before"],
            "properties": {
                "path": {"type": "string"},
                "kind": {"type": "string"},
                "backup": {"type": "string"},
                "backup_sha256": {"type": ["string", "null"]},
                "target": {"type": "string"},
                "mode": {"type": "integer", "minimum": 0, "maximum": 4095},
                "uid": {"type": "integer", "minimum": 0, "maximum": 4294967295u64},
                "gid": {"type": "integer", "minimum": 0, "maximum": 4294967295u64},
                "mtime": {"type": "integer"},
                "managed_before": {"type": "boolean"},
            },
        },
    })
});

internal_schema!(publication_journal, "publication-journal.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["spec", "type", "state", "pid", "entries", "links"],
        "properties": {
            "spec": {"type": "string"},
            "type": {"type": "string"},
            "state": {"type": "string"},
            "pid": {"type": "integer", "minimum": 0, "maximum": 4294967295u64},
            "pid_start_time": {"type": "integer", "minimum": 0},
            "entries": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["target", "backup", "had_target", "backup_ready", "backup_sha256"],
                    "properties": {
                        "target": {"type": "string"},
                        "backup": {"type": "string"},
                        "had_target": {"type": "boolean"},
                        "backup_ready": {"type": "boolean"},
                        "backup_sha256": {"type": ["string", "null"]},
                    },
                },
            },
            "links": {"type": "array", "items": {"type": "string"}},
        },
    })
});

internal_schema!(failure_attempts, "failure-attempts.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["attempts"],
        "properties": {
            "spec": {"const": "xpn/4"},
            "type": {"const": "failure-attempts"},
            "attempts": {"type": "integer", "minimum": 0, "maximum": 4294967295u64},
            "completed": {"type": "boolean"},
            "operation": {"type": "string"},
        },
    })
});

internal_schema!(external_dirs, "external-dirs.schema.json", {
    json!({
        "type": "array",
        "items": {"type": "string", "pattern": "^/"},
    })
});

internal_schema!(recovery_options, "recovery-options.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "spec", "type", "command", "caller", "targets", "ordered",
            "kept", "removed", "directories", "allow_breaking_deps", "purge_conffiles"
        ],
        "properties": {
            "spec": {"const": "xpn/4"},
            "type": {"const": "recovery-options"},
            "command": {"type": "string"},
            "caller": {"type": "string"},
            "targets": {"type": "array", "items": {"type": "string"}},
            "ordered": {"type": "array", "items": {"type": "string"}},
            "kept": {"type": "array", "items": {"type": "string"}},
            "removed": {"type": "array", "items": {"type": "string"}},
            "directories": {"type": "array", "items": {"type": "string"}},
            "allow_breaking_deps": {"type": "boolean"},
            "purge_conffiles": {"type": "boolean"},
        },
    })
});

internal_schema!(verification_document, "verification-document.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["spec", "type", "operate_id", "instances", "report"],
        "properties": {
            "spec": {"const": "xpn/4"},
            "type": {"enum": ["pre-commit-check", "final-check"]},
            "operate_id": {"type": "string", "minLength": 1},
            "instances": {"type": "array", "items": {"type": "string"}},
            "report": {"type": "object"},
        },
    })
});

internal_schema!(hooks_log, "hooks-log.schema.json", {
    json!({
        "type": "array",
        "items": {"type": "object"},
    })
});

internal_schema!(drift_log, "drift-log.schema.json", {
    json!({
        "type": "array",
        "items": {
            "type": "object",
            "additionalProperties": false,
            "required": ["path", "expected", "actual", "kind", "attributed_to"],
            "properties": {
                "path": {"type": "string"},
                "expected": {},
                "actual": {},
                "kind": {"type": "string"},
                "attributed_to": {"type": "string"},
            },
        },
    })
});

internal_schema!(unpack_publication, "unpack-publication.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["spec", "type", "backup"],
        "properties": {
            "spec": {"const": "xpn/4"},
            "type": {"const": "unpack-publication"},
            "backup": {"type": "string"},
        },
    })
});

internal_schema!(payload_hashes, "payload-hashes.schema.json", {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["algorithm", "files", "links"],
        "properties": {
            "algorithm": {"type": "string"},
            "files": {"type": "object", "additionalProperties": {"type": "string"}},
            "links": {"type": "object", "additionalProperties": {"type": "string"}},
        },
    })
});

#[cfg(test)]
mod tests {
    #[test]
    fn all_internal_schemas_compile_under_boon() {
        let _ = [
            super::action_stream(),
            super::source_provenance(),
            super::state_dto(),
            super::state_meta(),
            super::environment_bindings(),
            super::environment_observations(),
            super::overwrites(),
            super::publication_journal(),
            super::failure_attempts(),
            super::external_dirs(),
            super::recovery_options(),
            super::verification_document(),
            super::hooks_log(),
            super::drift_log(),
            super::unpack_publication(),
            super::payload_hashes(),
        ];
    }
}
