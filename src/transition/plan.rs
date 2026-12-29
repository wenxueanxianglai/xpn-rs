//! Transition Plan 构建：Desired 与 Actual 差异收敛为线性 Transition 与 plan id。
//!
//! 依赖方向：plan → validate/desired/chain → mod。

use super::*;
use super::chain::*;
use super::desired::*;
use super::validate::*;

pub(super) fn build_transition(
    db: &StateDb,
    nodes: &[ChainNode],
    selection: &ChainSelection,
    allow_breaking: bool,
) -> Result<Transition> {
    let target_index = selection
        .target
        .ok_or_else(|| unresolved("没有可撤销的成功安装操作".to_string()))?;
    let target_id = nodes[target_index].id.clone();
    let current_state = db.load()?;
    if !db.has_state() {
        return Err(unresolved("没有可撤销的成功安装操作".to_string()));
    }
    let current_started = std::time::Instant::now();
    let current_desired = recompute_desired_state(db, nodes, &selection.active)?;
    crate::info!("Undo 当前状态重算耗时 {:.3}s", current_started.elapsed().as_secs_f64());
    let desired_started = std::time::Instant::now();
    let active_chain: Vec<String> = selection
        .active
        .iter()
        .map(|&idx| nodes[idx].id.clone())
        .collect();
    let new_active: Vec<usize> = selection
        .active
        .iter()
        .copied()
        .filter(|&idx| idx != target_index)
        .collect();
    let new_active_chain: Vec<String> = new_active
        .iter()
        .map(|&idx| nodes[idx].id.clone())
        .collect();
    let desired = recompute_desired(db, nodes, &new_active)?;
    crate::info!("Undo 目标 Desired 重算耗时 {:.3}s", desired_started.elapsed().as_secs_f64());
    let validation_started = std::time::Instant::now();
    let index = validate_actual_against_chain(db, &current_state, &current_desired)?;
    crate::info!("Undo 实际状态校验耗时 {:.3}s", validation_started.elapsed().as_secs_f64());
    let plan_started = std::time::Instant::now();
    let active_ids: BTreeSet<String> = selection
        .active
        .iter()
        .map(|&idx| nodes[idx].id.clone())
        .collect();
    let authorization = authorize_undo(
        nodes,
        &active_ids,
        &current_desired,
        &desired,
        allow_breaking,
    )?;

    let root = db.install_root().to_path_buf();
    let guard = crate::pathguard::PathGuard::new(&root)?;
    let actual_index_paths = index["paths"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let actual_managed: BTreeSet<String> = actual_index_paths.keys().cloned().collect();
    let mut ledger_owners: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let actual_ledger_paths: BTreeSet<String> = {
        let mut set = BTreeSet::new();
        for id in current_state.packages.keys() {
            let ledger = db.files_db(id)?;
            for (path, _) in ledger_managed_paths(&ledger)? {
                set.insert(path.clone());
                ledger_owners.entry(path).or_default().insert(id.clone());
            }
        }
        set
    };
    let mut managed_paths = actual_managed.clone();
    managed_paths.extend(actual_ledger_paths.iter().cloned());
    let kept_paths: BTreeSet<String> = nodes
        .iter()
        .flat_map(|node| {
            node.result["outputs"]["kept"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();

    // 未记账外部对象占用目标路径或待删除目录含未记账内容 fail-closed。
    let mut external_reused_dirs: Vec<String> = Vec::new();
    let mut validated_dirs: Vec<PathBuf> = Vec::new();
    let mut lstat_elapsed = std::time::Duration::ZERO;
    let mut lstat_count = 0u64;
    let mut external_elapsed = std::time::Duration::ZERO;
    let mut directory_elapsed = std::time::Duration::ZERO;
    let mut directory_calls = 0u64;
    let mut directory_entries = 0u64;
    let mut object_check_elapsed = std::time::Duration::ZERO;
    for (physical, object) in &desired.objects {
        let path = Path::new(physical);
        let observation_started = std::time::Instant::now();
        let observed = path_lstat(path);
        lstat_elapsed += observation_started.elapsed();
        lstat_count += 1;
        if let Some(meta) = observed {
            if !managed_paths.contains(physical) && !kept_paths.contains(physical) {
                let is_existing_dir = meta.is_dir() && !meta.file_type().is_symlink();
                // 目录容器（例如 remove 后保留的实例根/父目录）不是被覆盖对象；
                // 未记账既有目录仅在其属性已与 Desired 一致（或为实例根 "/"）时
                // 可复用，否则 fail-closed，避免改写外部目录的 mode/uid/gid。
                if !(object.kind == "dir"
                    && is_existing_dir
                    && (object.relative == "/" || attrs_match_meta(&meta, object)))
                {
                    return Err(occupied(
                        physical,
                        format!(
                            "恢复目标路径存在未记账外部对象，拒绝覆盖: {} (desired kind={})",
                            physical, object.kind
                        ),
                    ));
                }
                let external_started = std::time::Instant::now();
                if !crate::ownership::is_external_dir(db, physical)? {
                    external_reused_dirs.push(physical.clone());
                }
                external_elapsed += external_started.elapsed();
            }
            if meta.is_dir() && !meta.file_type().is_symlink() && object.kind != "dir" {
                // 目录将被文件/链接替换：不得包含未记账内容。
                if !validated_dirs.iter().any(|dir| path.starts_with(dir)) {
                    let validation_started = std::time::Instant::now();
                    directory_entries += check_dir_removable(path, physical, &managed_paths, &desired.objects)?;
                    directory_elapsed += validation_started.elapsed();
                    directory_calls += 1;
                    validated_dirs.push(path.to_path_buf());
                }
            }
        }
    }
    let mut removals: Vec<String> = Vec::new();
    for physical in &managed_paths {
        if desired.objects.contains_key(physical) {
            continue;
        }
        let path = Path::new(physical);
        let observation_started = std::time::Instant::now();
        let observed = path_lstat(path);
        lstat_elapsed += observation_started.elapsed();
        lstat_count += 1;
        let Some(meta) = observed else {
            removals.push(physical.clone());
            continue;
        };
        if physical.as_str() == root.to_string_lossy().as_ref() {
            continue;
        }
        if meta.is_dir() && !meta.file_type().is_symlink() {
            let external_started = std::time::Instant::now();
            if crate::ownership::is_external_dir(db, physical)? {
                // 标记的外部/未记账既有目录不纳入删除。
                external_elapsed += external_started.elapsed();
                continue;
            }
            external_elapsed += external_started.elapsed();
            if !validated_dirs.iter().any(|dir| path.starts_with(dir)) {
                let validation_started = std::time::Instant::now();
                directory_entries += check_dir_removable(path, physical, &managed_paths, &desired.objects)?;
                directory_elapsed += validation_started.elapsed();
                directory_calls += 1;
                validated_dirs.push(path.to_path_buf());
            }
        }
        removals.push(physical.clone());
    }
    let mut writes = Vec::new();
    for (physical, object) in &desired.objects {
        let path = Path::new(physical);
        let guard_path = guard.check_target(physical)?;
        let _ = guard_path;
        let write_started = std::time::Instant::now();
        if object_needs_write(path, object)? {
            writes.push(object.clone());
        }
        object_check_elapsed += write_started.elapsed();
    }

    crate::info!(
        "Undo 计划路径观测: lstat={} 次/{:.3}s, external-dirs={:.3}s, 目录校验={} 次/{} 项/{:.3}s, 写入检查={:.3}s",
        lstat_count,
        lstat_elapsed.as_secs_f64(),
        external_elapsed.as_secs_f64(),
        directory_calls,
        directory_entries,
        directory_elapsed.as_secs_f64(),
        object_check_elapsed.as_secs_f64()
    );
    // 受影响实例集合（用于 plan actions 与 prepare/recovery）。
    let affected_started = std::time::Instant::now();
    let mut affected = BTreeSet::new();
    for id in current_state.packages.keys() {
        if !desired.state.packages.contains_key(id) {
            affected.insert(id.clone());
        } else {
            let actual_ledger = db.files_db(id)?;
            let desired_ledger = desired.ledgers.get(id);
            let changed = desired_ledger.is_none_or(|ledger| {
                normalized_ledger(ledger) != normalized_ledger(&actual_ledger)
            });
            if changed {
                affected.insert(id.clone());
            }
        }
    }
    for id in desired.state.packages.keys() {
        if !current_state.packages.contains_key(id) {
            affected.insert(id.clone());
        }
    }
    // 即使实例账本一致，只要其有效 owner 的路径被写入/删除也纳入 affected。
    for object in &writes {
        affected.insert(object.owner.clone());
    }
    for path in &removals {
        if let Some(owners) = ledger_owners.get(path) {
            affected.extend(owners.iter().cloned());
        }
    }

    crate::info!("Undo 受影响实例计算耗时 {:.3}s", affected_started.elapsed().as_secs_f64());
    let plan_json_started = std::time::Instant::now();
    let plan = build_plan_value(
        db,
        nodes,
        selection,
        &target_id,
        &active_chain,
        &new_active_chain,
        &current_state,
        &desired,
        &writes,
        &removals,
        &affected,
        &authorization,
        &ledger_owners,
    )?;
    crate::info!("Undo Plan JSON 生成耗时 {:.3}s", plan_json_started.elapsed().as_secs_f64());
    crate::info!("Undo 删除/恢复计划构建耗时 {:.3}s", plan_started.elapsed().as_secs_f64());
    Ok(Transition {
        current_state,
        desired,
        authorization,
        target_id,
        active_chain,
        new_active_chain,
        index,
        plan,
        wires: writes,
        removals,
        affected_instances: affected.into_iter().collect(),
        external_reused_dirs,
    })
}

pub(super) fn check_dir_removable(
    path: &Path,
    physical: &str,
    managed_paths: &BTreeSet<String>,
    desired_objects: &BTreeMap<String, DesiredObject>,
) -> Result<u64> {
    let mut entries_count = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current).map_err(|e| {
            XpkgError::io_categorized("E_TRANSITION_FAILED", "transition", &e, format!("无法读取目录 {}: {}", current.display(), e))
        })? {
            let entry = entry.map_err(|e| XpkgError::from_io_error("E_TRANSITION_FAILED", "transition", &e))?;
            let child = entry.path();
            let child_text = child.to_string_lossy().to_string();
            entries_count += 1;
            if desired_objects.contains_key(&child_text) {
                continue;
            }
            if !managed_paths.contains(&child_text) {
                return Err(occupied(
                    physical,
                    format!(
                        "待删除/替换目录包含未记账外部对象，拒绝操作: {}",
                        child_text
                    ),
                ));
            }
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                stack.push(child);
            }
        }
    }
    Ok(entries_count)
}

pub(super) fn normalized_ledger(ledger: &Value) -> Value {
    let mut value = ledger.clone();
    if let Some(object) = value.as_object_mut() {
        object.remove("operation_id");
        object.remove("ledger_sha256");
    }
    value
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_plan_value(
    db: &StateDb,
    _nodes: &[ChainNode],
    _selection: &ChainSelection,
    target_id: &str,
    active_chain: &[String],
    new_active_chain: &[String],
    current_state: &State,
    desired: &Desired,
    writes: &[DesiredObject],
    removals: &[String],
    affected: &BTreeSet<String>,
    authorization: &Authorization,
    removal_owners: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Plan> {
    let root = db.install_root().to_string_lossy().to_string();
    let revision = db.revision()?;
    let state_sha256 = db.state_sha256()?;
    let platform: Platform = crate::deployment_plan::current_platform()?;
    let plan_id = compute_transition_plan_id(
        &root,
        revision,
        &state_sha256,
        target_id,
        active_chain,
        new_active_chain,
        &platform,
    )?;

    let mut actions = Vec::new();
    let mut assigned_entries: BTreeSet<String> = BTreeSet::new();
    let mut assigned_dirs: BTreeSet<String> = BTreeSet::new();
    let mut assigned_removes: BTreeSet<String> = BTreeSet::new();
    let write_paths: BTreeSet<String> = writes.iter().map(|object| object.physical.clone()).collect();
    let mut ordered_affected: Vec<&String> = affected.iter().collect();
    ordered_affected.sort_by_key(|id| {
        desired
            .instances
            .get(*id)
            .map(|def| (0u8, def.base_seq, def.order_index))
            .unwrap_or((1u8, u64::MAX, usize::MAX))
    });
    for id in ordered_affected {
        let desired_instance = desired.instances.get(id);
        let current_info = current_state.packages.get(id);
        let info = desired_instance.map(|def| &def.pkg_info).or(current_info);
        let Some(info) = info else {
            continue;
        };
        let spec = desired_instance.map(|def| &def.spec);
        let name = spec.map(|s| s.name.clone()).unwrap_or_else(|| info.name.clone());
        let version = spec.map(|s| s.version.clone()).unwrap_or_else(|| info.version.clone());
        let build_id = spec.map(|s| s.build_id.clone()).unwrap_or_else(|| info.build_id.clone());
        let strategy = info.strategy.clone();
        let logical_prefix = desired_instance
            .map(|def| def.logical_prefix.clone())
            .unwrap_or_else(|| {
                current_state
                    .packages
                    .get(id)
                    .and_then(|_| db.files_db(id).ok())
                    .and_then(|ledger| ledger["logical_prefix"].as_str().map(str::to_string))
                    .unwrap_or_else(|| "/".to_string())
            });
        let physical_prefix = desired_instance
            .map(|def| def.physical_prefix.clone())
            .unwrap_or_else(|| {
                crate::profile::physical_prefix(db.install_root(), &logical_prefix)
                    .map(|path| path.to_string_lossy().to_string())
                    .unwrap_or_else(|_| root.clone())
            });
        let mut entries = Vec::new();
        for object in desired.objects.values() {
            if object.owner != *id {
                continue;
            }
            if !write_paths.contains(&object.physical) {
                continue;
            }
            if !matches!(object.kind.as_str(), "file" | "link") {
                continue;
            }
            if !assigned_entries.insert(object.physical.clone()) {
                continue;
            }
            entries.push(PlanEntry {
                path: object.relative.clone(),
                physical: object.physical.clone(),
                kind: object.kind.clone(),
                mode: object.mode,
                uid: object.uid,
                gid: object.gid,
                sha256_final: (object.kind == "file").then(|| object.sha256.clone()),
                size_final: (object.kind == "file").then_some(object.size),
                mtime: object.mtime,
                substitute: object
                    .content
                    .as_ref()
                    .map(|content| content.substitute)
                    .unwrap_or(false),
                target: object.target.clone(),
            });
        }
        let mut directories = Vec::new();
        for object in desired.objects.values() {
            if object.owner != *id || object.kind != "dir" {
                continue;
            }
            if !writes.iter().any(|write| write.physical == object.physical) {
                continue;
            }
            if !assigned_dirs.insert(object.physical.clone()) {
                continue;
            }
            directories.push(PlanDirectory {
                physical: object.physical.clone(),
                mode: object.mode,
                uid: object.uid,
                gid: object.gid,
                empty: false,
            });
        }
        let mut remove = Vec::new();
        for path in removals {
            if assigned_removes.contains(path) {
                continue;
            }
            let belongs = removal_owners
                .get(path)
                .is_some_and(|owners| owners.contains(id));
            if belongs {
                assigned_removes.insert(path.clone());
                remove.push(path.clone());
            }
        }
        if entries.is_empty() && directories.is_empty() && remove.is_empty() {
            continue;
        }
        let dependencies = info
            .dependencies
            .iter()
            .map(|(target, dependency)| {
                (
                    target.clone(),
                    DependencyRef {
                        name: dependency.name.clone(),
                        range: dependency.range.clone(),
                    },
                )
            })
            .collect();
        actions.push(PlanAction {
            instance_id: id.clone(),
            name,
            version,
            codename: info.codename.clone(),
            description: info.description.clone(),
            license: info.license.clone(),
            maintainer: info.maintainer.clone(),
            source_provenance: info.source_provenance.clone(),
            build_id,
            build_environment_sha256: desired_instance
                .and_then(|def| def.spec.build_environment_sha256.clone()),
            action: "restore".to_string(),
            reason: "explicit".to_string(),
            strategy,
            logical_prefix,
            physical_prefix,
            install_fingerprint: None,
            preconditions: ActionPreconditions {
                instance_present: current_state.packages.contains_key(id),
                instance_state_sha256: None,
                paths: Vec::new(),
            },
            dependencies,
            entries,
            directories,
            remove,
            keep: Vec::new(),
            conffiles: Vec::new(),
            hooks: Vec::new(),
        });
    }
    // 任何尚未归属到 action 的 remove 路径并入首个 action（保持 Plan 不自相矛盾）。
    let leftover: Vec<String> = removals
        .iter()
        .filter(|path| !assigned_removes.contains(*path))
        .cloned()
        .collect();
    if !leftover.is_empty() {
        if let Some(action) = actions.first_mut() {
            action.remove.extend(leftover);
        } else if let Some(id) = affected.iter().next() {
            let info = current_state
                .packages
                .get(id)
                .cloned()
                .or_else(|| desired.state.packages.get(id).cloned())
                .ok_or_else(|| unresolved("无法构建 remove action".to_string()))?;
            let logical_prefix = db
                .files_db(id)
                .ok()
                .and_then(|ledger| ledger["logical_prefix"].as_str().map(str::to_string))
                .unwrap_or_else(|| "/".to_string());
            let physical_prefix = crate::profile::physical_prefix(db.install_root(), &logical_prefix)
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_else(|_| root.clone());
            actions.push(PlanAction {
                instance_id: id.clone(),
                name: info.name.clone(),
                version: info.version.clone(),
                codename: info.codename.clone(),
                description: info.description.clone(),
                license: info.license.clone(),
                maintainer: info.maintainer.clone(),
                source_provenance: info.source_provenance.clone(),
                build_id: info.build_id.clone(),
                build_environment_sha256: desired
                    .instances
                    .get(id)
                    .and_then(|def| def.spec.build_environment_sha256.clone()),
                action: "restore".to_string(),
                reason: "explicit".to_string(),
                strategy: info.strategy.clone(),
                logical_prefix,
                physical_prefix,
                install_fingerprint: None,
                preconditions: ActionPreconditions {
                    instance_present: current_state.packages.contains_key(id),
                    instance_state_sha256: None,
                    paths: Vec::new(),
                },
                dependencies: info
                    .dependencies
                    .iter()
                    .map(|(target, dependency)| {
                        (
                            target.clone(),
                            DependencyRef {
                                name: dependency.name.clone(),
                                range: dependency.range.clone(),
                            },
                        )
                    })
                    .collect(),
                entries: Vec::new(),
                directories: Vec::new(),
                remove: leftover,
                keep: Vec::new(),
                conffiles: Vec::new(),
                hooks: Vec::new(),
            });
        }
    }
    let notices = if desired.catalog_touched || current_state.release != desired.state.release {
        vec![crate::deployment_plan::Notice {
            level: "info".to_string(),
            code: "METADATA_REBUILD".to_string(),
            message: format!(
                "UNDO 目标 {}：从 Action Chain 全量重算元数据 (authorization_source={})",
                target_id, authorization.source
            ),
        }]
    } else {
        Vec::new()
    };
    let mut plan = Plan {
        spec: xpkg::SPEC_VERSION.to_string(),
        kind: "plan".to_string(),
        command: "undo".to_string(),
        plan_id,
        derived_from_created_at: None,
        tool_version: env!("CARGO_PKG_VERSION").to_string(),
        contract: None,
        deployment_id: None,
        media: None,
        target: None,
        source_operate_id: Some(target_id.to_string()),
        install_root: root,
        platform,
        preconditions: Preconditions {
            state_revision: revision,
            state_sha256,
            paths: Vec::new(),
        },
        actions,
        environment_bindings: {
            let mut ids: BTreeSet<String> = BTreeSet::new();
            for (id, current) in &current_state.environment_bindings {
                if desired.state.environment_bindings.get(id) != Some(current) {
                    ids.insert(id.clone());
                }
            }
            for id in desired.state.environment_bindings.keys() {
                if !current_state.environment_bindings.contains_key(id) {
                    ids.insert(id.clone());
                }
            }
            json!(ids
                .into_iter()
                .map(|id| json!({"instance_id": id, "action": "restore_binding"}))
                .collect::<Vec<_>>())
        },
        hooks: Vec::new(),
        notices,
        plan_digest: String::new(),
    };
    plan.recompute_digest()?;
    plan.validate()?;
    Ok(plan)
}

pub(super) fn compute_transition_plan_id(
    install_root: &str,
    revision: u64,
    state_sha256: &str,
    target_id: &str,
    active_chain: &[String],
    new_active_chain: &[String],
    platform: &Platform,
) -> Result<String> {
    let platform = serde_json::to_value(platform)
        .map_err(|e| XpkgError::io_categorized("E_TRANSITION_FAILED", "transition", &e, format!("platform 序列化失败: {}", e)))?;
    let value = json!({
        "command": "undo",
        "install_root": install_root,
        "state_revision": revision,
        "state_sha256": state_sha256,
        "platform": platform,
        "target_base_operate_id": target_id,
        "active_chain": active_chain,
        "new_active_chain": new_active_chain,
    });
    Ok(xpkg::sha256_bytes(value.to_string().as_bytes()))
}
