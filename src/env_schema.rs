use crate::schema::CompiledSchema;
use serde_json::Value;
use std::sync::OnceLock;

const ENVIRONMENTS_SCHEMA_JSON: &str = include_str!("../assets/environments.v4.schema.json");

static ENVELOPE_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();
static DEFINITION_SCHEMA: OnceLock<CompiledSchema> = OnceLock::new();

fn envelope_compiled() -> &'static CompiledSchema {
    ENVELOPE_SCHEMA.get_or_init(|| {
        crate::schema::compile_embedded("https://xpn.local/schema/environments.v4.schema.json", ENVIRONMENTS_SCHEMA_JSON)
    })
}

fn definition_compiled() -> &'static CompiledSchema {
    DEFINITION_SCHEMA.get_or_init(|| {
        let schema: Value = serde_json::from_str(ENVIRONMENTS_SCHEMA_JSON)
            .expect("embedded environments schema is valid JSON");
        crate::schema::compile_value(
            "https://xpn.local/schema/environment-definition.v4.schema.json",
            schema["properties"]["environments"]["additionalProperties"].clone(),
        )
    })
}

fn validate_with(compiled: &CompiledSchema, value: &Value) -> Result<(), String> {
    compiled.validate(value)
}

pub fn validate_envelope(value: &Value) -> Result<(), String> {
    validate_with(envelope_compiled(), value)
}

pub fn validate_definition(value: &Value) -> Result<(), String> {
    validate_with(definition_compiled(), value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_env() -> Value {
        json!({
            "name": "demo",
            "root": "/opt/demo",
            "version_kind": "named",
            "probe": {"files": ["/opt/demo/run"]}
        })
    }

    #[test]
    fn schema_accepts_optional_runtime_fields() {
        let mut def = valid_env();
        def["install_hint"] = json!("Install demo");
        def["include_dirs"] = json!(["include"]);
        def["library_dirs"] = json!(["lib"]);
        def["runtime_library_dirs"] = json!(["lib"]);
        def["bin_dirs"] = json!(["bin"]);
        def["cmake_prefixes"] = json!(["."]);
        def["pkg_config_dirs"] = json!(["lib/pkgconfig"]);
        assert!(validate_definition(&def).is_ok(), "valid def rejected: {:?}", validate_definition(&def));

        let envelope = json!({
            "spec": "xpn/4",
            "type": "environments",
            "environments": {"demo": def}
        });
        assert!(validate_envelope(&envelope).is_ok());
    }

    #[test]
    fn schema_rejects_unknown_fields_and_bad_types() {
        let mut unknown = valid_env();
        unknown["typo_field"] = json!(1);
        assert!(validate_definition(&unknown).is_err());

        let mut bad_probe_item = valid_env();
        bad_probe_item["probe"] = json!({"files": [42]});
        assert!(validate_definition(&bad_probe_item).is_err());

        let mut relative_root = valid_env();
        relative_root["root"] = json!("opt/demo");
        assert!(validate_definition(&relative_root).is_err());
    }

    #[test]
    fn embedded_schema_matches_repository_schema_when_present() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for candidate in [
            manifest_dir.join("../docs/schemas/environments.v4.schema.json"),
            manifest_dir.join("docs/schemas/environments.v4.schema.json"),
        ] {
            if let Ok(text) = std::fs::read_to_string(&candidate) {
                let expected: Value = serde_json::from_str(&text).unwrap();
                let embedded: Value = serde_json::from_str(ENVIRONMENTS_SCHEMA_JSON).unwrap();
                assert_eq!(embedded, expected, "embedded schema diverges from {candidate:?}");
            }
        }
    }
}
