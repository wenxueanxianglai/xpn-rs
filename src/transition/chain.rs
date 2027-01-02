//! Action Chain 加载与选择：读取已提交操作历史、解析归档 Plan、校验环境与材料。
//!
//! 依赖方向：chain → mod（共享类型与读取 helper）；不反向依赖 desired/validate/plan/execute。

use super::*;

/// 把 L2 命令块投影为合成 ChainNode（纯 fold 入口；不读旧 State 做业务回退）。
impl ChainNode {
pub(super) fn from_l2_block(db: &StateDb, block: &crate::command_stream::L2Block) -> Result<ChainNode> {
    let dir = db.dir.join("operations").join(&block.origin_operate_id);
    let plan_path = dir.join("plan.json");
    let plan = if plan_path.is_file() {
        let value = read_json(&plan_path)?;
        crate::schema::plan()
            .validate(&value)
            .map_err(|e| corrupt(format!("plan.json Schema 校验失败: {e}")))?;
        value
    } else {
        json!({"command": block.kind, "actions": []})
    };
    let result_path = dir.join("result.json");
    let result = if result_path.is_file() {
        let value = read_json(&result_path)?;
        crate::schema::validate_value(value, "result.json", crate::schema::operation_result())
            .map_err(corrupt)?
    } else {
        json!({})
    };
    let after_path = dir.join("state.after.json");
    let state_after = if after_path.is_file() {
        crate::installed::load_state_snapshot(db, &after_path)?
    } else {
        State::default()
    };
    let completed: Vec<String> = match block.kind.as_str() {
        "install" => block
            .actions
            .iter()
            .filter(|action| action.action == "install")
            .map(|action| action.instance_id.clone())
            .collect(),
        _ => block.target_instances.clone(),
    };
    let authorized_affected = result["outputs"]["action_chain"]["authorized_affected_instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    Ok(ChainNode {
        id: block.origin_operate_id.clone(),
        seq: block.origin_cmd_seq,
        dir,
        plan_command: block.kind.clone(),
        has_effect: true,
        lightweight_noop: false,
        is_undo: false,
        completed,
        plan,
        state_after,
        authorized_affected,
        frozen_targets: (block.kind == "remove").then(|| block.target_instances.clone()),
    })
}
}

pub(super) fn parse_archive_json(raw: &[u8], label: &str) -> Result<Value> {
    crate::json_io::parse_strict_json(raw, label).map_err(corrupt)
}

pub(super) struct ChainSelection {
}

pub(super) fn load_plan_from_value(value: &Value) -> Result<Plan> {
    let declared = value["plan_digest"].as_str().unwrap_or("").to_string();
    let plan: Plan = crate::schema::from_value(value.clone(), "plan.json", crate::schema::plan())
        .map_err(|e| corrupt(format!("归档 Plan 不符合 Schema: {}", e)))?;
    plan.validate()
        .map_err(|e| corrupt(format!("归档 Plan 校验失败: {}", e)))?;
    let mut recomputed = plan.clone();
    recomputed
        .recompute_digest()
        .map_err(|e| corrupt(format!("归档 Plan 摘要计算失败: {}", e)))?;
    if recomputed.plan_digest != declared {
        return Err(corrupt(format!(
            "归档 Plan plan_digest 不符: 声明 {} 实际 {}",
            declared, recomputed.plan_digest
        )));
    }
    Ok(plan)
}

pub(super) fn validate_environments_value(value: &Value, dir: &Path) -> Result<()> {
    if value["spec"].as_str() != Some("xpn/4")
        || value["type"].as_str() != Some("environments")
        || value["environments"].as_object().is_none()
    {
        return Err(corrupt(format!(
            "归档 environments 结构非法（spec/type/environments）: {}",
            dir.display()
        )));
    }
    crate::env_schema::validate_envelope(value)
        .map_err(|e| corrupt(format!("归档 environments envelope 非法: {e}")))?;
    Ok(())
}

pub(super) fn load_install_material(db: &StateDb, node: &ChainNode) -> Result<InstallMaterial> {
    let contract_started = std::time::Instant::now();
    let input = node.dir.join("input");
    let manifest_path = node.dir.join("archive-manifest.json");
    let manifest = if manifest_path.is_file() {
        read_json(&manifest_path)?
    } else {
        return Err(missing(format!(
            "操作缺少 archive-manifest.json: {}",
            node.dir.display()
        )));
    };
    if manifest["type"] != "archive-manifest" {
        return Err(corrupt(format!(
            "archive-manifest type 非法: {}",
            node.dir.display()
        )));
    }
    let contract_path = input.join("contract.json");
    if !contract_path.is_file() {
        return Err(missing(format!(
            "操作缺少归档 Contract 原始字节: {}",
            node.dir.display()
        )));
    }
    let raw_contract = std::fs::read(&contract_path)
        .map_err(|e| corrupt(format!("无法读取归档 Contract: {}", e)))?;
    let contract_sha256 = xpkg::sha256_bytes(&raw_contract);
    if let Some(expected) = manifest["contract_sha256"].as_str() {
        if expected != contract_sha256 {
            return Err(corrupt(format!(
                "归档 Contract sha256 不符: 期望 {} 实际 {}",
                expected, contract_sha256
            )));
        }
    } else {
        return Err(corrupt(format!(
            "archive-manifest 缺少 contract_sha256: {}",
            node.dir.display()
        )));
    }
    let contract_value = parse_archive_json(&raw_contract, "归档 Contract")?;
    let mut contract: Contract = crate::schema::from_value(contract_value, "归档 contract.json", crate::schema::contract())
        .map_err(|e| corrupt(format!("归档 Contract 不符合 Schema: {}", e)))?;
    contract
        .validate()
        .map_err(|e| corrupt(format!("归档 Contract 校验失败: {}", e)))?;
    let stored_digest = contract.digest.clone();
    contract
        .recompute_digest()
        .map_err(|e| corrupt(format!("归档 Contract 摘要计算失败: {}", e)))?;
    if contract.digest != stored_digest {
        return Err(corrupt(format!(
            "归档 Contract digest 与内容不符: {} != {}",
            stored_digest, contract.digest
        )));
    }
    if let Some(expected) = manifest["contract_digest"].as_str() {
        if expected != contract.digest {
            return Err(corrupt(format!(
                "归档 Contract digest 与 manifest 不符: {} != {}",
                expected, contract.digest
            )));
        }
    }
    crate::info!(
        "归档 {} Contract 校验耗时 {:.3}s",
        node.id,
        contract_started.elapsed().as_secs_f64()
    );
    let profile_path = manifest["materials"]["profile"]
        .as_str()
        .map(|relative| node.dir.join(relative))
        .unwrap_or_else(|| input.join("xprofile.json"));
    let lock_path = manifest["materials"]["lock"]
        .as_str()
        .map(|relative| node.dir.join(relative))
        .unwrap_or_else(|| input.join("xp_lock.json"));
    if !profile_path.is_file() || !lock_path.is_file() {
        return Err(missing(format!(
            "操作缺少 profile/lock 重放材料: {}",
            node.dir.display()
        )));
    }
    let profile_raw = std::fs::read(&profile_path)
        .map_err(|e| corrupt(format!("无法读取归档 profile: {}", e)))?;
    let lock_raw = std::fs::read(&lock_path)
        .map_err(|e| corrupt(format!("无法读取归档 lock: {}", e)))?;
    if xpkg::sha256_bytes(&profile_raw) != contract.profile.sha256 {
        return Err(corrupt(format!(
            "归档 profile sha256 与 Contract 不符: {}",
            node.dir.display()
        )));
    }
    if contract.lock.sha256 != xpkg::sha256_bytes(&lock_raw) {
        return Err(corrupt(format!(
            "归档 lock sha256 与 Contract 不符: {}",
            node.dir.display()
        )));
    }
    let profile_json = parse_archive_json(&profile_raw, "归档 profile")?;
    if profile_json["spec"].as_str() != Some("xpn/4")
        || profile_json["type"].as_str() != Some("profile")
        || profile_json["name"].as_str().is_none()
    {
        return Err(corrupt(format!(
            "归档 profile 结构非法: {}",
            node.dir.display()
        )));
    }
    crate::schema::profile().validate(&profile_json)
        .map_err(|e| corrupt(format!("归档 profile Schema 校验失败: {e}")))?;
    let lock_json = parse_archive_json(&lock_raw, "归档 lock")?;
    if lock_json["spec"].as_str() != Some("xpn/4")
        || lock_json["type"].as_str() != Some("lock")
    {
        return Err(corrupt(format!(
            "归档 lock 结构非法: {}",
            node.dir.display()
        )));
    }
    crate::schema::lock()
        .validate(&lock_json)
        .map_err(|e| corrupt(format!("归档 lock Schema 校验失败: {e}")))?;
    let environments_sha = manifest["environments_sha256"].as_str();
    let env_json = if let Some(relative) = manifest["materials"]["environments"].as_str() {
        let env_path = node.dir.join(relative);
        if !env_path.is_file() {
            return Err(missing(format!(
                "操作缺少归档 environments 材料: {}",
                node.dir.display()
            )));
        }
        let raw = std::fs::read(&env_path)
            .map_err(|e| corrupt(format!("无法读取归档 environments: {}", e)))?;
        let expected_sha = environments_sha.ok_or_else(|| {
            corrupt(format!(
                "archive-manifest 缺少 environments_sha256: {}",
                node.dir.display()
            ))
        })?;
        let actual_sha = xpkg::sha256_bytes(&raw);
        if expected_sha != actual_sha {
            return Err(corrupt(format!(
                "归档 environments sha256 不符: 期望 {} 实际 {}",
                expected_sha, actual_sha
            )));
        }
        let value = parse_archive_json(&raw, "归档 environments")?;
        validate_environments_value(&value, &node.dir)?;
        Some(value)
    } else if input.join("environments.json").is_file() {
        return Err(corrupt(format!(
            "归档存在 input/environments.json 但 archive-manifest 未绑定 materials.environments/environments_sha256: {}",
            node.dir.display()
        )));
    } else {
        None
    };
    let packages_started = std::time::Instant::now();
    let mut packages = BTreeMap::new();
    let manifest_packages = manifest["packages"].as_array().cloned().unwrap_or_default();
    for package in &contract.packages {
        let material_path = manifest_packages
            .iter()
            .find(|item| item["instance_id"].as_str() == Some(package.instance_id.as_str()))
            .or_else(|| {
                manifest_packages
                    .iter()
                    .find(|item| item["sha256"].as_str() == Some(package.sha256.as_str()))
            });
        let path = if let Some(item) = material_path {
            let relative = item["path"]
                .as_str()
                .ok_or_else(|| missing(format!("archive-manifest 包材料缺少 path: {}", package.instance_id)))?;
            db.dir.join(relative)
        } else {
            db.dir
                .join("package-store")
                .join(format!("{}.zxp", package.sha256))
        };
        if !path.is_file() {
            return Err(missing(format!(
                "重放缺少包材料 {}: {}",
                package.instance_id,
                path.display()
            )));
        }
        let digest_started = std::time::Instant::now();
        if sha256_file_hex(&path)? != package.sha256 {
            return Err(corrupt(format!(
                "重放包材料摘要不符: {}",
                package.instance_id
            )));
        }
        crate::info!(
            "归档 {} 包 {} 摘要校验耗时 {:.3}s",
            node.id,
            package.instance_id,
            digest_started.elapsed().as_secs_f64()
        );
        packages.insert(
            package.instance_id.clone(),
            PackageMaterial {
                path,
                
            },
        );
    }
    crate::info!(
        "归档 {} 全部包材料校验耗时 {:.3}s",
        node.id,
        packages_started.elapsed().as_secs_f64()
    );
    let mut packages_by_name = BTreeMap::new();
    for package in &contract.packages {
        packages_by_name.insert(package.name.clone(), package.instance_id.clone());
    }
    let mut state_after_packages = BTreeMap::new();
    for (id, info) in &node.state_after.packages {
        state_after_packages.insert(id.clone(), info.clone());
    }
    crate::schema::archive_manifest()
        .validate(&manifest)
        .map_err(|e| corrupt(format!("archive-manifest.json Schema 校验失败: {e}")))?;
    Ok(InstallMaterial {
        contract,
        profile_json,
        lock_json,
        env_json,
        packages,
        packages_by_name,
        state_after: node.state_after.clone(),
        scope: match manifest.get("scope") {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) => Some(value.clone()),
            Some(other) => {
                return Err(corrupt(format!(
                    "archive-manifest scope 必须是字符串或 null: {}",
                    other
                )))
            }
        },
    })
}

pub(super) fn load_remove_material(node: &ChainNode) -> Result<RemoveMaterial> {
    let plan = load_plan_from_value(&node.plan)?;
    if plan.command != "remove" {
        return Err(corrupt(format!(
            "REMOVE 节点 plan.command 非 remove: {}",
            node.id
        )));
    }
    let mut targets = BTreeSet::new();
    for action in &plan.actions {
        targets.insert(action.instance_id.clone());
    }
    Ok(RemoveMaterial { targets })
}
