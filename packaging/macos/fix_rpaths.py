#!/usr/bin/env python3
"""Sanitize Mach-O LC_RPATH entries and verify bundled dependencies in RustyTube.app."""

import glob
import os
import re
import subprocess
import sys


def get_rpaths(path: str) -> list[str]:
    out = subprocess.check_output(["otool", "-l", path], text=True)
    rpaths: list[str] = []
    lines = out.splitlines()
    for i, line in enumerate(lines):
        if "cmd LC_RPATH" in line:
            for j in range(i + 1, min(i + 6, len(lines))):
                match = re.match(r"\s*path\s+(.+?)\s+\(offset\s+\d+\)", lines[j])
                if match:
                    rpaths.append(match.group(1))
                    break
    return rpaths


def main() -> int:
    if len(sys.argv) != 2:
        print(f"Usage: {sys.argv[0]} <RustyTube.app>", file=sys.stderr)
        return 2

    app = sys.argv[1]
    exe = os.path.join(app, "Contents", "MacOS", "youtube-gpui")
    dylibs = sorted(glob.glob(os.path.join(app, "Contents", "Frameworks", "*.dylib")))

    targets = [(exe, "@executable_path/../Frameworks", True)] + [
        (d, "@loader_path", False) for d in dylibs
    ]
    for target, wanted, required in targets:
        for rp in get_rpaths(target):
            subprocess.run(["install_name_tool", "-delete_rpath", rp, target], check=False)
        subprocess.run(["install_name_tool", "-add_rpath", wanted, target], check=required)

    for path in [exe] + dylibs:
        rpaths = get_rpaths(path)
        if len(rpaths) != len(set(rpaths)):
            raise RuntimeError(f"Duplicate LC_RPATH in {path}: {rpaths}")
        if "@rpath/" in rpaths or "@rpath" in rpaths:
            raise RuntimeError(f"Invalid LC_RPATH in {path}: {rpaths}")
        deps = subprocess.check_output(["otool", "-L", path], text=True)
        for line in deps.splitlines()[1:]:
            dep = line.strip().split(" (", 1)[0]
            if dep.startswith("/opt/homebrew/") or dep.startswith("/opt/local/"):
                raise RuntimeError(f"Unbundled dependency in {path}: {dep}")

    print(f"Verified clean rpaths and deps for {len(dylibs) + 1} Mach-O files.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
