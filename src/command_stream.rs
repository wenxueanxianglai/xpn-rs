use crate::state::{ResolvedDependency, StateDb};
use crate::xpkg::{Result, XpkgError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn state_err(message: impl Into<String>) -> XpkgError {
    XpkgError::new_categorized("E_STATE_FAILED", "state", message)
}

fn history_err(message: impl Into<String>) -> XpkgError {
    XpkgError::new_categorized("E_HISTORY_STATE_MISMATCH", "history", message)
}

fn path_err(message: impl Into<String>) -> XpkgError {
    crate::xpkg::coded_err("E_PATH_INVALID", "path", None, message)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct L2Action {
    pub instance_id: String,
    pub action: String,
    pub version: String,
    pub strategy: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct L2Block {
    pub block_id: String,
    pub origin_cmd_seq: u64,
    pub origin_operate_id: String,
    pub kind: String,
    pub actions: Vec<L2Action>,
    pub target_instances: Vec<String>,
    pub metadata: Value,
    pub input_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandStatus {
    Running,
    Committed,
    Failed,
    Recovered,
}

impl CommandStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CommandStatus::Running => "running",
            CommandStatus::Committed => "committed",
            CommandStatus::Failed => "failed",
            CommandStatus::Recovered => "recovered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectKind {
    #[serde(rename = "push")]
    Push,
    #[serde(rename = "empty")]
    Empty,
    #[serde(rename = "pop")]
    Pop,
    #[serde(rename = "none")]
    NoneEffect,
}

impl EffectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EffectKind::Push => "push",
            EffectKind::Empty => "empty",
            EffectKind::Pop => "pop",
            EffectKind::NoneEffect => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandRecord {
    pub spec: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub cmd_seq: u64,
    pub operate_id: String,
    pub transaction_id: String,
    pub command: Value,
    pub status: CommandStatus,
    pub effect_kind: EffectKind,
    pub l2_block: Option<L2Block>,
    pub l2_digest_after: Option<String>,
    pub state_digest_after: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionStream {
    pub format_version: u32,
    pub blocks: Vec<L2Block>,
    pub l2_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageFact {
    pub name: String,
    pub version: String,
    pub codename: String,
    pub build_id: String,
    pub package_sha256: String,
    pub provider: String,
    pub scope: String,
    pub source_id: String,
    #[serde(rename = "as")]
    pub strategy: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deb_name: Option<String>,
    pub dependencies: BTreeMap<String, ResolvedDependency>,
    pub prerequisites: BTreeMap<String, String>,
    pub origin_cmd_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstalledFileFact {
    pub package_id: String,
    pub kind: String,
    pub sha256: String,
    pub size: u64,
    pub mode: u64,
    pub uid: u64,
    pub gid: u64,
    pub target: Option<String>,
    pub conffile: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstalledState {
    pub spec: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub root: String,
    pub generation: u64,
    pub source_l2_digest: String,
    pub packages: BTreeMap<String, PackageFact>,
    pub package_files: BTreeMap<String, Vec<String>>,
    pub installed_files: BTreeMap<String, InstalledFileFact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationSummary {
    pub spec: String,
    #[serde(rename = "type")]
    pub record_type: String,
    pub operate_id: String,
    pub history_seq: u64,
    pub kind: String,
    pub status: String,
    pub effect_kind: String,
    pub l2_digest_after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryListDocument {
    pub spec: String,
    #[serde(rename = "type")]
    pub record_type: String,
    pub operations: Vec<OperationSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<L2Block>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l2_digest: Option<String>,
}

fn canonicalize_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|left, right| left.0.cmp(right.0));
            let mut sorted = Map::with_capacity(entries.len());
            for (key, child) in entries {
                sorted.insert(key.clone(), canonicalize_value(child));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize_value).collect()),
        other => other.clone(),
    }
}

pub fn canonical_json_bytes(value: &Value) -> Vec<u8> {
    let sorted = canonicalize_value(value);
    serde_json::to_vec(&sorted).expect("serializing a serde_json::Value cannot fail")
}

pub fn prefixed_digest(bytes: &[u8]) -> String {
    format!("sha256:{}", crate::xpkg::sha256_bytes(bytes))
}

pub fn l2_digest(blocks: &[L2Block]) -> Result<String> {
    let value = serde_json::to_value(blocks).map_err(|error| {
        state_err(format!("L2 块无法序列化为规范 JSON: {error}"))
    })?;
    Ok(prefixed_digest(&canonical_json_bytes(&value)))
}

pub fn state_tables_digest(packages: &Value, package_files: &Value, installed_files: &Value) -> String {
    let value = serde_json::json!({
        "packages": packages,
        "package_files": package_files,
        "installed_files": installed_files,
    });
    prefixed_digest(&canonical_json_bytes(&value))
}

/// 仅检查 JSON Schema 无法表达的跨字段语义；const、类型、范围与格式由 schema 模块在 Value 阶段先行校验。
pub fn validate_command_record_semantics(rec: &CommandRecord) -> Result<()> {
    match rec.status {
        CommandStatus::Committed => match rec.effect_kind {
            EffectKind::Push => {
                let block = rec
                    .l2_block
                    .as_ref()
                    .ok_or_else(|| state_err("committed push 必须携带 l2_block"))?;
                if block.origin_cmd_seq != rec.cmd_seq {
                    return Err(state_err(format!(
                        "l2_block.origin_cmd_seq {} 与 cmd_seq {} 不一致",
                        block.origin_cmd_seq, rec.cmd_seq
                    )));
                }
                if rec.l2_digest_after.is_none() || rec.state_digest_after.is_none() {
                    return Err(state_err(
                        "committed push 必须填写 l2_digest_after 与 state_digest_after",
                    ));
                }
            }
            EffectKind::Empty | EffectKind::Pop => {
                if rec.l2_block.is_some() {
                    return Err(state_err("committed empty/pop 不得携带 l2_block"));
                }
                if rec.l2_digest_after.is_none() || rec.state_digest_after.is_none() {
                    return Err(state_err(
                        "committed empty/pop 必须填写 l2_digest_after 与 state_digest_after",
                    ));
                }
            }
            EffectKind::NoneEffect => {
                return Err(state_err("committed 记录的 effect_kind 不得为 none"));
            }
        },
        CommandStatus::Running | CommandStatus::Failed | CommandStatus::Recovered => {
            if rec.effect_kind != EffectKind::NoneEffect {
                return Err(state_err("非 committed 记录的 effect_kind 必须为 none"));
            }
            if rec.l2_block.is_some()
                || rec.l2_digest_after.is_some()
                || rec.state_digest_after.is_some()
            {
                return Err(state_err(
                    "非 committed 记录的 l2_block/l2_digest_after/state_digest_after 必须为 null",
                ));
            }
        }
    }
    Ok(())
}

/// `Value` → Schema 校验 → `CommandRecord` struct → 跨字段语义校验。
#[cfg(test)]
pub fn parse_command_record_value(value: Value) -> Result<CommandRecord> {
    let record: CommandRecord =
        crate::schema::from_value(value, "command-record", crate::schema::command_record())
            .map_err(state_err)?;
    validate_command_record_semantics(&record)?;
    Ok(record)
}

/// JSON 字节 → 严格解析（拒绝重复键）→ Schema 校验 → `CommandRecord` struct → 跨字段语义校验。
pub fn parse_command_record_bytes(bytes: &[u8], label: &str) -> Result<CommandRecord> {
    let record: CommandRecord =
        crate::schema::from_strict_bytes(bytes, label, crate::schema::command_record())
            .map_err(state_err)?;
    validate_command_record_semantics(&record)?;
    Ok(record)
}

fn serialize_l1_for_write(rec: &CommandRecord) -> Result<Value> {
    validate_command_record_semantics(rec)?;
    crate::schema::to_value(rec, "command-record", crate::schema::command_record())
        .map_err(state_err)
}

pub fn fold_l2(records: &[CommandRecord]) -> Result<Vec<L2Block>> {
    let mut ordered: Vec<&CommandRecord> = records.iter().collect();
    ordered.sort_by_key(|record| record.cmd_seq);
    for pair in ordered.windows(2) {
        if pair[0].cmd_seq == pair[1].cmd_seq {
            return Err(history_err(format!(
                "L1 记录 cmd_seq 重复: {}",
                pair[0].cmd_seq
            )));
        }
    }
    let mut stack: Vec<L2Block> = Vec::new();
    for record in ordered {
        if record.status != CommandStatus::Committed {
            continue;
        }
        match record.effect_kind {
            EffectKind::Push => {
                let block = record.l2_block.as_ref().ok_or_else(|| {
                    state_err(format!(
                        "cmd_seq {} 为 committed push 但缺少 l2_block",
                        record.cmd_seq
                    ))
                })?;
                if block.origin_cmd_seq != record.cmd_seq {
                    return Err(state_err(format!(
                        "cmd_seq {} 的 l2_block.origin_cmd_seq {} 不一致",
                        record.cmd_seq, block.origin_cmd_seq
                    )));
                }
                if let Some(top) = stack.last() {
                    if block.origin_cmd_seq <= top.origin_cmd_seq {
                        return Err(history_err(format!(
                            "L2 栈内 origin_cmd_seq 必须严格递增: 栈顶 {}，新块 {}",
                            top.origin_cmd_seq, block.origin_cmd_seq
                        )));
                    }
                }
                stack.push(block.clone());
            }
            EffectKind::Empty => {}
            EffectKind::Pop => {
                if stack.pop().is_none() {
                    return Err(history_err(format!(
                        "cmd_seq {} 在空 L2 栈上执行 pop",
                        record.cmd_seq
                    )));
                }
            }
            EffectKind::NoneEffect => {
                return Err(state_err(format!(
                    "cmd_seq {} 为 committed 但 effect_kind 为 none",
                    record.cmd_seq
                )));
            }
        }
    }
    Ok(stack)
}

fn l1_command_path(dir: &Path) -> PathBuf {
    dir.join("command.json")
}

fn absolute_lexical(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| XpkgError::from_io_error("E_STATE_FAILED", "state", &error))?
            .join(path)
    };
    crate::pathguard::normalize_absolute(&absolute)
}

pub fn write_new_l1_record(db: &StateDb, dir: &Path, rec: &CommandRecord) -> Result<()> {
    if rec.status != CommandStatus::Running {
        return Err(state_err(format!(
            "新建 L1 记录必须为 running，实际为 {}",
            rec.status.as_str()
        )));
    }
    let base = absolute_lexical(&db.dir)?;
    let operations = base.join("operations");
    let target = absolute_lexical(dir)?;
    if target == operations || !target.starts_with(&operations) {
        return Err(state_err(format!(
            "L1 记录目录不在 operations 下: {}",
            dir.display()
        )));
    }
    crate::atomic_fs::create_dir_all_synced(&operations)?;
    let guard = crate::pathguard::PathGuard::new(&operations)?;
    let target_text = target
        .to_str()
        .ok_or_else(|| state_err("L1 记录目录不是合法 UTF-8 路径"))?;
    guard.check_directory(target_text)?;
    crate::atomic_fs::create_dir_all_synced(&target)?;
    let path = l1_command_path(&target);
    if std::fs::symlink_metadata(&path).is_ok() {
        return Err(state_err(format!(
            "L1 记录已存在，拒绝覆盖: {}",
            path.display()
        )));
    }
    let value = serialize_l1_for_write(rec)?;
    crate::action::write_json_atomic(&path, &value)
}

pub fn load_l1_record(dir: &Path) -> Result<Option<CommandRecord>> {
    let path = l1_command_path(dir);
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None)
        }
        Err(error) => {
            return Err(XpkgError::from_io_error(
                "E_STATE_FAILED",
                "state",
                &error,
            ))
        }
    };
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(state_err(format!(
            "L1 记录不是普通文件: {}",
            path.display()
        )));
    }
    let bytes = std::fs::read(&path)
        .map_err(|error| XpkgError::from_io_error("E_STATE_FAILED", "state", &error))?;
    let label = path.display().to_string();
    let record = parse_command_record_bytes(&bytes, &label)?;
    Ok(Some(record))
}

/// 更新 `running` 状态 L1 记录的 `command` 对象（不改变不可变字段）。
pub fn update_running_l1_command(dir: &Path, command: &Value) -> Result<()> {
    let mut record = load_l1_record(dir)?
        .ok_or_else(|| state_err(format!("L1 记录不存在: {}", l1_command_path(dir).display())))?;
    if record.status != CommandStatus::Running {
        return Err(state_err(format!(
            "L1 记录已处于终态 {}，拒绝更新 command",
            record.status.as_str()
        )));
    }
    record.command = if command.is_object() {
        command.clone()
    } else {
        serde_json::json!({"command": command})
    };
    let value = serialize_l1_for_write(&record)?;
    crate::action::write_json_atomic(&l1_command_path(dir), &value)
}

pub fn transition_l1_record(dir: &Path, next: &CommandRecord) -> Result<CommandRecord> {
    let old = load_l1_record(dir)?
        .ok_or_else(|| state_err(format!("L1 记录不存在: {}", l1_command_path(dir).display())))?;
    if old.status != CommandStatus::Running {
        if old == *next {
            return Ok(old);
        }
        return Err(state_err(format!(
            "L1 记录已处于终态 {}，拒绝改写载荷",
            old.status.as_str()
        )));
    }
    if next.status == CommandStatus::Running {
        return Err(state_err("状态转换目标不得仍为 running"));
    }
    if next.cmd_seq != old.cmd_seq
        || next.operate_id != old.operate_id
        || next.transaction_id != old.transaction_id
        || next.created_at != old.created_at
        || next.command != old.command
        || next.spec != old.spec
        || next.kind != old.kind
    {
        return Err(state_err(format!(
            "状态转换不得修改不可变字段: cmd_seq={}",
            old.cmd_seq
        )));
    }
    let value = serialize_l1_for_write(next)?;
    crate::action::write_json_atomic(&l1_command_path(dir), &value)?;
    Ok(next.clone())
}

pub fn mark_l1_failed_or_recovered(dir: &Path, terminal: CommandStatus) -> Result<CommandRecord> {
    if !matches!(terminal, CommandStatus::Failed | CommandStatus::Recovered) {
        return Err(state_err("mark_l1_failed_or_recovered 仅接受 failed/recovered"));
    }
    let old = load_l1_record(dir)?
        .ok_or_else(|| state_err(format!("L1 记录不存在: {}", l1_command_path(dir).display())))?;
    let mut next = old;
    next.status = terminal;
    next.effect_kind = EffectKind::NoneEffect;
    next.l2_block = None;
    next.l2_digest_after = None;
    next.state_digest_after = None;
    transition_l1_record(dir, &next)
}

pub fn load_l1_records(db: &StateDb) -> Result<Vec<CommandRecord>> {
    let operations = db.dir.join("operations");
    match std::fs::symlink_metadata(&operations) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
                return Err(state_err(format!(
                    "operations 路径不是普通目录: {}",
                    operations.display()
                )));
            }
        }
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(Vec::new())
        }
        Err(error) => {
            return Err(XpkgError::from_io_error(
                "E_STATE_FAILED",
                "state",
                &error,
            ))
        }
    }
    let entries = std::fs::read_dir(&operations)
        .map_err(|error| XpkgError::from_io_error("E_STATE_FAILED", "state", &error))?;
    let mut records = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|error| XpkgError::from_io_error("E_STATE_FAILED", "state", &error))?;
        let file_type = entry
            .file_type()
            .map_err(|error| XpkgError::from_io_error("E_STATE_FAILED", "state", &error))?;
        if file_type.is_symlink() || !file_type.is_dir() {
            continue;
        }
        if let Some(record) = load_l1_record(&entry.path())? {
            records.push(record);
        }
    }
    records.sort_by_key(|record| record.cmd_seq);
    let mut seen_seq = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    for record in &records {
        if !seen_seq.insert(record.cmd_seq) {
            return Err(history_err(format!(
                "L1 记录 cmd_seq 重复: {}",
                record.cmd_seq
            )));
        }
        if !seen_ids.insert(record.operate_id.clone()) {
            return Err(history_err(format!(
                "L1 记录 operate_id 重复: {}",
                record.operate_id
            )));
        }
    }
    Ok(records)
}

pub fn fold_l1_from_disk(db: &StateDb) -> Result<Vec<L2Block>> {
    let records = load_l1_records(db)?;
    fold_l2(&records)
}

pub fn write_l2_projection(db: &StateDb, blocks: &[L2Block]) -> Result<ActionStream> {
    let stream = ActionStream {
        format_version: 1,
        blocks: blocks.to_vec(),
        l2_digest: l2_digest(blocks)?,
    };
    crate::atomic_fs::create_dir_all_synced(&db.dir)?;
    let value = crate::schema::to_value(&stream, "action-stream.json", crate::internal_schema::action_stream())
        .map_err(|e| state_err(e).fail_closed())?;
    crate::action::write_json_atomic(&db.dir.join("action-stream.json"), &value)?;
    Ok(stream)
}

pub fn read_l2_projection(db: &StateDb) -> Result<Option<ActionStream>> {
    let path = db.dir.join("action-stream.json");
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None)
        }
        Err(error) => {
            return Err(XpkgError::from_io_error(
                "E_STATE_FAILED",
                "state",
                &error,
            ))
        }
    };
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(state_err(format!(
            "action-stream.json 不是普通文件: {}",
            path.display()
        )));
    }
    let bytes = std::fs::read(&path)
        .map_err(|error| XpkgError::from_io_error("E_STATE_FAILED", "state", &error))?;
    let label = path.display().to_string();
    let value = crate::json_io::parse_strict_json(&bytes, &label).map_err(state_err)?;
    let stream: ActionStream = crate::schema::from_value(value, "action-stream.json", crate::internal_schema::action_stream())
        .map_err(|error| state_err(format!("{label} 反序列化失败: {error}")))?;
    if stream.format_version != 1 {
        return Err(state_err(format!(
            "action-stream format_version 非法: {}",
            stream.format_version
        ))
        .fail_closed());
    }
    let expected = l2_digest(&stream.blocks)?;
    if stream.l2_digest != expected {
        return Err(state_err(format!(
            "action-stream l2_digest 不一致: 记录 {}，重算 {}",
            stream.l2_digest, expected
        ))
        .fail_closed());
    }
    Ok(Some(stream))
}

pub fn normalize_logical_key(raw: &str) -> Result<String> {
    if !raw.starts_with('/') {
        return Err(path_err(format!("LogicalKey 必须以 / 开头: {raw:?}")));
    }
    if raw.chars().any(|ch| ch.is_control() || ch == '\\') {
        return Err(path_err(format!(
            "LogicalKey 不得包含控制字符或反斜杠: {raw:?}"
        )));
    }
    if raw == "/" {
        return Ok("/".to_string());
    }
    let mut segments = Vec::new();
    for segment in raw[1..].split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(path_err(format!("LogicalKey 包含非法路径段: {raw:?}")));
        }
        segments.push(segment);
    }
    Ok(format!("/{}", segments.join("/")))
}

pub fn join_logical_key(logical_prefix: &str, relative: &str) -> Result<String> {
    let prefix = normalize_logical_key(logical_prefix)?;
    if relative.is_empty() || relative == "/" {
        return Ok(prefix);
    }
    let joined = if prefix == "/" {
        format!("/{relative}")
    } else {
        format!("{prefix}/{relative}")
    };
    normalize_logical_key(&joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema;
    use serde_json::json;

    fn repo_fixture_values(name: &str) -> Vec<(String, Value)> {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut dirs = Vec::new();
        for candidate in [
            manifest_dir.join("../docs/examples/schemas").join(name),
            manifest_dir.join("docs/examples/schemas").join(name),
        ] {
            if candidate.is_dir() && !dirs.contains(&candidate) {
                dirs.push(candidate);
            }
        }
        let mut values = Vec::new();
        if let Some(dir) = dirs.first() {
            let mut paths: Vec<_> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
                .collect();
            paths.sort();
            for path in paths {
                let text = std::fs::read_to_string(&path).unwrap();
                let value: Value = serde_json::from_str(&text).unwrap();
                values.push((path.to_string_lossy().to_string(), value));
            }
        }
        values
    }

    fn inline_installed_fixture() -> Value {
        json!({
            "spec": "xpn/4",
            "type": "installed-state",
            "root": "/opt/demo-root",
            "generation": 1,
            "source_l2_digest": digest('a'),
            "packages": {
                "package:demo#default": {
                    "name": "demo",
                    "version": "1.0.0",
                    "codename": "dev",
                    "build_id": "default",
                    "package_sha256": raw_sha('b'),
                    "provider": "package",
                    "scope": "",
                    "source_id": "local",
                    "as": "tar",
                    "dependencies": {},
                    "prerequisites": {},
                    "origin_cmd_seq": 1
                }
            },
            "package_files": {
                "package:demo#default": ["/usr/share/demo/file.txt"]
            },
            "installed_files": {
                "/usr/share/demo/file.txt": {
                    "package_id": "package:demo#default",
                    "kind": "file",
                    "sha256": raw_sha('c'),
                    "size": 5,
                    "mode": 420,
                    "uid": 0,
                    "gid": 0,
                    "target": null,
                    "conffile": false
                }
            }
        })
    }

    fn digest(ch: char) -> String {
        format!("sha256:{}", std::iter::repeat(ch).take(64).collect::<String>())
    }

    fn raw_sha(ch: char) -> String {
        std::iter::repeat(ch).take(64).collect()
    }

    fn block(cmd_seq: u64, instance: &str, action: &str, version: &str) -> L2Block {
        L2Block {
            block_id: format!("blk-{cmd_seq}"),
            origin_cmd_seq: cmd_seq,
            origin_operate_id: format!("op-{cmd_seq}"),
            kind: if action == "remove" { "remove" } else { "install" }.to_string(),
            actions: vec![L2Action {
                instance_id: instance.to_string(),
                action: action.to_string(),
                version: version.to_string(),
                strategy: "tar".to_string(),
            }],
            target_instances: vec![instance.to_string()],
            metadata: json!({"release": "demo"}),
            input_sha256: raw_sha('a'),
        }
    }

    fn running_record(cmd_seq: u64, operate_id: &str) -> CommandRecord {
        CommandRecord {
            spec: "xpn/4".to_string(),
            kind: "command-record".to_string(),
            cmd_seq,
            operate_id: operate_id.to_string(),
            transaction_id: operate_id.to_string(),
            command: json!({"name": "install", "instance": format!("package:demo#{cmd_seq}")}),
            status: CommandStatus::Running,
            effect_kind: EffectKind::NoneEffect,
            l2_block: None,
            l2_digest_after: None,
            state_digest_after: None,
            created_at: "2026-12-11T00:00:00Z".to_string(),
        }
    }

    fn committed_push(
        cmd_seq: u64,
        operate_id: &str,
        block: L2Block,
        l2_digest_after: String,
    ) -> CommandRecord {
        CommandRecord {
            spec: "xpn/4".to_string(),
            kind: "command-record".to_string(),
            cmd_seq,
            operate_id: operate_id.to_string(),
            transaction_id: operate_id.to_string(),
            command: json!({"name": "install"}),
            status: CommandStatus::Committed,
            effect_kind: EffectKind::Push,
            l2_block: Some(block),
            l2_digest_after: Some(l2_digest_after),
            state_digest_after: Some(digest('c')),
            created_at: "2026-12-11T00:00:00Z".to_string(),
        }
    }

    fn committed_noop(
        cmd_seq: u64,
        operate_id: &str,
        effect_kind: EffectKind,
        l2_digest_after: String,
    ) -> CommandRecord {
        CommandRecord {
            spec: "xpn/4".to_string(),
            kind: "command-record".to_string(),
            cmd_seq,
            operate_id: operate_id.to_string(),
            transaction_id: operate_id.to_string(),
            command: json!({"name": if effect_kind == EffectKind::Pop { "undo" } else { "check" }}),
            status: CommandStatus::Committed,
            effect_kind,
            l2_block: None,
            l2_digest_after: Some(l2_digest_after),
            state_digest_after: Some(digest('d')),
            created_at: "2026-12-11T00:00:00Z".to_string(),
        }
    }

    fn non_committed(cmd_seq: u64, operate_id: &str, status: CommandStatus) -> CommandRecord {
        let mut record = running_record(cmd_seq, operate_id);
        record.status = status;
        record
    }

    #[test]
    fn embedded_command_record_schema_accepts_examples_and_rejects_invalid() {
        let mut saw_repo_valid = false;
        for (label, value) in repo_fixture_values("command-record") {
            if label.ends_with("valid.json") {
                saw_repo_valid = true;
                assert!(schema::command_record().validate(&value).is_ok(), "repo valid rejected: {label}");
            } else {
                assert!(schema::command_record().validate(&value).is_err(), "invalid command-record was accepted: {label}");
            }
        }
        assert!(saw_repo_valid || repo_fixture_values("command-record").is_empty());

        let base_value = serde_json::to_value(committed_push(
            1,
            "op-1",
            block(1, "package:demo#1", "install", "1.0.0"),
            digest('b'),
        ))
        .unwrap();
        assert!(schema::command_record().validate(&base_value).is_ok());
        let mut bad_seq = base_value.clone();
        bad_seq["cmd_seq"] = json!(0);
        assert!(schema::command_record().validate(&bad_seq).is_err());
        let mut bad_unknown = base_value.clone();
        bad_unknown["unexpected"] = json!(true);
        assert!(schema::command_record().validate(&bad_unknown).is_err());
        let mut bad_digest = base_value;
        bad_digest["l2_digest_after"] = json!("not-a-digest");
        assert!(schema::command_record().validate(&bad_digest).is_err());

        let pop_block = block(2, "package:demo#2", "remove", "1.0.0");
        let pop = committed_push(2, "op-2", pop_block, digest('b'));
        let mut pop_value = serde_json::to_value(pop).unwrap();
        pop_value["status"] = json!("committed");
        pop_value["effect_kind"] = json!("pop");
        pop_value["l2_block"] = Value::Null;
        assert!(schema::command_record().validate(&pop_value).is_ok());

        let mut empty_value = pop_value.clone();
        empty_value["effect_kind"] = json!("empty");
        assert!(schema::command_record().validate(&empty_value).is_ok());

        let mut running_value = empty_value;
        running_value["status"] = json!("running");
        running_value["effect_kind"] = json!("none");
        running_value["l2_digest_after"] = Value::Null;
        running_value["state_digest_after"] = Value::Null;
        assert!(schema::command_record().validate(&running_value).is_ok());
    }

    #[test]
    fn embedded_installed_state_schema_accepts_valid_and_rejects_invalid() {
        let repo_values = repo_fixture_values("installed-state");
        for (label, value) in &repo_values {
            if label.ends_with("valid.json") {
                assert!(schema::installed_state().validate(value).is_ok(), "repo valid rejected: {label}");
            } else {
                assert!(schema::installed_state().validate(value).is_err(), "invalid installed-state was accepted: {label}");
            }
        }
        assert!(schema::installed_state().validate(&inline_installed_fixture()).is_ok());
        let mut bad_owner = inline_installed_fixture();
        bad_owner["installed_files"]["/usr/share/demo/file.txt"]["package_id"] = json!("");
        assert!(schema::installed_state().validate(&bad_owner).is_err());
        let mut extra = inline_installed_fixture();
        extra["broken"] = json!([]);
        assert!(schema::installed_state().validate(&extra).is_err());
        let mut bad_hash = inline_installed_fixture();
        bad_hash["installed_files"]["/usr/share/demo/file.txt"]["sha256"] = json!("zz");
        assert!(schema::installed_state().validate(&bad_hash).is_err());
    }

    #[test]
    fn dto_serialization_passes_installed_state_schema() {
        let mut fixtures: Vec<Value> = repo_fixture_values("installed-state")
            .into_iter()
            .map(|(_, value)| value)
            .filter(|value| schema::installed_state().validate(value).is_ok())
            .collect();
        fixtures.push(inline_installed_fixture());
        for fixture in fixtures {
            let state: InstalledState = serde_json::from_value(fixture.clone()).unwrap();
            let roundtrip = serde_json::to_value(&state).unwrap();
            assert_eq!(roundtrip, fixture);
            assert!(schema::installed_state().validate(&roundtrip).is_ok());

            let mut state_without_deb = state;
            for package in state_without_deb.packages.values_mut() {
                package.deb_name = None;
            }
            let value = serde_json::to_value(&state_without_deb).unwrap();
            for package in value["packages"].as_object().unwrap().values() {
                assert!(!package.as_object().unwrap().contains_key("deb_name"));
            }
            assert!(schema::installed_state().validate(&value).is_ok());
        }
    }

    #[test]
    fn canonical_digest_is_key_order_independent_and_block_order_sensitive() {
        let first: Value = serde_json::from_str(r#"{"a":1,"b":{"y":2,"x":3}}"#).unwrap();
        let second: Value = serde_json::from_str(r#"{"b":{"x":3,"y":2},"a":1}"#).unwrap();
        assert_eq!(canonical_json_bytes(&first), canonical_json_bytes(&second));
        assert_eq!(
            prefixed_digest(&canonical_json_bytes(&first)),
            prefixed_digest(&canonical_json_bytes(&second))
        );

        let b1 = block(1, "package:a#1", "install", "1.0.0");
        let b2 = block(2, "package:b#1", "install", "1.0.0");
        let forward = l2_digest(&[b1.clone(), b2.clone()]).unwrap();
        let reverse = l2_digest(&[b2, b1.clone()]).unwrap();
        assert_ne!(forward, reverse);
        assert!(forward.starts_with("sha256:"));
        assert_eq!(forward.len(), 71);
        assert_eq!(forward, l2_digest(&[b1.clone(), block(2, "package:b#1", "install", "1.0.0")]).unwrap());
        assert_eq!(
            forward,
            prefixed_digest(&canonical_json_bytes(&serde_json::to_value(vec![
                block(1, "package:a#1", "install", "1.0.0"),
                block(2, "package:b#1", "install", "1.0.0"),
            ]).unwrap()))
        );
    }

    #[test]
    fn state_tables_digest_only_covers_three_tables() {
        let packages = json!({"package:a#1": {"name": "a"}});
        let package_files = json!({"package:a#1": ["/opt/a/bin/a"]});
        let installed_files = json!({"/opt/a/bin/a": {"package_id": "package:a#1"}});
        let digest_value = state_tables_digest(&packages, &package_files, &installed_files);
        assert!(digest_value.starts_with("sha256:"));
        let expected = prefixed_digest(&canonical_json_bytes(&json!({
            "packages": packages,
            "package_files": package_files,
            "installed_files": installed_files,
        })));
        assert_eq!(digest_value, expected);
        assert_ne!(
            digest_value,
            state_tables_digest(&json!({"package:a#1": {"name": "b"}}), &package_files, &installed_files)
        );
    }

    #[test]
    fn semantic_validation_enforces_cross_field_rules() {
        let valid = committed_push(
            1,
            "op-1",
            block(1, "package:a#1", "install", "1.0.0"),
            digest('b'),
        );
        assert!(validate_command_record_semantics(&valid).is_ok());

        let mut bad = valid.clone();
        bad.l2_block = None;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = valid.clone();
        bad.effect_kind = EffectKind::NoneEffect;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = valid.clone();
        bad.effect_kind = EffectKind::Empty;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = valid.clone();
        bad.l2_block.as_mut().unwrap().origin_cmd_seq = 2;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = valid.clone();
        bad.l2_digest_after = None;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = valid.clone();
        bad.status = CommandStatus::Running;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = committed_noop(2, "op-2", EffectKind::Pop, digest('e'));
        bad.l2_block = Some(block(2, "package:a#1", "remove", "1.0.0"));
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = committed_noop(2, "op-2", EffectKind::Pop, digest('e'));
        bad.l2_digest_after = None;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = running_record(3, "op-3");
        bad.effect_kind = EffectKind::Push;
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad = running_record(3, "op-3");
        bad.l2_digest_after = Some(digest('e'));
        assert!(validate_command_record_semantics(&bad).is_err());

        let mut bad_format = running_record(3, "op-3");
        bad_format.created_at = "2026-12-11 00:00:00".to_string();
        assert!(schema::command_record().validate(&serde_json::to_value(&bad_format).unwrap()).is_err());
        assert!(parse_command_record_value(serde_json::to_value(&bad_format).unwrap()).is_err());
    }

    #[test]
    fn fold_handles_push_empty_multi_action_pop_and_non_committed() {
        let first = block(1, "package:a#1", "install", "1.0.0");
        let first_stack = vec![first.clone()];
        let first_digest = l2_digest(&first_stack).unwrap();

        let mut multi = block(3, "package:b#1", "install", "2.0.0");
        multi.actions.push(L2Action {
            instance_id: "package:c#1".to_string(),
            action: "install".to_string(),
            version: "2.0.0".to_string(),
            strategy: "deb".to_string(),
        });
        multi.target_instances.push("package:c#1".to_string());

        let two_stack = vec![first.clone(), multi.clone()];
        let two_digest = l2_digest(&two_stack).unwrap();
        let empty_digest = l2_digest(&[]).unwrap();

        let records = vec![
            committed_push(1, "op-1", first.clone(), first_digest.clone()),
            committed_noop(2, "op-2", EffectKind::Empty, first_digest.clone()),
            committed_push(3, "op-3", multi.clone(), two_digest.clone()),
            non_committed(4, "op-4", CommandStatus::Failed),
            non_committed(5, "op-5", CommandStatus::Running),
            non_committed(6, "op-6", CommandStatus::Recovered),
            committed_noop(7, "op-7", EffectKind::Pop, first_digest.clone()),
            committed_noop(8, "op-8", EffectKind::Pop, empty_digest.clone()),
        ];
        for record in &records {
            validate_command_record_semantics(record).unwrap();
        }

        let folded = fold_l2(&records).unwrap();
        assert!(folded.is_empty());

        let after_undo = fold_l2(&records[..7]).unwrap();
        assert_eq!(after_undo, first_stack);
        assert_eq!(l2_digest(&after_undo).unwrap(), first_digest);

        let before_undo = fold_l2(&records[..6]).unwrap();
        assert_eq!(before_undo, two_stack);
        assert_eq!(l2_digest(&before_undo).unwrap(), two_digest);
        assert_eq!(before_undo[1].actions.len(), 2);

        let mut unsorted = records.clone();
        unsorted.reverse();
        assert_eq!(fold_l2(&unsorted).unwrap(), folded);
    }

    #[test]
    fn fold_lifo_reduction_identity_with_deterministic_sequence() {
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self
                    .0
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                self.0 >> 33
            }
        }

        let mut rng = Lcg(0x5eed_1234_abcd_9876);
        let mut records = Vec::new();
        let mut simulated: Vec<L2Block> = Vec::new();
        let mut history_stacks: Vec<Vec<L2Block>> = vec![Vec::new()];
        let mut pop_points: Vec<(usize, Vec<L2Block>)> = Vec::new();
        let mut committed_points: Vec<(usize, Vec<L2Block>, String)> = Vec::new();

        for step in 1..=240u64 {
            let choice = rng.next() % 10;
            let operate_id = format!("op-{step}");
            let record = match choice {
                0..=3 => {
                    let count = 1 + (rng.next() % 3) as usize;
                    let mut actions = Vec::new();
                    let mut targets = Vec::new();
                    let kind = if rng.next() % 5 == 0 { "remove" } else { "install" };
                    for index in 0..count {
                        let instance = format!("package:p{step}-{index}#1");
                        actions.push(L2Action {
                            instance_id: instance.clone(),
                            action: if kind == "remove" { "remove" } else { "install" }.to_string(),
                            version: format!("1.{}.{}", step % 10, index),
                            strategy: if index % 2 == 0 { "tar" } else { "deb" }.to_string(),
                        });
                        targets.push(instance);
                    }
                    let block = L2Block {
                        block_id: format!("blk-{step}"),
                        origin_cmd_seq: step,
                        origin_operate_id: operate_id.clone(),
                        kind: kind.to_string(),
                        actions,
                        target_instances: targets,
                        metadata: json!({"step": step}),
                        input_sha256: raw_sha('b'),
                    };
                    simulated.push(block.clone());
                    committed_push(step, &operate_id, block, l2_digest(&simulated).unwrap())
                }
                4..=5 => committed_noop(
                    step,
                    &operate_id,
                    EffectKind::Empty,
                    l2_digest(&simulated).unwrap(),
                ),
                6..=8 if !simulated.is_empty() => {
                    simulated.pop();
                    let stack_after = simulated.clone();
                    let record = committed_noop(
                        step,
                        &operate_id,
                        EffectKind::Pop,
                        l2_digest(&simulated).unwrap(),
                    );
                    pop_points.push((records.len(), stack_after));
                    record
                }
                _ => {
                    let status = match rng.next() % 3 {
                        0 => CommandStatus::Failed,
                        1 => CommandStatus::Running,
                        _ => CommandStatus::Recovered,
                    };
                    non_committed(step, &operate_id, status)
                }
            };
            records.push(record.clone());
            if record.status == CommandStatus::Committed {
                let snapshot = simulated.clone();
                let digest_after = l2_digest(&snapshot).unwrap();
                assert_eq!(record.l2_digest_after.as_deref(), Some(digest_after.as_str()));
                history_stacks.push(snapshot.clone());
                committed_points.push((records.len() - 1, snapshot, digest_after));
            }
        }

        assert!(!pop_points.is_empty());
        let folded = fold_l2(&records).unwrap();
        assert_eq!(folded, simulated);
        assert_eq!(
            l2_digest(&folded).unwrap(),
            l2_digest(&simulated).unwrap()
        );

        for (index, stack, digest_after) in &committed_points {
            let prefix = fold_l2(&records[..=*index]).unwrap();
            assert_eq!(&prefix, stack);
            assert_eq!(&l2_digest(&prefix).unwrap(), digest_after);
            assert_eq!(
                records[*index].l2_digest_after.as_deref(),
                Some(digest_after.as_str())
            );
        }
        for (_index, stack_after) in &pop_points {
            assert!(
                history_stacks.contains(stack_after),
                "pop 后的栈必须等于某个历史 committed 前缀栈"
            );
        }
    }

    #[test]
    fn pop_does_not_mutate_l1_inputs_and_empty_stack_pop_fails() {
        let b1 = block(1, "package:a#1", "install", "1.0.0");
        let stack1 = vec![b1.clone()];
        let records = vec![
            committed_push(1, "op-1", b1, l2_digest(&stack1).unwrap()),
            committed_noop(2, "op-2", EffectKind::Pop, l2_digest(&[]).unwrap()),
        ];
        let before = records.clone();
        let folded = fold_l2(&records).unwrap();
        assert!(folded.is_empty());
        assert_eq!(records, before);

        let illegal = vec![
            committed_noop(1, "op-1", EffectKind::Pop, l2_digest(&[]).unwrap()),
        ];
        assert!(fold_l2(&illegal).is_err());

        let illegal_twice = vec![
            committed_push(
                1,
                "op-1",
                block(1, "package:a#1", "install", "1.0.0"),
                digest('b'),
            ),
            committed_noop(2, "op-2", EffectKind::Pop, l2_digest(&[]).unwrap()),
            committed_noop(3, "op-3", EffectKind::Pop, l2_digest(&[]).unwrap()),
        ];
        assert!(fold_l2(&illegal_twice).is_err());

        let duplicate_seq = vec![
            non_committed(1, "op-1", CommandStatus::Running),
            non_committed(1, "op-2", CommandStatus::Running),
        ];
        assert!(fold_l2(&duplicate_seq).is_err());
    }

    #[test]
    fn l1_record_lifecycle_and_terminal_immutability() {
        let temp = tempfile::tempdir().unwrap();
        let db = StateDb::at(temp.path());
        let operations = db.dir.join("operations");
        let dir1 = operations.join("op-1");

        let running = running_record(1, "op-1");
        write_new_l1_record(&db, &dir1, &running).unwrap();
        assert_eq!(load_l1_record(&dir1).unwrap(), Some(running.clone()));
        assert!(write_new_l1_record(&db, &dir1, &running).is_err());

        let outside = temp.path().join("outside-op");
        assert!(write_new_l1_record(&db, &outside, &running_record(9, "op-9")).is_err());
        let committed_direct = {
            let mut rec = running_record(2, "op-2");
            rec.status = CommandStatus::Committed;
            rec
        };
        assert!(write_new_l1_record(&db, &operations.join("op-2"), &committed_direct).is_err());

        let mut invalid_combo = running.clone();
        invalid_combo.status = CommandStatus::Committed;
        assert!(transition_l1_record(&dir1, &invalid_combo).is_err());

        let block1 = block(1, "package:a#1", "install", "1.0.0");
        let digest1 = l2_digest(&[block1.clone()]).unwrap();
        let committed = {
            let mut rec = running.clone();
            rec.status = CommandStatus::Committed;
            rec.effect_kind = EffectKind::Push;
            rec.l2_block = Some(block1);
            rec.l2_digest_after = Some(digest1);
            rec.state_digest_after = Some(digest('c'));
            rec
        };
        assert_eq!(
            transition_l1_record(&dir1, &committed).unwrap(),
            committed
        );
        assert_eq!(load_l1_record(&dir1).unwrap(), Some(committed.clone()));

        assert_eq!(transition_l1_record(&dir1, &committed).unwrap(), committed);
        let mut tampered = committed.clone();
        tampered.state_digest_after = Some(digest('f'));
        assert!(transition_l1_record(&dir1, &tampered).is_err());
        let mut changed_command = committed.clone();
        changed_command.command = json!({"name": "remove"});
        assert!(transition_l1_record(&dir1, &changed_command).is_err());

        let dir2 = operations.join("op-2");
        write_new_l1_record(&db, &dir2, &running_record(2, "op-2")).unwrap();
        let recovered = mark_l1_failed_or_recovered(&dir2, CommandStatus::Recovered).unwrap();
        assert_eq!(recovered.status, CommandStatus::Recovered);
        assert_eq!(recovered.effect_kind, EffectKind::NoneEffect);
        assert!(recovered.l2_block.is_none());
        assert!(recovered.l2_digest_after.is_none());
        assert!(recovered.state_digest_after.is_none());
        assert_eq!(recovered.created_at, running_record(2, "op-2").created_at);
        assert!(mark_l1_failed_or_recovered(&dir2, CommandStatus::Running).is_err());
        assert_eq!(
            mark_l1_failed_or_recovered(&dir2, CommandStatus::Recovered).unwrap(),
            recovered
        );

        let dir3 = operations.join("op-3");
        let running3 = running_record(3, "op-3");
        write_new_l1_record(&db, &dir3, &running3).unwrap();
        let failed = mark_l1_failed_or_recovered(&dir3, CommandStatus::Failed).unwrap();
        assert_eq!(failed.status, CommandStatus::Failed);
        assert!(failed.l2_digest_after.is_none());

        std::fs::create_dir_all(operations.join("no-command")).unwrap();

        let loaded = load_l1_records(&db).unwrap();
        assert_eq!(
            loaded.iter().map(|record| record.cmd_seq).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(loaded[0], committed);
        assert_eq!(loaded[1], recovered);
        assert_eq!(loaded[2], failed);
        assert_eq!(fold_l1_from_disk(&db).unwrap(), vec![block(1, "package:a#1", "install", "1.0.0")]);

        let empty_temp = tempfile::tempdir().unwrap();
        let empty_db = StateDb::at(empty_temp.path());
        assert!(load_l1_records(&empty_db).unwrap().is_empty());
        assert!(fold_l1_from_disk(&empty_db).unwrap().is_empty());
    }

    #[test]
    fn l1_transition_rejects_immutable_field_changes() {
        let temp = tempfile::tempdir().unwrap();
        let db = StateDb::at(temp.path());
        let dir = db.dir.join("operations").join("op-1");
        let running = running_record(1, "op-1");
        write_new_l1_record(&db, &dir, &running).unwrap();

        let mut next = running.clone();
        next.status = CommandStatus::Failed;
        next.cmd_seq = 2;
        assert!(transition_l1_record(&dir, &next).is_err());

        let mut next = running.clone();
        next.status = CommandStatus::Failed;
        next.operate_id = "op-x".to_string();
        assert!(transition_l1_record(&dir, &next).is_err());

        let mut next = running.clone();
        next.status = CommandStatus::Failed;
        next.transaction_id = "tx-x".to_string();
        assert!(transition_l1_record(&dir, &next).is_err());

        let mut next = running.clone();
        next.status = CommandStatus::Failed;
        next.created_at = "2026-12-12T00:00:00Z".to_string();
        assert!(transition_l1_record(&dir, &next).is_err());

        let mut next = running.clone();
        next.status = CommandStatus::Failed;
        next.command = json!({"name": "remove"});
        assert!(transition_l1_record(&dir, &next).is_err());

        let mut next = running;
        next.status = CommandStatus::Running;
        assert!(transition_l1_record(&dir, &next).is_err());
    }

    #[test]
    fn action_stream_roundtrip_and_tamper_detection() {
        let temp = tempfile::tempdir().unwrap();
        let db = StateDb::at(temp.path());
        assert!(read_l2_projection(&db).unwrap().is_none());

        let blocks = vec![
            block(1, "package:a#1", "install", "1.0.0"),
            block(2, "package:b#1", "remove", "1.0.0"),
        ];
        let stream = write_l2_projection(&db, &blocks).unwrap();
        assert_eq!(stream.format_version, 1);
        assert_eq!(stream.blocks, blocks);
        assert_eq!(stream.l2_digest, l2_digest(&blocks).unwrap());
        assert_eq!(read_l2_projection(&db).unwrap(), Some(stream.clone()));

        let path = db.dir.join("action-stream.json");
        let mut value = crate::action::read_json(&path).unwrap();
        value["l2_digest"] = json!(digest('0'));
        crate::action::write_json_atomic(&path, &value).unwrap();
        assert!(read_l2_projection(&db).is_err());

        value["l2_digest"] = json!(stream.l2_digest.clone());
        value["format_version"] = json!(2);
        crate::action::write_json_atomic(&path, &value).unwrap();
        assert!(read_l2_projection(&db).is_err());
    }

    #[test]
    fn logical_key_normalization_and_join() {
        assert_eq!(normalize_logical_key("/").unwrap(), "/");
        assert_eq!(normalize_logical_key("/a").unwrap(), "/a");
        assert_eq!(normalize_logical_key("/a/b/c").unwrap(), "/a/b/c");
        assert_eq!(normalize_logical_key("/a.b/c-d_e").unwrap(), "/a.b/c-d_e");

        for invalid in [
            "",
            "a/b",
            "//a",
            "/a//b",
            "/a/./b",
            "/a/../b",
            "/..",
            "/.",
            "/a/",
            "/a\\b",
            "/a\nb",
            "/a\0b",
            "/a\tb",
        ] {
            assert!(
                normalize_logical_key(invalid).is_err(),
                "invalid logical key accepted: {invalid:?}"
            );
        }

        assert_eq!(join_logical_key("/", "bin/demo").unwrap(), "/bin/demo");
        assert_eq!(join_logical_key("/opt/demo", "bin/demo").unwrap(), "/opt/demo/bin/demo");
        assert_eq!(join_logical_key("/opt/demo", "").unwrap(), "/opt/demo");
        assert_eq!(join_logical_key("/opt/demo", "/").unwrap(), "/opt/demo");
        assert_eq!(join_logical_key("/", "").unwrap(), "/");
        assert_eq!(join_logical_key("/", "/").unwrap(), "/");
        assert!(join_logical_key("/opt/demo", "../etc").is_err());
        assert!(join_logical_key("/opt/demo", "a//b").is_err());
        assert!(join_logical_key("/opt//demo", "bin").is_err());
        assert!(join_logical_key("opt/demo", "bin").is_err());

    }

    #[test]
    fn random_l1_l2_fold_matches_independent_reference_interpreter() {
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self
                    .0
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                self.0 >> 32
            }
        }
        fn block_key(blocks: &[L2Block]) -> Vec<u8> {
            canonical_json_bytes(&serde_json::to_value(blocks).unwrap())
        }
        let mut rng = Lcg(0x1234_5678_9abc_def0);
        let mut records: Vec<CommandRecord> = Vec::new();
        let mut reference: Vec<L2Block> = Vec::new();
        let mut history_keys: Vec<Vec<u8>> = vec![block_key(&reference)];
        let mut committed_digests: Vec<(usize, String)> = Vec::new();
        let mut saw_pop = false;
        let mut saw_noop = false;
        let mut saw_non_committed = false;
        for step in 1..=400u64 {
            let operate_id = format!("op-{step}");
            let choice = rng.next() % 10;
            let record = match choice {
                0..=3 => {
                    let count = 1 + (rng.next() % 3) as usize;
                    let mut actions = Vec::new();
                    let mut targets = Vec::new();
                    let kind = if rng.next() % 4 == 0 { "remove" } else { "install" };
                    for index in 0..count {
                        let instance = format!("package:p{}-{index}#1", step % 17);
                        actions.push(L2Action {
                            instance_id: instance.clone(),
                            action: if kind == "remove" { "remove" } else { "install" }.to_string(),
                            version: format!("1.{}.{}", step % 10, index),
                            strategy: if (step + index as u64) % 2 == 0 { "tar" } else { "deb" }.to_string(),
                        });
                        targets.push(instance);
                    }
                    let block = L2Block {
                        block_id: format!("blk-{step}"),
                        origin_cmd_seq: step,
                        origin_operate_id: operate_id.clone(),
                        kind: kind.to_string(),
                        actions,
                        target_instances: targets,
                        metadata: json!({"step": step}),
                        input_sha256: raw_sha('c'),
                    };
                    reference.push(block.clone());
                    let digest = l2_digest(&reference).unwrap();
                    committed_digests.push((records.len(), digest.clone()));
                    committed_push(step, &operate_id, block, digest)
                }
                4 => {
                    saw_noop = true;
                    let digest = l2_digest(&reference).unwrap();
                    committed_digests.push((records.len(), digest.clone()));
                    committed_noop(step, &operate_id, EffectKind::Empty, digest)
                }
                5..=7 if !reference.is_empty() => {
                    saw_pop = true;
                    reference.pop();
                    let digest = l2_digest(&reference).unwrap();
                    committed_digests.push((records.len(), digest.clone()));
                    committed_noop(step, &operate_id, EffectKind::Pop, digest)
                }
                _ => {
                    saw_non_committed = true;
                    let status = match rng.next() % 3 {
                        0 => CommandStatus::Failed,
                        1 => CommandStatus::Running,
                        _ => CommandStatus::Recovered,
                    };
                    non_committed(step, &operate_id, status)
                }
            };
            history_keys.push(block_key(&reference));
            records.push(record);
            let folded = fold_l2(&records).unwrap();
            assert_eq!(folded, reference, "step {step}");
            if records.last().unwrap().status == CommandStatus::Committed {
                let (index, expected_digest) = committed_digests.last().unwrap();
                assert_eq!(*index, records.len() - 1);
                assert_eq!(
                    records.last().unwrap().l2_digest_after.as_deref(),
                    Some(expected_digest.as_str()),
                    "step {step}"
                );
            }
            if records.last().unwrap().status == CommandStatus::Committed
                && records.last().unwrap().effect_kind == EffectKind::Pop
            {
                assert!(
                    history_keys[..history_keys.len() - 1]
                        .iter()
                        .any(|key| key == &block_key(&reference)),
                    "pop at step {step} must match a historical prefix stack"
                );
            }
        }
        assert!(saw_pop && saw_noop && saw_non_committed);
        let illegal_pop = vec![committed_noop(
            1,
            "op-empty-pop",
            EffectKind::Pop,
            l2_digest(&[]).unwrap(),
        )];
        assert!(fold_l2(&illegal_pop).is_err(), "empty-stack pop must be rejected");
    }
}
