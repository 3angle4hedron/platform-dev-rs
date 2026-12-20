"""Pure helpers for the phone Lobotomy Labs plugin (stdlib only, no Lobotomy Labs import).

Every slash command, CLI subcommand and dashboard body is mapped through a fixed
allowlist to argv for the Rust `platform-dev` binary (`platform-dev phone ...`).
No shell is ever involved.
"""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path

BIN_NAME = "platform-dev"

USAGE = (
    "Usage: /phone <command>\n"
    "  devices                                             list phones, mark the default\n"
    "  launch [--app PKG] [--serial S] [--max-size N] [--no-mirror] [--no-reverse] [--dry-run]\n"
    "  mirror [--serial S] [--max-size N] [--dry-run]      mirror with scrcpy 2+\n"
    "  reverse [--port 9120] [--serial S] [--remove] [--list]\n"
    "  screenshot [--out FILE] [--serial S]\n"
    "  logcat [--lines N] [--tag TAG] [--follow] [--clear] [--serial S]\n"
    "  wireless-pair <ip:pair-port> <6-digit-code> [--connect <ip:port>]\n"
    "  install-apk <file.apk> [--serial S] [--no-reinstall]\n"
    "Runs `platform-dev phone ...` (scrcpy 2+ from ~/.local/opt/scrcpy)."
)

ALIASES = {
    "pair": "wireless-pair",
    "install_apk": "install-apk",
    "shot": "screenshot",
    "dev": "devices",
    "open": "launch",
}

POSITIONAL_KINDS = {"address": "addr", "code": "code", "apk": "path"}

SPECS: dict[str, dict[str, object]] = {
    "devices": {"positionals": [], "values": {}, "bool": [], "required": []},
    "launch": {
        "positionals": [],
        "values": {"--app": "pkg", "--serial": "serial", "--max-size": "num", "--gateway-port": "port"},
        "bool": ["--no-mirror", "--no-reverse", "--dry-run"],
        "required": [],
    },
    "mirror": {
        "positionals": [],
        "values": {"--serial": "serial", "--max-size": "num"},
        "bool": ["--dry-run"],
        "required": [],
    },
    "reverse": {
        "positionals": [],
        "values": {"--port": "port", "--serial": "serial"},
        "bool": ["--remove", "--list"],
        "required": [],
    },
    "screenshot": {
        "positionals": [],
        "values": {"--out": "path", "--serial": "serial"},
        "bool": [],
        "required": [],
    },
    "logcat": {
        "positionals": [],
        "values": {"--serial": "serial", "--lines": "num", "--tag": "text"},
        "bool": ["--follow", "--clear"],
        "required": [],
    },
    "wireless-pair": {
        "positionals": ["address", "code"],
        "values": {"--connect": "addr"},
        "bool": [],
        "required": ["address", "code"],
    },
    "install-apk": {
        "positionals": ["apk"],
        "values": {"--serial": "serial"},
        "bool": ["--no-reinstall"],
        "required": ["apk"],
    },
}

# Dashboard body keys (snake_case) -> (flag, kind, required) or positional name.
BODY_FIELDS: dict[str, dict[str, object]] = {
    "devices": {"positionals": [], "fields": {}},
    "launch": {
        "positionals": [],
        "fields": {
            "app": ("--app", "pkg", False),
            "serial": ("--serial", "serial", False),
            "max_size": ("--max-size", "num", False),
            "gateway_port": ("--gateway-port", "port", False),
            "no_mirror": ("--no-mirror", "bool", False),
            "no_reverse": ("--no-reverse", "bool", False),
            "dry_run": ("--dry-run", "bool", False),
        },
    },
    "mirror": {
        "positionals": [],
        "fields": {
            "serial": ("--serial", "serial", False),
            "max_size": ("--max-size", "num", False),
            "dry_run": ("--dry-run", "bool", False),
        },
    },
    "reverse": {
        "positionals": [],
        "fields": {
            "port": ("--port", "port", False),
            "serial": ("--serial", "serial", False),
            "remove": ("--remove", "bool", False),
            "list": ("--list", "bool", False),
        },
    },
    "screenshot": {
        "positionals": [],
        "fields": {"out": ("--out", "path", False), "serial": ("--serial", "serial", False)},
    },
    "logcat": {
        "positionals": [],
        "fields": {
            "serial": ("--serial", "serial", False),
            "lines": ("--lines", "num", False),
            "tag": ("--tag", "text", False),
            "follow": ("--follow", "bool", False),
            "clear": ("--clear", "bool", False),
        },
    },
    "wireless-pair": {
        "positionals": ["address", "code"],
        "fields": {"connect": ("--connect", "addr", False)},
    },
    "install-apk": {
        "positionals": ["apk"],
        "fields": {"serial": ("--serial", "serial", False), "no_reinstall": ("--no-reinstall", "bool", False)},
    },
}

_SERIAL_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,63}$")
_PKG_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_]*(\.[A-Za-z0-9_]+)+$")
_ADDR_RE = re.compile(r"^[A-Za-z0-9.\-\[\]:]{3,64}:\d{1,5}$")
_CODE_RE = re.compile(r"^\d{6}$")
_SAFE_TEXT_RE = re.compile(r"^[A-Za-z0-9._:-]{1,80}$")


def find_binary() -> Path | None:
    """Locate the platform-dev binary: $PLATFORM_DEV_BIN, PATH, then ~/.local/bin."""
    env = os.environ.get("PLATFORM_DEV_BIN", "").strip()
    if env:
        p = Path(env).expanduser()
        return p if p.is_file() and os.access(p, os.X_OK) else None
    found = shutil.which(BIN_NAME)
    if found:
        return Path(found)
    local = Path.home() / ".local/bin" / BIN_NAME
    if local.is_file() and os.access(local, os.X_OK):
        return local
    return None


def validate(kind: str, value: object) -> str:
    text = str(value).strip()
    if kind == "serial":
        if not _SERIAL_RE.match(text):
            raise ValueError(f"invalid serial {text!r}")
    elif kind == "pkg":
        if not _PKG_RE.match(text):
            raise ValueError(f"invalid package {text!r}")
    elif kind == "port":
        if not text.isdigit() or not 1 <= int(text) <= 65535:
            raise ValueError(f"invalid port {text!r}")
    elif kind == "num":
        if not text.isdigit() or int(text) > 100000:
            raise ValueError(f"invalid number {text!r}")
    elif kind == "addr":
        if not _ADDR_RE.match(text):
            raise ValueError(f"invalid address {text!r} (expected ip:port)")
    elif kind == "code":
        if not _CODE_RE.match(text):
            raise ValueError("pairing code must be 6 digits")
    elif kind == "path":
        if not text or "\x00" in text:
            raise ValueError("invalid path")
    elif kind == "text":
        if not _SAFE_TEXT_RE.match(text):
            raise ValueError(f"invalid text {text!r}")
    else:
        raise ValueError(f"unknown value kind {kind}")
    return text


def canonical_action(action: str) -> str:
    key = action.strip().lower().replace("_", "-")
    key = ALIASES.get(key, ALIASES.get(action.strip().lower(), key))
    if key not in SPECS:
        raise ValueError(f"unknown phone command {action!r}\n{USAGE}")
    return key


def argv_from_tokens(tokens: list[str]) -> list[str]:
    """Validate slash/CLI tokens and return `platform-dev phone <argv>` arguments."""
    tokens = [str(t) for t in tokens if str(t).strip()]
    if not tokens:
        return ["phone", "devices"]
    action = canonical_action(tokens[0])
    spec = SPECS[action]
    values: dict[str, str] = spec["values"]  # type: ignore[assignment]
    bools: list[str] = spec["bool"]  # type: ignore[assignment]
    positionals: list[str] = spec["positionals"]  # type: ignore[assignment]
    required: list[str] = spec["required"]  # type: ignore[assignment]

    out_flags: list[str] = []
    out_pos: list[str] = []
    i = 1
    while i < len(tokens):
        tok = tokens[i]
        if tok.startswith("--"):
            flag, eq, inline = tok.partition("=")
            if flag in bools:
                if eq:
                    raise ValueError(f"{flag} takes no value")
                out_flags.append(flag)
                i += 1
                continue
            if flag not in values:
                raise ValueError(f"unknown flag {flag} for {action}")
            if eq:
                raw = inline
                i += 1
            else:
                if i + 1 >= len(tokens):
                    raise ValueError(f"{flag} needs a value")
                raw = tokens[i + 1]
                i += 2
            out_flags.extend([flag, validate(values[flag], raw)])
            continue
        if len(out_pos) >= len(positionals):
            raise ValueError(f"unexpected argument {tok!r} for {action}")
        name = positionals[len(out_pos)]
        out_pos.append(validate(POSITIONAL_KINDS.get(name, "text"), tok))
        i += 1
    for idx, name in enumerate(positionals):
        if name in required and idx >= len(out_pos):
            raise ValueError(f"{action} needs <{name}>")
    return ["phone", action, *out_pos, *out_flags]


_BODY_POSITIONAL_KINDS = POSITIONAL_KINDS


def argv_from_body(action: str, body: dict | None) -> list[str]:
    """Validate a dashboard JSON body and return `platform-dev phone <argv>` arguments."""
    action = canonical_action(action)
    payload = body if isinstance(body, dict) else {}
    spec = BODY_FIELDS[action]
    positionals: list[str] = spec["positionals"]  # type: ignore[assignment]
    fields: dict[str, tuple] = spec["fields"]  # type: ignore[assignment]
    allowed = set(positionals) | set(fields) | {"_"}
    for key in payload:
        if not key.startswith("_") and key not in allowed:
            raise ValueError(f"unknown field {key!r} for {action}")
    pos_values: list[str] = []
    for name in positionals:
        if name not in payload or payload[name] is None or str(payload[name]).strip() == "":
            raise ValueError(f"{action} needs {name!r}")
        pos_values.append(validate(_BODY_POSITIONAL_KINDS.get(name, "text"), payload[name]))
    flags: list[str] = []
    for key, (flag, kind, required) in fields.items():
        value = payload.get(key)
        if kind == "bool":
            if value:
                flags.append(flag)
            continue
        if value is None or str(value).strip() == "":
            if required:
                raise ValueError(f"{action} needs {key!r}")
            continue
        flags.extend([flag, validate(kind, value)])
    return ["phone", action, *pos_values, *flags]
