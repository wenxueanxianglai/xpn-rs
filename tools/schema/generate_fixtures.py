#!/usr/bin/env python3
"""生成 Schema 正向/负向 fixture。

每个协议 Schema 至少一个有效样例与一个无效样例，覆盖核心字段与封闭结构约束。
负向 fixture 由正向 fixture 做单一、可命名的语义破坏得到；破坏点记录在
docs/examples/schemas/manifest.json，并同步生成夹具基线
docs/examples/schemas/inventory.json。

用法:
    python3 tools/schema/generate_fixtures.py
"""
import copy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "examples" / "schemas"

H = lambda ch: ch * 64
H1, H2, H3 = H("a"), H("b"), H("c")
PROVENANCE = {"type": "git", "commit": "a" * 40, "branch": "main", "dirty": False}
DESCRIPTION = "Demo application"
LICENSE = "Apache-2.0"
MAINTAINER = "XPN Developers"
UTC1 = "2026-12-11T00:00:00Z"
UTC2 = "2027-12-11T00:00:00Z"
EOL = "1970-01-01T00:00:00Z"

PKG_INFO = {
    "description": DESCRIPTION,
    "license": LICENSE,
    "maintainer": MAINTAINER,
    "source_provenance": PROVENANCE,
    "name": "demo-app",
    "codename": "dev",
    "provider": "package",
    "source_id": "local",
    "version": "1.2.3",
    "build_id": "release-shared",
    "build_config_hash": H1,
    "as": "tar",
    "sha256": H2,
    "package_file": "sources/local/dist/demo-app-1.2.3.zxp",
    "dependencies": {"package:libbase#release-shared": {"name": "libbase", "range": "^1.0.0"}},
    "prerequisites": {"libc6": ">=2.35"},
    "installed_at": UTC1,
    "status": "installed",
    "install_fingerprint": H3,
    "operation_id": "000001-100-1",
    "ledger_sha256": H1,
}

RESOLVED = {"instance_id": "package:libbase#release-shared", "name": "libbase", "source_id": "local",
            "description": DESCRIPTION, "license": LICENSE, "maintainer": MAINTAINER,
            "source_provenance": PROVENANCE,
            "version": "1.0.0", "codename": "dev", "build_id": "release-shared", "arch": "amd64",
            "build_config_hash": H1, "file": "sources/local/dist/libbase-1.0.0.zxp", "sha256": H2}

HOOK = {
    "instance_id": "package:demo-app#release-shared",
    "trigger": "post_install",
    "member": "hooks/post_install",
    "sha256": H2,
    "timeout": 60,
    "failure": "fail",
    "cwd": "/",
    "env": {"inherit": True, "set": {"DEMO": "1"}},
    "purity": "bounded",
    "outputs": ["/var/lib/demo-app"],
    "order": 0,
    "idempotent": True,
    "exclusive": True,
}

STATE_BINDING = {
    "instance_id": "system:ros-humble",
    "name": "ros-humble",
    "provider": "system",
    "scope": None,
    "source_id": "local",
    "environment": "local:ros-humble",
    "root": "/opt/ros/humble",
    "build_root": "/opt/ros/humble",
    "target_root": "/opt/ros/humble",
    "expected_version": "2.16.0",
    "definition_sha256": H1,
    "definition": {
        "spec": "xpn/4", "type": "environment", "name": "ros-humble",
        "provider": "system", "source_id": "local",
        "root": "/opt/ros/humble", "build_root": "/opt/ros/humble",
        "target_root": "/opt/ros/humble", "version_kind": "semver",
        "probe": {"commands": ["ros2"], "version_command": "printf 2.16.0"},
    },
    "detected_version": "2.16.0",
}

PLAN_ACTION = {
    "instance_id": "package:demo-app#release-shared",
    "description": DESCRIPTION,
    "license": LICENSE,
    "maintainer": MAINTAINER,
    "source_provenance": PROVENANCE,
    "name": "demo-app",
    "version": "1.2.3",
    "codename": "dev",
    "build_id": "release-shared",
    "action": "install",
    "reason": "new",
    "strategy": "tar",
    "logical_prefix": "/opt/demo",
    "physical_prefix": "/opt/demo",
    "install_fingerprint": H3,
    "preconditions": {
        "instance_present": False,
        "instance_state_sha256": None,
        "paths": [{"path": "/opt/demo/bin/demo", "kind": "absent", "expected": "missing"}],
    },
    "dependencies": {"package:libbase#release-shared": {"name": "libbase", "range": "^1.0.0"}},
    "entries": [{
        "path": "bin/demo", "physical": "/opt/demo/bin/demo", "kind": "file", "mode": 493,
        "uid": 0, "gid": 0, "sha256_final": H2, "size_final": 1024, "mtime": 1700000000,
        "substitute": False,
    }],
    "directories": [{"physical": "/opt/demo/var", "mode": 493, "uid": 0, "gid": 0, "empty": True}],
    "remove": [],
    "keep": [],
    "conffiles": [{"physical": "/opt/demo/etc/demo.conf", "action": "keep"}],
    "hooks": [HOOK],
}

VALID = {}

VALID["xpkg"] = {
    "spec": "xpn/4", "type": "xpkg", "pkg_type": "executable",
    "name": "demo-app", "version": "1.2.3", "codename": "dev",
    "arch": "amd64", "description": "demo application", "license": "proprietary",
    "maintainer": "xpn developers", "source_provenance": PROVENANCE,
    "build_system": "cmake", "build_id": "release-shared",
    "build": {"system": "cmake", "build_type": "release", "linkage": "shared", "features": {"ros2": True}},
    "build_config_hash": H1,
    "target": {"os": "linux", "os_version": "22.04", "arch": "amd64", "libc": "glibc", "libc_min": "2.35"},
    "build_tools": {"cmake": {"path": "/usr/bin/cmake", "version": "3.22.1", "arch": "amd64"}},
    "cmake_args": ["-DBUILD_TESTING=OFF"],
    "exclude_paths": ["tests"],
    "dependencies": {"libbase": {"range": "^1.0.0", "provider": "package", "scope": "shared"}},
    "dependency_scopes": {"libbase": "shared"},
    "prerequisites": {"libc6": ">=2.35"},
    "conffiles": ["etc/demo.conf"],
    "hooks": {"post_install": "hooks/post_install"},
    "directories": ["var/lib/demo-app"],
}

VALID["index"] = {
    "spec": "xpn/4", "type": "index",
    "sources": [{"source_id": "local", "index_sha256": H1}],
    "packages": [{
        "description": DESCRIPTION, "license": LICENSE, "maintainer": MAINTAINER,
        "source_provenance": PROVENANCE,
        "name": "demo-app", "version": "1.2.3", "codename": "dev", "arch": "amd64",
        "build_id": "release-shared", "build_config_hash": H1, "source_id": "local",
        "dependencies": {"libbase": {"range": "^1.0.0", "provider": "package"}},
        "dependency_scopes": {"libbase": "shared"}, "prerequisites": {"libc6": ">=2.35"},
        "conffiles": ["etc/demo.conf"], "directories": ["var/lib/demo-app"],
        "hooks": {"post_install": "hooks/post_install"}, "pkg_type": "executable",
        "file": "sources/local/dist/demo-app-1.2.3.zxp", "sha256": H2, "size": 4096,
    }],
}

VALID["lock"] = {
    "spec": "xpn/4", "type": "lock",
    "resolved": [RESOLVED],
    "environment_bindings": [{
        "instance_id": "system/package:ros-humble#system", "environment": "ros-humble",
        "definition_sha256": H1, "expected_version": "0.0.0", "provider": "system",
    }],
    "install_order": ["package:libbase#release-shared", "package:demo-app#release-shared"],
    "release": {"name": "demo", "version": "1.2.3", "codename": "dev"},
}

VALID["profile"] = {
    "spec": "xpn/4", "type": "profile", "name": "app", "rootdir": "/opt/app",
    "default_strategy": "tar",
    "prefix_map": {"executable": "{rootdir}/bin", "shared_library": "{rootdir}/lib"},
    "package_prefix_map": {"demo-app": "{rootdir}/apps/demo"},
    "instance_prefix_map": {"package:demo-app#release-shared": "{rootdir}/apps/demo"},
    "hooks": {"timeout_seconds": 60},
    "default_owner": {"uid": 0, "gid": 0},
    "permissions": [
        {"match": {"pkg_type": "executable"}, "mode": "0755", "uid": 0, "gid": 0,
         "recursive": True, "allow_special_bits": False},
        {"match": {"path": "bin/tool"}, "mode": "0755"},
    ],
}

VALID["environments"] = {
    "spec": "xpn/4", "type": "environments",
    "environments": {"local:ros-humble": {
        "name": "ros-humble", "provider": "system", "source_id": "local",
        "root": "/opt/ros/humble", "build_root": "/opt/ros/humble",
        "target_root": "/opt/ros/humble", "version_kind": "semver",
        "install_hint": "安装 ROS 2 Humble",
        "include_dirs": ["include"],
        "library_dirs": ["lib"],
        "runtime_library_dirs": ["lib"],
        "bin_dirs": ["bin"],
        "cmake_prefixes": ["."],
        "pkg_config_dirs": ["lib/pkgconfig"],
        "probe": {
            "files": ["setup.bash"],
            "libraries": ["lib/librclcpp.so"],
            "commands": ["ros2"],
            "version_command": "printf 2.16.0",
            "header_symbols": {"file": "include/rclcpp/rclcpp.hpp", "symbols": ["rclcpp::init"]},
        },
    }},
}

VALID["contract"] = {
    "spec": "xpn/4", "type": "contract", "deployment_id": "demo-app", "tool_version": "4.0.0",
    "created_at": UTC1,
    "profile": {"name": "app", "sha256": H1},
    "lock": {"sha256": H2},
    "packages": [{
        "instance_id": "package:demo-app#release-shared",
        "description": DESCRIPTION, "license": LICENSE, "maintainer": MAINTAINER,
        "source_provenance": PROVENANCE, "name": "demo-app",
        "version": "1.2.3", "codename": "dev", "build_id": "release-shared", "source_id": "local",
        "build_config_hash": H1, "file": "sources/local/dist/demo-app-1.2.3.zxp",
        "sha256": H2, "arch": "amd64", "pkg_type": "executable",
        "logical_prefix": "/opt/demo", "strategy": "tar",
        "dependencies": {"libbase": {"name": "libbase", "range": "^1.0.0"}},
        "prerequisites": {"libc6": ">=2.35"}, "conffiles": ["etc/demo.conf"],
    }],
    "entries": [{
        "instance_id": "package:demo-app#release-shared", "path": "bin/demo", "kind": "file",
        "mode": 493, "uid": 0, "gid": 0, "size_staged": 1024, "size_final": 1024,
        "sha256_staged": H2, "sha256_final": H2, "mtime": 1700000000, "substitute": False,
        "source": {"package": "demo-app", "member": "payload/bin/demo"},
    }, {
        "instance_id": "package:demo-app#release-shared", "path": "bin/demo-link", "kind": "link",
        "mode": 511, "uid": 0, "gid": 0, "mtime": 1700000000, "substitute": False,
        "source": {"package": "demo-app", "member": "payload/bin/demo-link"}, "target": "demo",
    }],
    "directories": [{"instance_id": "package:demo-app#release-shared", "path": "var/lib/demo-app",
                     "mode": 493, "uid": 0, "gid": 0}],
    "hooks": [HOOK],
    "hook_order": "per_instance",
    "conffiles": [{"instance_id": "package:demo-app#release-shared", "path": "etc/demo.conf"}],
    "digest": "sha256:" + H1,
}

VALID["media"] = {
    "spec": "xpn/4", "type": "media", "created_at": EOL, "tool_version": "4.0.0",
    "profile": {"name": "app", "sha256": H1},
    "lock": {"sha256": H2}, "index": {"sha256": H3},
    "contract": {"sha256": H1, "digest": "sha256:" + H2},
    "packages": [{"instance_id": "package:demo-app#release-shared",
                  "file": "sources/local/dist/demo-app-1.2.3.zxp", "sha256": H2, "size": 4096}],
}

VALID["unbundle-media"] = {
    "spec": "xpn/4", "type": "unbundle-media", "kind": "dir", "created_at": UTC1,
    "source": {"kind": "xpse", "sha256": H1, "file": "source/source.xpse",
               "signature_file": "source/source.xpse.sig",
               "sha256_file": "source/source.xpse.sha256"},
    "profile": {"name": "app", "sha256": H1},
    "lock": {"sha256": H2}, "index": {"sha256": H3},
    "contract": {"sha256": H1, "digest": "sha256:" + H2},
    "deployment_id": "demo-app",
    "packages": [{"instance_id": "package:demo-app#release-shared",
                  "file": "sources/local/dist/demo-app-1.2.3.zxp", "sha256": H2, "size": 4096}],
}

VALID["stage-manifest"] = {
    "spec": "xpn/4", "type": "stage-manifest", "plan_digest": "sha256:" + H1,
    "media": {"kind": "dir", "sha256": H2, "contract_sha256": H1, "contract_digest": "sha256:" + H3},
    "state_revision": 3, "state_sha256": H1, "created_at": UTC1, "tool_version": "4.0.0",
    "items": [{"instance_id": "package:demo-app#release-shared", "path": "bin/demo",
               "physical": "/opt/demo/bin/demo", "kind": "file", "mode": 493, "uid": 0, "gid": 0,
               "sha256": H2, "size": 1024,
               "source": {"package": "demo-app", "member": "payload/bin/demo"}}],
    "manifest_sha256": H3,
}

VALID["artifact-manifest"] = {
    "spec": "xpn/4", "type": "artifact-manifest", "plan_digest": "sha256:" + H1,
    "stage_manifest_sha256": H2, "contract": {"sha256": H3, "digest": "sha256:" + H1},
    "created_at": UTC1,
    "items": [{
        "instance_id": "package:demo-app#release-shared", "package_name": "demo-app",
        "strategy": "tar", "artifact": "/workspace/artifacts/demo-app.tar",
        "sha256": H2, "size": 2048,
        "entries": [{
            "layer": "data", "path": "bin/tool", "kind": "file", "mode": 493,
            "uid": 1002, "gid": 1003, "size": 1234, "sha256": H1, "target": None,
        }],
    }],
    "manifest_sha256": H3,
}

VALID["plan"] = {
    "spec": "xpn/4", "type": "plan", "command": "install", "plan_id": "01HX0000000000000000000000",
    "derived_from_created_at": UTC1,
    "tool_version": "4.0.0", "install_root": "/opt/app",
    "platform": {"arch": "amd64", "os": "linux", "os_version": "22.04", "libc": "glibc", "libc_min": "2.35"},
    "contract": {"sha256": H1, "digest": "sha256:" + H2}, "deployment_id": "demo-app",
    "media": {"kind": "dir", "sha256": H3, "deployment_id": "demo-app"},
    "preconditions": {"state_revision": 0, "state_sha256": H1,
                      "paths": [{"path": "/opt/demo/bin/demo", "kind": "absent", "expected": "missing"}]},
    "actions": [PLAN_ACTION],
    "hooks": [HOOK],
    "environment_bindings": {},
    "notices": [{"level": "info", "code": "unsigned", "message": "media signature not present"}],
    "plan_digest": "sha256:" + H3,
}

VALID["installed-state"] = {
    "spec": "xpn/4", "type": "installed-state", "root": "/opt/app", "generation": 7,
    "source_l2_digest": "sha256:" + H1,
    "packages": {
        "package:demo-app#release-shared": {
            "name": "demo-app", "version": "1.2.3", "codename": "dev",
            "build_id": "release-shared", "package_sha256": H2,
            "provider": "package", "scope": "", "source_id": "local",
            "as": "tar", "deb_name": "demo-app",
            "dependencies": {"package:libbase#release-shared": {"name": "libbase", "range": "^1.0.0"}},
            "prerequisites": {"libc6": ">=2.35"},
            "origin_cmd_seq": 1,
        },
        "package:libbase#release-shared": {
            "name": "libbase", "version": "1.0.0", "codename": "dev",
            "build_id": "release-shared", "package_sha256": H3,
            "provider": "package", "scope": "", "source_id": "local",
            "as": "tar",
            "dependencies": {}, "prerequisites": {},
            "origin_cmd_seq": 1,
        },
    },
    "package_files": {
        "package:demo-app#release-shared": ["/opt/demo/bin/demo", "/opt/demo/etc/demo.conf"],
        "package:libbase#release-shared": ["/opt/demo/lib/libbase.so"],
    },
    "installed_files": {
        "/opt/demo/bin/demo": {
            "package_id": "package:demo-app#release-shared", "kind": "file",
            "sha256": H2, "size": 1024, "mode": 493, "uid": 0, "gid": 0,
            "target": None, "conffile": False,
        },
        "/opt/demo/etc/demo.conf": {
            "package_id": "package:demo-app#release-shared", "kind": "file",
            "sha256": H1, "size": 64, "mode": 420, "uid": 0, "gid": 0,
            "target": None, "conffile": True,
        },
        "/opt/demo/lib/libbase.so": {
            "package_id": "package:libbase#release-shared", "kind": "link",
            "sha256": H3, "size": 14, "mode": 511, "uid": 0, "gid": 0,
            "target": "libbase.so.1", "conffile": False,
        },
    },
}

VALID["command-record"] = {
    "spec": "xpn/4", "type": "command-record",
    "cmd_seq": 1, "operate_id": "000001-100-1", "transaction_id": "000001-100-1",
    "command": {"name": "install", "instance": "package:demo-app#release-shared"},
    "status": "committed", "effect_kind": "push",
    "l2_block": {
        "block_id": "blk-1", "origin_cmd_seq": 1, "origin_operate_id": "000001-100-1",
        "kind": "install",
        "actions": [{
            "instance_id": "package:demo-app#release-shared", "action": "install",
            "version": "1.2.3", "strategy": "tar",
        }],
        "target_instances": ["package:demo-app#release-shared"],
        "metadata": {"release": "demo"},
        "input_sha256": H1,
    },
    "l2_digest_after": "sha256:" + H2,
    "state_digest_after": "sha256:" + H3,
    "created_at": UTC1,
}

VALID["file-ledger"] = {
    "spec": "xpn/4", "type": "file-ledger", "instance_id": "package:demo-app#release-shared",
    "root": "/opt/app", "logical_prefix": "/opt/demo", "physical_prefix": "/opt/demo",
    "manager": "tar",
    "files": {"bin/demo": {"sha256": H2, "size": 1024, "mode": 493, "uid": 0, "gid": 0,
                           "mtime": 1700000000, "kind": "file"}},
    "links": {"bin/demo-link": "demo"},
    "conffiles": {"etc/demo.conf": {"sha256_initial": H1, "sha256_current": H1, "mode": 420,
                                    "uid": 0, "gid": 0, "state": "pristine",
                                    "action_on_remove": "keep"}},
    "directories": [{"path": "var/lib/demo-app", "mode": 493, "uid": 0, "gid": 0}],
    "operation_id": "000001-100-1", "ledger_sha256": H3,
}

VALID["file-ownership"] = {
    "spec": "xpn/4", "type": "file-ownership",
    "paths": {"/opt/demo/bin/demo": {"owners": ["package:demo-app#release-shared"], "kind": "file",
                                     "sha256": H2, "mode": 493, "uid": 0, "gid": 0, "shared": False}},
}

VALID["operation"] = {
    "spec": "xpn/4", "type": "operation", "operate_id": "000001-100-1", "history_seq": 7,
    "kind": "install", "status": "running", "stage": "execute", "pid": 100,
    "command_sha256": H1, "media_sha256": H2,
}

VALID["operation-result"] = {
    "spec": "xpn/4", "type": "operation-result", "operate_id": "000001-100-1",
    "command": "deploy", "status": "success", "stage": "finished",
    "plan_digest": "sha256:" + H1, "plan_file_sha256": H2,
    "outputs": {"revision": 7},
    "external_effects": [{"kind": "hook", "instance_id": "package:demo-app#release-shared",
                          "trigger": "post_install", "paths": ["/var/lib/demo-app"],
                          "rolled_back": False}],
}

VALID["transaction"] = {
    "spec": "xpn/4", "type": "transaction", "status": "committed",
    "completed": ["package:demo-app#release-shared"], "inflight": None,
}

VALID["package-change"] = {
    "spec": "xpn/4", "type": "package-change", "instance_id": "package:demo-app#release-shared",
    "provider": "package", "build_id": "release-shared", "action": "install",
    "new_strategy": "tar", "new_root": "/opt/app", "new_prefix": "/opt/demo",
    "new_files": {"manager": "tar"}, "backup_hashes": {}, "external_effects": [],
}

VALID["binding-change"] = {
    "spec": "xpn/4", "type": "binding-change", "instance_id": "system:ros-humble",
    "old_binding": None, "new_binding": {"environment": "ros-humble"},
}

VALID["signature"] = {
    "spec": "xpn/4", "type": "signature",
    "subject": {"spec": "xpn/4", "type": "signature-subject", "media_sha256": H1,
                "deployment_id": "demo-app", "key_id": "release-2026",
                "created_at": UTC1, "expires_at": UTC2, "revoked": False},
    "algorithm": "minisign", "signature": "RWS1c2lnbmF0dXJl",
}

VALID["plan-signature"] = {
    "spec": "xpn/4", "type": "plan-signature",
    "subject": {"spec": "xpn/4", "type": "plan-signature-subject", "plan_digest": "sha256:" + H1,
                "install_root": "/opt/app", "deployment_id": "demo-app", "state_revision": 7,
                "state_sha256": H2, "key_id": "operator", "created_at": UTC1,
                "expires_at": UTC2, "revoked": False},
    "algorithm": "pgp", "signature": "-----BEGIN PGP SIGNATURE-----",
}

VALID["trust"] = {
    "spec": "xpn/4", "type": "trust",
    "signature": {"mode": "required", "key_ids": ["release-2026"], "max_age_days": 365,
                  "algorithms": ["minisign", "pgp"]},
    "plan_signature": {"mode": "optional"},
    "revoked_key_ids": [],
}

VALID["command"] = {
    "spec": "xpn/4", "type": "command", "command": "install", "effective": False,
    "in": "plan.json", "artifacts": "./artifacts", "media": "./media",
    "instance": "package:demo-app#release-shared",
}

VALID["error"] = {
    "spec": "xpn/4", "type": "error", "code": "E_LOCK_BUSY", "category": "lock",
    "command": "deploy", "field": "install_root", "message": "state lock is held", "detail": None,
    "retryable": True,
}

VALID["integrity-report"] = {
    "spec": "xpn/4", "type": "integrity-report", "install_root": "/opt/app", "revision": 7,
    "items": [{"instance": "package:demo-app#release-shared", "path": "/opt/demo/bin/demo",
               "kind": "file", "expected": H1, "actual": H2, "status": "modified"}],
    "summary": {"checked": 1, "drift": 1},
}

VALID["install-result"] = {
    "spec": "xpn/4", "type": "install-result", "command": "install",
    "instance_id": "package:demo-app#release-shared", "artifact": "/workspace/artifacts/demo-app.tar",
    "strategy": "tar", "action": "install", "revision": 7, "external_effects": [],
    "outputs": {"duration_ms": 1234},
}

VALID["apply-result"] = {
    "spec": "xpn/4", "type": "apply-result", "command": "apply", "install_root": "/opt/app",
    "revision": 7, "actions": [{"instance_id": "package:demo-app#release-shared", "action": "install"}],
    "external_effects": [], "warnings": [], "outputs": {"duration_ms": 1234},
}

VALID["remove-result"] = {
    "spec": "xpn/4", "type": "remove-result", "command": "remove", "install_root": "/opt/app",
    "revision": 8, "removed": ["package:demo-app#release-shared"], "kept": [],
    "external_effects": [], "outputs": {"duration_ms": 1234},
}

VALID["verify-result"] = {
    "spec": "xpn/4", "type": "verify-result", "subject_type": "media", "scope": "full",
    "status": "verified", "deployment_id": "demo-app", "media_sha256": H1,
    "contract": {"sha256": H2, "digest": "sha256:" + H3},
    "checks": {"structure": True, "content": True, "contract": True,
               "packages": True, "manifest": True, "path": True},
}

VALID["unpack-result"] = {
    "spec": "xpn/4", "type": "unpack-result", "command": "unbundle", "in": "/media/app.xpse",
    "out": "/media/app", "files": ["contract.json", "xp_lock.json"],
    "links": [], "warnings": [],
}

VALID["installed-list"] = {
    "spec": "xpn/4", "type": "installed-list", "command": "list", "install_root": "/opt/app",
    "revision": 7, "baseline": {"package:demo-app#release-shared": "1.2.3"},
    "packages": [PKG_INFO], "environment_bindings": [], "pending_operations": [],
}

VALID["installed-instance"] = {
    "spec": "xpn/4", "type": "installed-instance", "instance_id": "package:demo-app#release-shared",
    **PKG_INFO,
    "ledger": {"ledger_sha256": H1}, "reverse_dependencies": [],
    "files": ["/opt/demo/bin/demo"],
}

VALID["history-list"] = {
    "spec": "xpn/4", "type": "history-list",
    "operations": [
        {"spec": "xpn/4", "type": "operation-summary",
         "operate_id": "000001-100-1", "history_seq": 1, "kind": "install",
         "status": "succeeded", "effect_kind": "push",
         "l2_digest_after": "sha256:" + H1},
        {"spec": "xpn/4", "type": "operation-summary",
         "operate_id": "000002-200-1", "history_seq": 2, "kind": "undo",
         "status": "succeeded", "effect_kind": "pop",
         "l2_digest_after": "sha256:" + H2},
        {"spec": "xpn/4", "type": "operation-summary",
         "operate_id": "000003-300-1", "history_seq": 3, "kind": "install",
         "status": "failed", "effect_kind": "none",
         "l2_digest_after": None},
    ],
}

VALID["history"] = {
    "spec": "xpn/4", "type": "history", "operate_id": "000001-100-1",
    "operation": {"history_seq": 7}, "result": {"status": "success"},
    "packages": [{"instance_id": "package:demo-app#release-shared"}], "bindings": [],
}

VALID["package-diff"] = {
    "spec": "xpn/4", "type": "package-diff",
    "items": [{"instance_id": "package:demo-app#release-shared", "provider": "package",
               "action": "upgrade", "old_version": "1.2.2", "new_version": "1.2.3",
               "old_build_id": "release-shared", "new_build_id": "release-shared",
               "old_strategy": "tar", "new_strategy": "tar",
               "old_prefix": "/opt/demo", "new_prefix": "/opt/demo",
               "old_file_count": 2, "new_file_count": 3, "backup_dir": "/opt/app/.xpn/operations/1"}],
}

VALID["dependency-graph"] = {
    "spec": "xpn/4", "type": "dependency-graph",
    "nodes": [{"id": "package:demo-app#release-shared"}, {"id": "package:libbase#release-shared"}],
    "edges": [{"from": "package:demo-app#release-shared", "to": "package:libbase#release-shared"}],
    "order": ["package:libbase#release-shared", "package:demo-app#release-shared"],
}

VALID["bump-result"] = {
    "spec": "xpn/4", "type": "bump-result", "status": "success",
    "outputs": {"version": "1.2.4"},
}

VALID["create-result"] = {
    "spec": "xpn/4", "type": "create-result", "status": "success",
    "outputs": {"project": "created"},
}

VALID["action-operation"] = {
    "spec": "xpn/4", "type": "build-operation",
    "operate_id": "1798810000000000000-1", "status": "succeeded", "stage": "finished",
    "input": {"command": {"command": "pack", "spec": "xpn/4", "type": "command"}},
    "output": {"artifacts": []}, "error": None,
}

VALID["pointer"] = {
    "operate_id": "op-1",
    "operation": "/tmp/xpn/operations/op-1/operation.json",
    "status": "succeeded",
    "record": {
        "spec": "xpn/4", "type": "pack-operation", "operate_id": "op-1",
        "status": "succeeded", "stage": "finished", "input": {"arch": "amd64"},
        "output": {"package": "/tmp/dist/app.zxp", "sha256": H1}, "error": None,
    },
    "output": {"package": "/tmp/dist/app.zxp", "sha256": H1},
}

VALID["stage-packages"] = {
    "spec": "xpn/4", "type": "stage-packages",
    "probe_names": ["demo-env"],
    "packages": {
        "package:demo-app#release-shared": {
            "name": "demo-app", "version": "1.2.3", "arch": "amd64", "codename": "dev",
            "maintainer": MAINTAINER, "description": DESCRIPTION, "pkg_type": "executable",
        },
    },
}

VALID["archive-manifest"] = {
    "spec": "xpn/4", "type": "archive-manifest",
    "operate_id": "op-1",
    "contract_sha256": H1, "contract_digest": "sha256:" + H1,
    "profile_sha256": H2, "lock_sha256": H3,
    "environments_sha256": None, "scope": None,
    "plan_digest": "sha256:" + H1,
    "media": {"kind": "dir", "sha256": H1},
    "packages": [{"instance_id": "package:demo-app#release-shared", "sha256": H1, "path": f"package-store/{H1}.zxp"}],
    "materials": {
        "contract": "input/contract.json", "profile": "input/xprofile.json",
        "lock": "input/xp_lock.json", "environments": None, "plan": "plan.json",
    },
}

# ---------------------------------------------------------------- 负向
# 每个负例 = 单一、可命名的语义破坏；desc 进入 manifest.json。

NEGATIVE = {}


def neg(name, desc, mutate):
    value = copy.deepcopy(VALID[name])
    mutate(value)
    return desc, value


def plan_remove(value, *, keep_media=False, keep_fingerprint=False):
    value["command"] = "remove"
    value["derived_from_created_at"] = None
    value.pop("contract", None)
    value.pop("deployment_id", None)
    if not keep_media:
        value.pop("media", None)
    value["target"] = "package:demo-app#release-shared"
    value["actions"][0]["action"] = "remove"
    value["actions"][0]["reason"] = "explicit"
    if not keep_fingerprint:
        value["actions"][0].pop("install_fingerprint", None)


def plan_undo(value):
    value["command"] = "undo"
    value["derived_from_created_at"] = None
    for field in ("contract", "deployment_id", "media", "target"):
        value.pop(field, None)
    value["source_operate_id"] = "000001-100-1"
    value["actions"][0]["action"] = "restore"
    value["actions"][0]["reason"] = "explicit"
    value["actions"][0].pop("install_fingerprint", None)


NEGATIVE["xpkg"] = [
    neg("xpkg", "system 依赖缺 environment（DATA §2.1.3）",
        lambda v: v["dependencies"].__setitem__(
            "libbase", {"range": "^1.0.0", "provider": "system"})),
    neg("xpkg", "旧格式：type 为包类型且缺少 pkg_type（AD-039）",
        lambda v: (v.__setitem__("type", "executable"), v.pop("pkg_type"))),
]
NEGATIVE["index"] = [neg("index", "索引条目缺 sha256（DATA §2.3 必填）",
                         lambda v: v["packages"][0].pop("sha256"))]
NEGATIVE["lock"] = [neg("lock", "arch=host 不在 lock 枚举（DATA §2.4）",
                        lambda v: v["resolved"][0].__setitem__("arch", "host"))]
NEGATIVE["profile"] = [neg("profile", "rootdir 非绝对路径（DATA §2.5）",
                           lambda v: v.__setitem__("rootdir", "opt/app"))]
NEGATIVE["environments"] = [("probe.files 数组项不是字符串（DATA §2.6）", {
    "spec": "xpn/4", "type": "environments",
    "environments": {"ros-humble": {
        "name": "ros-humble", "root": "/opt/ros/humble", "version_kind": "semver",
        "probe": {"files": [42]},
    }},
})]
NEGATIVE["contract"] = [
    neg("contract", "缺 deployment_id（SECOND-SCHEMA-001 核心字段）",
        lambda v: v.pop("deployment_id")),
    neg("contract", "顶层 conffiles 退回 array<string>（旧错误形状）",
        lambda v: v.__setitem__("conffiles", ["etc/demo.conf"])),
]
NEGATIVE["media"] = [neg("media", "缺 contract 摘要（xpse 必须携带 contract）",
                         lambda v: v.pop("contract"))]
NEGATIVE["unbundle-media"] = [neg("unbundle-media", "source.file 非固定 source/source.xpse",
                                  lambda v: v["source"].__setitem__("file", "source.xpse"))]
NEGATIVE["stage-manifest"] = [neg("stage-manifest", "缺 manifest_sha256（DATA §2.10）",
                                  lambda v: v.pop("manifest_sha256"))]
NEGATIVE["artifact-manifest"] = [neg("artifact-manifest", "strategy 非法枚举 zip（DATA §2.11）",
                                     lambda v: v["items"][0].__setitem__("strategy", "zip"))]
NEGATIVE["plan"] = [
    neg("plan", "install 计划缺 deployment_id（DATA §3.1 条件必填）",
        lambda v: v.pop("deployment_id")),
    neg("plan", "remove 计划携带 media（DATA §3.1 约束 2）",
        lambda v: plan_remove(v, keep_media=True)),
    neg("plan", "remove action 携带 install_fingerprint（D03方案C零兼容）",
        lambda v: plan_remove(v, keep_fingerprint=True)),
    neg("plan", "install 计划缺 media（运行期 Plan::validate）",
        lambda v: v.pop("media")),
    neg("plan", "install media={} 缺少 kind（运行期 MediaRef）",
        lambda v: v.__setitem__("media", {})),
    neg("plan", "install media 含运行期未知字段 manifest_sha256（MediaRef deny_unknown_fields）",
        lambda v: v["media"].__setitem__("manifest_sha256", H1)),
    neg("plan", "install derived_from_created_at 为 null（运行期要求 UTC 字符串）",
        lambda v: v.__setitem__("derived_from_created_at", None)),
    neg("plan", "remove derived_from_created_at 非 null（运行期要求 null）",
        lambda v: (plan_remove(v), v.__setitem__("derived_from_created_at", UTC1))),
    neg("plan", "remove 计划缺 target（运行期要求 target）",
        lambda v: (plan_remove(v), v.pop("target"))),
    neg("plan", "undo 计划缺 source_operate_id（运行期要求非空）",
        lambda v: (plan_undo(v), v.pop("source_operate_id"))),
    neg("plan", "install 计划携带 source_operate_id（非 undo 禁止）",
        lambda v: v.__setitem__("source_operate_id", "000001-100-1")),
    neg("plan", "install 计划包含 remove action（运行期命令/action 约束）",
        lambda v: (v["actions"][0].__setitem__("action", "remove"),
                   v["actions"][0].__setitem__("reason", "explicit"),
                   v["actions"][0].pop("install_fingerprint", None))),
    neg("plan", "install action 使用不匹配 reason（运行期 Action::validate）",
        lambda v: v["actions"][0].__setitem__("reason", "version")),
]
NEGATIVE["installed-state"] = [
    neg("installed-state", "包事实含禁止字段 status（§20.2 不存 status）",
        lambda v: v["packages"]["package:demo-app#release-shared"].__setitem__("status", "broken")),
    neg("installed-state", "顶层含禁止字段 strategy_history（§20.1 仅 8 键）",
        lambda v: v.__setitem__("strategy_history", {})),
    neg("installed-state", "installed_files.kind 非法枚举 fifo（§20.4）",
        lambda v: v["installed_files"]["/opt/demo/bin/demo"].__setitem__("kind", "fifo")),
    neg("installed-state", "generation 为负（§20.1 非负整数）",
        lambda v: v.__setitem__("generation", -1)),
    neg("installed-state", "source_l2_digest 缺 sha256: 前缀（§5.2/§18.3）",
        lambda v: v.__setitem__("source_l2_digest", H1)),
    neg("installed-state", "包事实缺 origin_cmd_seq（§20.2 必填溯源）",
        lambda v: v["packages"]["package:libbase#release-shared"].pop("origin_cmd_seq")),
    neg("installed-state", "package_files 路径非绝对逻辑全路径（§20.3）",
        lambda v: v["package_files"]["package:libbase#release-shared"].__setitem__(0, "opt/demo/lib/libbase.so")),
]
NEGATIVE["file-ledger"] = [neg("file-ledger", "conffile state 非法（DATA §3.3）",
                               lambda v: v["conffiles"]["etc/demo.conf"]
                               .__setitem__("state", "changed"))]
NEGATIVE["file-ownership"] = [
    neg("file-ownership", "owners 为空（必须至少一个 owner）",
        lambda v: v["paths"]["/opt/demo/bin/demo"].__setitem__("owners", [])),
    neg("file-ownership", "owners 多于一个（D-UR-07 单 owner）",
        lambda v: v["paths"]["/opt/demo/bin/demo"].__setitem__(
            "owners", ["package:demo-app#release-shared", "package:libbase#release-shared"])),
    neg("file-ownership", "shared=true（D-UR-07 要求 false）",
        lambda v: v["paths"]["/opt/demo/bin/demo"].__setitem__("shared", True)),
    neg("file-ownership", "owner 为 system 实例（必须 package 实例）",
        lambda v: v["paths"]["/opt/demo/bin/demo"].__setitem__("owners", ["system:ros-humble"])),
    neg("file-ownership", "owner 缺少 build_id（InstanceId package 格式）",
        lambda v: v["paths"]["/opt/demo/bin/demo"].__setitem__("owners", ["package:demo-app"])),
]
NEGATIVE["operation"] = [neg("operation", "stage 非法枚举 applying（DATA §3.6）",
                             lambda v: v.__setitem__("stage", "applying"))]
NEGATIVE["operation-result"] = [neg("operation-result", "status 非法枚举 ok（DATA §3.6）",
                                    lambda v: v.__setitem__("status", "ok"))]
NEGATIVE["transaction"] = [neg("transaction", "status=rolled_back 未定义（SECOND-DOC-004）",
                               lambda v: v.__setitem__("status", "rolled_back"))]
NEGATIVE["package-change"] = [neg("package-change", "action 非法枚举 update（DATA §3.7）",
                                  lambda v: v.__setitem__("action", "update"))]
NEGATIVE["binding-change"] = [neg("binding-change", "缺 instance_id（DATA §3.7）",
                                  lambda v: v.pop("instance_id"))]
NEGATIVE["signature"] = [neg("signature", "旧扁平信封（顶层 media_sha256，无 subject，REL-BLOCK-003）",
                             lambda v: (v.pop("subject"), v.__setitem__("media_sha256", H1)))]
NEGATIVE["plan-signature"] = [neg("plan-signature", "缺 subject（信封规则）",
                                  lambda v: v.pop("subject"))]
NEGATIVE["trust"] = [
    neg("trust", "mode=none 缺负责人审计字段（DATA §3.4 规则 2）",
        lambda v: v["signature"].__setitem__("mode", "none")),
    neg("trust", "mode 非法枚举 sometimes（DATA §3.4）",
        lambda v: v["signature"].__setitem__("mode", "sometimes")),
    neg("trust", "包含已移除 keyring 字段（OC-001 F4/F5 零兼容）",
        lambda v: v.__setitem__("keyring", {"path": "/etc/xpn/keyring.gpg", "sha256": H1})),
]
NEGATIVE["command"] = [
    neg("command", "命令 sign 已由 D11 从当前 xpn/4 命令面移除",
        lambda v: v.__setitem__("command", "sign")),
    neg("command", "history list actions 必须为布尔（§14.2）",
        lambda v: (v.__setitem__("command", "history list"), v.__setitem__("actions", "yes"))),
]
NEGATIVE["command-record"] = [
    neg("command-record", "L1 status=succeeded 不在 L1 状态枚举（§5.1）",
        lambda v: v.__setitem__("status", "succeeded")),
    neg("command-record", "l2_block.kind=undo 非法（undo 不压栈，§5.2）",
        lambda v: v["l2_block"].__setitem__("kind", "undo")),
    neg("command-record", "l2_digest_after 缺 sha256: 前缀（§5.2）",
        lambda v: v.__setitem__("l2_digest_after", H2)),
    neg("command-record", "l2_block.actions 项缺 version（§5.2 冻结动作参数）",
        lambda v: v["l2_block"]["actions"][0].pop("version")),
    neg("command-record", "l2_block.input_sha256 非 64 位小写十六进制（§5.2）",
        lambda v: v["l2_block"].__setitem__("input_sha256", "sha256:" + H1)),
]
NEGATIVE["error"] = [neg("error", "E_LOCK_BUSY retryable=false 违反 OC-002-F4 真值表",
                         lambda v: v.__setitem__("retryable", False))]
NEGATIVE["integrity-report"] = [neg("integrity-report", "item 缺 path（IF §5.4）",
                                    lambda v: v["items"][0].pop("path"))]
NEGATIVE["install-result"] = [neg("install-result", "command 非 install（IF §5.4）",
                                  lambda v: v.__setitem__("command", "apply"))]
NEGATIVE["apply-result"] = [neg("apply-result", "缺 warnings（IF §5.4）",
                                lambda v: v.pop("warnings"))]
NEGATIVE["remove-result"] = [neg("remove-result", "revision 为负（计数语义）",
                                 lambda v: v.__setitem__("revision", -1))]
NEGATIVE["verify-result"] = [
    neg("verify-result", "media 结果 scope=structure（V-DEC-02）",
        lambda v: v.__setitem__("scope", "structure")),
    neg("verify-result", "media 结果缺 contract（V-DEC-02）",
        lambda v: v.pop("contract")),
]
NEGATIVE["unpack-result"] = [neg("unpack-result", "command 非 unpack/unbundle（IF §5.4）",
                                 lambda v: v.__setitem__("command", "pack"))]
NEGATIVE["installed-list"] = [neg("installed-list", "缺 pending_operations（IF §5.4）",
                                  lambda v: v.pop("pending_operations"))]
NEGATIVE["installed-instance"] = [neg("installed-instance", "缺 ledger 摘要（IF §5.4）",
                                      lambda v: v.pop("ledger"))]
NEGATIVE["history-list"] = [
    neg("history-list", "status 非法枚举 skipped（L1 终态映射枚举，§13.1/§14.2）",
        lambda v: v["operations"][0].__setitem__("status", "skipped")),
    neg("history-list", "条目携带已移除字段 source（operation-summary 封闭结构）",
        lambda v: v["operations"][0].__setitem__("source", "media")),
    neg("history-list", "effect_kind 非法枚举 replace（§13.1）",
        lambda v: v["operations"][0].__setitem__("effect_kind", "replace")),
    neg("history-list", "l2_digest_after 缺 sha256: 前缀（§14.2）",
        lambda v: v["operations"][0].__setitem__("l2_digest_after", H1)),
]
NEGATIVE["history"] = [neg("history", "缺 result（IF §5.4）",
                           lambda v: v.pop("result"))]
NEGATIVE["package-diff"] = [neg("package-diff", "缺 old_file_count（IF §5.4）",
                                lambda v: v["items"][0].pop("old_file_count"))]
NEGATIVE["dependency-graph"] = [neg("dependency-graph", "缺 order（IF §5.4）",
                                    lambda v: v.pop("order"))]
NEGATIVE["bump-result"] = [
    neg("bump-result", "status 非法枚举 ok（bump-result 合同）",
        lambda v: v.__setitem__("status", "ok")),
    neg("bump-result", "缺 outputs（bump-result 合同）",
        lambda v: v.pop("outputs")),
]
NEGATIVE["action-operation"] = [
    neg("action-operation", "type 误用状态库 operation 类型（工作区类型枚举隔离）",
        lambda v: v.__setitem__("type", "operation")),
    neg("action-operation", "status 非法枚举 success（工作区枚举为 succeeded）",
        lambda v: v.__setitem__("status", "success")),
    neg("action-operation", "混入状态库专属字段 history_seq（封闭对象）",
        lambda v: v.__setitem__("history_seq", 1)),
]

NEGATIVE["pointer"] = [
    neg("pointer", "status 非 succeeded（成功指针状态常量）",
        lambda v: v.__setitem__("status", "failed")),
    neg("pointer", "内嵌 record 混入多余字段（封闭 record）",
        lambda v: v["record"].__setitem__("history_seq", 1)),
]
NEGATIVE["stage-packages"] = [
    neg("stage-packages", "packages 项缺少 arch（deb control 元数据必填字段）",
        lambda v: v["packages"]["package:demo-app#release-shared"].pop("arch")),
    neg("stage-packages", "packages 项包含未定义字段（封闭对象）",
        lambda v: v["packages"]["package:demo-app#release-shared"].__setitem__("extra", 1)),
]
NEGATIVE["archive-manifest"] = [
    neg("archive-manifest", "缺少 plan_digest",
        lambda v: v.pop("plan_digest")),
    neg("archive-manifest", "contract_sha256 非 64 位小写十六进制",
        lambda v: v.__setitem__("contract_sha256", "not-a-sha")),
]

NEGATIVE["create-result"] = [
    neg("create-result", "status 非法枚举 completed（create-result 合同）",
        lambda v: v.__setitem__("status", "completed")),
    neg("create-result", "缺 outputs（create-result 合同）",
        lambda v: v.pop("outputs")),
]


def main():
    manifest = {}
    for name, value in VALID.items():
        target = OUT / name
        target.mkdir(parents=True, exist_ok=True)
        valid_path = target / "valid.json"
        valid_path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\r\n")
        entries = [{"file": "valid.json", "expect": "valid", "violation": None}]
        generated = {"valid.json"}
        for index, (desc, bad) in enumerate(NEGATIVE.get(name, []), start=1):
            file_name = f"invalid-{index}.json"
            (target / file_name).write_text(
                json.dumps(bad, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\r\n")
            generated.add(file_name)
            entries.append({"file": file_name, "expect": "invalid", "violation": desc})
        for stale in target.glob("invalid-*.json"):
            if stale.name not in generated:
                stale.unlink()
        manifest[name] = entries
    (OUT / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8", newline="\r\n")
    fixture_ids = {
        name: sorted(f"{item['expect']}:{item['file']}" for item in entries)
        for name, entries in sorted(manifest.items())
    }
    (OUT / "inventory.json").write_text(
        json.dumps({"schema_fixtures": fixture_ids}, indent=2, ensure_ascii=False, sort_keys=True) + "\n",
        encoding="utf-8", newline="\r\n")
    negatives = sum(len(v) - 1 for v in manifest.values())
    print(f"已生成 {len(manifest)} 个对象 fixture：{len(manifest)} 正例 / {negatives} 负例")


if __name__ == "__main__":
    main()
