//! Desired 状态重算：从链节点材料物化文件内容/元数据并合并各实例期望。
//!
//! 依赖方向：desired → chain → mod。

use super::*;
use super::chain::*;
use std::io::Read;

fn validate_replay_size(size: u64) -> Result<()> {
    if size > crate::xpkg::MAX_REPLAY_MEMBER_SIZE {
        return crate::xpkg::err_categorized(
            "E_XPKG_INVALID",
            "invalid_document",
            "重放成员实际读取大小超过 1 GiB 限制".to_string(),
        );
    }
    Ok(())
}

fn validate_staged_digest(spec: &ContentSpec, actual: &str) -> Result<()> {
    if let Some(expected) = &spec.expected_staged_sha {
        if expected != actual {
            return Err(corrupt(format!(
                "重放包成员 staged 摘要不符: {}:{}",
                spec.instance_id, spec.member
            )));
        }
    }
    Ok(())
}

fn validate_final_digest(spec: &ContentSpec, actual: &str) -> Result<()> {
    if let Some(expected) = &spec.expected_final_sha {
        if expected != actual {
            return Err(corrupt(format!(
                "重放包成员逻辑摘要不符: {}:{}",
                spec.instance_id, spec.member
            )));
        }
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct ArchiveCache {
    archives: BTreeMap<PathBuf, zip::ZipArchive<std::fs::File>>,
}

impl ArchiveCache {
    fn with_member<T>(
        &mut self,
        package: &Path,
        member: &str,
        consume: impl FnOnce(&mut dyn Read) -> Result<T>,
    ) -> Result<T> {
        if !self.archives.contains_key(package) {
            self.archives.insert(
                package.to_path_buf(),
                crate::xpkg::open_validated_archive(package)?,
            );
        }
        let archive = self.archives.get_mut(package).expect("archive inserted above");
        let mut entry = archive.by_name(member).map_err(|_| {
            XpkgError::new_categorized(
                "E_XPKG_INVALID",
                "invalid_document",
                format!("包内缺少 {}: {}", member, package.display()),
            )
        })?;
        consume(&mut entry)
    }
}

pub(super) fn inspect_content(
    spec: &ContentSpec,
    archives: &mut ArchiveCache,
) -> Result<(u64, String)> {
    let inspected = archives.with_member(
        &spec.package_path,
        &spec.member,
        |reader| {
            let mut total = 0;
            crate::xpkg::inspect_stream(
                reader,
                crate::xpkg::MAX_REPLAY_MEMBER_SIZE,
                &mut total,
                false,
            )
        },
    )?;
    validate_staged_digest(spec, &inspected.sha256)?;
    if !spec.substitute {
        validate_final_digest(spec, &inspected.sha256)?;
        return Ok((inspected.size, inspected.sha256));
    }

    let logical_pairs =
        crate::contract::substitution_pairs(&spec.instance_id, &spec.logical_prefix)?;
    let logical_refs: Vec<(&[u8], &[u8])> = logical_pairs
        .iter()
        .map(|(pattern, replacement)| (*pattern, replacement.as_slice()))
        .collect();
    let logical = archives.with_member(
        &spec.package_path,
        &spec.member,
        |reader| {
            crate::xpkg::replace_stream(
                reader,
                &mut std::io::sink(),
                &logical_refs,
            )
        },
    )?;
    validate_replay_size(logical.written)?;
    validate_final_digest(spec, &logical.sha256)?;

    let physical_pairs =
        crate::contract::substitution_pairs(&spec.instance_id, &spec.physical_prefix)?;
    let physical_refs: Vec<(&[u8], &[u8])> = physical_pairs
        .iter()
        .map(|(pattern, replacement)| (*pattern, replacement.as_slice()))
        .collect();
    let physical = archives.with_member(
        &spec.package_path,
        &spec.member,
        |reader| {
            crate::xpkg::replace_stream(
                reader,
                &mut std::io::sink(),
                &physical_refs,
            )
        },
    )?;
    validate_replay_size(physical.written)?;
    Ok((physical.written, physical.sha256))
}

pub(super) fn materialize_content_to_writer<W: std::io::Write>(
    spec: &ContentSpec,
    archives: &mut ArchiveCache,
    writer: &mut W,
) -> Result<(u64, String)> {
    if !spec.substitute {
        let (size, sha256) = archives.with_member(
            &spec.package_path,
            &spec.member,
            |reader| {
                crate::xpkg::copy_stream_limited(
                    reader,
                    writer,
                    crate::xpkg::MAX_REPLAY_MEMBER_SIZE,
                )
            },
        )?;
        validate_staged_digest(spec, &sha256)?;
        validate_final_digest(spec, &sha256)?;
        return Ok((size, sha256));
    }

    let physical_pairs =
        crate::contract::substitution_pairs(&spec.instance_id, &spec.physical_prefix)?;
    let physical_refs: Vec<(&[u8], &[u8])> = physical_pairs
        .iter()
        .map(|(pattern, replacement)| (*pattern, replacement.as_slice()))
        .collect();
    let physical = archives.with_member(
        &spec.package_path,
        &spec.member,
        |reader| {
            crate::xpkg::replace_stream(
                reader,
                writer,
                &physical_refs,
            )
        },
    )?;
    validate_replay_size(physical.written)?;
    Ok((physical.written, physical.sha256))
}

pub(super) fn apply_install_metadata(
    state: &mut State,
    material: &InstallMaterial,
    strategies: &BTreeMap<String, String>,
    update_release_profile: bool,
) -> Result<()> {
    if !update_release_profile {
        return Ok(());
    }
    let Some(release) = material
        .lock_json
        .get("release")
        .filter(|value| value.is_object())
    else {
        return Ok(());
    };
    state.release = Some(release.clone());
    let profile = &material.profile_json;
    state.profile = Some(json!({
        "name": material.contract.profile.name,
        "sha256": material.contract.profile.sha256,
        "rootdir": profile["rootdir"].as_str().unwrap_or("/"),
        "default_strategy": profile["default_strategy"].as_str().unwrap_or("tar"),
    }));
    for id in strategies.keys() {
        if let Some(package) = material
            .contract
            .packages
            .iter()
            .find(|package| &package.instance_id == id)
        {
            state.baseline.insert(id.clone(), package.version.clone());
        }
    }
    let key = format!(
        "{}:{}:{}",
        release["name"].as_str().unwrap_or(""),
        release["version"].as_str().unwrap_or(""),
        release["codename"].as_str().unwrap_or("")
    );
    if key != "::" {
        let entry = state.strategy_history.entry(key).or_default();
        for (id, strategy) in strategies {
            entry.insert(id.clone(), strategy.clone());
        }
    }
    Ok(())
}

/// 纯函数 `fold_state(L2)`：从 L2 块栈重算逻辑布局，不读旧 State、不做实时环境 probe。
pub(super) fn fold_l2_desired(
    db: &StateDb,
    blocks: &[crate::command_stream::L2Block],
    include_objects: bool,
) -> Result<Desired> {
    let mut nodes = Vec::with_capacity(blocks.len());
    for block in blocks {
        if !matches!(block.kind.as_str(), "install" | "remove") {
            return Err(corrupt(format!(
                "L2 块 kind 非法: {}",
                block.kind
            )));
        }
        nodes.push(ChainNode::from_l2_block(db, block)?);
    }
    for pair in nodes.windows(2) {
        if pair[1].seq <= pair[0].seq {
            return Err(corrupt(format!(
                "L2 块 origin_cmd_seq 未严格递增: {} -> {}",
                pair[0].seq, pair[1].seq
            )));
        }
    }
    let active: Vec<usize> = (0..nodes.len()).collect();
    recompute_desired_impl(db, &nodes, &active, include_objects, true)
}

fn recompute_desired_impl(
    db: &StateDb,
    nodes: &[ChainNode],
    active: &[usize],
    include_objects: bool,
    pure_l2: bool,
) -> Result<Desired> {
    let install_root = db.install_root().to_path_buf();
    let mut defs: BTreeMap<String, DesiredInstance> = BTreeMap::new();
    let mut metadata_state = State::default();
    let mut catalog: BTreeMap<String, Value> = BTreeMap::new();
    let mut catalog_touched = false;
    let mut bindings: BTreeMap<String, Value> = BTreeMap::new();
    let mut archives = ArchiveCache::default();

    for &node_index in active {
        let node = &nodes[node_index];
        if node.is_undo || node.lightweight_noop {
            continue;
        }
        if node.plan_command == "install" {
            let material = Arc::new(load_install_material(db, node)?);
            let contract = &material.contract;
            let completed: BTreeSet<String> = node.completed.iter().cloned().collect();
            let mut effective_completed = Vec::new();
            for package in &contract.packages {
                if completed.contains(&package.instance_id) {
                    effective_completed.push(package.instance_id.clone());
                }
            }
            if !node.has_effect && effective_completed.is_empty() {
                // metadata-only base：不改变实例集合，仅贡献元数据材料。
            }
            let mut new_defs = Vec::new();
            for (pkg_index, package) in contract.packages.iter().enumerate() {
                if !completed.contains(&package.instance_id) {
                    continue;
                }
                let pkg_info = material
                    .state_after
                    .packages
                    .get(&package.instance_id)
                    .cloned()
                    .ok_or_else(|| {
                        corrupt(format!(
                            "操作 {} 的 state.after 缺少已安装实例 {}",
                            node.id, package.instance_id
                        ))
                    })?;
                let logical_prefix = package.logical_prefix.clone();
                let physical_prefix = crate::profile::physical_prefix(
                    &install_root,
                    &logical_prefix,
                )?
                .to_string_lossy()
                .to_string();
                let entries: Vec<crate::contract::Entry> = contract
                    .entries
                    .iter()
                    .filter(|entry| entry.instance_id == package.instance_id)
                    .cloned()
                    .collect();
                let directories: Vec<Directory> = contract
                    .directories
                    .iter()
                    .filter(|directory| directory.instance_id == package.instance_id)
                    .cloned()
                    .collect();
                let conffiles: Vec<String> = contract
                    .conffiles
                    .iter()
                    .filter(|item| item.instance_id == package.instance_id)
                    .map(|item| item.path.clone())
                    .collect();
                let hooks: Vec<HookSpec> = contract
                    .hooks
                    .iter()
                    .filter(|hook| hook.instance_id == package.instance_id)
                    .cloned()
                    .collect();
                new_defs.push((
                    package.instance_id.clone(),
                    DesiredInstance {
                        instance_id: package.instance_id.clone(),
                        spec: package.clone(),
                        pkg_info,
                        base_seq: node.seq,
                        order_index: pkg_index,
                        logical_prefix,
                        physical_prefix,
                        entries,
                        directories,
                        conffiles,
                        hooks,
                        material: material.clone(),
                        node_dir: node.dir.clone(),
                    },
                ));
            }
            for (id, def) in new_defs {
                defs.insert(id, def);
            }
            // 元数据 fold：release/profile/catalog/strategy_history。
            // 与原 apply_media_metadata_fields 一致：该 base 介质 Contract 的
            // 全部 package 都写入本 release key（含 skip/metadata-only）。
            let mut node_strategies: BTreeMap<String, String> = BTreeMap::new();
            for package in &material.contract.packages {
                if material
                    .scope
                    .as_deref()
                    .is_some_and(|scope| package.instance_id != scope)
                {
                    continue;
                }
                if let Some(info) = material.state_after.packages.get(&package.instance_id) {
                    node_strategies.insert(package.instance_id.clone(), info.strategy.clone());
                } else if let Some(def) = defs.get(&package.instance_id) {
                    node_strategies
                        .insert(package.instance_id.clone(), def.pkg_info.strategy.clone());
                }
            }
            apply_install_metadata(
                &mut metadata_state,
                &material,
                &node_strategies,
                true,
            )?;
            if let Some(env) = &material.env_json {
                catalog_touched = true;
                for (key, definition) in env["environments"].as_object().into_iter().flatten() {
                    catalog.insert(key.clone(), definition.clone());
                }
            }
            // lock 的 environment_bindings 合同形态为数组：
            // 非数组形态（含旧 object）一律 fail-closed，避免规划/执行/重算不一致。
            let lock_bindings: Vec<(String, Value)> =
                match material.lock_json.get("environment_bindings") {
                    Some(Value::Array(items)) => items
                        .iter()
                        .filter_map(|binding| {
                            binding["instance_id"]
                                .as_str()
                                .map(|id| (id.to_string(), binding.clone()))
                        })
                        .collect(),
                    Some(Value::Null) | None => Vec::new(),
                    Some(_) => {
                        return Err(corrupt(format!(
                            "归档 lock environment_bindings 必须是数组: {}",
                            node.dir.display()
                        )))
                    }
                };
            if !lock_bindings.is_empty() {
                catalog_touched = true;
                // 单实例 install 节点只贡献目标 action 闭包所需绑定；
                // 全量安装（scope=None）保留全部 lock 绑定。
                let node_plan = load_plan_from_value(&node.plan)?;
                let scoped = crate::deployment_plan::scoped_environment_bindings(
                    &node_plan,
                    material.scope.as_deref(),
                );
                let allowed_bindings: BTreeSet<String> = scoped
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(id, _)| id.clone())
                    .collect();
                for (id, binding) in lock_bindings {
                    if allowed_bindings.contains(&id) {
                        bindings.insert(id, binding);
                    }
                }
                let _ = material.contract.deployment_id.clone();
            }

        } else if node.plan_command == "remove" {
            let targets: BTreeSet<String> = if pure_l2 {
                node.frozen_targets
                    .clone()
                    .unwrap_or_default()
                    .into_iter()
                    .collect()
            } else {
                let material = load_remove_material(node)?;
                match &node.frozen_targets {
                    Some(frozen) => frozen.iter().cloned().collect(),
                    None => material.targets,
                }
            };
            let mut removed_dependencies = BTreeSet::new();
            for id in &targets {
                if let Some(def) = defs.remove(id) {
                    for dep in def.pkg_info.dependencies.keys() {
                        removed_dependencies.insert(dep.clone());
                    }
                }
            }
            let remaining_references: BTreeSet<String> = defs
                .values()
                .flat_map(|def| def.pkg_info.dependencies.keys().cloned())
                .collect();
            let removed_scopes: BTreeSet<String> = targets
                .iter()
                .filter_map(|id| xpkg::instance_scope(id).map(str::to_string))
                .collect();
            bindings.retain(|id, _| {
                // 仍被任何剩余实例引用的绑定必须保留（含同 scope 多实例共享）。
                if remaining_references.contains(id) {
                    return true;
                }
                let scope_removed = xpkg::instance_scope(id)
                    .is_some_and(|scope| removed_scopes.contains(scope));
                !(removed_dependencies.contains(id) || scope_removed)
            });
            for history in metadata_state.strategy_history.values_mut() {
                for id in &targets {
                    history.remove(id);
                }
            }
            metadata_state
                .strategy_history
                .retain(|_, entries| !entries.is_empty());
        }
    }

    // 重新构建 packages 状态（按 defs），清理 metadata_state 之前可能存在的旧 packages。
    metadata_state.packages.clear();
    let ordered_defs: Vec<DesiredInstance> = {
        let mut values: Vec<DesiredInstance> = defs.values().cloned().collect();
        values.sort_by_key(|def| (def.base_seq, def.order_index));
        values
    };
    for def in &ordered_defs {
        let mut info = def.pkg_info.clone();
        info.name = def.spec.name.clone();
        info.version = def.spec.version.clone();
        info.build_id = def.spec.build_id.clone();
        if !["tar", "deb"].contains(&info.strategy.as_str()) {
            info.strategy = def.spec.strategy.clone();
        }
        info.sha256 = Some(def.spec.sha256.clone());
        info.operation_id = def
            .node_dir
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .filter(|name| !name.is_empty() && name != ".xpn");
        info.ledger_sha256 = None;
        info.status = Some(crate::state::PackageStatus::Installed);
        metadata_state
            .packages
            .insert(def.instance_id.clone(), info);
    }
    // strategy_history 按最终 active 实例清理；保留各 release key 的策略记录。
    for history in metadata_state.strategy_history.values_mut() {
        history.retain(|id, _| defs.contains_key(id));
    }
    metadata_state
        .strategy_history
        .retain(|_, entries| !entries.is_empty());
    if pure_l2 {
        let mut logical_bindings = BTreeMap::new();
        for (id, mut binding) in bindings {
            if let Some(object) = binding.as_object_mut() {
                object.remove("detected_version");
            }
            logical_bindings.insert(id, binding);
        }
        metadata_state.environment_bindings = logical_bindings;
    } else {
        let current_bindings = db.load().map(|state| state.environment_bindings).unwrap_or_default();
        let mut probed_bindings = BTreeMap::new();
        for (id, mut binding) in bindings {
            match crate::install::probe_system_binding(&binding, &catalog) {
                Ok(Some(version)) => {
                    binding["detected_version"] = json!(version);
                }
                Ok(None) => {
                    if let Some(object) = binding.as_object_mut() {
                        object.remove("detected_version");
                    }
                }
                Err(error) => {
                    // 仅对本次重算中新增/变更的绑定执行探测校验；未变更的既有绑定
                    // 保留当前状态值（例如其环境根在外部被移走，不阻断无关 UNDO）。
                    let unchanged = current_bindings.get(&id).is_some_and(|current| {
                        let mut left = current.clone();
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
                        if let Some(current) = current_bindings.get(&id) {
                            binding = current.clone();
                        }
                    } else {
                        return Err(XpkgError::io_categorized("E_TRANSITION_FAILED", "transition", &error, format!("撤销系统绑定冲突: {}", error)));
                    }
                }
            }
            probed_bindings.insert(id, binding);
        }
        metadata_state.environment_bindings = probed_bindings;
    }
    crate::install::recompute_broken(&mut metadata_state);

    if !include_objects {
        return Ok(Desired {
            state: metadata_state,
            objects: BTreeMap::new(),
            ledgers: BTreeMap::new(),
            hooks: BTreeMap::new(),
            hook_dirs: BTreeSet::new(),
            catalog,
            catalog_touched,
            instances: BTreeMap::new(),
        });
    }

    // 构建全局 Desired 对象与每实例账本。
    let mut objects: BTreeMap<String, DesiredObject> = BTreeMap::new();
    let mut own_files: BTreeMap<(String, String), Value> = BTreeMap::new();
    let mut own_links: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut own_dirs: BTreeMap<(String, String), (u32, u32, u32)> = BTreeMap::new();
    let mut conffile_paths: BTreeSet<String> = BTreeSet::new();
    for def in &ordered_defs {
        for path in &def.conffiles {
            if let Ok(physical) = crate::profile::physical_path(
                &install_root,
                &def.logical_prefix,
                path,
            ) {
                conffile_paths.insert(physical.to_string_lossy().to_string());
            }
        }
    }
    for (index, def) in ordered_defs.iter().enumerate() {
        crate::info!(
            "目标重算 [{}/{}] {} ({} 个条目)",
            index + 1,
            ordered_defs.len(),
            def.instance_id,
            def.entries.len()
        );
        let material = &def.material;
        for entry in &def.entries {
            let physical = crate::profile::physical_path(
                &install_root,
                &def.logical_prefix,
                &entry.path,
            )?
            .to_string_lossy()
            .to_string();
            match entry.kind.as_str() {
                "file" => {
                    let source = entry.source.as_ref().ok_or_else(|| {
                        corrupt(format!(
                            "归档 Contract 条目缺少 source: {}:{}",
                            def.instance_id, entry.path
                        ))
                    })?;
                    let package_material = material
                        .packages
                        .get(&def.instance_id)
                        .or_else(|| {
                            material
                                .packages_by_name
                                .get(&source.package)
                                .and_then(|id| material.packages.get(id))
                        })
                        .ok_or_else(|| {
                            missing(format!(
                                "重放缺少包材料引用: {}:{}",
                                def.instance_id, entry.path
                            ))
                        })?;
                    let content = ContentSpec {
                        instance_id: def.instance_id.clone(),
                        package_path: package_material.path.clone(),
                        member: source.member.clone(),
                        substitute: entry.substitute,
                        logical_prefix: def.logical_prefix.clone(),
                        physical_prefix: def.physical_prefix.clone(),
                        expected_staged_sha: entry.sha256_staged.clone(),
                        expected_final_sha: entry.sha256_final.clone(),
                    };
                    let (size, final_sha) = inspect_content(&content, &mut archives)?;
                    own_files.insert(
                        (def.instance_id.clone(), entry.path.clone()),
                        json!({
                            "sha256": final_sha,
                            "size": size,
                            "mode": entry.mode,
                            "uid": entry.uid,
                            "gid": entry.gid,
                            "mtime": entry.mtime,
                            "kind": "file",
                        }),
                    );
                    objects.insert(
                        physical.clone(),
                        DesiredObject {
                            physical,
                            kind: "file".to_string(),
                            sha256: final_sha,
                            size,
                            mode: entry.mode,
                            uid: entry.uid,
                            gid: entry.gid,
                            mtime: entry.mtime,
                            target: None,
                            content: Some(content),
                            owner: def.instance_id.clone(),
                            relative: entry.path.clone(),
                        },
                    );
                }
                "link" => {
                    let target = entry.target.clone().ok_or_else(|| {
                        corrupt(format!(
                            "归档 Contract 链接缺少 target: {}:{}",
                            def.instance_id, entry.path
                        ))
                    })?;
                    own_links.insert(
                        (def.instance_id.clone(), entry.path.clone()),
                        target.clone(),
                    );
                    objects.insert(
                        physical.clone(),
                        DesiredObject {
                            physical,
                            kind: "link".to_string(),
                            sha256: sha256_text(&target),
                            size: target.len() as u64,
                            mode: entry.mode,
                            uid: entry.uid,
                            gid: entry.gid,
                            mtime: entry.mtime,
                            target: Some(target),
                            content: None,
                            owner: def.instance_id.clone(),
                            relative: entry.path.clone(),
                        },
                    );
                }
                "dir" => {
                    objects.insert(
                        physical.clone(),
                        DesiredObject {
                            physical,
                            kind: "dir".to_string(),
                            sha256: EMPTY_SHA256.to_string(),
                            size: 0,
                            mode: entry.mode,
                            uid: entry.uid,
                            gid: entry.gid,
                            mtime: 0,
                            target: None,
                            content: None,
                            owner: def.instance_id.clone(),
                            relative: entry.path.clone(),
                        },
                    );
                }
                other => {
                    return Err(corrupt(format!(
                        "归档 Contract 条目 kind 非法: {}",
                        other
                    )))
                }
            }
        }
        for directory in &def.directories {
            let is_root = directory.path.is_empty() || directory.path == "/";
            let relative = if is_root {
                "/".to_string()
            } else {
                directory.path.clone()
            };
            let physical = if is_root {
                PathBuf::from(&def.physical_prefix)
            } else {
                crate::profile::physical_path(
                    &install_root,
                    &def.logical_prefix,
                    &directory.path,
                )?
            };
            let physical_text = physical.to_string_lossy().to_string();
            let (mode, uid, gid) = if is_root {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                match std::fs::symlink_metadata(&physical) {
                    Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => (
                        (meta.permissions().mode() & 0o7777) as u32,
                        meta.uid(),
                        meta.gid(),
                    ),
                    _ => (directory.mode, directory.uid, directory.gid),
                }
            } else {
                (directory.mode, directory.uid, directory.gid)
            };
            own_dirs.insert(
                (def.instance_id.clone(), relative.clone()),
                (mode, uid, gid),
            );
            objects.insert(
                physical_text.clone(),
                DesiredObject {
                    physical: physical_text,
                    kind: "dir".to_string(),
                    sha256: EMPTY_SHA256.to_string(),
                    size: 0,
                    mode,
                    uid,
                    gid,
                    mtime: 0,
                    target: None,
                    content: None,
                    owner: def.instance_id.clone(),
                    relative,
                },
            );
        }
    }

    // 每实例 ledger 必须记录该实例自身归档 Contract 声明的条目属性；
    // 全局 Desired 对象仅决定最终有效 owner/写回内容（单一有效 owner）。
    let mut ledgers = BTreeMap::new();
    for def in &ordered_defs {
        let mut files = serde_json::Map::new();
        let mut links = serde_json::Map::new();
        let mut directories = Vec::new();
        let mut directory_seen = BTreeSet::new();
        for entry in &def.entries {
            match entry.kind.as_str() {
                "file" => {
                    if let Some(meta) =
                        own_files.get(&(def.instance_id.clone(), entry.path.clone()))
                    {
                        files.insert(entry.path.clone(), meta.clone());
                    }
                }
                "link" => {
                    if let Some(target) =
                        own_links.get(&(def.instance_id.clone(), entry.path.clone()))
                    {
                        links.insert(entry.path.clone(), json!(target));
                    }
                }
                _ => {}
            }
        }
        for directory in &def.directories {
            let is_root = directory.path.is_empty() || directory.path == "/";
            let relative = if is_root {
                "/".to_string()
            } else {
                directory.path.clone()
            };
            if !directory_seen.insert(relative.clone()) {
                continue;
            }
            let (mode, uid, gid) = own_dirs
                .get(&(def.instance_id.clone(), relative.clone()))
                .copied()
                .unwrap_or((directory.mode, directory.uid, directory.gid));
            directories.push(json!({
                "path": relative,
                "mode": mode,
                "uid": uid,
                "gid": gid,
            }));
        }
        let mut conffiles = serde_json::Map::new();
        for relative in &def.conffiles {
            if let Some(meta) =
                own_files.get(&(def.instance_id.clone(), relative.clone()))
            {
                conffiles.insert(
                    relative.clone(),
                    json!({
                        "sha256_initial": meta["sha256"],
                        "sha256_current": meta["sha256"],
                        "mode": meta["mode"],
                        "uid": meta["uid"],
                        "gid": meta["gid"],
                        "state": "pristine",
                        "action_on_remove": "keep",
                    }),
                );
            }
        }
        let mut ledger = json!({
            "spec": xpkg::SPEC_VERSION,
            "type": "file-ledger",
            "instance_id": def.instance_id,
            "root": install_root.to_string_lossy(),
            "logical_prefix": def.logical_prefix,
            "physical_prefix": def.physical_prefix,
            "manager": def.pkg_info.strategy,
            "files": files,
            "links": links,
            "conffiles": conffiles,
            "directories": directories,
            "operation_id": "pending-transition",
        });
        if def.pkg_info.strategy == "deb" {
            let recover_name = format!(
                "{}.json",
                def.instance_id.replace(['/', ':', '#'], "_")
            );
            let archived_name = read_json(&def.node_dir.join("packages").join(recover_name))
                .ok()
                .and_then(|value| value["new_files"]["deb_name"].as_str().map(str::to_string));
            let deb_name = archived_name
                .or_else(|| {
                    def.material
                        .packages
                        .get(&def.instance_id)
                        .and_then(|package| crate::index::read_zxp_xpkg(&package.path).ok())
                        .map(|xpkg| crate::deb::deb_package_name(&xpkg))
                })
                .unwrap_or_else(|| crate::deb::deb_name_for_instance(&def.instance_id));
            ledger["deb_name"] = json!(deb_name);
        }
        crate::persistence::finalize_ledger_digest(&mut ledger);
        ledgers.insert(def.instance_id.clone(), ledger);
    }

    // hooks 文件目标（不执行 hooks；只物化/删除文件）。
    let mut hooks: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut hook_dirs = BTreeSet::new();
    for def in &ordered_defs {
        let dir = db.hook_dir(Path::new(&def.physical_prefix), &def.instance_id)?;
        hook_dirs.insert(dir.to_string_lossy().to_string());
        let _ = &def.material;
        for hook in &def.hooks {
            let package = def
                .material
                .packages
                .get(&def.instance_id)
                .ok_or_else(|| missing(format!("重放缺少包材料: {}", def.instance_id)))?;
            let bytes = crate::xpkg::read_archive_member(
                &package.path,
                &hook.member,
                crate::xpkg::MAX_METADATA_SIZE,
            )?;
            if xpkg::sha256_bytes(&bytes) != hook.sha256 {
                return Err(corrupt(format!(
                    "hook 成员摘要不符: {}/{}",
                    def.instance_id, hook.member
                )));
            }
            let phase = match hook.trigger.as_str() {
                "pre_stage" => "pre_install",
                "post_commit" => "post_install",
                "pre_remove" => "pre_remove",
                "post_remove" => "post_remove",
                _ => continue,
            };
            hooks.insert(dir.join(phase).to_string_lossy().to_string(), bytes);
        }
    }

    let _ = metadata_state;
    Ok(Desired {
        state: metadata_state,
        objects,
        ledgers,
        hooks,
        hook_dirs,
        catalog,
        catalog_touched,
        instances: defs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn archive_cache_reuses_one_validated_archive_per_package() {
        let directory = tempfile::tempdir().unwrap();
        let package = directory.path().join("demo.zxp");
        let file = std::fs::File::create(&package).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file(".xpn/xpkg.json", options)
            .unwrap();
        writer
            .write_all(br#"{"spec":"xpn/4","type":"xpkg","name":"demo","version":"1.0.0","codename":"dev","pkg_type":"resource"}"#)
            .unwrap();
        writer
            .start_file(".xpn/hashes.json", options)
            .unwrap();
        writer
            .write_all(br#"{"algorithm":"sha256","files":{},"links":{}}"#)
            .unwrap();
        writer.start_file("payload/share/x", options).unwrap();
        writer.write_all(b"payload").unwrap();
        writer.set_comment("zxp/4".to_string()).unwrap();
        writer.finish().unwrap();

        let mut cache = ArchiveCache::default();
        for _ in 0..2 {
            let data = cache
                .with_member(&package, "payload/share/x", |reader| {
                    let mut data = Vec::new();
                    std::io::Read::read_to_end(reader, &mut data)
                        .map_err(|error| XpkgError::from_io_error("E_XPKG_INVALID", "invalid_document", &error))?;
                    Ok(data)
                })
                .unwrap();
            assert_eq!(data, b"payload");
        }
        assert_eq!(cache.archives.len(), 1);
    }
}

