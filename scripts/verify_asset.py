#!/usr/bin/env python3
"""Verify a 4dref release archive and its binary without trusting filenames."""

import argparse
import hashlib
import json
from pathlib import Path
import sys
import tarfile

from package import BINARIES, RELEASE_NAMES, check_binary


def verify(archive_path, target, expected_sha256):
    archive_bytes = archive_path.read_bytes()
    actual = hashlib.sha256(archive_bytes).hexdigest()
    if actual != expected_sha256:
        raise ValueError(f"archive SHA-256 mismatch: {actual} != {expected_sha256}")
    if archive_path.name != RELEASE_NAMES.get(target):
        raise ValueError(f"unexpected archive name for {target}")
    with tarfile.open(archive_path, "r:xz") as archive:
        names = set(archive.getnames())
        binary_name = BINARIES[target]
        required = {binary_name, "manifest.json", "README.md", "LICENSE", "docs/SUPPORT.md"}
        if not required.issubset(names):
            raise ValueError(f"archive is missing required members: {sorted(required - names)}")
        manifest = json.loads(archive.extractfile("manifest.json").read())
        if manifest.get("target") != target or manifest.get("binary") != binary_name:
            raise ValueError("manifest target or binary name mismatch")
        binary = archive.extractfile(binary_name).read()
        check_binary(binary, target)
        if hashlib.sha256(binary).hexdigest() != manifest.get("binary_sha256"):
            raise ValueError("binary SHA-256 does not match manifest")
        if not manifest.get("version"):
            raise ValueError("manifest has no version")
        return manifest


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    parser.add_argument("--target", required=True, choices=sorted(BINARIES))
    parser.add_argument("--sha256", required=True)
    args = parser.parse_args()
    manifest = verify(args.archive, args.target, args.sha256)
    print(f"verified {args.archive} ({manifest['version']}, {manifest['target']})")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, tarfile.TarError, json.JSONDecodeError) as error:
        print(f"verify error: {error}", file=sys.stderr)
        raise SystemExit(1)
