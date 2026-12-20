"""phone Lobotomy Labs plugin: mirror and drive an Android phone from the desktop.

Surfaces:

* slash command ``/phone <devices|launch|mirror|reverse|screenshot|logcat|wireless-pair|install-apk> ...``
* CLI subcommand ``lobotomy phone ...``
* dashboard routes supplied by ``dashboard/plugin_api.py``:
  ``GET /api/plugins/phone/status``, ``GET /api/plugins/phone/devices`` and POST
  ``/launch``, ``/mirror``, ``/reverse``, ``/screenshot``, ``/logcat``,
  ``/wireless-pair``, ``/install-apk``
* sidebar page ``/phone`` (manifest sidebar entry) and native desktop plugin

The plugin runs the Rust ``platform-dev`` binary (``platform-dev phone ...``) with fixed,
validated argv (no shell). ``launch`` and ``mirror`` open scrcpy 2+ from
``~/.local/opt/scrcpy`` (the apt 1.25 build fails on Android 17).
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from typing import Any

from . import phone as logic


def run_cli(argv: list[str], timeout: int = 120) -> tuple[int, str]:
    """Run platform-dev with fixed argv. Returns (exit code, combined output)."""
    binary = logic.find_binary()
    if binary is None:
        return 127, (
            "platform-dev is not installed. Install platform-dev-rs (sh install.sh) so the binary "
            "is on PATH or at ~/.local/bin/platform-dev, or set PLATFORM_DEV_BIN."
        )
    try:
        proc = subprocess.run(
            [str(binary), *argv],
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    except subprocess.TimeoutExpired:
        return 124, f"platform-dev {argv[0] if argv else ''} timed out after {timeout}s"
    except OSError as exc:
        return 126, f"could not run {binary}: {exc}"
    output = (proc.stdout or "") + (proc.stderr or "")
    return proc.returncode, output.strip() or "(no output)"


def _slash(raw_args: str = "") -> str:
    import shlex

    text = (raw_args or "").strip()
    if not text or text in ("help", "-h", "--help"):
        return logic.USAGE
    try:
        tokens = shlex.split(text)
        argv = logic.argv_from_tokens(tokens)
    except ValueError as exc:
        return str(exc)
    code, output = run_cli(argv)
    return output if code == 0 else f"Failed (exit {code}): {output}"


def _cli_setup(parser: Any) -> None:
    parser.add_argument(
        "rest",
        nargs=argparse.REMAINDER,
        help="devices | launch | mirror | reverse | screenshot | logcat | wireless-pair | install-apk",
    )


def _cli_run(args: Any) -> None:
    tokens = [str(t) for t in (getattr(args, "rest", None) or [])]
    if not tokens or tokens[0] in ("help", "-h", "--help"):
        print(logic.USAGE)
        return
    try:
        argv = logic.argv_from_tokens(tokens)
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        raise SystemExit(2)
    code, output = run_cli(argv)
    print(output)
    raise SystemExit(code)


def register(ctx: Any) -> None:
    ctx.register_command(
        "phone",
        _slash,
        description="Use the Android phone from the desktop: devices, launch, mirror, reverse, screenshot, logcat, pair, install-apk",
        args_hint="<devices|launch|mirror|reverse|screenshot|logcat|wireless-pair|install-apk> ...",
    )
    ctx.register_cli_command(
        "phone",
        "Android phone from the desktop via platform-dev phone (adb + scrcpy 2+)",
        _cli_setup,
        _cli_run,
    )
