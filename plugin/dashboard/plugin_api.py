"""Dashboard backend for the phone plugin.

GET  /api/plugins/phone/status        -> {ok, version, binary, scrcpy}
GET  /api/plugins/phone/devices       -> platform-dev phone devices --json
POST /api/plugins/phone/launch        -> body {app?, serial?, max_size?, gateway_port?, no_mirror?, no_reverse?, dry_run?}
POST /api/plugins/phone/mirror        -> body {serial?, max_size?, dry_run?}
POST /api/plugins/phone/reverse       -> body {port?, serial?, remove?, list?}
POST /api/plugins/phone/screenshot    -> body {out?, serial?}
POST /api/plugins/phone/logcat        -> body {lines?, tag?, follow?, clear?, serial?}
POST /api/plugins/phone/wireless-pair -> body {address, code, connect?}
POST /api/plugins/phone/install-apk   -> body {apk, serial?, no_reinstall?}

Every call runs the local `platform-dev` binary with fixed, validated argv (no shell).
`launch` and `mirror` spawn scrcpy detached (the window stays open independently); pass
`dry_run: true` to return the argv without running anything.
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

from fastapi import APIRouter, Body, HTTPException

router = APIRouter()

_PLUGIN_DIR = Path(__file__).resolve().parent.parent
_LOGIC: Any = None


def _logic() -> Any:
    global _LOGIC
    if _LOGIC is not None:
        return _LOGIC
    name = "phone_plugin_logic"
    cached = sys.modules.get(name)
    if cached is not None and getattr(cached, "_hermes_plugin_logic_loaded", False):
        _LOGIC = cached
        return _LOGIC
    sys.modules.pop(name, None)
    spec = importlib.util.spec_from_file_location(name, _PLUGIN_DIR / "phone.py")
    if spec is None or spec.loader is None:
        raise RuntimeError("phone: phone.py not found beside the dashboard dir")
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    try:
        spec.loader.exec_module(mod)
    except Exception:
        sys.modules.pop(name, None)
        raise
    mod._hermes_plugin_logic_loaded = True
    _LOGIC = mod
    return _LOGIC


def _binary() -> Any:
    logic = _logic()
    binary = logic.find_binary()
    if binary is None:
        raise HTTPException(
            status_code=503,
            detail="platform-dev is not installed (expected on PATH or ~/.local/bin/platform-dev; set PLATFORM_DEV_BIN)",
        )
    return binary


def _run(argv: list[str], timeout: int = 60) -> dict[str, Any]:
    binary = _binary()
    try:
        proc = subprocess.run(
            [str(binary), *argv], capture_output=True, text=True, timeout=timeout, check=False
        )
    except subprocess.TimeoutExpired as exc:
        raise HTTPException(status_code=504, detail=f"platform-dev timed out after {timeout}s") from exc
    except OSError as exc:
        raise HTTPException(status_code=503, detail=f"could not run platform-dev: {exc}") from exc
    return {
        "ok": proc.returncode == 0,
        "exit_code": proc.returncode,
        "stdout": proc.stdout or "",
        "stderr": proc.stderr or "",
        "argv": argv,
    }


def _argv(action: str, body: dict[str, Any] | None) -> list[str]:
    logic = _logic()
    try:
        return logic.argv_from_body(action, body)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc


def _spawn(action: str, body: dict[str, Any] | None) -> dict[str, Any]:
    argv = _argv(action, body)
    binary = _binary()
    try:
        proc = subprocess.Popen(
            [str(binary), *argv],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
    except OSError as exc:
        raise HTTPException(status_code=503, detail=f"could not run platform-dev: {exc}") from exc
    return {"ok": True, "started": True, "pid": proc.pid, "argv": argv}


@router.get("/status")
def phone_status() -> Any:
    logic = _logic()
    binary = logic.find_binary()
    if binary is None:
        return {"ok": False, "version": None, "binary": None, "detail": "platform-dev binary not found"}
    try:
        proc = subprocess.run([str(binary), "--version"], capture_output=True, text=True, timeout=15, check=False)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise HTTPException(status_code=503, detail=f"could not run platform-dev: {exc}") from exc
    res = _run(["phone", "devices", "--json"])
    devices: list[Any] = []
    default = None
    if res["ok"]:
        try:
            data = json.loads(res["stdout"])
            devices = data.get("devices", [])
            default = data.get("default")
        except ValueError:
            pass
    return {
        "ok": proc.returncode == 0,
        "version": (proc.stdout or "").strip(),
        "binary": str(binary),
        "devices": devices,
        "default": default,
    }


@router.get("/devices")
def phone_devices() -> Any:
    res = _run(["phone", "devices", "--json"])
    if not res["ok"]:
        raise HTTPException(status_code=502, detail=(res["stderr"] or res["stdout"]).strip()[:2000])
    try:
        return json.loads(res["stdout"])
    except ValueError as exc:
        raise HTTPException(status_code=502, detail="platform-dev returned invalid JSON") from exc


@router.post("/launch")
def phone_launch(body: dict[str, Any] | None = Body(default=None)) -> Any:
    payload = body if isinstance(body, dict) else {}
    if payload.get("dry_run"):
        return _run(_argv("launch", payload))
    return _spawn("launch", payload)


@router.post("/mirror")
def phone_mirror(body: dict[str, Any] | None = Body(default=None)) -> Any:
    payload = body if isinstance(body, dict) else {}
    if payload.get("dry_run"):
        return _run(_argv("mirror", payload))
    return _spawn("mirror", payload)


@router.post("/reverse")
def phone_reverse(body: dict[str, Any] | None = Body(default=None)) -> Any:
    return _run(_argv("reverse", body))


@router.post("/screenshot")
def phone_screenshot(body: dict[str, Any] | None = Body(default=None)) -> Any:
    return _run(_argv("screenshot", body))


@router.post("/logcat")
def phone_logcat(body: dict[str, Any] | None = Body(default=None)) -> Any:
    return _run(_argv("logcat", body))


@router.post("/wireless-pair")
def phone_wireless_pair(body: dict[str, Any] | None = Body(default=None)) -> Any:
    return _run(_argv("wireless-pair", body))


@router.post("/install-apk")
def phone_install_apk(body: dict[str, Any] | None = Body(default=None)) -> Any:
    return _run(_argv("install-apk", body))
