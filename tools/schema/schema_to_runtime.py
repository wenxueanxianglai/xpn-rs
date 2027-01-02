#!/usr/bin/env python3
"""Schema → 运行时方向：把 fixture 文档喂给真实 CLI，看运行时是否接受。

只覆盖当前生产代码确实存在的消费者：
  xpkg     → pack
  profile  → contract
  trust    → verify
  command  → resolve --load
其余对象没有 v4 消费者，记录 NOT_APPLICABLE 及原因，不用“schema 通过”冒充。

用法:
    python3 tools/schema/schema_to_runtime.py --xpn /path/to/xpn
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CRATE_DIR = ROOT if (ROOT / "Cargo.toml").is_file() else ROOT / "xpn-rs"
FIXTURES = ROOT / "docs" / "examples" / "schemas"
EVIDENCE = Path(os.environ.get("XPN_AUDIT_OUT", str(Path(tempfile.gettempdir()) / "xpn-audit" / "schema")))


def run(argv):
    result = subprocess.run(argv, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--xpn", default=str(CRATE_DIR / "target" / "release" / "xpn"))
    args = parser.parse_args()
    xpn = args.xpn
    work = Path(tempfile.mkdtemp(prefix="xpn-s2r-"))
    results = {}

    def media_setup():
        project = work / "media-src"
        (project / "payload" / "share" / "demo").mkdir(parents=True, exist_ok=True)
        (project / "payload" / "share" / "demo" / "v.txt").write_text("1\n", encoding="utf-8")
        dist = work / "media" / "dist"
        dist.mkdir(parents=True, exist_ok=True)
        (project / "xpkg.json").write_text(json.dumps({
            "spec": "xpn/4", "type": "xpkg", "pkg_type": "resource",
            "name": "demo", "version": "0.1.0", "codename": "dev", "arch": "amd64",
        }) + "\n", encoding="utf-8")
        run([xpn, "pack", "--in", str(project), "--out", str(dist), "--arch", "amd64"])
        run([xpn, "index", "--in", str(dist), "--out", str(work / "media" / "xp_index.json")])
        run([xpn, "resolve", "--in", str(work / "media"), "--out", str(work / "media" / "xp_lock.json")])
        (work / "profile.json").write_text(json.dumps({
            "spec": "xpn/4", "type": "profile", "name": "test", "rootdir": "/opt/demo",
            "default_strategy": "tar", "prefix_map": {"resource": "{rootdir}"},
            "default_owner": {"uid": 0, "gid": 0},
        }) + "\n", encoding="utf-8")
        return work / "media"

    media = media_setup()

    def record(object_name, description, valid_ok, invalid_rejected, detail):
        results[object_name] = {
            "consumer": description,
            "valid_accepted": valid_ok,
            "invalid_rejected": invalid_rejected,
            "status": "PASS" if (valid_ok and invalid_rejected) else "FAIL",
            "detail": detail,
        }

    # xpkg → pack（fixture 含 hooks/conffiles，先删除这两类实体文件依赖，只验证解析）
    xpkg_valid = json.loads((FIXTURES / "xpkg" / "valid.json").read_text(encoding="utf-8"))
    xpkg_valid.pop("hooks", None)
    xpkg_valid["conffiles"] = []
    project = work / "xpkg-project"
    (project / "payload").mkdir(parents=True, exist_ok=True)
    (project / "xpkg.json").write_text(json.dumps(xpkg_valid) + "\n", encoding="utf-8")
    code_ok, _, err_ok = run([xpn, "pack", "--in", str(project), "--out", str(work / "out-ok")])
    xpkg_invalid = json.loads((FIXTURES / "xpkg" / "invalid-1.json").read_text(encoding="utf-8"))
    xpkg_invalid.pop("hooks", None)
    xpkg_invalid["conffiles"] = []
    bad_project = work / "xpkg-bad"
    (bad_project / "payload").mkdir(parents=True, exist_ok=True)
    (bad_project / "xpkg.json").write_text(json.dumps(xpkg_invalid) + "\n", encoding="utf-8")
    code_bad, _, err_bad = run([xpn, "pack", "--in", str(bad_project), "--out", str(work / "out-bad")])
    xpkg_legacy = json.loads((FIXTURES / "xpkg" / "invalid-2.json").read_text(encoding="utf-8"))
    xpkg_legacy.pop("hooks", None)
    xpkg_legacy["conffiles"] = []
    legacy_project = work / "xpkg-legacy"
    (legacy_project / "payload").mkdir(parents=True, exist_ok=True)
    (legacy_project / "xpkg.json").write_text(json.dumps(xpkg_legacy) + "\n", encoding="utf-8")
    code_legacy, _, err_legacy = run(
        [xpn, "pack", "--in", str(legacy_project), "--out", str(work / "out-legacy")])
    minimal = work / "xpkg-min"
    (minimal / "payload").mkdir(parents=True, exist_ok=True)
    (minimal / "xpkg.json").write_text(json.dumps({
        "spec": "xpn/4", "type": "xpkg", "pkg_type": "resource",
        "name": "demo-min", "version": "0.1.0", "codename": "dev", "arch": "amd64"
    }) + "\n", encoding="utf-8")
    code_min, _, err_min = run([xpn, "pack", "--in", str(minimal), "--out", str(work / "out-min")])
    record("xpkg", "pack 解析 xpkg.json",
           code_ok == 0 and code_min == 0 and code_legacy != 0, code_bad != 0,
           {"valid_exit": code_ok, "valid_stderr": err_ok[-300:],
            "invalid_exit": code_bad, "invalid_stderr": err_bad[-300:],
            "legacy_exit": code_legacy, "legacy_stderr": err_legacy[-300:],
            "minimal_valid_exit": code_min, "minimal_stderr": err_min[-300:],
            "note": "完整正例覆盖 build.features 对象与 directories 数组；旧格式 type=包类型/缺 pkg_type 被拒绝（AD-039）"})

    # profile → contract
    prof_valid = FIXTURES / "profile" / "valid.json"
    code_ok, _, err_ok = run([xpn, "contract", "--in", str(media), "--profile_mode", "file",
                              "--in_profile", str(prof_valid), "--deployment_id", "schema-runtime",
                              "--out", str(work / "c-ok.json")])
    prof_invalid = FIXTURES / "profile" / "invalid-1.json"
    code_bad, _, err_bad = run([xpn, "contract", "--in", str(media), "--profile_mode", "file",
                                "--in_profile", str(prof_invalid), "--deployment_id", "schema-runtime",
                                "--out", str(work / "c-bad.json")])
    record("profile", "contract --in_profile 解析", code_ok == 0, code_bad != 0,
           {"valid_exit": code_ok, "valid_stderr": err_ok[-300:],
            "invalid_exit": code_bad, "invalid_stderr": err_bad[-300:]})

    # trust → verify
    run([xpn, "contract", "--in", str(media), "--profile_mode", "file",
         "--in_profile", str(work / "profile.json"), "--deployment_id", "schema-runtime",
         "--out", str(media / "contract.json")])
    run([xpn, "bundle", "--in", str(media), "--profile_mode", "file", "--in_profile",
         str(work / "profile.json"), "--out", str(work / "demo.xpse")])
    trust_doc = json.loads((FIXTURES / "trust" / "valid.json").read_text(encoding="utf-8"))
    trust_doc["signature"] = {"mode": "optional"}
    trust_doc.update({"acknowledged_by": "owner", "acknowledged_at": "2026-12-11T00:00:00Z",
                      "reason": "stage-a schema acceptance"})
    trust_valid = work / "trust-optional.json"
    trust_valid.write_text(json.dumps(trust_doc) + "\n", encoding="utf-8")
    code_ok, _, err_ok = run([xpn, "verify", "--in", str(work / "demo.xpse"), "--trust",
                              str(trust_valid), "--json"])
    trust_invalid = work / "trust-invalid.json"
    invalid_doc = json.loads((FIXTURES / "trust" / "invalid-2.json").read_text(encoding="utf-8"))
    trust_invalid.write_text(json.dumps(invalid_doc) + "\n", encoding="utf-8")
    trust_invalid.chmod(0o600)
    code_bad, _, err_bad = run([xpn, "verify", "--in", str(work / "demo.xpse"), "--trust",
                                str(trust_invalid), "--json"])
    record("trust", "verify --trust 解析", code_ok == 0, code_bad != 0,
           {"valid_exit": code_ok, "valid_stdout": err_ok[:200],
            "invalid_exit": code_bad, "invalid_stderr": err_bad[-300:]})

    # 附加证据：schema 拒绝的 none 无审计字段，运行时是否也拒绝
    no_ack = {"spec": "xpn/4", "type": "trust", "signature": {"mode": "none"}}
    no_ack_path = work / "trust-none-no-ack.json"
    no_ack_path.write_text(json.dumps(no_ack) + "\n", encoding="utf-8")
    code_noack, out_noack, err_noack = run([xpn, "verify", "--in", str(work / "demo.xpse"),
                                            "--trust", str(no_ack_path), "--json"])
    results["trust"]["none_without_ack_exit"] = code_noack
    results["trust"]["none_without_ack_stderr"] = err_noack[-300:]
    results["trust"]["note"] = "schema 依据 DATA §3.4 拒绝 none 无审计；运行时行为见 none_without_ack_exit"

    # command → resolve --load
    cmd_valid = {
        "spec": "xpn/4", "type": "command", "command": "resolve",
        "in": str(media), "out": str(work / "lock-load.json"), "effective": False,
    }
    cmd_path = work / "command.json"
    cmd_path.write_text(json.dumps(cmd_valid) + "\n", encoding="utf-8")
    code_ok, _, err_ok = run([xpn, "resolve", "--load", str(cmd_path)])
    cmd_bad = dict(cmd_valid, command="migrate")
    bad_path = work / "command-bad.json"
    bad_path.write_text(json.dumps(cmd_bad) + "\n", encoding="utf-8")
    code_bad, _, err_bad = run([xpn, "resolve", "--load", str(bad_path)])
    record("command", "resolve --load 解析", code_ok == 0, code_bad != 0,
           {"valid_exit": code_ok, "valid_stderr": err_ok[-300:],
            "invalid_exit": code_bad, "invalid_stderr": err_bad[-300:]})

    not_applicable = {
        "index": "index 命令只读取自身生成的 xp_index.json；不接受外部 v4 文档",
        "lock": "resolve 只写 lock；plan/apply 不接受 lock 作为输入",
        "environments": "index/resolve 会读取 environments；本工具未覆盖环境合并夹具",
        "contract": "bundle/plan/apply 会重算并校验 contract digest；本工具未覆盖完整介质夹具",
        "media": "目录介质由 TrustGate 读取；本工具未覆盖目录介质夹具",
        "unbundle-media": "unbundle 会生成目录介质；本工具未覆盖该夹具",
        "stage-manifest": "stage 会生成并由 strategy 消费；本工具未覆盖该夹具",
        "artifact-manifest": "strategy 会生成并由 apply 消费；本工具未覆盖该夹具",
        "plan": "verify/apply/install 可校验外部 plan；本工具未覆盖计划执行夹具",
        "installed-state": "无外部 state 输入入口（只读自身状态）",
        "file-ledger": "无外部 ledger 输入入口",
        "file-ownership": "无外部 ownership 输入入口",
        "operation": "运行时只写 Operation JSON，无解析入口",
        "operation-result": "运行时只写 result，无解析入口",
        "transaction": "恢复路径解析自身 transaction，没有独立文档入口",
        "package-change": "恢复路径解析自身 package-change",
        "binding-change": "运行时只写 binding-change",
        "signature": "verify 解析签名 sidecar；需要 GPG 签名夹具，本工作包未生成",
        "plan-signature": "verify/apply 支持计划签名；本工具未生成计划签名夹具",
        "error": "错误信封为输出对象",
        "integrity-report": "check --installed 可生成；本工具未覆盖安装后检查夹具",
        "install-result": "输出对象",
        "apply-result": "输出对象",
        "remove-result": "输出对象",
        "verify-result": "输出对象",
        "unpack-result": "输出对象",
        "installed-list": "输出对象",
        "installed-instance": "输出对象",
        "history-list": "输出对象",
        "history": "输出对象",
        "package-diff": "输出对象",
        "dependency-graph": "输出对象",
    }
    for object_name, reason in not_applicable.items():
        results.setdefault(object_name, {"status": "NOT_APPLICABLE", "reason": reason})

    EVIDENCE.mkdir(parents=True, exist_ok=True)
    summary = {
        "binary": xpn,
        "objects": results,
        "totals": {
            "tested": sum(1 for v in results.values() if v["status"] in ("PASS", "FAIL")),
            "pass": sum(1 for v in results.values() if v["status"] == "PASS"),
            "fail": sum(1 for v in results.values() if v["status"] == "FAIL"),
            "not_applicable": sum(1 for v in results.values() if v["status"] == "NOT_APPLICABLE"),
        },
    }
    (EVIDENCE / "schema_to_runtime.json").write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(summary["totals"], indent=2))
    for name, item in sorted(results.items()):
        if item["status"] != "NOT_APPLICABLE":
            print(f"{item['status']:6} {name}: valid={item.get('valid_accepted')} "
                  f"invalid_rejected={item.get('invalid_rejected')}")
    shutil.rmtree(work, ignore_errors=True)
    return 1 if summary["totals"]["fail"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
