#!/usr/bin/env python3
import hashlib
import json
import sys
import tarfile
from pathlib import Path, PurePosixPath


def digest(data):
    return hashlib.sha256(data).hexdigest()


def members(archive):
    result = {}
    with tarfile.open(archive, "r:gz") as bundle:
        for member in bundle.getmembers():
            path = PurePosixPath(member.name)
            canonical = path.as_posix() + "/" if member.isdir() else path.as_posix()
            if (
                path.is_absolute()
                or ".." in path.parts
                or member.name != canonical
                or member.name in result
            ):
                raise ValueError(f"unsafe, non-canonical, or duplicate archive member: {member.name}")
            if not (member.isfile() or member.isdir()):
                raise ValueError(f"unsupported archive member: {member.name}")
            content = bundle.extractfile(member).read() if member.isfile() else b""
            result[member.name] = {
                "size": member.size,
                "mode": member.mode,
                "mtime": member.mtime,
                "sha256": digest(content) if member.isfile() else None,
            }
    return result


def compare(first, second, output):
    first_bytes = first.read_bytes()
    second_bytes = second.read_bytes()
    report = {
        "first": {"path": str(first), "sha256": digest(first_bytes)},
        "second": {"path": str(second), "sha256": digest(second_bytes)},
        "rawBytesEqual": first_bytes == second_bytes,
        "firstMembers": members(first),
        "secondMembers": members(second),
    }
    report["membersEqual"] = report["firstMembers"] == report["secondMembers"]
    report["memberCount"] = len(report["firstMembers"])
    output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    if not report["rawBytesEqual"] or not report["membersEqual"]:
        raise SystemExit(1)


def extract(archive, destination):
    members(archive)
    destination.mkdir(parents=True)
    with tarfile.open(archive, "r:gz") as bundle:
        bundle.extractall(destination, filter="data")


def main():
    if len(sys.argv) < 2:
        raise SystemExit(64)
    command = sys.argv[1]
    if command == "compare" and len(sys.argv) == 5:
        compare(*(Path(value) for value in sys.argv[2:]))
    elif command == "extract" and len(sys.argv) == 4:
        extract(Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        raise SystemExit(64)


if __name__ == "__main__":
    main()
