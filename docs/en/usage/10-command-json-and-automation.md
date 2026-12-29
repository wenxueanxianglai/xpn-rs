# 10 Command JSON and Automation

> This document is for script/CI users and explains Command JSON input, Raw/Effective, printing default/effective JSON, `--json` structured output, and exit codes. For the machine-readable field contract see [../schemas/command.v4.schema.json](../../schemas/command.v4.schema.json).

## 1. Two mutually exclusive input methods

```text
built-in default parameters + CLI → RawCommand → EffectiveCommand → execute
built-in default parameters + --load FILE → RawCommand → EffectiveCommand → execute
```

```bash
xpn pack --in /work/app --arch amd64 --out /work/media/dist
xpn pack --load /work/commands/pack.json
```

- `--load` is mutually exclusive with all business CLI parameters (including `--in`, `--out`, `--dry_run`, target and strategy parameters); it is rejected even when values are identical; `--json`, `--verbose`, `--debug` are display parameters and can coexist;
- `--load` is mutually exclusive with `--print_default_json` and `--print_effective_json`; `--print_default_json` is mutually exclusive with business parameters;
- Input JSON field names are exactly the same as CLI field names: removing the leading `--` from a CLI flag gives the JSON field (uniformly snake_case);
- Relative paths inside JSON are relative to the directory containing the JSON file; CLI relative paths are relative to the current working directory;
- Unknown fields, duplicate fields, wrong types, and illegal combinations are rejected with exit code `2` before creating an operation or output file.

## 2. Viewing default and effective configuration

```bash
xpn pack --print_default_json # complete Raw default template, does not execute
xpn install --print_default_json
xpn pack --in app --arch amd64 --print_effective_json # merged and frozen as Effective, does not execute
```

- The default JSON is a complete Raw template; automatic input uses `in: null`, not `"in": "."`, so after the template is moved to another directory the default discovery still runs against the caller's current directory;
- Explicit CLI relative paths are based on cwd; explicit JSON relative paths are based on the directory containing the JSON file;
- A file generated with `<command> --print_default_json` can be edited directly and passed to `--load`.

## 3. Raw and Effective

`effective=false` or omitted means Raw Command: fields may be omitted, paths may be relative, and `host/auto/null` may request default behavior.

`effective=true` means a frozen command:

- All fields of this command are listed in full; nullable fields are `null`, booleans/arrays may be `false`/`[]`;
- Paths are lexically normalized absolute paths; architecture and modes no longer contain `host`/`auto`;
- Auto-discovery results, profile source, success pointers, and output paths are fixed;
- Loading performs only full validation: it does not re-discover, does not re-select default values, and does not reduce any security checks;
- Fields that do not belong to the current command are all rejected; unrelated `null` values are not inserted.

Explicit mode fields:

| Command | Field | Raw | Effective |
|---|---|---|---|
| `build`/`pack` | `mode` | `auto`/`project`/`discover` | `project`/`discover` |
| `pack` | `stage_source` | `auto`/`build_pointer`/`external_stage` | `build_pointer`/`external_stage` |
| `index` | `mode` | `auto`/`create`/`merge` | `create`/`merge` |
| `contract`/`bundle` | `profile_mode` | `auto`/`file`/`builtin` | `file`/`builtin` |
| `check`/`deploy` | `profile_mode` | `auto`/`file`/`builtin`/`media` | `file`/`builtin`/`media` |

Discovery results for `build`/`pack` are solidified by the repeatable `in_project`; when `effective=true`, projects must not be rescanned. `index` `merge` uses the repeatable `in_repo`, in which case `in=null` and `out` must be provided explicitly. `pack`'s `build_pointer` requires `in_build_pointer` and `in_stage=null`; `external_stage` is the opposite.

## 4. Canonical text is fully reversible

EffectiveCommand simultaneously has canonical argv, canonical CLI, and canonical JSON representations: canonical output fixes field order, array order, number format, string escaping, indentation, and the trailing newline; all object keys of canonical JSON (including `spec`/`type`/`command`/`effective`) are sorted lexicographically, and canonical CLI business parameters use the same order.

The canonical CLI and canonical JSON of the same command can be converted into each other losslessly, and `--json`/`--verbose`/`--debug`/`--load`/print parameters are invocation meta-parameters that do not enter the business Command JSON.

## 5. `--json` output and automation

- `--json`: stdout outputs only one complete JSON document; logs and error JSON go to stderr;
- All JSON documents carry `spec: "xpn/4"` and `type`; field constraints for command results, state, plans, and error envelopes are in the corresponding `*.v4.schema.json` under `docs/schemas/`;
- Error envelope fields: `spec`, `type=error`, `code`, `category`, `command`, `field`, `message`, `retryable`;
- Exit codes: `0` success/idempotent skip/read-only check passed; `1` business failure; `2` parameter or Command JSON error;
- `check`, `list`, `show`, `graph`, `history list/show/diff` are read-only and write no state, and can be used for automation assertions.

## 6. Automation example

```bash
# 1) Generate a Raw template and fix the input
xpn deploy --print_default_json > deploy.json
# Edit deploy.json: in=media.xpse, install_root=/srv/app/root, json=true

# 2) Freeze as Effective for auditing/reproduction
xpn deploy --in media.xpse --install_root /srv/app/root --json --print_effective_json > deploy.effective.json

# 3) Execute and parse the result
xpn deploy --load deploy.json > result.json
python3 -c 'import json,sys; r=json.load(open("result.json")); print(r["type"], r.get("status"))'

# 4) Query state read-only
xpn check --installed --install_root /srv/app/root --json
xpn history list --install_root /srv/app/root --json
```

Batch/pipeline notes:

- The JSON `command` values for `history list/show/diff` are `history list`, `history show`, `history diff` respectively;
- Repeated parameters correspond to an array under the singular JSON key (for example, repeated `--target` corresponds to `"target": [...]`), and the array as a whole is replaced;
- The `strategy` default strategy is allowed at most once; `strategy_for` is repeatable but the same instance must not repeat; the three release fields must be present or absent together and are mutually exclusive with `no_release`; `work_jobs` and `compile_jobs` are both integers greater than zero, and do not accept floats/strings;
- Parameter errors do not create an operation and do not produce output files.
