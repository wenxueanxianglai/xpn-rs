use crate::xpkg::{
    build_config_hash, check_container_comment, default_build_id, sha256_bytes, sha256_file,
    validate_release_component, Container, Result, Xpkg, XpkgError, SPEC_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IndexEntry {
    pub name: String,
    pub version: String,
    pub codename: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maintainer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_provenance: Option<crate::xpkg::SourceProvenance>,
    pub arch: String,
    #[serde(default)]
    pub build_id: String,
    #[serde(default)]
    pub build_config_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_environment_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub build_config: Value,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub dependencies: BTreeMap<String, crate::xpkg::Dependency>,
    #[serde(default)]
    pub dependency_scopes: BTreeMap<String, String>,
    #[serde(default)]
    pub prerequisites: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conffiles: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hooks: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<crate::xpkg::Target>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub directories: Vec<String>,
    pub pkg_type: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexDoc {
    pub spec: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub sources: Vec<Value>,
    pub packages: Vec<IndexEntry>,
    #[serde(default)]
    pub operation_inputs: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<Value>,
    #[serde(skip)]
    pub media_root: Option<PathBuf>,
}

impl IndexEntry {
    pub fn instance_id(&self, scope: Option<&str>) -> String {
        instance_id(scope, "package", &self.name, Some(&self.build_id))
    }
}
pub fn instance_id(
    scope: Option<&str>,
    provider: &str,
    name: &str,
    build_id: Option<&str>,
) -> String {
    let scope = scope.map(|s| format!("{}/", s)).unwrap_or_default();
    let build = build_id.map(|id| format!("#{}", id)).unwrap_or_default();
    format!("{}{}:{}{}", scope, provider, name, build)
}
pub fn validate_index_entry(entry: &IndexEntry, xpkg: &Xpkg) -> Result<()> {
    crate::xpkg::validate_xpkg(&xpkg)?;
    crate::xpkg::validate_xpkg_build_environment(xpkg)?;
    if entry.name == xpkg.name
        && entry.version == xpkg.version
        && entry.codename == xpkg.codename
        && entry.description == xpkg.description
        && entry.license == xpkg.license
        && entry.maintainer == xpkg.maintainer
        && entry.source_provenance == xpkg.source_provenance
        && xpkg.arch.as_deref() == Some(entry.arch.as_str())
        && entry.pkg_type == xpkg.pkg_type
        && entry.dependencies == xpkg.dependencies
        && entry.dependency_scopes == xpkg.dependency_scopes
        && entry.prerequisites == xpkg.prerequisites
        && entry.conffiles == xpkg.conffiles
        && entry.hooks == xpkg.hooks
        && entry.target == xpkg.target
        && entry.build_id == default_build_id(xpkg)
        && entry.build_config_hash == build_config_hash(xpkg)
        && entry.build_environment_sha256 == xpkg.build_environment_sha256
    {
        return Ok(());
    }
    crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!(
        "index 与包内 xpkg 元数据不一致: {} ({})",
        entry.name, entry.file
    ))
}
pub fn read_zxp_xpkg(path: &Path) -> Result<Xpkg> {
    let file = std::fs::File::open(path)
        .map_err(|e| XpkgError::io_categorized("E_INDEX_INVALID", "index", &e, format!("无法打开 {}: {}", path.display(), e)))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| XpkgError::io_categorized("E_INDEX_INVALID", "index", &e, format!("不是合法 zip: {}", e)))?;
    check_container_comment(archive.comment(), Container::Zxp, path)?;
    crate::xpkg::validate_zip_archive(&mut archive, path)?;
    let mut member = archive
        .by_name(".xpn/xpkg.json")
        .map_err(|_| XpkgError::new_categorized("E_INDEX_INVALID", "index", format!("包内缺少 .xpn/xpkg.json: {}", path.display())))?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut member, &mut text).map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
    let value = crate::json_io::parse_strict_json(
        text.as_bytes(),
        &format!("包内 .xpn/xpkg.json: {}", path.display()),
    )
    .map_err(|error| XpkgError::new_categorized("E_INDEX_INVALID", "index", error.to_string()))?;
    let xpkg = crate::xpkg::parse_xpkg_schema_value(value, "E_INDEX_INVALID", "index")?;
    crate::xpkg::validate_xpkg_build_environment(&xpkg)?;
    if xpkg.arch.is_none() {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("打包态 xpkg 缺少 arch: {}", path.display()));
    }
    Ok(xpkg)
}

fn read_json(path: &Path) -> Result<Value> {
    crate::json_io::read_strict_json_for(path, "E_INDEX_INVALID", "index")
}

fn read_source_index(path: &Path) -> Result<IndexDoc> {
    let value = read_json(path)?;
    crate::schema::from_value(value, "xp_index.json", crate::schema::index())
        .map_err(|e| crate::xpkg::XpkgError::new_categorized("E_INDEX_INVALID", "index", e))
}
fn source_id_from_path(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect()
}
/// 环境目录读取从 install 移入 index（消除 deployment_plan/apply→install 环边）。
pub fn read_environments_catalog(root: &Path) -> Result<BTreeMap<String, Value>> {
    let path = root.join("environments.json");
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let catalog: Value = crate::action::read_json(&path).map_err(|e| {
        XpkgError::io_categorized(
            "E_INSTALL_FAILED",
            "install",
            &e,
            format!("环境目录损坏 {}: {}", path.display(), e),
        )
    })?;
    validate_catalog(&catalog, None).or_else(|_| -> Result<()> {
        for (key, definition) in catalog["environments"].as_object().into_iter().flatten() {
            let source = key.split(':').next().unwrap_or("");
            let singleton = json!({"spec": SPEC_VERSION, "type": "environments", "environments": {key: definition}});
            validate_catalog(&singleton, Some(source))?;
        }
        Ok(())
    })?;
    serde_json::from_value(catalog["environments"].clone())
        .map_err(|e| XpkgError::from_io_error("E_INSTALL_FAILED", "install", &e))
}

pub(crate) fn validate_environment_definition(def: &Value, key: &str) -> Result<()> {
    if let Some(object) = def.as_object() {
        if object.get("parent").is_some() || object.get("include").is_some() {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} 禁止隐式继承", key));
        }
    }
    if let Err(details) = crate::env_schema::validate_definition(def) {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} 校验失败: {}", key, details));
    }
    let probe_empty = def.get("probe").and_then(Value::as_object).is_none_or(|p| p.is_empty());
    if probe_empty {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} probe 不能为空", key));
    }
    if def.get("version_kind").and_then(Value::as_str) == Some("semver")
        && def.get("probe").and_then(|probe| probe.get("version_command")).is_none()
    {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} semver 缺少 version_command", key));
    }
    Ok(())
}

pub fn validate_catalog(value: &Value, expected_source: Option<&str>) -> Result<()> {
    if !crate::xpkg::spec_supported(value["spec"].as_str().unwrap_or(""))
        || value["type"] != "environments"
    {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", "environment catalog spec/type 不符".to_string());
    }
    if let Some(envs) = value.get("environments").and_then(Value::as_object) {
        for (key, def) in envs {
            if let Some(object) = def.as_object() {
                if object.get("parent").is_some() || object.get("include").is_some() {
                    return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} 禁止隐式继承", key));
                }
            }
        }
    }
    if let Err(details) = crate::env_schema::validate_envelope(value) {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("environment catalog schema 校验失败: {}", details));
    }
    let envs = value["environments"]
        .as_object()
        .ok_or_else(|| XpkgError::new_categorized("E_INDEX_INVALID", "index", "environments 必须是对象".to_string()))?;
    for (key, def) in envs {
        if key.contains(':') != expected_source.is_some() {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境键的 source 命名空间非法: {}", key));
        }
        let name = def["name"]
            .as_str()
            .ok_or_else(|| XpkgError::new_categorized("E_INDEX_INVALID", "index", format!("环境 {} 缺少 name", key)))?;
        let expected = match expected_source {
            Some(source) => format!("{}:{}", source, name),
            None => name.to_string(),
        };
        if key != &expected {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境映射键与 name/source_id 不一致: {}", key));
        }
        if expected_source.is_some() && def["source_id"].as_str() != expected_source {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} source_id 不一致", key));
        }
    }
    Ok(())
}

fn canonical_entry(value: &Value) -> Result<String> {
    serde_json::to_string(value).map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))
}
pub fn definition_sha256(value: &Value) -> Result<String> {
    Ok(sha256_bytes(canonical_entry(value)?.as_bytes()))
}
fn qualify_catalog(value: &Value, source_id: &str) -> Result<Value> {
    let mut environments = serde_json::Map::new();
    for (name, definition) in value["environments"].as_object().unwrap() {
        let mut def = definition.clone();
        def["source_id"] = json!(source_id);
        environments.insert(format!("{}:{}", source_id, name), def);
    }
    let value = json!({"spec": SPEC_VERSION, "type": "environments", "environments": environments});
    validate_catalog(&value, Some(source_id))?;
    Ok(value)
}
fn check_duplicate_candidates(entries: &[IndexEntry]) -> Result<()> {
    let mut identities = BTreeMap::new();
    for entry in entries {
        let identity = (
            entry.name.clone(),
            entry.version.clone(),
            entry.arch.clone(),
            entry.build_id.clone(),
        );
        if let Some(previous) = identities.insert(identity, entry) {
            if previous.sha256 != entry.sha256 {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!(
                    "相同产物身份却有不同文件或 sha256: {} {} {}",
                    entry.name, entry.version, entry.build_id
                ));
            }
        }
    }
    Ok(())
}

fn validate_candidate_dependencies(entries: &[IndexEntry], allow_external: bool) -> Result<()> {
    for entry in entries {
        for (name, dependency) in &entry.dependencies {
            if dependency.provider != "package" {
                continue;
            }
            let candidates: Vec<_> = entries
                .iter()
                .filter(|candidate| &candidate.name == name)
                .collect();
            if candidates.is_empty() {
                if allow_external {
                    continue;
                }
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("{}: 依赖 {} 不在介质内", entry.name, name));
            }
            if !candidates.iter().any(|candidate| {
                crate::xpkg::version_satisfies(&candidate.version, &dependency.range)
            }) {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!(
                    "{}: 依赖 {} {} 无可满足版本",
                    entry.name, name, dependency.range
                ));
            }
        }
    }
    let graph: BTreeMap<&str, Vec<&str>> = entries
        .iter()
        .map(|entry| {
            (
                entry.name.as_str(),
                entry
                    .dependencies
                    .iter()
                    .filter(|(_, dep)| dep.provider == "package")
                    .map(|(name, _)| name.as_str())
                    .collect(),
            )
        })
        .collect();
    fn visit<'a>(
        node: &'a str,
        graph: &BTreeMap<&'a str, Vec<&'a str>>,
        state: &mut BTreeMap<&'a str, u8>,
        stack: &mut Vec<&'a str>,
    ) -> Result<()> {
        if state.get(node) == Some(&2) {
            return Ok(());
        }
        if state.get(node) == Some(&1) {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("依赖环: {} -> {}", stack.join(" -> "), node));
        }
        state.insert(node, 1);
        stack.push(node);
        for next in graph.get(node).into_iter().flatten() {
            visit(next, graph, state, stack)?;
        }
        stack.pop();
        state.insert(node, 2);
        Ok(())
    }
    let mut state = BTreeMap::new();
    for node in graph.keys() {
        visit(node, &graph, &mut state, &mut Vec::new())?;
    }
    Ok(())
}

pub struct IndexOptions<'a> {
    pub dist_dir: &'a Path,
    pub release: Option<(String, String, String)>,
    pub no_release: bool,
    pub allow_external_dependencies: bool,
    pub out_file: Option<&'a Path>,
    pub env_dir: Option<&'a Path>,
    pub source_id: Option<&'a str>,
    pub sources: &'a [PathBuf],
    pub pack_pointers: &'a [PathBuf],
    pub command: Option<serde_json::Value>,
}
fn generate_catalog(root: &Path, env_dir: Option<&Path>, source_id: &str) -> Result<Value> {
    let path = root.join("environments.json");
    if path.is_file() {
        let value = read_json(&path)?;
        if value["environments"].as_object().is_some_and(|envs| {
            envs.keys()
                .all(|key| key.starts_with(&format!("{}:", source_id)))
        }) {
            let mut environments = serde_json::Map::new();
            for (qualified, definition) in value["environments"].as_object().unwrap() {
                let mut definition = definition.clone();
                definition.as_object_mut().unwrap().remove("source_id");
                environments.insert(qualified[source_id.len() + 1..].to_string(), definition);
            }
            let original =
                json!({"spec": SPEC_VERSION, "type": "environments", "environments": environments});
            validate_catalog(&original, None)?;
            return Ok(original);
        }
        validate_catalog(&value, None)?;
        return Ok(value);
    }
    let mut environments = serde_json::Map::new();
    if let Some(dir) = env_dir {
        if !dir.is_dir() {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("in_env_dir 不是目录: {}", dir.display()));
        }
        let mut fragment_paths: Vec<PathBuf> = Vec::new();
        for file in std::fs::read_dir(dir)
            .map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?
        {
            let entry = file.map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|ext| ext == "json") {
                fragment_paths.push(path);
            }
        }
        fragment_paths.sort();
        for path in fragment_paths {
            let raw_def = read_json(&path)?;
            let name_hint = raw_def
                .as_object()
                .and_then(|obj| obj.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("<missing-name>");
            let label = format!("{} ({})", name_hint, path.display());
            if !raw_def.is_object() {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境 {} 必须是 JSON 对象", label));
            }
            let mut def = raw_def;
            if def.get("root").is_none() {
                def["root"] = json!("/");
            }
            validate_environment_definition(&def, &label)?;
            let name = def["name"].as_str().unwrap().to_string();
            if environments.insert(name.clone(), def).is_some() {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境目录包含重名定义: {}", name));
            }
        }
    }
    let catalog =
        json!({"spec": SPEC_VERSION, "type": "environments", "environments": environments});
    validate_catalog(&catalog, None)?;
    Ok(catalog)
}
fn make_entry(package: &Path, source_id: &str) -> Result<IndexEntry> {
    let xpkg = read_zxp_xpkg(package)?;
    let relative = package.file_name().unwrap().to_string_lossy();
    let successful = package
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("pack")
        .join(&xpkg.name)
        .join(&xpkg.version)
        .join(default_build_id(&xpkg))
        .join("successful.json");
    if successful.is_file() {
        crate::action::pointer_with_hash(&successful, package)?;
    }
    Ok(IndexEntry {
        description: xpkg.description.clone(),
        license: xpkg.license.clone(),
        maintainer: xpkg.maintainer.clone(),
        source_provenance: xpkg.source_provenance.clone(),
        build_id: default_build_id(&xpkg),
        build_config_hash: build_config_hash(&xpkg),
        build_environment_sha256: xpkg.build_environment_sha256.clone(),
        build_config: crate::xpkg::build_config_value(&xpkg),
        source_id: source_id.into(),
        name: xpkg.name,
        version: xpkg.version,
        codename: xpkg.codename,
        arch: xpkg.arch.unwrap(),
        dependencies: xpkg.dependencies,
        dependency_scopes: xpkg.dependency_scopes,
        prerequisites: xpkg.prerequisites,
        conffiles: xpkg.conffiles,
        directories: xpkg.directories,
        hooks: xpkg.hooks,
        target: xpkg.target,
        pkg_type: xpkg.pkg_type,
        file: format!("sources/{}/dist/{}", source_id, relative),
        sha256: sha256_file(package)?,
        size: std::fs::metadata(package).map(|m| m.len()).unwrap_or(0),
    })
}
fn operation_inputs(dist_dir: &Path) -> Result<Vec<Value>> {
    let mut parents = Vec::new();
    let mut packages: Vec<_> = dist_dir
        .read_dir()
        .map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "zxp"))
        .collect();
    packages.sort();
    for package in packages {
        let xpkg = read_zxp_xpkg(&package)?;
        let successful = package
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("pack")
            .join(&xpkg.name)
            .join(&xpkg.version)
            .join(default_build_id(&xpkg))
            .join("successful.json");
        if successful.is_file() {
            parents.push(crate::action::pointer_with_recovery(&successful)?);
        }
    }
    Ok(parents)
}

pub fn run_index(opts: &IndexOptions) -> Result<PathBuf> {
    let workspace = opts.dist_dir.parent().unwrap_or(opts.dist_dir);
    crate::action::recover_publications_tree(workspace)?;
    let parents = if !opts.pack_pointers.is_empty() {
        opts.pack_pointers
            .iter()
            .map(|path| crate::action::pointer_with_recovery(path))
            .collect::<Result<Vec<_>>>()?
    } else if opts.sources.is_empty() {
        operation_inputs(opts.dist_dir)?
    } else {
        let mut inputs = Vec::new();
        for source in opts.sources {
            let index = read_source_index(&source.join("xp_index.json"))?;
            for input in &index.operation_inputs {
                crate::action::validate_pointer_value(input)?;
                if !inputs
                    .iter()
                    .any(|existing: &Value| existing["operate_id"] == input["operate_id"])
                {
                    inputs.push(input.clone());
                }
            }
        }
        inputs
    };
    let parent_ids: Vec<String> = parents
        .iter()
        .map(|parent| parent["operate_id"].as_str().unwrap_or("").to_string())
        .collect();
    let input = serde_json::json!({"dist": opts.dist_dir, "release": opts.no_release, "parent_operate_ids": parent_ids, "command": opts.command});
    let mut action = crate::action::Action::new(
        workspace,
        "index",
        input,
        Some(workspace.join("action.lock")),
    )?;
    match run_index_inner(opts) {
        Ok((out, mut publication)) => {
            let output = serde_json::json!({"index": out, "sha256": sha256_file(&out)?});
            let pointer = out.parent().unwrap().join("successful-index.json");
            publication.protect(&[
                action.record_path().to_path_buf(),
                action.result_path(),
                pointer.clone(),
            ])?;
            action.succeed_and_publish(output, &pointer)?;
            publication.commit()?;
            action.complete();
            Ok(out)
        }
        Err(error) => {
            action.fail(&error);
            Err(error)
        }
    }
}

fn run_index_inner(opts: &IndexOptions) -> Result<(PathBuf, crate::action::Publication)> {
    let dist_dir = opts.dist_dir;
    let media_root = dist_dir.parent().unwrap_or(dist_dir);
    std::fs::create_dir_all(media_root).map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
    let out = opts
        .out_file
        .map(Path::to_path_buf)
        .unwrap_or_else(|| media_root.join("xp_index.json"));
    if out.parent().unwrap() != media_root {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", "--out 必须位于介质根内".to_string());
    }
    if out == media_root.join("environments.json") {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", "--out 不能覆盖 environments.json".to_string());
    }
    let archive_stage = tempfile::tempdir_in(media_root).map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
    let mut publications = Vec::new();
    let mut entries = Vec::new();
    let mut sources = Vec::new();
    let mut environments = serde_json::Map::new();
    if opts.sources.is_empty() {
        let id = opts
            .source_id
            .map(str::to_string)
            .unwrap_or_else(|| source_id_from_path(media_root));
        if !regex::Regex::new(r"^[a-z0-9][a-z0-9._-]*$")
            .unwrap()
            .is_match(&id)
        {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("source_id 非法: {}", id));
        }
        let mut packages: Vec<_> = dist_dir
            .read_dir()
            .map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "zxp"))
            .collect();
        packages.sort();
        if packages.is_empty() {
            return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("目录中没有 .zxp: {}", dist_dir.display()));
        }
        if !opts.pack_pointers.is_empty() {
            let expected: BTreeMap<String, String> = opts
                .pack_pointers
                .iter()
                .map(|path| {
                    let pointer = crate::action::pointer_with_recovery(path)?;
                    Ok((
                        pointer["output"]["sha256"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                        pointer["operate_id"].as_str().unwrap_or("").to_string(),
                    ))
                })
                .collect::<Result<_>>()?;
            packages.retain(|package| {
                expected.contains_key(&crate::xpkg::sha256_file(package).unwrap_or_default())
            });
            if packages.len() != expected.len() {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", "显式 pack 指针与 dist 中的 zxp 集合不一致".to_string());
            }
        }
        for package in packages {
            entries.push(make_entry(&package, &id)?);
        }
        let catalog = generate_catalog(media_root, opts.env_dir, &id)?;
        let qualified = qualify_catalog(&catalog, &id)?;
        environments.extend(qualified["environments"].as_object().unwrap().clone());
        sources.push(json!({"id": id, "path": media_root.canonicalize().map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?.to_string_lossy(), "index_sha256": "self", "environments_sha256": ""}));
    } else {
        let mut seen_sources = BTreeSet::new();
        for source_root in opts.sources {
            let index = read_source_index(&source_root.join("xp_index.json"))?;
            let source_list = &index.sources;
            if source_list.len() != 1 {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!(
                    "合并来源必须是单仓库 index: {}",
                    source_root.display()
                ));
            }
            let source = &source_list[0];
            let id = source["id"].as_str().unwrap_or("");
            if !seen_sources.insert(id.to_string()) {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("重复 source_id: {}", id));
            }
            if source["index_sha256"] != "self" {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("来源不是原始单仓库 index: {}", id));
            }
            if sha256_file(&source_root.join("environments.json"))?
                != source["environments_sha256"].as_str().unwrap_or("")
            {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境目录摘要不符: {}", id));
            }
            let catalog = generate_catalog(source_root, None, id)?;
            qualify_catalog(&catalog, id)?;
            for entry in index.packages.clone() {
                let package = source_package_path(source_root, &entry, &index)?;
                if sha256_file(&package)? != entry.sha256 {
                    return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("来源包摘要不符: {}", package.display()));
                }
            }
        }
        let source_id_re = regex::Regex::new(r"^[a-z0-9][a-z0-9._-]*$").unwrap();
        for source_root in opts.sources {
            let index = read_source_index(&source_root.join("xp_index.json"))?;
            if !crate::xpkg::spec_supported(&index.spec) {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("来源不是 xpn/4: {}", source_root.display()));
            }
            let source_list = &index.sources;
            if source_list.len() != 1 {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!(
                    "合并来源必须是单仓库 index: {}",
                    source_root.display()
                ));
            }
            let source = &source_list[0];
            let id = source["id"].as_str().unwrap_or("");
            if !source_id_re.is_match(id) {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("source_id 非法: {}", id));
            }
            if source["index_sha256"] != "self" {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("来源不是原始单仓库 index: {}", id));
            }
            if sha256_file(&source_root.join("environments.json"))?
                != source["environments_sha256"].as_str().unwrap_or("")
            {
                return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("环境目录摘要不符: {}", id));
            }
            for entry in index.packages.clone() {
                if entry.source_id != id || !entry.file.starts_with(&format!("sources/{}/", id)) {
                    return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("候选 source/file 不一致: {}", entry.name));
                }
                let package = source_package_path(source_root, &entry, &index)?;
                if sha256_file(&package)? != entry.sha256 {
                    return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("来源包摘要不符: {}", package.display()));
                }
                let merged_package = media_root.join(&entry.file);
                let staged_package = archive_stage.path().join(&entry.file);
                std::fs::create_dir_all(staged_package.parent().unwrap())
                    .map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
                std::fs::copy(&package, &staged_package).map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
                publications.push((staged_package, merged_package));
                entries.push(entry);
            }
            sources.push(json!({"id": id, "path": source_root.canonicalize().map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?.to_string_lossy(), "index_sha256": sha256_file(&source_root.join("xp_index.json"))?, "environments_sha256": source["environments_sha256"]}));
            let catalog = qualify_catalog(&generate_catalog(source_root, None, id)?, id)?;
            environments.extend(catalog["environments"].as_object().unwrap().clone());
        }
    }
    check_duplicate_candidates(&entries)?;
    if !opts.sources.is_empty() && opts.allow_external_dependencies {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", "多仓库合并时必须完成依赖校验,不能使用 --allow_external_deps".to_string());
    }
    validate_candidate_dependencies(&entries, opts.allow_external_dependencies)?;
    let operation_inputs = if !opts.pack_pointers.is_empty() {
        opts.pack_pointers
            .iter()
            .map(|path| crate::action::pointer_with_recovery(path))
            .collect::<Result<Vec<_>>>()?
    } else if opts.sources.is_empty() {
        operation_inputs(dist_dir)?
    } else {
        let mut inputs = Vec::new();
        for source in opts.sources {
            let index = read_source_index(&source.join("xp_index.json"))?;
            for input in &index.operation_inputs {
                crate::action::validate_pointer_value(input)?;
                if !inputs
                    .iter()
                    .any(|existing: &Value| existing["operate_id"] == input["operate_id"])
                {
                    inputs.push(input.clone());
                }
            }
        }
        inputs
    };
    let mut index = IndexDoc {
        spec: SPEC_VERSION.to_string(),
        kind: "index".to_string(),
        sources: sources.clone(),
        packages: entries.clone(),
        operation_inputs,
        release: None,
        media_root: None,
    };
    if !opts.no_release {
        index.release = Some(if let Some((name, version, codename)) = &opts.release {
            json!({"name": name, "version": version, "codename": codename})
        } else {
            let mut roots: BTreeSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
            let deps: BTreeSet<&str> = entries
                .iter()
                .flat_map(|e| {
                    e.dependencies
                        .iter()
                        .filter(|(_, d)| d.provider == "package")
                        .map(|(n, _)| n.as_str())
                })
                .collect();
            roots.retain(|name| !deps.contains(name));
            let version = if roots.len() == 1 {
                let versions: BTreeSet<&str> = entries
                    .iter()
                    .filter(|entry| roots.contains(entry.name.as_str()))
                    .map(|entry| entry.version.as_str())
                    .collect();
                if versions.len() != 1 {
                    return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", 
                        "唯一根包存在多个版本,自动 release 无法确定版本;请显式指定 --release_version"
                            .to_string(),
                    );
                }
                versions.into_iter().next().unwrap().to_string()
            } else {
                "0.1.0".into()
            };
            let codenames: BTreeSet<&str> = entries
                .iter()
                .map(|entry| entry.codename.as_str())
                .collect();
            let codename = if codenames.len() == 1 {
                codenames.into_iter().next().unwrap()
            } else {
                "dev"
            };
            json!({"name": media_root.file_name().unwrap_or_default().to_string_lossy(), "version": version, "codename": codename})
        });
    }
    if let Some(release) = &index.release {
        for field in ["name", "codename"] {
            validate_release_component(field, release[field].as_str().unwrap_or_default())?;
        }
    }
    let merged =
        json!({"spec": SPEC_VERSION, "type": "environments", "environments": environments});
    for (key, definition) in merged["environments"].as_object().unwrap() {
        let source_id = key.split(':').next().unwrap_or("");
        let singleton = json!({"spec": SPEC_VERSION, "type": "environments", "environments": {key: definition}});
        validate_catalog(&singleton, Some(source_id))?;
    }
    crate::env_schema::validate_envelope(&merged)
        .map_err(|e| crate::xpkg::XpkgError::new_categorized("E_INDEX_INVALID", "index", format!("environments envelope 非法: {}", e)))?;
    let environment_temp = archive_stage.path().join("environments.json");
    std::fs::write(
        &environment_temp,
        serde_json::to_string_pretty(&merged).unwrap(),
    )
    .map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
    if opts.sources.is_empty() {
        index.sources[0]["environments_sha256"] = json!(sha256_file(&environment_temp)?);
    }
    let index_value = crate::schema::to_value(&index, "xp_index.json", crate::schema::index())
        .map_err(|e| crate::xpkg::XpkgError::new_categorized("E_INDEX_INVALID", "index", e))?;
    let index_temp = archive_stage.path().join("xp_index.json");
    std::fs::write(&index_temp, serde_json::to_string_pretty(&index_value).unwrap())
        .map_err(|e| XpkgError::from_io_error("E_INDEX_INVALID", "index", &e))?;
    publications.push((environment_temp, media_root.join("environments.json")));
    publications.push((index_temp, out.clone()));
    let publication = crate::action::publish_guard(media_root, &publications)?;
    crate::info!(
        "  已生成: {} ({} 个候选, {} 个仓库)",
        out.display(),
        entries.len(),
        sources.len()
    );
    Ok((out, publication))
}

pub fn source_package_path(
    media_root: &Path,
    entry: &IndexEntry,
    index: &IndexDoc,
) -> Result<PathBuf> {
    crate::xpkg::validate_relative_path(&entry.file)?;
    let parts: Vec<&str> = entry.file.split('/').collect();
    if parts.len() < 4 || parts[0] != "sources" {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("候选 file 不含 source 命名空间: {}", entry.file));
    }
    let source_id = parts[1];
    if source_id != entry.source_id {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("候选 source_id 与 file 不符: {}", entry.name));
    }
    let bundled = media_root.join(&entry.file);
    if bundled.is_file() {
        return Ok(bundled);
    }
    let sources = &index.sources;
    let source = sources
        .iter()
        .find(|source| source["id"] == source_id)
        .ok_or_else(|| XpkgError::new_categorized("E_INDEX_INVALID", "index", format!("候选引用未知 source: {}", source_id)))?;
    let root = if source["index_sha256"] == "self" {
        media_root.to_path_buf()
    } else {
        PathBuf::from(source["path"].as_str().unwrap_or(""))
    };
    let rel = parts[2..].join("/");
    crate::xpkg::validate_relative_path(&rel)?;
    let path = root.join(rel);
    if !path.is_file() {
        return crate::xpkg::err_categorized("E_INDEX_INVALID", "index", format!("介质缺包: {}", path.display()));
    }
    Ok(path)
}


#[cfg(test)]
mod env_validation_tests {
    use super::*;
    use serde_json::json;

    fn fragment() -> Value {
        json!({
            "name": "demo-env",
            "version_kind": "named",
            "probe": {"files": ["include/demo.h"]}
        })
    }

    fn run_fragment_dir(defs: &[(&str, Value)]) -> Result<Value> {
        let work = tempfile::tempdir().unwrap();
        let root = work.path().join("media");
        let frags = work.path().join("fragments");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&frags).unwrap();
        for (name, value) in defs {
            std::fs::write(frags.join(name), serde_json::to_vec_pretty(value).unwrap()).unwrap();
        }
        generate_catalog(&root, Some(&frags), "src")
    }

    #[test]
    fn fragment_defaults_root_and_accepts_optional_envelope_fields() {
        let mut f = fragment();
        f["spec"] = json!("xpn/4");
        f["type"] = json!("environment");
        let catalog = run_fragment_dir(&[("demo.json", f)]).unwrap();
        assert_eq!(catalog["environments"]["demo-env"]["root"], "/");
        assert_eq!(catalog["environments"]["demo-env"]["probe"]["files"][0], "include/demo.h");
    }

    #[test]
    fn fragment_rejects_missing_or_empty_probe_without_fake_default() {
        for p in [Value::Null, json!({})] {
            let mut f = fragment();
            if p.is_null() {
                f.as_object_mut().unwrap().remove("probe");
            } else {
                f["probe"] = p;
            }
            let err = run_fragment_dir(&[("bad.json", f)]).unwrap_err();
            assert_eq!(err.code, "E_INDEX_INVALID");
            assert!(err.message.contains("probe"), "{}", err.message);
        }
    }

    #[test]
    fn fragment_rejects_non_object_and_empty_name_and_relative_root() {
        for bad in [json!([1, 2]), json!("str"), {
            let mut f = fragment();
            f["name"] = json!("");
            f
        }, {
            let mut f = fragment();
            f["root"] = json!("opt/relative");
            f
        }] {
            let err = run_fragment_dir(&[("bad.json", bad)]).unwrap_err();
            assert_eq!(err.code, "E_INDEX_INVALID");
        }
    }

    #[test]
    fn fragment_rejects_unknown_fields_and_bad_constants() {
        let mut unknown = fragment();
        unknown["rrot"] = json!("/tmp");
        unknown["parent"] = json!("base");
        let err = run_fragment_dir(&[("bad.json", unknown)]).unwrap_err();
        assert!(err.message.contains("禁止隐式继承"), "{}", err.message);

        let mut typo = fragment();
        typo["include_drirs"] = json!(["include"]);
        let err = run_fragment_dir(&[("typo.json", typo)]).unwrap_err();
        assert!(err.message.contains("typo.json") && err.message.contains("校验"), "{}", err.message);

        let mut bad_provider = fragment();
        bad_provider["provider"] = json!("custom");
        assert!(run_fragment_dir(&[("p.json", bad_provider)]).is_err());

        let mut bad_type = fragment();
        bad_type["type"] = json!("environments");
        assert!(run_fragment_dir(&[("t.json", bad_type)]).is_err());

        let mut bad_spec = fragment();
        bad_spec["spec"] = json!("xpn/3");
        assert!(run_fragment_dir(&[("s.json", bad_spec)]).is_err());
    }

    #[test]
    fn fragment_rejects_bad_probe_shapes_and_runtime_field_types() {
        for bad_probe in [
            json!({"files": [42]}),
            json!({"files": "not-array"}),
            json!({"files": [""]}),
            json!({"bogus_probe": ["/tmp"]}),
            json!({"version_command": ""}),
            json!({"header_symbols": {"file": "a.h"}}),
            json!({"header_symbols": {"file": "a.h", "symbols": [1]}}),
        ] {
            let mut f = fragment();
            f["probe"] = bad_probe;
            assert!(run_fragment_dir(&[("probe.json", f)]).is_err());
        }

        let mut bad_dirs = fragment();
        bad_dirs["include_dirs"] = json!("include");
        assert!(run_fragment_dir(&[("d.json", bad_dirs)]).is_err());

        let mut bad_hint = fragment();
        bad_hint["install_hint"] = json!(123);
        assert!(run_fragment_dir(&[("h.json", bad_hint)]).is_err());

        let mut good_extra = fragment();
        good_extra["install_hint"] = json!("install demo");
        good_extra["include_dirs"] = json!(["include"]);
        good_extra["library_dirs"] = json!(["lib"]);
        assert!(run_fragment_dir(&[("ok.json", good_extra)]).is_ok());
    }

    #[test]
    fn fragment_semver_requires_version_command_and_valid_roots() {
        let mut semver_missing = fragment();
        semver_missing["version_kind"] = json!("semver");
        assert!(run_fragment_dir(&[("s.json", semver_missing.clone())]).is_err());

        let mut semver_ok = semver_missing;
        semver_ok["probe"]["version_command"] = json!("printf 1.2.3");
        semver_ok["build_root"] = json!("/opt/build");
        semver_ok["target_root"] = json!("/opt/target");
        assert!(run_fragment_dir(&[("s.json", semver_ok.clone())]).is_ok());

        let mut bad_build_root = semver_ok;
        bad_build_root["build_root"] = json!("relative/build");
        assert!(run_fragment_dir(&[("s.json", bad_build_root)]).is_err());
    }

    #[test]
    fn catalog_rejects_extra_top_level_and_qualified_keys_still_work() {
        let extra = json!({
            "spec": "xpn/4",
            "type": "environments",
            "environments": {},
            "extra": true
        });
        assert!(validate_catalog(&extra, None).is_err());

        let qualified = json!({
            "spec": "xpn/4",
            "type": "environments",
            "environments": {
                "repo:demo-env": {
                    "name": "demo-env",
                    "source_id": "repo",
                    "root": "/tmp",
                    "version_kind": "named",
                    "probe": {"files": ["/tmp"]}
                }
            }
        });
        assert!(validate_catalog(&qualified, Some("repo")).is_ok());
        assert!(validate_catalog(&qualified, None).is_err());
    }

    #[test]
    fn new_validation_messages_have_english_translations() {
        let err = run_fragment_dir(&[("bad.json", {
            let mut f = fragment();
            f["probe"] = json!({"files": [42]});
            f
        })]).unwrap_err();
        let en = crate::i18n::localize_english(&err.message);
        assert!(!en.is_empty() && en != err.message, "missing i18n entry for: {}", err.message);
    }
}
