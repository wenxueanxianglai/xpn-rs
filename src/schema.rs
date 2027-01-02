//! JSON Schema 边界：集中编译缓存与统一的 parse → schema → struct 转换流水线。
//!
//! 约定：
//! - 读取磁盘 JSON：严格解析（拒绝重复键）为 `Value` → boon Schema 校验 `Value` → serde 反序列化为 struct；
//! - 内存 `Value` 转 struct：Schema 校验 `Value` → 消费式 `from_value` 反序列化（不二次克隆/往返）；
//! - struct 落盘前：`to_value` 序列化为 `Value` → Schema 校验 → 返回可原子写入的 `Value`。
//! Schema 无法表达的跨字段语义由各领域模块在拿到 struct 后单独校验，不在本模块混入。

use boon::{Compiler, Draft, SchemaIndex, Schemas};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::sync::OnceLock;

const COMMAND_RECORD_SCHEMA_JSON: &str =
    include_str!("../assets/command-record.v4.schema.json");
const INSTALLED_STATE_SCHEMA_JSON: &str =
    include_str!("../assets/installed-state.v4.schema.json");
const HISTORY_LIST_SCHEMA_JSON: &str =
    include_str!("../assets/history-list.v4.schema.json");
const XPKG_SCHEMA_JSON: &str =
    include_str!("../assets/xpkg.v4.schema.json");
const PROFILE_SCHEMA_JSON: &str =
    include_str!("../assets/profile.v4.schema.json");
const CONTRACT_SCHEMA_JSON: &str =
    include_str!("../assets/contract.v4.schema.json");
const PLAN_SCHEMA_JSON: &str =
    include_str!("../assets/plan.v4.schema.json");
const LOCK_SCHEMA_JSON: &str =
    include_str!("../assets/lock.v4.schema.json");
const INDEX_SCHEMA_JSON: &str =
    include_str!("../assets/index.v4.schema.json");
const SIGNATURE_SCHEMA_JSON: &str =
    include_str!("../assets/signature.v4.schema.json");
const PLAN_SIGNATURE_SCHEMA_JSON: &str =
    include_str!("../assets/plan-signature.v4.schema.json");
const COMMAND_SCHEMA_JSON: &str =
    include_str!("../assets/command.v4.schema.json");
const TRUST_SCHEMA_JSON: &str =
    include_str!("../assets/trust.v4.schema.json");
const FILE_LEDGER_SCHEMA_JSON: &str =
    include_str!("../assets/file-ledger.v4.schema.json");
const FILE_OWNERSHIP_SCHEMA_JSON: &str =
    include_str!("../assets/file-ownership.v4.schema.json");
const TRANSACTION_SCHEMA_JSON: &str =
    include_str!("../assets/transaction.v4.schema.json");
const PACKAGE_CHANGE_SCHEMA_JSON: &str =
    include_str!("../assets/package-change.v4.schema.json");
const OPERATION_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/operation-result.v4.schema.json");
const STAGE_MANIFEST_SCHEMA_JSON: &str =
    include_str!("../assets/stage-manifest.v4.schema.json");
const ARTIFACT_MANIFEST_SCHEMA_JSON: &str =
    include_str!("../assets/artifact-manifest.v4.schema.json");
const MEDIA_SCHEMA_JSON: &str =
    include_str!("../assets/media.v4.schema.json");
const UNBUNDLE_MEDIA_SCHEMA_JSON: &str =
    include_str!("../assets/unbundle-media.v4.schema.json");
const BINDING_CHANGE_SCHEMA_JSON: &str =
    include_str!("../assets/binding-change.v4.schema.json");
const OPERATION_SCHEMA_JSON: &str =
    include_str!("../assets/operation.v4.schema.json");
const APPLY_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/apply-result.v4.schema.json");
const BUMP_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/bump-result.v4.schema.json");
const CREATE_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/create-result.v4.schema.json");
const DEPENDENCY_GRAPH_SCHEMA_JSON: &str =
    include_str!("../assets/dependency-graph.v4.schema.json");
const ERROR_SCHEMA_JSON: &str =
    include_str!("../assets/error.v4.schema.json");
const HISTORY_SCHEMA_JSON: &str =
    include_str!("../assets/history.v4.schema.json");
const INSTALL_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/install-result.v4.schema.json");
const INSTALLED_INSTANCE_SCHEMA_JSON: &str =
    include_str!("../assets/installed-instance.v4.schema.json");
const INSTALLED_LIST_SCHEMA_JSON: &str =
    include_str!("../assets/installed-list.v4.schema.json");
const INTEGRITY_REPORT_SCHEMA_JSON: &str =
    include_str!("../assets/integrity-report.v4.schema.json");
const PACKAGE_DIFF_SCHEMA_JSON: &str =
    include_str!("../assets/package-diff.v4.schema.json");
const REMOVE_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/remove-result.v4.schema.json");
const UNPACK_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/unpack-result.v4.schema.json");
const VERIFY_RESULT_SCHEMA_JSON: &str =
    include_str!("../assets/verify-result.v4.schema.json");
const ACTION_OPERATION_SCHEMA_JSON: &str =
    include_str!("../assets/action-operation.v4.schema.json");
const POINTER_SCHEMA_JSON: &str =
    include_str!("../assets/pointer.v4.schema.json");
const STAGE_PACKAGES_SCHEMA_JSON: &str =
    include_str!("../assets/stage-packages.v4.schema.json");
const ARCHIVE_MANIFEST_SCHEMA_JSON: &str =
    include_str!("../assets/archive-manifest.v4.schema.json");

pub(crate) struct CompiledSchema {
    schemas: Schemas,
    index: SchemaIndex,
}

pub(crate) fn compile_embedded(loc: &str, schema_json: &str) -> CompiledSchema {
    let schema: Value = serde_json::from_str(schema_json)
        .expect("embedded schema asset must be valid JSON");
    compile_value(loc, schema)
}

pub(crate) fn compile_value(loc: &str, schema: Value) -> CompiledSchema {
    try_compile_value(loc, schema).expect("embedded schema compiles under Draft 2020-12")
}

pub(crate) fn try_compile_value(loc: &str, schema: Value) -> std::result::Result<CompiledSchema, String> {
    let mut compiler = Compiler::new();
    compiler.set_default_draft(Draft::V2020_12);
    compiler
        .add_resource(loc, schema)
        .map_err(|error| format!("add_resource failed: {error}"))?;
    let mut schemas = Schemas::new();
    let index = compiler
        .compile(loc, &mut schemas)
        .map_err(|error| format!("compile failed: {error:?}"))?;
    Ok(CompiledSchema { schemas, index })
}

impl CompiledSchema {
    pub(crate) fn validate(&self, value: &Value) -> std::result::Result<(), String> {
        self.schemas
            .validate(value, self.index)
            .map_err(|error| format!("{error}"))
    }
}

static COMMAND_RECORD_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static INSTALLED_STATE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static HISTORY_LIST_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static XPKG_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static PROFILE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static CONTRACT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static PLAN_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static LOCK_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static INDEX_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static SIGNATURE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static PLAN_SIGNATURE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static COMMAND_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static TRUST_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static FILE_LEDGER_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static FILE_OWNERSHIP_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static TRANSACTION_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static PACKAGE_CHANGE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static OPERATION_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static STAGE_MANIFEST_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static ARTIFACT_MANIFEST_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static MEDIA_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static UNBUNDLE_MEDIA_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static BINDING_CHANGE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static OPERATION_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static APPLY_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static BUMP_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static CREATE_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static DEPENDENCY_GRAPH_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static ERROR_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static HISTORY_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static INSTALL_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static INSTALLED_INSTANCE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static INSTALLED_LIST_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static INTEGRITY_REPORT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static PACKAGE_DIFF_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static REMOVE_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static UNPACK_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static VERIFY_RESULT_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static ACTION_OPERATION_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static POINTER_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static STAGE_PACKAGES_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static ARCHIVE_MANIFEST_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();

pub(crate) fn command_record() -> &'static CompiledSchema {
    COMMAND_RECORD_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/command-record.v4.schema.json", COMMAND_RECORD_SCHEMA_JSON)
    })
}

pub(crate) fn installed_state() -> &'static CompiledSchema {
    INSTALLED_STATE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/installed-state.v4.schema.json", INSTALLED_STATE_SCHEMA_JSON)
    })
}

pub(crate) fn history_list() -> &'static CompiledSchema {
    HISTORY_LIST_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/history-list.v4.schema.json", HISTORY_LIST_SCHEMA_JSON)
    })
}
pub(crate) fn xpkg() -> &'static CompiledSchema {
    XPKG_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/xpkg.v4.schema.json", XPKG_SCHEMA_JSON)
    })
}
pub(crate) fn profile() -> &'static CompiledSchema {
    PROFILE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/profile.v4.schema.json", PROFILE_SCHEMA_JSON)
    })
}
pub(crate) fn contract() -> &'static CompiledSchema {
    CONTRACT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/contract.v4.schema.json", CONTRACT_SCHEMA_JSON)
    })
}
pub(crate) fn plan() -> &'static CompiledSchema {
    PLAN_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/plan.v4.schema.json", PLAN_SCHEMA_JSON)
    })
}
pub(crate) fn lock() -> &'static CompiledSchema {
    LOCK_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/lock.v4.schema.json", LOCK_SCHEMA_JSON)
    })
}
pub(crate) fn index() -> &'static CompiledSchema {
    INDEX_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/index.v4.schema.json", INDEX_SCHEMA_JSON)
    })
}
pub(crate) fn signature() -> &'static CompiledSchema {
    SIGNATURE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/signature.v4.schema.json", SIGNATURE_SCHEMA_JSON)
    })
}
pub(crate) fn plan_signature() -> &'static CompiledSchema {
    PLAN_SIGNATURE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/plan-signature.v4.schema.json", PLAN_SIGNATURE_SCHEMA_JSON)
    })
}

pub(crate) fn command() -> &'static CompiledSchema {
    COMMAND_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/command.v4.schema.json", COMMAND_SCHEMA_JSON)
    })
}
pub(crate) fn trust() -> &'static CompiledSchema {
    TRUST_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/trust.v4.schema.json", TRUST_SCHEMA_JSON)
    })
}
pub(crate) fn file_ledger() -> &'static CompiledSchema {
    FILE_LEDGER_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/file-ledger.v4.schema.json", FILE_LEDGER_SCHEMA_JSON)
    })
}
pub(crate) fn file_ownership() -> &'static CompiledSchema {
    FILE_OWNERSHIP_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/file-ownership.v4.schema.json", FILE_OWNERSHIP_SCHEMA_JSON)
    })
}
pub(crate) fn transaction() -> &'static CompiledSchema {
    TRANSACTION_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/transaction.v4.schema.json", TRANSACTION_SCHEMA_JSON)
    })
}
pub(crate) fn package_change() -> &'static CompiledSchema {
    PACKAGE_CHANGE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/package-change.v4.schema.json", PACKAGE_CHANGE_SCHEMA_JSON)
    })
}
pub(crate) fn operation_result() -> &'static CompiledSchema {
    OPERATION_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/operation-result.v4.schema.json", OPERATION_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn stage_manifest() -> &'static CompiledSchema {
    STAGE_MANIFEST_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/stage-manifest.v4.schema.json", STAGE_MANIFEST_SCHEMA_JSON)
    })
}
pub(crate) fn artifact_manifest() -> &'static CompiledSchema {
    ARTIFACT_MANIFEST_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/artifact-manifest.v4.schema.json", ARTIFACT_MANIFEST_SCHEMA_JSON)
    })
}
pub(crate) fn media() -> &'static CompiledSchema {
    MEDIA_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/media.v4.schema.json", MEDIA_SCHEMA_JSON)
    })
}
pub(crate) fn unbundle_media() -> &'static CompiledSchema {
    UNBUNDLE_MEDIA_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/unbundle-media.v4.schema.json", UNBUNDLE_MEDIA_SCHEMA_JSON)
    })
}
pub(crate) fn binding_change() -> &'static CompiledSchema {
    BINDING_CHANGE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/binding-change.v4.schema.json", BINDING_CHANGE_SCHEMA_JSON)
    })
}
pub(crate) fn operation() -> &'static CompiledSchema {
    OPERATION_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/operation.v4.schema.json", OPERATION_SCHEMA_JSON)
    })
}
pub(crate) fn apply_result() -> &'static CompiledSchema {
    APPLY_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/apply-result.v4.schema.json", APPLY_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn bump_result() -> &'static CompiledSchema {
    BUMP_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/bump-result.v4.schema.json", BUMP_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn create_result() -> &'static CompiledSchema {
    CREATE_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/create-result.v4.schema.json", CREATE_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn dependency_graph() -> &'static CompiledSchema {
    DEPENDENCY_GRAPH_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/dependency-graph.v4.schema.json", DEPENDENCY_GRAPH_SCHEMA_JSON)
    })
}
pub(crate) fn error() -> &'static CompiledSchema {
    ERROR_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/error.v4.schema.json", ERROR_SCHEMA_JSON)
    })
}
pub(crate) fn history() -> &'static CompiledSchema {
    HISTORY_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/history.v4.schema.json", HISTORY_SCHEMA_JSON)
    })
}
pub(crate) fn install_result() -> &'static CompiledSchema {
    INSTALL_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/install-result.v4.schema.json", INSTALL_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn installed_instance() -> &'static CompiledSchema {
    INSTALLED_INSTANCE_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/installed-instance.v4.schema.json", INSTALLED_INSTANCE_SCHEMA_JSON)
    })
}
pub(crate) fn installed_list() -> &'static CompiledSchema {
    INSTALLED_LIST_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/installed-list.v4.schema.json", INSTALLED_LIST_SCHEMA_JSON)
    })
}
pub(crate) fn integrity_report() -> &'static CompiledSchema {
    INTEGRITY_REPORT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/integrity-report.v4.schema.json", INTEGRITY_REPORT_SCHEMA_JSON)
    })
}
pub(crate) fn package_diff() -> &'static CompiledSchema {
    PACKAGE_DIFF_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/package-diff.v4.schema.json", PACKAGE_DIFF_SCHEMA_JSON)
    })
}
pub(crate) fn remove_result() -> &'static CompiledSchema {
    REMOVE_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/remove-result.v4.schema.json", REMOVE_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn unpack_result() -> &'static CompiledSchema {
    UNPACK_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/unpack-result.v4.schema.json", UNPACK_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn verify_result() -> &'static CompiledSchema {
    VERIFY_RESULT_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/verify-result.v4.schema.json", VERIFY_RESULT_SCHEMA_JSON)
    })
}
pub(crate) fn action_operation() -> &'static CompiledSchema {
    ACTION_OPERATION_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/action-operation.v4.schema.json", ACTION_OPERATION_SCHEMA_JSON)
    })
}
pub(crate) fn pointer() -> &'static CompiledSchema {
    POINTER_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/pointer.v4.schema.json", POINTER_SCHEMA_JSON)
    })
}
pub(crate) fn stage_packages() -> &'static CompiledSchema {
    STAGE_PACKAGES_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/stage-packages.v4.schema.json", STAGE_PACKAGES_SCHEMA_JSON)
    })
}
pub(crate) fn archive_manifest() -> &'static CompiledSchema {
    ARCHIVE_MANIFEST_SCHEMA.get_or_init(|| {
        compile_embedded("https://xpn.local/schema/archive-manifest.v4.schema.json", ARCHIVE_MANIFEST_SCHEMA_JSON)
    })
}

/// 对暂以 `Value` 消费的对象提供 Schema 边界校验：校验通过后原样返回 `Value`。
pub(crate) fn validate_value(
    value: Value,
    label: &str,
    schema: &CompiledSchema,
) -> std::result::Result<Value, String> {
    schema
        .validate(&value)
        .map_err(|message| format!("{label} Schema 校验失败: {message}"))?;
    Ok(value)
}

/// `Value` → Schema 校验 → struct。Schema 校验在反序列化之前完成。
pub(crate) fn from_value<T: DeserializeOwned>(
    value: Value,
    label: &str,
    schema: &CompiledSchema,
) -> std::result::Result<T, String> {
    schema
        .validate(&value)
        .map_err(|message| format!("{label} Schema 校验失败: {message}"))?;
    serde_json::from_value(value).map_err(|error| format!("{label} struct 反序列化失败: {error}"))
}

/// JSON 字节 → 严格解析（拒绝重复键）→ Schema 校验 → struct。
pub(crate) fn from_strict_bytes<T: DeserializeOwned>(
    bytes: &[u8],
    label: &str,
    schema: &CompiledSchema,
) -> std::result::Result<T, String> {
    let value = crate::json_io::parse_strict_json(bytes, label)?;
    from_value(value, label, schema)
}

/// struct → 序列化为 `Value` → Schema 校验 → 可写盘的 `Value`。
pub(crate) fn to_value<T: Serialize>(
    value: &T,
    label: &str,
    schema: &CompiledSchema,
) -> std::result::Result<Value, String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("{label} struct 序列化失败: {error}"))?;
    schema
        .validate(&value)
        .map_err(|message| format!("{label} Schema 校验失败: {message}"))?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct Sample {
        spec: String,
        generation: u64,
    }

    fn sample_schema() -> &'static CompiledSchema {
        static SAMPLE: OnceLock<CompiledSchema> = OnceLock::new();
        SAMPLE.get_or_init(|| {
            compile_value(
                "https://xpn.local/schema/test-sample.schema.json",
                json!({
                    "$schema": "https://json-schema.org/draft/2020-12/schema",
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["spec", "generation"],
                    "properties": {
                        "spec": {"const": "xpn/4"},
                        "generation": {"type": "integer", "minimum": 0}
                    }
                }),
            )
        })
    }

    #[test]
    fn all_repository_v4_schemas_compile_under_boon() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let schemas_dir = [
            manifest_dir.join("../docs/schemas"),
            manifest_dir.join("docs/schemas"),
        ]
        .into_iter()
        .find(|dir| dir.is_dir())
        .expect("docs/schemas directory is available in repository layouts");
        let mut paths: Vec<_> = std::fs::read_dir(schemas_dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();
        assert_eq!(paths.len(), 43, "expected 43 v4 schema files in docs/schemas");
        for path in paths {
            let text = std::fs::read_to_string(&path).unwrap();
            let value: Value = serde_json::from_str(&text).unwrap();
            let loc = value["$id"].as_str().unwrap_or("https://xpn.local/schema/unknown.json").to_string();
            try_compile_value(&loc, value)
                .unwrap_or_else(|err| panic!("boon cannot compile {}: {}", path.display(), err));
        }
    }

    #[test]
    fn embedded_schemas_match_docs_and_valid_fixtures() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for (name, compiled, raw_json) in [
            ("command-record", command_record(), COMMAND_RECORD_SCHEMA_JSON),
            ("installed-state", installed_state(), INSTALLED_STATE_SCHEMA_JSON),
            ("history-list", history_list(), HISTORY_LIST_SCHEMA_JSON),
            ("xpkg", xpkg(), XPKG_SCHEMA_JSON),
            ("profile", profile(), PROFILE_SCHEMA_JSON),
            ("contract", contract(), CONTRACT_SCHEMA_JSON),
            ("plan", plan(), PLAN_SCHEMA_JSON),
            ("lock", lock(), LOCK_SCHEMA_JSON),
            ("index", index(), INDEX_SCHEMA_JSON),
            ("signature", signature(), SIGNATURE_SCHEMA_JSON),
            ("plan-signature", plan_signature(), PLAN_SIGNATURE_SCHEMA_JSON),
            ("command", command(), COMMAND_SCHEMA_JSON),
            ("trust", trust(), TRUST_SCHEMA_JSON),
            ("file-ledger", file_ledger(), FILE_LEDGER_SCHEMA_JSON),
            ("file-ownership", file_ownership(), FILE_OWNERSHIP_SCHEMA_JSON),
            ("transaction", transaction(), TRANSACTION_SCHEMA_JSON),
            ("package-change", package_change(), PACKAGE_CHANGE_SCHEMA_JSON),
            ("operation-result", operation_result(), OPERATION_RESULT_SCHEMA_JSON),
            ("stage-manifest", stage_manifest(), STAGE_MANIFEST_SCHEMA_JSON),
            ("artifact-manifest", artifact_manifest(), ARTIFACT_MANIFEST_SCHEMA_JSON),
            ("media", media(), MEDIA_SCHEMA_JSON),
            ("unbundle-media", unbundle_media(), UNBUNDLE_MEDIA_SCHEMA_JSON),
            ("binding-change", binding_change(), BINDING_CHANGE_SCHEMA_JSON),
            ("operation", operation(), OPERATION_SCHEMA_JSON),
            ("apply-result", apply_result(), APPLY_RESULT_SCHEMA_JSON),
            ("bump-result", bump_result(), BUMP_RESULT_SCHEMA_JSON),
            ("create-result", create_result(), CREATE_RESULT_SCHEMA_JSON),
            ("dependency-graph", dependency_graph(), DEPENDENCY_GRAPH_SCHEMA_JSON),
            ("error", error(), ERROR_SCHEMA_JSON),
            ("history", history(), HISTORY_SCHEMA_JSON),
            ("install-result", install_result(), INSTALL_RESULT_SCHEMA_JSON),
            ("installed-instance", installed_instance(), INSTALLED_INSTANCE_SCHEMA_JSON),
            ("installed-list", installed_list(), INSTALLED_LIST_SCHEMA_JSON),
            ("integrity-report", integrity_report(), INTEGRITY_REPORT_SCHEMA_JSON),
            ("package-diff", package_diff(), PACKAGE_DIFF_SCHEMA_JSON),
            ("remove-result", remove_result(), REMOVE_RESULT_SCHEMA_JSON),
            ("unpack-result", unpack_result(), UNPACK_RESULT_SCHEMA_JSON),
            ("verify-result", verify_result(), VERIFY_RESULT_SCHEMA_JSON),
            ("action-operation", action_operation(), ACTION_OPERATION_SCHEMA_JSON),
            ("pointer", pointer(), POINTER_SCHEMA_JSON),
            ("stage-packages", stage_packages(), STAGE_PACKAGES_SCHEMA_JSON),
            ("archive-manifest", archive_manifest(), ARCHIVE_MANIFEST_SCHEMA_JSON),
        ] {
            for base in [manifest_dir.join("../docs"), manifest_dir.join("docs")] {
                let schema_path = base.join("schemas").join(format!("{name}.v4.schema.json"));
                if let Ok(text) = std::fs::read_to_string(&schema_path) {
                    let expected: Value = serde_json::from_str(&text).unwrap();
                    let embedded: Value = serde_json::from_str(raw_json).unwrap();
                    assert_eq!(embedded, expected, "embedded asset diverges: {schema_path:?}");
                }
                let fixture = base.join("examples/schemas").join(name).join("valid.json");
                if let Ok(text) = std::fs::read_to_string(&fixture) {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    assert!(compiled.validate(&value).is_ok(), "valid fixture rejected for {name}");
                }
            }
        }
    }

    #[test]
    fn strict_bytes_rejects_duplicate_keys_before_schema_and_struct() {
        let raw = br#"{"spec":"xpn/4","spec":"xpn/4","generation":1}"#;
        let err = from_strict_bytes::<Sample>(raw, "sample", sample_schema()).unwrap_err();
        assert!(err.contains("duplicate") || err.contains("重复"), "{err}");
        assert!(!err.contains("struct 反序列化失败"), "{err}");
    }

    #[test]
    fn schema_runs_before_struct_deserialization() {
        // generation = -1 在 Schema 阶段（minimum: 0）被拒绝，不会进入 u64 反序列化阶段。
        let err = from_value::<Sample>(
            json!({"spec": "xpn/4", "generation": -1}),
            "sample",
            sample_schema(),
        )
        .unwrap_err();
        assert!(err.contains("Schema 校验失败"), "{err}");
        assert!(!err.contains("struct 反序列化失败"), "{err}");

        // 未知字段同样先由 Schema additionalProperties 拒绝。
        let err = from_value::<Sample>(
            json!({"spec": "xpn/4", "generation": 0, "extra": 1}),
            "sample",
            sample_schema(),
        )
        .unwrap_err();
        assert!(err.contains("Schema 校验失败"), "{err}");
    }

    #[test]
    fn valid_pipeline_roundtrip_and_to_value_schema_guard() {
        let parsed: Sample = from_strict_bytes(
            br#"{"spec":"xpn/4","generation":3}"#,
            "sample",
            sample_schema(),
        )
        .unwrap();
        assert_eq!(parsed, Sample { spec: "xpn/4".into(), generation: 3 });
        let value = to_value(&parsed, "sample", sample_schema()).unwrap();
        assert_eq!(value["generation"], 3);

        let invalid_struct = Sample { spec: "xpn/9".into(), generation: 0 };
        assert!(to_value(&invalid_struct, "sample", sample_schema()).is_err());
    }

    #[test]
    fn embedded_schemas_match_repository_schemas_when_present() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for (asset, name, embedded) in [
            (
                "../docs/schemas/command-record.v4.schema.json",
                "command-record.v4.schema.json",
                COMMAND_RECORD_SCHEMA_JSON,
            ),
            (
                "../docs/schemas/installed-state.v4.schema.json",
                "installed-state.v4.schema.json",
                INSTALLED_STATE_SCHEMA_JSON,
            ),
            (
                "../docs/schemas/history-list.v4.schema.json",
                "history-list.v4.schema.json",
                HISTORY_LIST_SCHEMA_JSON,
            ),
        ] {
            for candidate in [
                manifest_dir.join(asset),
                manifest_dir.join("docs/schemas").join(name),
            ] {
                if let Ok(text) = std::fs::read_to_string(&candidate) {
                    let expected: Value = serde_json::from_str(&text).unwrap();
                    let embedded_value: Value = serde_json::from_str(embedded).unwrap();
                    assert_eq!(
                        embedded_value, expected,
                        "embedded schema diverges from {candidate:?}"
                    );
                }
            }
        }
    }

}
