//! 8 键 `installed.json` 三表构建、第④步实测校验与内部 `State` DTO 边界转换。

use crate::command_stream::{
    self, InstalledFileFact, InstalledState, L2Block, PackageFact,
};
use crate::state::{PkgInfo, ResolvedDependency, State, StateDb, PackageStatus};
use crate::xpkg::{Result, XpkgError};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

pub const EMPTY_SHA256: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn state_err(message: impl Into<String>) -> XpkgError {
    XpkgError::new_categorized("E_STATE_FAILED", "state", message.into())
}

fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone)]
struct ExpectedObject {
    kind: String,
    sha256: Option<String>,
    target: Option<String>,
    conffile: bool,
}

/// 构建 8 键 `installed.json` 值：包事实、归属表与实际文件表，并在写盘前完成第④步全量实测校验。
pub fn build_installed_state_value(
    db: &StateDb,
    state: &State,
    generation: u64,
    l2_blocks: &[L2Block],
) -> Result<Value> {
    let root = db.install_root();
    let root_text = root.to_string_lossy().to_string();

    let mut origin_of: BTreeMap<String, u64> = BTreeMap::new();
    let mut order_of: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (block_index, block) in l2_blocks.iter().enumerate() {
        match block.kind.as_str() {
            "install" => {
                for (action_index, action) in block.actions.iter().enumerate() {
                    if action.action == "install" {
                        origin_of.insert(action.instance_id.clone(), block.origin_cmd_seq);
                        order_of.insert(action.instance_id.clone(), (block_index, action_index));
                    }
                }
            }
            "remove" => {
                for id in &block.target_instances {
                    origin_of.remove(id);
                    order_of.remove(id);
                }
            }
            _ => {}
        }
    }
    for id in state.packages.keys() {
        if !origin_of.contains_key(id) {
            let seq = l2_blocks
                .iter()
                .rev()
                .find(|block| {
                    block.kind == "install"
                        && block.target_instances.iter().any(|target| target == id)
                })
                .map(|block| block.origin_cmd_seq)
                .unwrap_or(1)
                .max(1);
            origin_of.insert(id.clone(), seq);
        }
    }

    let mut ordered: Vec<&String> = state.packages.keys().collect();
    ordered.sort_by(|left, right| {
        let left_order = order_of
            .get(*left)
            .copied()
            .unwrap_or((usize::MAX, usize::MAX));
        let right_order = order_of
            .get(*right)
            .copied()
            .unwrap_or((usize::MAX, usize::MAX));
        left_order.cmp(&right_order).then_with(|| left.cmp(right))
    });

    let mut packages: BTreeMap<String, PackageFact> = BTreeMap::new();
    let mut ledgers: BTreeMap<String, Value> = BTreeMap::new();
    for id in &ordered {
        let info = &state.packages[*id];
        let ledger = match db.files_db(id) {
            Ok(ledger) => ledger,
            Err(error) => return Err(error),
        };
        let strategy = info.strategy.clone();
        let deb_name = if strategy == "deb" {
            Some(
                ledger["deb_name"]
                    .as_str()
                    .map(str::to_string)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| crate::deb::deb_name_for_instance(id)),
            )
        } else {
            None
        };
        let package_sha256 = info
            .sha256
            .clone()
            .filter(|sha| is_sha256_hex(sha))
            .or_else(|| {
                ledger["ledger_sha256"]
                    .as_str()
                    .filter(|sha| is_sha256_hex(sha))
                    .map(str::to_string)
            })
            .unwrap_or_else(|| EMPTY_SHA256.to_string());
        let source_id = info
            .source_id
            .clone()
            .filter(|source| !source.is_empty())
            .unwrap_or_else(|| "local".to_string());
        let scope = info.scope.clone().unwrap_or_default();
        let origin_cmd_seq = origin_of.get(*id).copied().unwrap_or(1).max(1);
        packages.insert(
            (*id).clone(),
            PackageFact {
                name: info.name.clone(),
                version: info.version.clone(),
                codename: info.codename.clone(),
                build_id: info.build_id.clone(),
                package_sha256,
                provider: info.provider.clone(),
                scope,
                source_id,
                strategy,
                deb_name,
                dependencies: info.dependencies.clone(),
                prerequisites: info.prerequisites.clone(),
                origin_cmd_seq,
            },
        );
        ledgers.insert((*id).clone(), ledger);
    }

    let mut assigned: BTreeMap<String, (String, ExpectedObject)> = BTreeMap::new();
    for id in &ordered {
        let ledger = &ledgers[*id];
        let prefix = ledger["logical_prefix"].as_str().unwrap_or("/");
        let conffiles: BTreeSet<String> = ledger["conffiles"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, _)| key.clone())
            .collect();
        for (relative, meta) in ledger["files"].as_object().into_iter().flatten() {
            let key = command_stream::join_logical_key(prefix, relative)?;
            let sha = meta["sha256"].as_str().unwrap_or("").to_string();
            assigned.insert(
                key,
                (
                    (*id).clone(),
                    ExpectedObject {
                        kind: "file".to_string(),
                        sha256: Some(sha),
                        target: None,
                        conffile: conffiles.contains(relative),
                    },
                ),
            );
        }
        for (relative, target_value) in ledger["links"].as_object().into_iter().flatten() {
            let key = command_stream::join_logical_key(prefix, relative)?;
            let target = target_value.as_str().unwrap_or("").to_string();
            assigned.insert(
                key,
                (
                    (*id).clone(),
                    ExpectedObject {
                        kind: "link".to_string(),
                        sha256: Some(crate::xpkg::sha256_bytes(target.as_bytes())),
                        target: Some(target),
                        conffile: false,
                    },
                ),
            );
        }
        for directory in ledger["directories"].as_array().into_iter().flatten() {
            let relative = directory["path"].as_str().unwrap_or("");
            let key = command_stream::join_logical_key(prefix, relative)?;
            if key == "/" {
                continue;
            }
            assigned.insert(
                key,
                (
                    (*id).clone(),
                    ExpectedObject {
                        kind: "dir".to_string(),
                        sha256: Some(EMPTY_SHA256.to_string()),
                        target: None,
                        conffile: false,
                    },
                ),
            );
        }
    }

    let guard = crate::pathguard::PathGuard::new(root)?;
    let mut installed_files: BTreeMap<String, InstalledFileFact> = BTreeMap::new();
    for (key, (package_id, expected)) in &assigned {
        let relative = key.trim_start_matches('/');
        let physical = if relative.is_empty() {
            root.to_path_buf()
        } else {
            root.join(relative)
        };
        let checked = guard.check_target(&physical.to_string_lossy())?;
        let metadata = std::fs::symlink_metadata(&checked).map_err(|error| {
            state_err(format!(
                "第④步实测失败：已安装对象缺失或不可观察 {}: {}",
                key, error
            ))
        })?;
        let actual_kind = if metadata.file_type().is_symlink() {
            "link"
        } else if metadata.is_dir() {
            "dir"
        } else if metadata.is_file() {
            "file"
        } else {
            return Err(state_err(format!(
                "第④步实测失败：不支持的文件类型 {}",
                key
            )));
        };
        if actual_kind != expected.kind {
            return Err(state_err(format!(
                "第④步实测失败：对象类型不符 {} 期望 {} 实际 {}",
                key, expected.kind, actual_kind
            )));
        }
        let (sha256, size, target) = match expected.kind.as_str() {
            "file" => {
                let actual = crate::xpkg::sha256_file(&checked)?;
                if let Some(expect_sha) = &expected.sha256 {
                    if !expect_sha.is_empty() && expect_sha != &actual {
                        return Err(state_err(format!(
                            "第④步实测失败：文件内容摘要不符 {} 期望 {} 实际 {}",
                            key, expect_sha, actual
                        )));
                    }
                }
                (actual, metadata.len(), None)
            }
            "link" => {
                let target_text = std::fs::read_link(&checked)
                    .map_err(|error| {
                        XpkgError::from_io_error("E_STATE_FAILED", "state", &error)
                    })?
                    .to_string_lossy()
                    .to_string();
                if let Some(expect_target) = &expected.target {
                    if expect_target != &target_text {
                        return Err(state_err(format!(
                            "第④步实测失败：链接目标不符 {} 期望 {} 实际 {}",
                            key, expect_target, target_text
                        )));
                    }
                }
                (
                    crate::xpkg::sha256_bytes(target_text.as_bytes()),
                    target_text.len() as u64,
                    Some(target_text),
                )
            }
            "dir" => (EMPTY_SHA256.to_string(), 0, None),
            other => {
                return Err(state_err(format!(
                    "第④步实测失败：未知对象类型 {} ({})",
                    other, key
                )))
            }
        };
        let mode = (metadata.permissions().mode() & 0o7777) as u64;
        installed_files.insert(
            key.clone(),
            InstalledFileFact {
                package_id: package_id.clone(),
                kind: expected.kind.clone(),
                sha256,
                size,
                mode,
                uid: metadata.uid() as u64,
                gid: metadata.gid() as u64,
                target,
                conffile: expected.conffile,
            },
        );
    }

    let mut package_files: BTreeMap<String, Vec<String>> = packages
        .keys()
        .map(|id| (id.clone(), Vec::new()))
        .collect();
    for (key, fact) in &installed_files {
        package_files
            .entry(fact.package_id.clone())
            .or_default()
            .push(key.clone());
    }

    let source_l2_digest = command_stream::l2_digest(l2_blocks)?;
    let installed = InstalledState {
        spec: crate::xpkg::SPEC_VERSION.to_string(),
        kind: "installed-state".to_string(),
        root: root_text,
        generation,
        source_l2_digest,
        packages,
        package_files,
        installed_files,
    };
    verify_three_table_closure(&installed)?;
    crate::schema::to_value(&installed, "installed-state", crate::schema::installed_state())
        .map_err(state_err)
}

/// §20.5 三表闭合不变量（写盘前强制校验）。
pub fn verify_three_table_closure(installed: &InstalledState) -> Result<()> {
    let package_keys: BTreeSet<String> = installed.packages.keys().cloned().collect();
    let files_keys: BTreeSet<String> = installed.package_files.keys().cloned().collect();
    if package_keys != files_keys {
        return Err(state_err(
            "三表闭合失败：keys(package_files) != keys(packages)",
        ));
    }
    let mut seen_owner: BTreeMap<String, String> = BTreeMap::new();
    for (package_id, keys) in &installed.package_files {
        for key in keys {
            let Some(fact) = installed.installed_files.get(key) else {
                return Err(state_err(format!(
                    "三表闭合失败：package_files[{}] 引用的 {} 不在 installed_files",
                    package_id, key
                )));
            };
            if &fact.package_id != package_id {
                return Err(state_err(format!(
                    "三表闭合失败：{} 的 package_id={} 与归属 {} 不一致",
                    key, fact.package_id, package_id
                )));
            }
            if let Some(existing) = seen_owner.insert(key.clone(), package_id.clone()) {
                return Err(state_err(format!(
                    "三表闭合失败：{} 同时归属于 {} 与 {}",
                    key, existing, package_id
                )));
            }
        }
    }
    let union: BTreeSet<String> = seen_owner.keys().cloned().collect();
    let installed_keys: BTreeSet<String> = installed.installed_files.keys().cloned().collect();
    if union != installed_keys {
        return Err(state_err(
            "三表闭合失败：keys(installed_files) != ⋃ package_files",
        ));
    }
    for (key, fact) in &installed.installed_files {
        if !installed.packages.contains_key(&fact.package_id) {
            return Err(state_err(format!(
                "三表闭合失败：{} 的归属包 {} 不在 packages",
                key, fact.package_id
            )));
        }
    }
    Ok(())
}

/// 确认应删除对象均已从磁盘消失（忽略安装根自身与 `.xpn` 状态目录）。
pub fn verify_no_forbidden_paths(root: &Path, absent_paths: &[String]) -> Result<()> {
    let root_text = root.to_string_lossy().to_string();
    let xpn_dir = root.join(".xpn");
    for path in absent_paths {
        if path == &root_text || Path::new(path) == root {
            continue;
        }
        if Path::new(path).starts_with(&xpn_dir) {
            continue;
        }
        match std::fs::symlink_metadata(path) {
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) => {}
            Ok(_) => {
                return Err(XpkgError::new_categorized(
                    "E_TRANSITION_FAILED",
                    "transition",
                    format!("物理收敛后应删除对象仍存在: {}", path),
                )
                .fail_closed())
            }
            Err(error) => return Err(XpkgError::from_io_error("E_STATE_FAILED", "state", &error)),
        }
    }
    Ok(())
}

fn binding_observations(state: &State) -> (Map<String, Value>, Map<String, Value>) {
    let mut logical = Map::new();
    let mut observations = Map::new();
    for (id, binding) in &state.environment_bindings {
        let mut copy = binding.clone();
        if let Some(object) = copy.as_object_mut() {
            if let Some(detected) = object.remove("detected_version") {
                if !detected.is_null() {
                    observations.insert(
                        id.clone(),
                        json!({
                            "detected_version": detected,
                            "observed_at": state
                                .updated_at
                                .clone()
                                .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string()),
                        }),
                    );
                }
            }
        }
        logical.insert(id.clone(), copy);
    }
    (logical, observations)
}

/// 内部非协议元数据（`state-meta.json` / 快照 meta）。
pub fn meta_value_for_state(state: &State, include_bindings: bool) -> Value {
    let mut pkg_extra = Map::new();
    for (id, info) in &state.packages {
        let mut extra = Map::new();
        if let Some(value) = &info.description {
            extra.insert("description".to_string(), json!(value));
        }
        if let Some(value) = &info.license {
            extra.insert("license".to_string(), json!(value));
        }
        if let Some(value) = &info.maintainer {
            extra.insert("maintainer".to_string(), json!(value));
        }
        if let Some(value) = &info.source_provenance {
            extra.insert(
                "source_provenance".to_string(),
                serde_json::to_value(value).unwrap_or(Value::Null),
            );
        }
        extra.insert("scope".to_string(), json!(info.scope));
        extra.insert("source_id".to_string(), json!(info.source_id));
        if let Some(value) = &info.build_config_hash {
            extra.insert("build_config_hash".to_string(), json!(value));
        }
        if let Some(value) = &info.build_config {
            extra.insert("build_config".to_string(), value.clone());
        }
        if let Some(value) = &info.package_file {
            extra.insert("package_file".to_string(), json!(value));
        }
        if let Some(value) = &info.installed_at {
            extra.insert("installed_at".to_string(), json!(value));
        }
        if let Some(value) = &info.install_fingerprint {
            extra.insert("install_fingerprint".to_string(), json!(value));
        }
        if let Some(value) = &info.operation_id {
            extra.insert("operation_id".to_string(), json!(value));
        }
        if let Some(value) = &info.ledger_sha256 {
            extra.insert("ledger_sha256".to_string(), json!(value));
        }
        pkg_extra.insert(id.clone(), Value::Object(extra));
    }
    let mut meta = json!({
        "release": state.release,
        "profile": state.profile,
        "baseline": state.baseline,
        "strategy_history": state.strategy_history,
        "updated_at": state.updated_at,
        "next_history_seq": state.next_history_seq,
        "pkg_extra": Value::Object(pkg_extra),
    });
    if include_bindings {
        let (logical, observations) = binding_observations(state);
        meta["environment_bindings"] = Value::Object(logical);
        meta["observations"] = json!({
            "version": 1,
            "observations": Value::Object(observations),
        });
    }
    meta
}

pub fn write_snapshot_meta(dir: &Path, label: &str, state: &State) -> Result<()> {
    let meta = meta_value_for_state(state, true);
    crate::internal_schema::state_meta().validate(&meta)
        .map_err(|e| state_err(format!("state-meta snapshot Schema 校验失败: {e}")))?;
    crate::action::write_json_atomic(&dir.join(format!("state-meta.{label}.json")), &meta)
}

/// 写主状态库侧车：state-meta.json、environment-bindings.json、environment-observations.json。
pub fn write_main_sidecars(db: &StateDb, state: &State) -> Result<()> {
    let meta = meta_value_for_state(state, false);
    crate::internal_schema::state_meta().validate(&meta)
        .map_err(|e| state_err(format!("state-meta.json Schema 校验失败: {e}")))?;
    crate::action::write_json_atomic(&db.dir.join("state-meta.json"), &meta)?;
    let (logical, observed) = binding_observations(state);
    let bindings_value = Value::Object(logical);
    crate::internal_schema::environment_bindings().validate(&bindings_value)
        .map_err(|e| state_err(format!("environment-bindings.json Schema 校验失败: {e}")))?;
    crate::action::write_json_atomic(&db.dir.join("environment-bindings.json"), &bindings_value)?;
    let observations_path = db.dir.join("environment-observations.json");
    let mut observations = crate::action::read_json(&observations_path)
        .ok()
        .and_then(|value| value["observations"].as_object().cloned())
        .unwrap_or_default();
    for id in state.environment_bindings.keys() {
        if let Some(entry) = observed.get(id) {
            let detected = entry["detected_version"].clone();
            let observed_at = if observations
                .get(id)
                .and_then(|existing| existing["detected_version"].as_str())
                == detected.as_str()
            {
                observations
                    .get(id)
                    .and_then(|existing| existing.get("observed_at").cloned())
                    .unwrap_or_else(|| entry["observed_at"].clone())
            } else {
                entry["observed_at"].clone()
            };
            observations.insert(
                id.clone(),
                json!({"detected_version": detected, "observed_at": observed_at}),
            );
        } else {
            observations.remove(id);
        }
    }
    let value = json!({"version": 1, "observations": Value::Object(observations)});
    crate::internal_schema::environment_observations().validate(&value)
        .map_err(|e| state_err(format!("environment-observations.json Schema 校验失败: {e}")))?;
    crate::action::write_json_atomic(&observations_path, &value)?;
    Ok(())
}

fn parse_bindings_state(
    bindings_map: Option<&Value>,
    observations: Option<&Value>,
) -> Result<BTreeMap<String, Value>> {
    let mut result: BTreeMap<String, Value> = BTreeMap::new();
    for (id, binding) in bindings_map
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let mut binding = binding.clone();
        if let Some(object) = binding.as_object_mut() {
            object.remove("detected_version");
        }
        result.insert(id.clone(), binding);
    }
    let observed = observations
        .and_then(|value| value.get("observations"))
        .and_then(Value::as_object)
        .or_else(|| observations.and_then(Value::as_object));
    for (id, binding) in result.iter_mut() {
        let version_kind = binding["definition"]["version_kind"].as_str().unwrap_or("");
        if version_kind == "named" {
            if let Some(object) = binding.as_object_mut() {
                object.remove("detected_version");
            }
            continue;
        }
        if let Some(observed) = observed.and_then(|map| map.get(id)) {
            let detected = observed
                .get("detected_version")
                .and_then(Value::as_str)
                .or_else(|| observed.as_str());
            if let Some(detected) = detected {
                binding["detected_version"] = json!(detected);
            }
        }
    }
    Ok(result)
}

fn decode_meta_field<T: serde::de::DeserializeOwned + Default>(meta: Option<&Value>, key: &str) -> Result<T> {
    match meta_field(meta, key) {
        None => Ok(T::default()),
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|e| state_err(format!("state-meta sidecar {} 字段非法: {}", key, e))),
    }
}

fn meta_field<'a>(meta: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    meta.and_then(|value| value.get(key))
        .filter(|value| !value.is_null())
}

fn state_from_parts(
    db: &StateDb,
    value: Value,
    meta: Option<&Value>,
    bindings_map: Option<&Value>,
    observations: Option<&Value>,
) -> Result<State> {
    if let Some(meta) = meta {
        crate::internal_schema::state_meta().validate(meta)
            .map_err(|e| state_err(format!("state-meta sidecar Schema 校验失败: {e}")).fail_closed())?;
    }
    if let Some(bindings_map) = bindings_map {
        crate::internal_schema::environment_bindings().validate(bindings_map)
            .map_err(|e| state_err(format!("environment-bindings sidecar Schema 校验失败: {e}")).fail_closed())?;
    }
    // 干净流水线：Value 先经 boon Schema 校验，再反序列化为 InstalledState struct，最后做领域闭合检查。
    let installed: InstalledState = crate::schema::from_value(
        value,
        "installed-state",
        crate::schema::installed_state(),
    )
    .map_err(|message| state_err(format!("installed-state 加载失败（拒绝旧格式）: {message}")).fail_closed())?;
    verify_three_table_closure(&installed)?;
    let root_text = db.install_root().to_string_lossy().to_string();
    if installed.root != root_text {
        return Err(XpkgError::new_categorized(
            "E_STATE_FAILED",
            "state",
            format!(
                "安装根已迁移:状态记录为 {},当前为 {}",
                installed.root,
                db.install_root().display()
            ),
        ));
    }
    let pkg_extra = meta_field(meta, "pkg_extra");
    let mut packages = BTreeMap::new();
    for (id, fact) in &installed.packages {
        let extra = pkg_extra.and_then(|value| value.get(id));
        let scope = match extra.and_then(|value| value.get("scope")) {
            Some(Value::String(text)) => Some(text.clone()),
            Some(Value::Null) | None => {
                if fact.scope.is_empty() {
                    None
                } else {
                    Some(fact.scope.clone())
                }
            }
            Some(_) => Some(fact.scope.clone()),
        };
        let source_id = extra
            .and_then(|value| value.get("source_id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .filter(|text| !text.is_empty())
            .or_else(|| (!fact.source_id.is_empty()).then(|| fact.source_id.clone()));
        let install_fingerprint = extra
            .and_then(|value| value.get("install_fingerprint"))
            .and_then(Value::as_str)
            .filter(|text| is_sha256_hex(text))
            .map(str::to_string)
            .or_else(|| {
                serde_json::to_value(fact).ok().map(|value| {
                    crate::xpkg::sha256_bytes(&command_stream::canonical_json_bytes(&value))
                })
            });
        let installed_at = extra
            .and_then(|value| value.get("installed_at"))
            .and_then(Value::as_str)
            .filter(|text| crate::xpkg::is_utc_iso8601(text))
            .map(str::to_string);
        let operation_id = extra
            .and_then(|value| value.get("operation_id"))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let package_file = extra
            .and_then(|value| value.get("package_file"))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let build_config_hash = extra
            .and_then(|value| value.get("build_config_hash"))
            .and_then(Value::as_str)
            .filter(|text| is_sha256_hex(text))
            .map(str::to_string);
        let build_config = extra
            .and_then(|value| value.get("build_config"))
            .filter(|value| !value.is_null())
            .cloned();
        let description = extra
            .and_then(|value| value.get("description"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let license = extra
            .and_then(|value| value.get("license"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let maintainer = extra
            .and_then(|value| value.get("maintainer"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let source_provenance: Option<crate::xpkg::SourceProvenance> =
            match extra.and_then(|value| value.get("source_provenance")).filter(|v| !v.is_null()) {
                Some(value) => Some(crate::schema::from_value(value.clone(), "state-meta source_provenance", crate::internal_schema::source_provenance()).map_err(|e| {
                    state_err(format!("state-meta sidecar source_provenance 非法 ({}): {}", id, e))
                })?),
                None => None,
            };
        let ledger_sha256 = db
            .files_db(id)
            .ok()
            .and_then(|ledger| ledger["ledger_sha256"].as_str().map(str::to_string))
            .filter(|text| is_sha256_hex(text))
            .or_else(|| {
                extra
                    .and_then(|value| value.get("ledger_sha256"))
                    .and_then(Value::as_str)
                    .filter(|text| is_sha256_hex(text))
                    .map(str::to_string)
            });
        let dependencies: BTreeMap<String, ResolvedDependency> = fact.dependencies.clone();
        packages.insert(
            id.clone(),
            PkgInfo {
                name: fact.name.clone(),
                description,
                license,
                maintainer,
                source_provenance,
                provider: fact.provider.clone(),
                scope,
                source_id,
                version: fact.version.clone(),
                codename: fact.codename.clone(),
                build_id: fact.build_id.clone(),
                build_config_hash,
                build_config,
                strategy: fact.strategy.clone(),
                sha256: Some(fact.package_sha256.clone()),
                dependencies,
                prerequisites: fact.prerequisites.clone(),
                package_file,
                installed_at,
                status: Some(PackageStatus::Installed),
                install_fingerprint,
                operation_id,
                ledger_sha256,
            },
        );
    }
    let environment_bindings = parse_bindings_state(bindings_map, observations)?;
    let baseline: BTreeMap<String, String> = decode_meta_field(meta, "baseline")?;
    let strategy_history: BTreeMap<String, BTreeMap<String, String>> =
        decode_meta_field(meta, "strategy_history")?;
    let mut state = State {
        root: Some(root_text),
        generation: installed.generation,
        updated_at: meta_field(meta, "updated_at")
            .and_then(Value::as_str)
            .map(str::to_string),
        next_history_seq: meta_field(meta, "next_history_seq")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .max(1),
        release: meta_field(meta, "release").cloned(),
        profile: meta_field(meta, "profile").cloned(),
        baseline,
        strategy_history,
        packages,
        environment_bindings,
        pending_operations: Vec::new(),
    };
    state.validate()?;
    crate::install::recompute_broken(&mut state);
    Ok(state)
}

/// 从事务 `state.<label>.json` 与同目录 `state-meta.<label>.json` 还原内部 `State`。
pub fn load_state_snapshot(db: &StateDb, snapshot_path: &Path) -> Result<State> {
    let value = crate::action::read_json(snapshot_path)?;
    let file_name = snapshot_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("state.before.json");
    let meta_name = if file_name.contains("after") {
        "state-meta.after.json"
    } else if file_name.contains("before") {
        "state-meta.before.json"
    } else {
        "state-meta.json"
    };
    let meta_path = snapshot_path
        .parent()
        .map(|parent| parent.join(meta_name))
        .unwrap_or_else(|| Path::new(meta_name).to_path_buf());
    let meta = if meta_path.is_file() {
        Some(crate::action::read_json(&meta_path)?)
    } else {
        None
    };
    let bindings = meta
        .as_ref()
        .and_then(|value| value.get("environment_bindings"));
    let observations = meta.as_ref().and_then(|value| value.get("observations"));
    state_from_parts(db, value, meta.as_ref(), bindings, observations)
}

/// 读取主状态库侧车，供 `StateDb::load` 使用。
pub fn load_state_from_disk(db: &StateDb, value: Value) -> Result<State> {
    let read_optional = |name: &str| -> Result<Option<Value>> {
        let path = db.dir.join(name);
        if !path.is_file() {
            return Ok(None);
        }
        Ok(Some(crate::action::read_json(&path)?))
    };
    let meta = read_optional("state-meta.json")?;
    let bindings = read_optional("environment-bindings.json")?;
    let observations = read_optional("environment-observations.json")?;
    if let Some(obs) = &observations {
        crate::internal_schema::environment_observations().validate(obs)
            .map_err(|e| state_err(format!("environment-observations.json Schema 校验失败: {e}")).fail_closed())?;
    }
    state_from_parts(
        db,
        value,
        meta.as_ref(),
        bindings.as_ref(),
        observations.as_ref(),
    )
}

/// 用快照/提交 meta 精确恢复主状态库侧车。
pub fn restore_main_sidecars_from_meta(
    db: &StateDb,
    meta: &Value,
    sync: &mut crate::atomic_fs::DirectorySync,
) -> Result<()> {
    crate::internal_schema::state_meta().validate(meta)
        .map_err(|e| state_err(format!("恢复 state-meta Schema 校验失败: {e}")))?;
    let mut stripped = meta.clone();
    if let Some(object) = stripped.as_object_mut() {
        object.remove("environment_bindings");
        object.remove("observations");
    }
    crate::action::write_json_atomic_with_sync(
        &db.dir.join("state-meta.json"),
        &stripped,
        Some(sync),
    )?;
    let bindings = meta
        .get("environment_bindings")
        .cloned()
        .filter(|value| value.is_object())
        .unwrap_or_else(|| json!({}));
    crate::internal_schema::environment_bindings().validate(&bindings)
        .map_err(|e| state_err(format!("恢复 environment-bindings Schema 校验失败: {e}")))?;
    crate::action::write_json_atomic_with_sync(
        &db.dir.join("environment-bindings.json"),
        &bindings,
        Some(sync),
    )?;
    let observations = meta
        .get("observations")
        .cloned()
        .filter(|value| value.is_object())
        .unwrap_or_else(|| json!({"version": 1, "observations": {}}));
    crate::internal_schema::environment_observations().validate(&observations)
        .map_err(|e| state_err(format!("恢复 environment-observations Schema 校验失败: {e}")))?;
    crate::action::write_json_atomic_with_sync(
        &db.dir.join("environment-observations.json"),
        &observations,
        Some(sync),
    )?;
    Ok(())
}

/// 回滚后用快照 meta 精确恢复主状态库侧车。
pub fn restore_main_sidecars_from_snapshot(
    db: &StateDb,
    dir: &Path,
    sync: &mut crate::atomic_fs::DirectorySync,
) -> Result<()> {
    let meta_path = dir.join("state-meta.before.json");
    if !meta_path.is_file() {
        return Ok(());
    }
    let meta = crate::action::read_json(&meta_path)?;
    restore_main_sidecars_from_meta(db, &meta, sync)
}

/// 刷新运行期观测注记：对 semver 绑定实时探测写入 `detected_version`，named 移除该字段。
/// 探测失败时，若绑定逻辑定义未变则沿用 current 的观测值；否则返回错误。
pub fn refresh_observations(
    state: &mut State,
    current: &State,
    catalog: &BTreeMap<String, Value>,
) -> Result<()> {
    let ids: Vec<String> = state.environment_bindings.keys().cloned().collect();
    for id in ids {
        let mut binding = state.environment_bindings[&id].clone();
        let version_kind = binding["definition"]["version_kind"]
            .as_str()
            .unwrap_or("")
            .to_string();
        match crate::install::probe_system_binding(&binding, catalog) {
            Ok(Some(version)) => {
                if version_kind == "named" {
                    if let Some(object) = binding.as_object_mut() {
                        object.remove("detected_version");
                    }
                } else {
                    binding["detected_version"] = json!(version);
                }
            }
            Ok(None) => {
                if let Some(object) = binding.as_object_mut() {
                    object.remove("detected_version");
                }
            }
            Err(error) => {
                let current_binding = current.environment_bindings.get(&id);
                let unchanged = current_binding.is_some_and(|existing| {
                    let mut left = existing.clone();
                    let mut right = binding.clone();
                    if let Some(object) = left.as_object_mut() {
                        object.remove("detected_version");
                    }
                    if let Some(object) = right.as_object_mut() {
                        object.remove("detected_version");
                    }
                    left == right
                });
                if unchanged {
                    if let Some(existing) = current_binding {
                        let mut kept = existing.clone();
                        if version_kind == "named" {
                            if let Some(object) = kept.as_object_mut() {
                                object.remove("detected_version");
                            }
                            state.environment_bindings.insert(id, kept);
                            continue;
                        }
                        if let Some(detected) = existing["detected_version"].as_str() {
                            binding["detected_version"] = json!(detected);
                        } else {
                            let mut right = binding.clone();
                            if let Some(object) = right.as_object_mut() {
                                object.remove("detected_version");
                            }
                            state.environment_bindings.insert(id, right);
                            continue;
                        }
                    }
                } else {
                    return Err(XpkgError::io_categorized(
                        "E_TRANSITION_FAILED",
                        "transition",
                        &error,
                        format!("撤销系统绑定冲突: {}", error),
                    ));
                }
            }
        }
        state.environment_bindings.insert(id, binding);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{PkgInfo, ResolvedDependency, State};
    use serde_json::json;

    fn sha(text: &str) -> String {
        crate::xpkg::sha256_bytes(text.as_bytes())
    }

    fn ledger(root: &Path, id: &str, files: Value) -> Value {
        let base = json!({
            "spec": crate::xpkg::SPEC_VERSION,
            "type": "file-ledger",
            "instance_id": id,
            "root": root.to_string_lossy(),
            "logical_prefix": "/",
            "physical_prefix": root.to_string_lossy(),
            "manager": "tar",
            "files": files,
            "links": {},
            "conffiles": {},
            "directories": [],
            "operation_id": "op-1",
        });
        let mut value = base;
        value["ledger_sha256"] = json!(crate::state::ledger_digest(&value));
        value
    }

    fn pkg(name: &str, sha256: &str) -> PkgInfo {
        PkgInfo {
            name: name.to_string(),
            provider: "package".to_string(),
            source_id: Some("src".to_string()),
            version: "1.0.0".to_string(),
            codename: "dev".to_string(),
            build_id: "default".to_string(),
            strategy: "tar".to_string(),
            sha256: Some(sha256.to_string()),
            dependencies: BTreeMap::<String, ResolvedDependency>::new(),
            prerequisites: BTreeMap::new(),
            status: Some(PackageStatus::Installed),
            install_fingerprint: Some("a".repeat(64)),
            operation_id: Some("op-1".to_string()),
            ..PkgInfo::default()
        }
    }

    fn install_block(seq: u64, id: &str) -> L2Block {
        L2Block {
            block_id: format!("blk-{seq}"),
            origin_cmd_seq: seq,
            origin_operate_id: format!("op-{seq}"),
            kind: "install".to_string(),
            actions: vec![command_stream::L2Action {
                instance_id: id.to_string(),
                action: "install".to_string(),
                version: "1.0.0".to_string(),
                strategy: "tar".to_string(),
            }],
            target_instances: vec![id.to_string()],
            metadata: json!({}),
            input_sha256: "b".repeat(64),
        }
    }

    #[test]
    fn overwrite_transfer_closure_and_step4_tamper_detection() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let db = StateDb::at(root);
        db.ensure_dir().unwrap();
        std::fs::create_dir_all(root.join("share")).unwrap();
        std::fs::write(root.join("share/a.txt"), "one").unwrap();
        std::fs::write(root.join("share/over.txt"), "two").unwrap();
        std::os::unix::fs::symlink("a.txt", root.join("share/link")).unwrap();

        let id_a = "package:a#default";
        let id_b = "package:b#default";
        let probe = json!({"files": ["a.txt"]});
        let digest = "c".repeat(64);
        let _ = (&probe, &digest);
        let ledger_a = ledger(
            root,
            id_a,
            json!({
                "share/a.txt": {"sha256": sha("one"), "size": 3, "mode": 0o644, "uid": unsafe { libc::geteuid() }, "gid": unsafe { libc::getegid() }, "mtime": 0, "kind": "file"},
                "share/over.txt": {"sha256": sha("old"), "size": 3, "mode": 0o644, "uid": unsafe { libc::geteuid() }, "gid": unsafe { libc::getegid() }, "mtime": 0, "kind": "file"},
            }),
        );
        let mut ledger_b = ledger(
            root,
            id_b,
            json!({
                "share/over.txt": {"sha256": sha("two"), "size": 3, "mode": 0o644, "uid": unsafe { libc::geteuid() }, "gid": unsafe { libc::getegid() }, "mtime": 0, "kind": "file"},
                "share/link": {"sha256": sha("a.txt"), "size": 5, "mode": 0o644, "uid": unsafe { libc::geteuid() }, "gid": unsafe { libc::getegid() }, "mtime": 0, "kind": "link"},
            }),
        );
        ledger_b["links"] = json!({"share/link": "a.txt"});
        let mut files_b = ledger_b["files"].as_object().unwrap().clone();
        files_b.remove("share/link");
        ledger_b["files"] = Value::Object(files_b);
        ledger_b["ledger_sha256"] = json!(crate::state::ledger_digest(&ledger_b));
        db.save_files_db(id_a, &ledger_a).unwrap();
        db.save_files_db(id_b, &ledger_b).unwrap();

        let mut state = State::default();
        state.root = Some(root.to_string_lossy().to_string());
        state.generation = 1;
        state.updated_at = Some("2026-01-01T00:00:00Z".to_string());
        state.packages.insert(id_a.to_string(), pkg("a", &sha("one")));
        state.packages.insert(id_b.to_string(), pkg("b", &sha("two")));
        let blocks = vec![install_block(1, id_a), install_block(2, id_b)];
        let value = build_installed_state_value(&db, &state, 1, &blocks).unwrap();
        crate::schema::installed_state().validate(&value).unwrap();
        assert_eq!(
            value["installed_files"]["/share/over.txt"]["package_id"],
            json!(id_b)
        );
        assert_eq!(value["installed_files"]["/share/link"]["kind"], json!("link"));
        assert_eq!(
            value["installed_files"]["/share/link"]["target"],
            json!("a.txt")
        );
        let files_a = value["package_files"][id_a].as_array().unwrap();
        assert!(files_a.contains(&json!("/share/a.txt")));
        assert!(!files_a.contains(&json!("/share/over.txt")));
        assert!(value["package_files"][id_b]
            .as_array()
            .unwrap()
            .contains(&json!("/share/over.txt")));
        let parsed: InstalledState = serde_json::from_value(value.clone()).unwrap();
        verify_three_table_closure(&parsed).unwrap();

        db.save_with_l2(&state, &blocks).unwrap();
        let loaded = db.load().unwrap();
        assert_eq!(loaded.packages.len(), 2);
        assert_eq!(loaded.packages[id_b].sha256, Some(sha("two")));

        std::fs::write(root.join("share/over.txt"), "bad").unwrap();
        let error = build_installed_state_value(&db, &state, 1, &blocks).unwrap_err();
        assert_eq!(error.code, "E_STATE_FAILED");
        assert!(error.message.contains("第④步实测失败"), "{}", error.message);
        assert!(db.save_with_l2(&state, &blocks).is_err());
    }

    #[test]
    fn observations_split_and_roundtrip_for_semver_and_named_bindings() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let db = StateDb::at(root);
        db.ensure_dir().unwrap();
        let mut state = State::default();
        state.root = Some(root.to_string_lossy().to_string());
        state.generation = 1;
        state.updated_at = Some("2026-01-01T00:00:00Z".to_string());
        let definition_sha = "d".repeat(64);
        state.environment_bindings.insert(
            "system:proto".to_string(),
            json!({
                "instance_id": "system:proto",
                "provider": "system",
                "environment": "proto",
                "root": "/opt/proto",
                "target_root": "/opt/proto",
                "expected_version": "1.0.0",
                "definition_sha256": definition_sha,
                "definition": {"version_kind": "semver", "name": "proto", "root": "/opt/proto"},
                "detected_version": "1.2.3",
            }),
        );
        state.environment_bindings.insert(
            "system:named-env".to_string(),
            json!({
                "instance_id": "system:named-env",
                "provider": "system",
                "environment": "named",
                "root": "/opt/named",
                "target_root": "/opt/named",
                "expected_version": "v1",
                "definition_sha256": definition_sha,
                "definition": {"version_kind": "named", "name": "named", "root": "/opt/named"},
            }),
        );
        db.save_with_l2(&state, &[]).unwrap();
        let installed = crate::action::read_json(&db.dir.join("installed.json")).unwrap();
        assert!(!installed.to_string().contains("detected_version"));
        assert!(!installed.to_string().contains("environment_bindings"));
        let bindings =
            crate::action::read_json(&db.dir.join("environment-bindings.json")).unwrap();
        assert!(bindings["system:proto"].get("detected_version").is_none());
        assert!(bindings["system:named-env"].get("detected_version").is_none());
        let observations =
            crate::action::read_json(&db.dir.join("environment-observations.json")).unwrap();
        assert_eq!(
            observations["observations"]["system:proto"]["detected_version"],
            json!("1.2.3")
        );
        assert!(observations["observations"].get("system:named-env").is_none());
        let loaded = db.load().unwrap();
        assert_eq!(
            loaded.environment_bindings["system:proto"]["detected_version"],
            json!("1.2.3")
        );
        assert!(loaded.environment_bindings["system:named-env"]
            .get("detected_version")
            .is_none());
    }
}
