#!/usr/bin/env python3
"""Sanitize Mach-O LC_RPATH entries and verify bundled dependencies in RustyTube.app."""

import argparse
import glob
import os
import re
import subprocess


def parse_load_commands(path: str) -> tuple[list[str], str | None]:
    """Return (LC_RPATH list, minos version string) from `otool -l` output."""
    out = subprocess.check_output(["otool", "-l", path], text=True)
    rpaths: list[str] = []
    minos: str | None = None
    lines = out.splitlines()
    for i, line in enumerate(lines):
        if "cmd LC_RPATH" in line:
            for j in range(i + 1, min(i + 6, len(lines))):
                match = re.match(r"\s*path\s+(.+?)\s+\(offset\s+\d+\)", lines[j])
                if match:
                    rpaths.append(match.group(1))
                    break
        elif "cmd LC_BUILD_VERSION" in line:
            for j in range(i + 1, min(i + 8, len(lines))):
                match = re.match(r"\s*minos\s+(\d+(?:\.\d+)*)", lines[j])
                if match:
                    minos = match.group(1)
                    break
        elif "cmd LC_VERSION_MIN_MACOSX" in line and minos is None:
            for j in range(i + 1, min(i + 6, len(lines))):
                match = re.match(r"\s*version\s+(\d+(?:\.\d+)*)", lines[j])
                if match:
                    minos = match.group(1)
                    break
    return rpaths, minos


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify and fix Mach-O rpaths and MinOS.")
    parser.add_argument("app", help="Path to RustyTube.app")
    parser.add_argument(
        "--max-minos-major",
        type=int,
        default=None,
        help="Fail if any Mach-O binary requires a macOS major version higher than this.",
    )
    args = parser.parse_args()

    app = args.app
    exe = os.path.join(app, "Contents", "MacOS", "youtube-gpui")
    fw_dir = os.path.join(app, "Contents", "Frameworks")
    dylibs = sorted(glob.glob(os.path.join(fw_dir, "*.dylib")))
    fw_names = {os.path.basename(d) for d in dylibs}

    targets = [(exe, "@executable_path/../Frameworks", True)] + [
        (d, "@loader_path", False) for d in dylibs
    ]
    for target, wanted, required in targets:
        rpaths, _ = parse_load_commands(target)
        for rp in rpaths:
            subprocess.run(["install_name_tool", "-delete_rpath", rp, target], check=False)
        subprocess.run(["install_name_tool", "-add_rpath", wanted, target], check=required)

    observed_minos: set[str] = set()
    for path in [exe] + dylibs:
        rpaths, minos = parse_load_commands(path)
        if len(rpaths) != len(set(rpaths)):
            raise RuntimeError(f"Duplicate LC_RPATH in {path}: {rpaths}")
        if "@rpath/" in rpaths or "@rpath" in rpaths:
            raise RuntimeError(f"Invalid LC_RPATH in {path}: {rpaths}")
        if minos:
            observed_minos.add(minos)
            if args.max_minos_major is not None:
                major = int(minos.split(".", 1)[0])
                if major > args.max_minos_major:
                    raise RuntimeError(
                        f"Incompatible MinOS {minos} (> {args.max_minos_major}.x) in {path}"
                    )

        deps = subprocess.check_output(["otool", "-L", path], text=True)
        for line in deps.splitlines()[1:]:
            dep = line.strip().split(" (", 1)[0]
            if dep.startswith("/opt/homebrew/") or dep.startswith("/opt/local/") or dep.startswith("/usr/local/"):
                raise RuntimeError(f"Unbundled dependency in {path}: {dep}")
            if dep.startswith("@rpath/") or dep.startswith("@loader_path/"):
                dep_name = dep.split("/", 1)[1]
                if dep_name not in fw_names:
                    raise RuntimeError(f"Missing bundled dylib {dep} referenced by {path}")

    print(
        f"Verified clean rpaths, bundled deps, and MinOS ({sorted(observed_minos)}) "
        f"for {len(dylibs) + 1} Mach-O files."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
