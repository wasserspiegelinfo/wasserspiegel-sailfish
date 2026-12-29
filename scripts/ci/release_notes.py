#!/usr/bin/env python3
"""Generate GitHub release notes from the RPM spec changelog."""

import argparse
import pathlib
import re
import sys


def normalized_version(version: str) -> str:
    parts = version.split(".")
    while len(parts) < 3:
        parts.append("0")
    return ".".join(parts)


def parse_changelog(spec_text: str):
    if "%changelog" not in spec_text:
        raise ValueError("spec file has no %changelog section")
    entries = []
    current = None
    for raw_line in spec_text.split("%changelog", 1)[1].splitlines():
        line = raw_line.strip()
        if line.startswith("* "):
            match = re.search(r"-\s*([0-9][^\s]*)$", line)
            if not match:
                raise ValueError(f"unrecognized changelog header: {raw_line}")
            version = match.group(1).rsplit("-", 1)[0]
            current = {"version": version, "bullets": []}
            entries.append(current)
        elif line.startswith("- ") and current is not None:
            current["bullets"].append(line[2:].strip())
        elif line and current is not None and current["bullets"]:
            current["bullets"][-1] += " " + line
    if not entries:
        raise ValueError("no changelog entries found")
    return entries


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tag", required=True, help="release tag, e.g. v0.11.0")
    parser.add_argument("--spec", default="rpm/wasserspiegel.spec")
    parser.add_argument("--asset", default="")
    parser.add_argument("--sha256", default="")
    args = parser.parse_args()

    spec_text = pathlib.Path(args.spec).read_text(encoding="utf-8")
    version_match = re.search(r"^Version:\s*(\S+)", spec_text, re.MULTILINE)
    if not version_match:
        sys.exit("spec file has no Version field")
    spec_version = version_match.group(1)
    tag_version = args.tag[1:] if args.tag.startswith("v") else args.tag
    if normalized_version(tag_version) != normalized_version(spec_version):
        sys.exit(
            f"tag {args.tag} does not match spec Version {spec_version} "
            f"(expected tag v{normalized_version(spec_version)})"
        )

    try:
        entries = parse_changelog(spec_text)
    except ValueError as error:
        sys.exit(str(error))

    lines = ["## Changelog", ""]
    for entry in entries:
        lines.append(f"### {normalized_version(entry['version'])}")
        for bullet in entry["bullets"]:
            lines.append(f"- {bullet}")
        lines.append("")

    if args.asset:
        lines.extend(["## Package", "", f"Sailfish OS RPM attached: `{args.asset}`"])
        if args.sha256:
            lines.append(f"SHA-256: `{args.sha256}`")
        lines.append("")

    print("\n".join(lines).rstrip())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
