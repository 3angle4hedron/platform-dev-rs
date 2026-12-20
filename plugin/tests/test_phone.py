"""Tests for the phone plugin pure helpers (stdlib only)."""

import importlib.util
import sys
from pathlib import Path

import pytest


def _load():
    path = Path(__file__).resolve().parent.parent / "phone.py"
    spec = importlib.util.spec_from_file_location("phone_plugin_under_test", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


phone = _load()


def test_tokens_devices_and_launch():
    assert phone.argv_from_tokens([]) == ["phone", "devices"]
    assert phone.argv_from_tokens(["devices"]) == ["phone", "devices"]
    assert phone.argv_from_tokens(["launch", "--app", "ai.lobotomy.mobile", "--no-mirror"]) == [
        "phone",
        "launch",
        "--app",
        "ai.lobotomy.mobile",
        "--no-mirror",
    ]
    assert phone.argv_from_tokens(["mirror", "--serial", "R5CY425BGGX", "--max-size", "1024"]) == [
        "phone",
        "mirror",
        "--serial",
        "R5CY425BGGX",
        "--max-size",
        "1024",
    ]
    assert phone.argv_from_tokens(["reverse", "--port", "9120", "--list"]) == [
        "phone",
        "reverse",
        "--port",
        "9120",
        "--list",
    ]


def test_tokens_pair_and_positionals():
    argv = phone.argv_from_tokens(["pair", "192.0.2.10:37123", "123456", "--connect", "192.0.2.10:5555"])
    assert argv == ["phone", "wireless-pair", "192.0.2.10:37123", "123456", "--connect", "192.0.2.10:5555"]
    apk = phone.argv_from_tokens(["install-apk", "/tmp/app.apk", "--no-reinstall"])
    assert apk == ["phone", "install-apk", "/tmp/app.apk", "--no-reinstall"]


def test_tokens_reject_bad_input():
    with pytest.raises(ValueError):
        phone.argv_from_tokens(["launch", "--app", "not a package"])
    with pytest.raises(ValueError):
        phone.argv_from_tokens(["reverse", "--port", "70000"])
    with pytest.raises(ValueError):
        phone.argv_from_tokens(["mirror", "--serial", "bad serial;rm"])
    with pytest.raises(ValueError):
        phone.argv_from_tokens(["pair", "192.0.2.10:37123", "12"])
    with pytest.raises(ValueError):
        phone.argv_from_tokens(["explode"])
    with pytest.raises(ValueError):
        phone.argv_from_tokens(["launch", "--bogus", "1"])


def test_body_argv():
    assert phone.argv_from_body("launch", {"app": "ai.lobotomy.mobile", "no_mirror": True}) == [
        "phone",
        "launch",
        "--app",
        "ai.lobotomy.mobile",
        "--no-mirror",
    ]
    assert phone.argv_from_body("reverse", {"port": 9120}) == ["phone", "reverse", "--port", "9120"]
    assert phone.argv_from_body("wireless-pair", {"address": "192.0.2.10:37123", "code": "123456"}) == [
        "phone",
        "wireless-pair",
        "192.0.2.10:37123",
        "123456",
    ]
    assert phone.argv_from_body("install-apk", {"apk": "/tmp/a.apk"}) == ["phone", "install-apk", "/tmp/a.apk"]
    with pytest.raises(ValueError):
        phone.argv_from_body("launch", {"shell": "rm -rf /"})
    with pytest.raises(ValueError):
        phone.argv_from_body("wireless-pair", {"address": "192.0.2.10:37123"})


def test_find_binary_env_override(tmp_path, monkeypatch):
    fake = tmp_path / "platform-dev"
    fake.write_text("#!/bin/sh\nexit 0\n")
    fake.chmod(0o755)
    monkeypatch.setenv("PLATFORM_DEV_BIN", str(fake))
    assert phone.find_binary() == fake
    monkeypatch.setenv("PLATFORM_DEV_BIN", str(tmp_path / "missing"))
    assert phone.find_binary() is None


def test_pages_offer_wireless_debugging_pairing():
    """Both the dashboard page and the desktop page must wire wireless-pair to the endpoint."""
    root = Path(__file__).resolve().parent.parent
    page = (root / "dashboard" / "dist" / "index.js").read_text()
    desk = (root / "desktop" / "plugin.js").read_text()
    for src in (page, desk):
        assert "Wireless debugging" in src
        assert "wireless-pair" in src
        assert "pair ip:port" in src
        assert "6-digit code" in src
    # the body the pages post must satisfy the backend validator
    argv = phone.argv_from_body(
        "wireless-pair", {"address": "192.0.2.10:37123", "code": "123456", "connect": "192.0.2.10:41235"}
    )
    assert argv == ["phone", "wireless-pair", "192.0.2.10:37123", "123456", "--connect", "192.0.2.10:41235"]
