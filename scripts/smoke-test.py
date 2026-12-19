#!/usr/bin/env python3
"""Starts Waves headless on each screen and fails on QML errors.

Usage: smoke-test.py <path-to-Waves-executable>
"""
import os
import re
import subprocess
import sys

exe = sys.argv[1]
bad = re.compile(r"(qrc:/\S+: (?!QML \w+: Binding loop).*)|ReferenceError|TypeError|is not a type|Cannot assign|module .* is not installed")
failed = False
for view in ["home", "search", "songs", "albums", "artists", "videos", "playlists", "settings", "nowplaying"]:
    env = dict(os.environ, QT_QPA_PLATFORM=os.environ.get("WAVES_SMOKE_PLATFORM", "offscreen"), WAVES_SMOKE_TEST="1",
               WAVES_START_VIEW=view, QT_FORCE_STDERR_LOGGING="1")
    proc = subprocess.run([exe], env=env, capture_output=True, text=True, timeout=120)
    output = proc.stdout + proc.stderr
    errors = [line for line in output.splitlines() if bad.search(line)]
    status = "ok" if proc.returncode == 0 and not errors else "FAILED"
    print(f"{view}: {status} (exit {proc.returncode})")
    for line in errors:
        print("   ", line)
    if status != "ok":
        failed = True
        if proc.returncode != 0:
            print(output[-4000:])
sys.exit(1 if failed else 0)
