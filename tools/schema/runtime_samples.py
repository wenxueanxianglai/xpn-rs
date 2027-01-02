#!/usr/bin/env python3
"""用真实 CLI 产物校验 v4 Schema（运行时 → Schema 方向）。

在 Linux（WSL）内运行，因为被测二进制是 Linux ELF。
流程：pack → index → resolve → contract → bundle → plan → apply → list/show/history/graph
      → verify → unbundle → unpack → error → command。

每个对象记录：来源命令、是否采样、Schema 校验结果、前 5 条错误。
未采样对象必须给出原因，不允许写成通过。

用法:
    python3 tools/schema/runtime_samples.py --xpn /path/to/xpn
"""
import argparse
import datetime
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[2]
CRATE_DIR = ROOT if (ROOT / "Cargo.toml").is_file() else ROOT / "xpn-rs"
SCHEMAS = ROOT / "docs" / "schemas"
EVIDENCE = Path(os.environ.get("XPN_AUDIT_OUT", str(Path(tempfile.gettempdir()) / "xpn-audit" / "schema")))

RESULT = {}
RAW = {}


def validate(object_name, value, source):
    schema_path = SCHEMAS / f"{object_name}.v4.schema.json"
    if not schema_path.exists():
        RESULT[object_name] = {"source": source, "status": "SCHEMA_MISSING"}
        return
    schema = json.loads(schema_path.read_text(encoding="utf-8"))
    validator = Draft202012Validator(schema)
    errors = sorted(validator.iter_errors(value), key=lambda e: list(e.path))
    RESULT[object_name] = {
        "source": source,
        "status": "PASS" if not errors else "FAIL",
        "errors": [f"{'/'.join(map(str, e.path)) or '<root>'}: {e.message}" for e in errors[:5]],
        "error_count": len(errors),
    }
    RAW[object_name] = value


def run(argv, cwd=None, ok=(0,)):
    result = subprocess.run(argv, cwd=cwd, capture_output=True, text=True)
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--xpn", default=str(CRATE_DIR / "target" / "release" / "xpn"))
    args = parser.parse_args()
    xpn = args.xpn
    work = Path(tempfile.mkdtemp(prefix="xpn-schema-"))
    project = work / "project"
    media = work / "media"
    dist = media / "dist"
    root = work / "root"
    for path in (project / "payload" / "share" / "demo", dist, root):
        path.mkdir(parents=True, exist_ok=True)
    (project / "xpkg.json").write_text(json.dumps({
        "spec": "xpn/4", "type": "xpkg", "pkg_type": "resource",
        "name": "demo", "version": "0.1.0",
        "codename": "dev", "arch": "amd64", "conffiles": ["etc/demo.conf"],
        "dependencies": {"sys": {"range": "1.0.0", "provider": "system", "environment": "demo"}},
    }, indent=2) + "\n", encoding="utf-8")
    (project / "payload" / "share" / "demo" / "version.txt").write_text("demo 0.1.0\n", encoding="utf-8")
    (project / "payload" / "etc").mkdir(parents=True, exist_ok=True)
    (project / "payload" / "etc" / "demo.conf").write_text("key=value\n", encoding="utf-8")
    (work / "profile.json").write_text(json.dumps({
        "spec": "xpn/4", "type": "profile", "name": "test", "rootdir": "/opt/demo",
        "default_strategy": "tar",
        "prefix_map": {"resource": "{rootdir}", "executable": "{rootdir}/bin"},
        "default_owner": {"uid": os.geteuid(), "gid": os.getegid()},
    }, indent=2) + "\n", encoding="utf-8")

    env_root = work / "env-root"
    env_root.mkdir()
    (env_root / "version.txt").write_text("1.0.0\n", encoding="utf-8")
    env_dir = work / "env-definitions"
    env_dir.mkdir()
    (env_dir / "demo.json").write_text(json.dumps({
        "spec": "xpn/4", "type": "environment", "name": "demo",
        "root": str(env_root), "build_root": str(env_root), "target_root": str(env_root),
        "version_kind": "semver",
        "probe": {"files": ["version.txt"], "version_command": "printf 1.0.0"},
    }), encoding="utf-8")

    commands = []

    def call(label, *argv, json_out=False):
        code, out, err = run([xpn, *argv])
        commands.append({"label": label, "command": [xpn, *argv], "exit": code,
                         "stdout_head": out[:400], "stderr_head": err[:400]})
        value = None
        if json_out:
            text = out if out.strip() else err
            try:
                value = json.loads(text)
            except json.JSONDecodeError:
                value = None
        return code, out, err, value

    # 输入协议对象
    validate("xpkg", json.loads((project / "xpkg.json").read_text(encoding="utf-8")),
             "project/xpkg.json（pack 的输入）")
    validate("profile", json.loads((work / "profile.json").read_text(encoding="utf-8")),
             "profile.json（contract/bundle 的输入）")
    trust_path = work / "trust.json"
    trust_path.write_text(json.dumps({
        "spec": "xpn/4", "type": "trust", "signature": {"mode": "optional"},
    }) + "\n", encoding="utf-8")
    validate("trust", json.loads(trust_path.read_text(encoding="utf-8")),
             "trust.json（verify 的输入）")

    call("pack", "pack", "--in", str(project), "--out", str(dist), "--arch", "amd64")
    zxp = next(iter(dist.glob("*.zxp")), None)
    index_out = media / "xp_index.json"
    call("index", "index", "--in", str(dist), "--out", str(index_out), "--in_env_dir", str(env_dir))
    if index_out.exists():
        validate("index", json.loads(index_out.read_text(encoding="utf-8")), "xpn index 输出")
    lock_out = media / "xp_lock.json"
    call("resolve", "resolve", "--in", str(media), "--out", str(lock_out))
    if lock_out.exists():
        validate("lock", json.loads(lock_out.read_text(encoding="utf-8")), "xpn resolve 输出")
    contract_out = media / "contract.json"
    code, _, _, _ = call("contract", "contract", "--in", str(media), "--profile_mode", "file",
                         "--in_profile", str(work / "profile.json"),
                         "--deployment_id", "runtime-samples", "--out", str(contract_out))
    if contract_out.exists():
        validate("contract", json.loads(contract_out.read_text(encoding="utf-8")), "xpn contract 输出")
    xpse = work / "demo.xpse"
    call("bundle", "bundle", "--in", str(media), "--profile_mode", "file",
         "--in_profile", str(work / "profile.json"), "--out", str(xpse))
    if xpse.exists():
        with zipfile.ZipFile(xpse) as archive:
            validate("media", json.loads(archive.read("media.json")), "XPSE media.json")
    if (media / "environments.json").exists():
        validate("environments", json.loads((media / "environments.json").read_text(encoding="utf-8")),
                 "xpn index environments.json")

    plan_out = work / "plan.json"
    code, _, _, plan_stdout = call("plan", "plan", "--plan_command", "install", "--in", str(xpse),
                                   "--install_root", str(root), "--out", str(plan_out), "--json",
                                   json_out=True)
    plan_value = None
    if plan_out.exists():
        plan_value = json.loads(plan_out.read_text(encoding="utf-8"))
        validate("plan", plan_value, "xpn plan --out 输出")
    elif plan_stdout:
        validate("plan", plan_stdout, "xpn plan --json stdout")

    if plan_out.exists():
        stage_out = work / "stage"
        call("stage", "stage", "--in", str(plan_out), "--media", str(xpse), "--out", str(stage_out))
        if (stage_out / "stage-manifest.json").exists():
            validate("stage-manifest", json.loads((stage_out / "stage-manifest.json").read_text(encoding="utf-8")),
                     "xpn stage 输出")
            strategy_out = work / "strategy"
            call("strategy", "strategy", "--in", str(stage_out / "stage-manifest.json"),
                 "--strategy", "tar", "--out", str(strategy_out))
            if (strategy_out / "artifact-manifest.json").exists():
                validate("artifact-manifest", json.loads((strategy_out / "artifact-manifest.json").read_text(encoding="utf-8")),
                         "xpn strategy 输出")
        _, _, _, value = call("apply", "apply", "--in", str(plan_out), "--media", str(xpse),
                              "--json", json_out=True)
        if value is not None:
            validate("apply-result", value, "xpn apply --json stdout")
        _, _, _, value = call("install", "install", "--in", str(plan_out), "--media", str(xpse),
                              "--target", "package:demo#default", "--json", json_out=True)
        if value is not None:
            validate("install-result", value, "xpn install --json stdout")
    else:
        call("deploy", "deploy", "--in", str(xpse), "--install_root", str(root), "--json")

    _, _, _, value = call("check-installed", "check", "--installed", "--install_root", str(root),
                          "--json", json_out=True)
    if value is not None:
        validate("integrity-report", value, "xpn check --installed --json stdout")

    state_dir = root / ".xpn"
    installed = state_dir / "installed.json"
    if installed.exists():
        validate("installed-state", json.loads(installed.read_text(encoding="utf-8")),
                 "安装根 .xpn/installed.json")
    ledgers = [
        path for path in ((state_dir / "files").rglob("*.json") if (state_dir / "files").exists() else [])
        if path.name not in ("index.json", "external-dirs.json")
    ]
    if ledgers:
        validate("file-ledger", json.loads(ledgers[0].read_text(encoding="utf-8")),
                 f"{ledgers[0].relative_to(root)}")
    if (state_dir / "files" / "index.json").exists():
        validate("file-ownership",
                 json.loads((state_dir / "files" / "index.json").read_text(encoding="utf-8")),
                 ".xpn/files/index.json")
    operations = sorted((state_dir / "operations").glob("*")) if (state_dir / "operations").exists() else []
    if operations:
        op_dir = operations[-1]
        for object_name, file_name in (("operation", "operation.json"),
                                       ("operation-result", "result.json"),
                                       ("transaction", "transaction.json")):
            path = op_dir / file_name
            if path.exists():
                validate(object_name, json.loads(path.read_text(encoding="utf-8")),
                         f"{path.relative_to(root)}")
        changes = list(op_dir.rglob("*.json"))
        for path in changes:
            if "package" in path.name or path.parent.name == "packages":
                try:
                    value = json.loads(path.read_text(encoding="utf-8"))
                except json.JSONDecodeError:
                    continue
                if isinstance(value, dict) and "instance_id" in value and "action" in value:
                    validate("package-change", value, f"{path.relative_to(root)}")
                    break
        for path in changes:
            if path.parent.name == "bindings":
                validate("binding-change", json.loads(path.read_text(encoding="utf-8")),
                         f"{path.relative_to(root)}")
                break

    _, _, _, value = call("list", "list", "--install_root", str(root), "--json", json_out=True)
    if value is not None:
        validate("installed-list", value, "xpn list --json stdout")
    _, _, _, value = call("show", "show", "--install_root", str(root), "--target", "demo", "--json",
                          json_out=True)
    if value is not None:
        validate("installed-instance", value, "xpn show --json stdout")
    _, _, _, value = call("history-list", "history", "list", "--install_root", str(root), "--json",
                          json_out=True)
    if value is not None:
        validate("history-list", value, "xpn history list --json stdout")
    operate_id = None
    if value and isinstance(value, dict):
        items = value.get("items") or value.get("operations") or []
        if items and isinstance(items, list) and isinstance(items[0], dict):
            operate_id = items[0].get("operate_id")
    if operate_id:
        _, _, _, value = call("history", "history", "show", "--install_root", str(root),
                              "--operate_id", operate_id, "--json", json_out=True)
        if value is not None:
            validate("history", value, "xpn history show --json stdout")
        _, _, _, value = call("package-diff", "history", "diff", "--install_root", str(root),
                              "--operate_id", operate_id, "--json", json_out=True)
        if value is not None:
            validate("package-diff", value, "xpn history diff --json stdout")
    _, _, _, value = call("graph", "graph", "--installed", "--install_root", str(root), "--json",
                          json_out=True)
    if value is not None:
        validate("dependency-graph", value, "xpn graph --installed --json stdout")

    gnupg = work / "gnupg"
    gnupg.mkdir(mode=0o700)
    batch = work / "gpg-batch"
    batch.write_text("Key-Type: RSA\nKey-Length: 2048\nName-Real: Runtime Samples\nName-Email: runtime@example.invalid\nExpire-Date: 0\n%no-protection\n%commit\n", encoding="utf-8")
    generated = subprocess.run(["gpg", "--batch", "--generate-key", str(batch)], env={**os.environ, "GNUPGHOME": str(gnupg)}, capture_output=True, text=True)
    commands.append({"label": "gpg-generate", "exit": generated.returncode, "stderr_head": generated.stderr[:400]})
    if generated.returncode == 0:
        os.environ["GNUPGHOME"] = str(gnupg)
        listing = subprocess.run(["gpg", "--list-keys", "--with-colons", "runtime@example.invalid"], capture_output=True, text=True, env=os.environ.copy())
        fingerprint = next((line.split(":")[9] for line in listing.stdout.splitlines() if line.startswith("fpr:")), None)
        if fingerprint:
            def external_sign(subject, algorithm):
                canonical = json.dumps(subject, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
                with tempfile.TemporaryDirectory(prefix="xpn-ext-sign-") as temp:
                    source = Path(temp) / "subject"
                    signature = Path(temp) / "signature"
                    source.write_text(canonical, encoding="utf-8")
                    signed = subprocess.run(
                        ["gpg", "--batch", "--yes", "--armor", "--detach-sign",
                         "--local-user", fingerprint, "--output", str(signature), str(source)],
                        env=os.environ.copy(), capture_output=True, text=True,
                    )
                    if signed.returncode != 0:
                        raise RuntimeError(signed.stderr)
                    return signature.read_text(encoding="utf-8")

            def now_utc():
                return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

            with zipfile.ZipFile(xpse) as archive:
                deployment_id = json.loads(archive.read("contract.json"))["deployment_id"]
            media_subject = {
                "spec": "xpn/4", "type": "signature-subject",
                "media_sha256": hashlib.sha256(Path(xpse).read_bytes()).hexdigest(),
                "deployment_id": deployment_id, "key_id": fingerprint,
                "created_at": now_utc(), "expires_at": "2030-12-31T00:00:00Z", "revoked": False,
            }
            media_envelope = {
                "spec": "xpn/4", "type": "signature", "subject": media_subject,
                "algorithm": "pgp", "signature": external_sign(media_subject, "pgp"),
            }
            signature_path = xpse.with_suffix(".xpse.sig")
            signature_path.write_text(json.dumps(media_envelope, indent=2) + "\n", encoding="utf-8")
            validate("signature", media_envelope, "外部签名器生成的 XPSE 签名 sidecar")
            if plan_out.exists():
                plan_value = json.loads(plan_out.read_text(encoding="utf-8"))
                plan_subject = {
                    "spec": "xpn/4", "type": "plan-signature-subject",
                    "plan_digest": plan_value["plan_digest"],
                    "install_root": plan_value["install_root"],
                    "deployment_id": plan_value.get("deployment_id"),
                    "state_revision": plan_value["preconditions"]["state_revision"],
                    "state_sha256": plan_value["preconditions"]["state_sha256"],
                    "key_id": fingerprint, "created_at": now_utc(),
                    "expires_at": "2030-12-31T00:00:00Z", "revoked": False,
                }
                plan_envelope = {
                    "spec": "xpn/4", "type": "plan-signature", "subject": plan_subject,
                    "algorithm": "pgp", "signature": external_sign(plan_subject, "pgp"),
                }
                plan_out.with_suffix(".json.sig").write_text(
                    json.dumps(plan_envelope, indent=2) + "\n", encoding="utf-8")
                validate("plan-signature", plan_envelope, "外部签名器生成的 Plan 签名 sidecar")

    _, _, _, value = call("verify", "verify", "--in", str(xpse), "--trust", str(trust_path),
                          "--json", json_out=True)
    if value is not None:
        validate("verify-result", value, "xpn verify --json stdout")

    un_out = work / "unbundled"
    _, _, _, value = call("unbundle", "unbundle", "--in", str(xpse), "--out", str(un_out), "--json",
                          json_out=True)
    if value is not None:
        validate("unpack-result", value, "xpn unbundle --json stdout")
    if (un_out / "media.json").exists():
        validate("unbundle-media", json.loads((un_out / "media.json").read_text(encoding="utf-8")),
                 "unbundle 产出的 media.json")
    if zxp is not None:
        up_out = work / "unpacked"
        _, _, _, value = call("unpack", "unpack", "--in", str(zxp), "--out", str(up_out), "--json",
                              json_out=True)
        if value is not None and "unpack-result" not in RESULT:
            validate("unpack-result", value, "xpn unpack --json stdout")

    _, _, _, value = call("remove", "remove", "--install_root", str(root), "--target", "demo",
                          "--json", json_out=True)
    if value is not None:
        validate("remove-result", value, "xpn remove --json stdout")

    _, _, _, value = call("error", "show", "--install_root", str(root), "--json", json_out=True)
    if value is not None:
        validate("error", value, "参数错误时的 --json stdout")

    code, out, err = run([xpn, "resolve", "--print_default_json"])
    commands.append({"label": "command", "command": [xpn, "resolve", "--print_default_json"],
                     "exit": code, "stdout_head": out[:400], "stderr_head": err[:400]})
    if out.strip():
        try:
            validate("command", json.loads(out), "xpn resolve --print_default_json stdout")
        except json.JSONDecodeError:
            pass

    _, _, _, value = call("create", "create", "--name", "created", "--out",
                          str(work / "created"), "--no_git", "--json", json_out=True)
    if value is not None:
        validate("create-result", value, "xpn create --json stdout")
    _, _, _, value = call("bump", "bump", "--in", str(project), "--set", "1.2.4",
                          "--json", json_out=True)
    if value is not None:
        validate("bump-result", value, "xpn bump --json stdout")

    # 无对应生产入口的对象：显式记录未采样原因
    not_sampled = {
        "media": "本次使用 xpse，未单独生成目录 media.json",
        "stage-manifest": "本次直接 apply，未执行独立 stage 命令",
        "artifact-manifest": "本次直接 apply，未执行独立 strategy 命令",
        "signature": "需要签名密钥；本次未生成介质签名夹具",
        "plan-signature": "需要签名密钥；本次未生成计划签名夹具",
        "install-result": "本次使用 apply，未执行单实例 install",
        "remove-result": "本次未执行 remove",
        "binding-change": "本次单包安装无 system 绑定，未产生 bindings 档案",
        "environments": "index 未生成 environments.json（无 --in_env_dir）",
        "file-ownership": "当前安装未生成 .xpn/files/index.json",
        "unbundle-media": "unbundle 未生成 media.json",
    }
    for object_name, reason in not_sampled.items():
        RESULT.setdefault(object_name, {"source": None, "status": "NOT_SAMPLED", "reason": reason})

    for object_name in RESULT:
        RESULT[object_name].setdefault("status", "NOT_SAMPLED")
    for schema_path in SCHEMAS.glob("*.v4.schema.json"):
        object_name = schema_path.name.removesuffix(".v4.schema.json")
        RESULT.setdefault(object_name, {
            "source": None, "status": "NOT_SAMPLED", "reason": "本轮没有生成该 Schema 对应对象",
        })

    EVIDENCE.mkdir(parents=True, exist_ok=True)
    raw_dir = EVIDENCE / "runtime_raw"
    raw_dir.mkdir(parents=True, exist_ok=True)
    for object_name, value in RAW.items():
        (raw_dir / f"{object_name}.json").write_text(
            json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    summary = {
        "binary": xpn,
        "binary_sha256": __import__("hashlib").sha256(Path(xpn).read_bytes()).hexdigest(),
        "workdir": str(work),
        "commands": commands,
        "objects": RESULT,
        "totals": {
            "tried": sum(1 for v in RESULT.values() if v["status"] in ("PASS", "FAIL")),
            "pass": sum(1 for v in RESULT.values() if v["status"] == "PASS"),
            "fail": sum(1 for v in RESULT.values() if v["status"] == "FAIL"),
            "not_sampled": sum(1 for v in RESULT.values() if v["status"] == "NOT_SAMPLED"),
            "schema_missing": sum(1 for v in RESULT.values() if v["status"] == "SCHEMA_MISSING"),
            "unexpected_command_failures": sum(
                1 for command in commands
                if command["exit"] != (2 if command["label"] == "error" else 0)
            ),
        },
    }
    (EVIDENCE / "runtime_samples.json").write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(summary["totals"], indent=2))
    for name, item in sorted(RESULT.items()):
        print(f"{item['status']:12} {name}")
    shutil.rmtree(work, ignore_errors=True)
    totals = summary["totals"]
    return 1 if any(totals[key] for key in ["fail", "not_sampled", "schema_missing", "unexpected_command_failures"]) else 0


if __name__ == "__main__":
    raise SystemExit(main())
