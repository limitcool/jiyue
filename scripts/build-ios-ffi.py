#!/usr/bin/env python3
"""Cross-compile `crates/jiyue-ffi` into an iOS XCFramework (macOS only).

Usage:
    python3 scripts/build-ios-ffi.py
    python3 scripts/build-ios-ffi.py --targets device --locked
    python3 scripts/build-ios-ffi.py --targets all
"""

from __future__ import annotations

import argparse
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

DEPLOYMENT_TARGET = "14.0"


def ensure_rust_targets(repo_root: Path, targets: list[str]) -> None:
    if not shutil.which("rustup"):
        return
    installed = {
        line.strip()
        for line in subprocess.check_output(
            ["rustup", "target", "list", "--installed"],
            cwd=repo_root,
            text=True,
        ).splitlines()
    }
    for triple in targets:
        if triple not in installed:
            print(f"[jiyue-ffi-ios] Installing rustup target {triple}...", flush=True)
            subprocess.check_call(["rustup", "target", "add", triple], cwd=repo_root)


def build_target(repo_root: Path, triple: str, locked: bool) -> Path:
    env = os.environ.copy()
    env["IPHONEOS_DEPLOYMENT_TARGET"] = DEPLOYMENT_TARGET

    cmd = [
        "cargo",
        "build",
        "--release",
        "-p",
        "jiyue-ffi",
        "--target",
        triple,
    ]
    if locked:
        cmd.append("--locked")

    print(
        f"[jiyue-ffi-ios] Building {triple} (iOS >= {DEPLOYMENT_TARGET})...",
        flush=True,
    )
    subprocess.check_call(cmd, cwd=repo_root, env=env)

    lib_path = repo_root / "target" / triple / "release" / "libjiyue_ffi.a"
    if not lib_path.is_file():
        raise RuntimeError(f"Expected static library not produced: {lib_path}")
    print(
        f"[jiyue-ffi-ios] Built {lib_path} ({lib_path.stat().st_size} bytes)",
        flush=True,
    )
    return lib_path


def create_xcframework(
    repo_root: Path,
    libraries: list[Path],
    out_xcframework: Path,
) -> None:
    if out_xcframework.exists():
        shutil.rmtree(out_xcframework)
    out_xcframework.parent.mkdir(parents=True, exist_ok=True)

    cmd = ["xcodebuild", "-create-xcframework"]
    for lib in libraries:
        cmd.extend(["-library", str(lib)])
    cmd.extend(["-output", str(out_xcframework)])

    print(f"[jiyue-ffi-ios] Creating {out_xcframework}...", flush=True)
    subprocess.check_call(cmd, cwd=repo_root)
    print(f"[jiyue-ffi-ios] Created {out_xcframework}", flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Build jiyue-ffi iOS static libraries and XCFramework."
    )
    parser.add_argument(
        "--targets",
        choices=("device", "sim", "all"),
        default="device",
        help="Target slice(s) to build: device (arm64), sim (universal sim), or all.",
    )
    parser.add_argument(
        "--locked",
        action="store_true",
        help="Pass --locked to cargo build.",
    )
    args = parser.parse_args()

    if platform.system() != "Darwin":
        print(
            "ERROR: build-ios-ffi.py must be run on macOS with Xcode installed.",
            file=sys.stderr,
        )
        return 1
    if not shutil.which("xcodebuild"):
        print("ERROR: xcodebuild not found in PATH.", file=sys.stderr)
        return 1

    repo_root = Path(__file__).resolve().parent.parent
    pod_dir = repo_root / "mobile" / "ios" / "JiyueFfi"
    out_xcframework = pod_dir / "Frameworks" / "JiyueFfi.xcframework"

    triples: list[str] = []
    if args.targets in ("device", "all"):
        triples.append("aarch64-apple-ios")
    if args.targets in ("sim", "all"):
        triples.extend(["aarch64-apple-ios-sim", "x86_64-apple-ios"])

    ensure_rust_targets(repo_root, triples)

    xc_libs: list[Path] = []
    if args.targets in ("device", "all"):
        xc_libs.append(build_target(repo_root, "aarch64-apple-ios", args.locked))

    if args.targets in ("sim", "all"):
        sim_arm64 = build_target(repo_root, "aarch64-apple-ios-sim", args.locked)
        sim_x64 = build_target(repo_root, "x86_64-apple-ios", args.locked)
        fat_dir = repo_root / "target" / "ios-sim-universal"
        fat_dir.mkdir(parents=True, exist_ok=True)
        fat_lib = fat_dir / "libjiyue_ffi.a"
        subprocess.check_call(
            ["lipo", "-create", str(sim_arm64), str(sim_x64), "-output", str(fat_lib)],
            cwd=repo_root,
        )
        print(
            f"[jiyue-ffi-ios] Created universal simulator lib {fat_lib} ({fat_lib.stat().st_size} bytes)",
            flush=True,
        )
        xc_libs.append(fat_lib)

    create_xcframework(repo_root, xc_libs, out_xcframework)
    return 0


if __name__ == "__main__":
    sys.exit(main())
