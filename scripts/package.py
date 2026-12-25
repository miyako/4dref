#!/usr/bin/env python3
"""Build a deterministic release archive from an already-built (and, for a
release, already-signed) executable. This script never signs anything."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parent.parent
BINARIES = {
    "universal-apple-darwin": "4dref",
    "x86_64-pc-windows-msvc": "4dref.exe",
    "x86_64-unknown-linux-musl": "4dref",
    "aarch64-unknown-linux-musl": "4dref",
}
RELEASE_NAMES = {
    "universal-apple-darwin": "4dref-macos-universal.tar.xz",
    "x86_64-pc-windows-msvc": "4dref-windows-x64.tar.xz",
    "x86_64-unknown-linux-musl": "4dref-linux-x64.tar.xz",
    "aarch64-unknown-linux-musl": "4dref-linux-arm64.tar.xz",
}


def canonical_json(value):
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=True) + "\n").encode()


def check_binary(data, target):
    if target == "universal-apple-darwin":
        if len(data) < 8 or data[:4] != b"\xca\xfe\xba\xbe":
            raise ValueError("expected a universal Mach-O executable")
        return
    if target.endswith("-linux-musl"):
        if len(data) < 64 or data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
            raise ValueError("expected a little-endian 64-bit ELF executable")
        expected_machine = 0x3E if target.startswith("x86_64") else 0xB7
        if int.from_bytes(data[18:20], "little") != expected_machine:
            raise ValueError("ELF machine does not match the target architecture")
        return
    if len(data) < 64 or data[:2] != b"MZ":
        raise ValueError("expected a Windows PE executable")
    offset = int.from_bytes(data[60:64], "little")
    if offset > len(data) - 26 or data[offset:offset + 4] != b"PE\0\0":
        raise ValueError("invalid PE header")
    if int.from_bytes(data[offset + 4:offset + 6], "little") != 0x8664:
        raise ValueError("expected an x86_64 PE image")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", required=True, choices=sorted(BINARIES))
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--revision", default="")
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()

    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    binary = args.binary.read_bytes()
    check_binary(binary, args.target)
    archive_name = BINARIES[args.target]
    output = args.output / RELEASE_NAMES[args.target]
    args.output.mkdir(parents=True, exist_ok=True)
    files = {
        archive_name: binary,
        "README.md": (ROOT / "README.md").read_bytes(),
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "docs/SUPPORT.md": (ROOT / "docs" / "SUPPORT.md").read_bytes(),
    }
    evidence_name = None
    if args.evidence:
        evidence_name = "signing-evidence.json"
        files[evidence_name] = args.evidence.read_bytes()
    manifest = {
        "name": "4dref",
        "version": version,
        "target": args.target,
        "source_revision": args.revision,
        "binary": archive_name,
        "binary_sha256": hashlib.sha256(binary).hexdigest(),
        "signing_evidence": evidence_name,
        "data_snapshot": "2026-12-25",
    }
    files["manifest.json"] = canonical_json(manifest)

    def add(tar, name, data, executable=False):
        info = tarfile.TarInfo(name)
        info.size = len(data)
        info.mtime = 0
        info.uid = info.gid = 0
        info.uname = info.gname = ""
        info.mode = 0o755 if executable else 0o644
        tar.addfile(info, io.BytesIO(data))

    with tarfile.open(output, "w:xz", preset=9) as archive:
        for name, data in sorted(files.items()):
            add(archive, name, data, executable=(name == archive_name))
    digest = hashlib.sha256(output.read_bytes()).hexdigest()
    print(f"{output} sha256={digest}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, tarfile.TarError) as error:
        print(f"package error: {error}", file=sys.stderr)
        raise SystemExit(1)
