#!/usr/bin/env python3
"""Build a metadata-only inventory of resolved third-party dependencies."""

from __future__ import annotations

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path
from typing import Any


def license_value(value: Any) -> str:
    if value is None:
        return "UNDECLARED"
    if isinstance(value, str):
        return value.strip() or "UNDECLARED"
    if isinstance(value, dict):
        return str(value.get("type") or value.get("name") or value.get("id") or "UNDECLARED")
    if isinstance(value, list):
        values = [license_value(item) for item in value]
        return " OR ".join(sorted(set(values))) if values else "UNDECLARED"
    return "UNDECLARED"


def markdown_cell(value: Any) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ").replace("\r", " ")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def gradle_sbom_digest(path: Path) -> str:
    """Hash stable runtime component identity, excluding volatile SBOM metadata."""
    data = json.loads(path.read_text(encoding="utf-8"))
    components = []
    for component in data.get("components", []):
        licenses = component.get("licenses") or []
        expressions = []
        for entry in licenses:
            if "expression" in entry:
                expressions.append(str(entry["expression"]))
            elif "license" in entry:
                item = entry["license"]
                expressions.append(str(item.get("id") or item.get("name") or "UNDECLARED"))
        components.append({
            "group": component.get("group", ""),
            "name": component.get("name", "unknown"),
            "version": component.get("version", "unknown"),
            "purl": component.get("purl", ""),
            "licenses": sorted(set(expressions)),
        })
    canonical = json.dumps(sorted(components, key=lambda item: (
        item["group"], item["name"], item["version"], item["purl"], item["licenses"]
    )), sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()


def cargo_inventory(path: Path) -> tuple[list[tuple[str, str, str]], int]:
    data = json.loads(path.read_text(encoding="utf-8"))
    rows: list[tuple[str, str, str]] = []
    workspace_count = 0
    for package in data.get("packages", []):
        if package.get("source") is None:
            workspace_count += 1
            continue
        license_text = package.get("license") or (
            f"LICENSE FILE: {Path(package['license_file']).name}" if package.get("license_file") else None
        )
        rows.append((
            package.get("name", "unknown"),
            package.get("version", "unknown"),
            license_value(license_text),
        ))
    return sorted(set(rows)), workspace_count


def npm_inventory(path: Path) -> list[tuple[str, str, str]]:
    data = json.loads(path.read_text(encoding="utf-8"))
    rows = []
    for package_path, package in data.get("packages", {}).items():
        if not package_path.startswith("node_modules/") or not package.get("version"):
            continue
        name = package.get("name") or package_path.removeprefix("node_modules/")
        rows.append((name, package["version"], license_value(package.get("license"))))
    return sorted(set(rows))


def gradle_inventory(path: Path) -> list[tuple[str, str, str]]:
    data = json.loads(path.read_text(encoding="utf-8"))
    rows = []
    for component in data.get("components", []):
        licenses = component.get("licenses") or []
        expressions = []
        for entry in licenses:
            if "expression" in entry:
                expressions.append(str(entry["expression"]))
            elif "license" in entry:
                item = entry["license"]
                expressions.append(str(item.get("id") or item.get("name") or "UNDECLARED"))
        rows.append((
            component.get("name", "unknown"),
            component.get("version", "unknown"),
            license_value(expressions),
        ))
    return sorted(set(rows))


def render_table(rows: list[tuple[str, str, str]]) -> str:
    lines = ["| Package | Resolved version | License metadata |", "|---|---:|---|"]
    for name, version, license_text in rows:
        lines.append(
            f"| {markdown_cell(name)} | {markdown_cell(version)} | {markdown_cell(license_text)} |"
        )
    return "\n".join(lines)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cargo-metadata", type=Path, required=True)
    parser.add_argument("--npm-lock", type=Path, required=True)
    parser.add_argument("--gradle-sbom", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    for path in (args.cargo_metadata, args.npm_lock, args.gradle_sbom):
        if not path.is_file():
            raise SystemExit(f"Required inventory input is missing: {path}")

    cargo_rows, workspace_count = cargo_inventory(args.cargo_metadata)
    npm_rows = npm_inventory(args.npm_lock)
    gradle_rows = gradle_inventory(args.gradle_sbom)

    sections = [
        "# Resolved third-party dependency license inventory",
        "",
        "Generated by CI from the committed lockfiles and resolved Gradle runtime SBOM.",
        "This report records package metadata. It is not a legal compatibility opinion.",
        "",
        "## Summary",
        "",
        f"- Cargo third-party packages: {len(cargo_rows)} ({workspace_count} local workspace packages excluded).",
        f"- npm packages: {len(npm_rows)}.",
        f"- Gradle runtime SBOM components: {len(gradle_rows)}.",
        "",
    ]

    for ecosystem, rows in (("Cargo", cargo_rows), ("npm", npm_rows), ("Gradle runtime", gradle_rows)):
        counts = Counter(license_text for _, _, license_text in rows)
        missing = counts.get("UNDECLARED", 0)
        sections.extend([
            f"## {ecosystem}",
            "",
            f"Packages: {len(rows)}. Entries without declared license metadata: {missing}.",
            "",
            render_table(rows),
            "",
            "License metadata counts:",
            "",
        ])
        if counts:
            sections.extend(f"- {license_text}: {count}" for license_text, count in sorted(counts.items()))
        else:
            sections.append("- No components reported.")
        sections.append("")

    sections.extend([
        "## Lockfile and component inventory digests",
        "",
        f"- Cargo.lock SHA-256: `{sha256(Path('Cargo.lock'))}`",
        f"- Dashboard package-lock.json SHA-256: `{sha256(args.npm_lock)}`",
        f"- Paper runtime component inventory SHA-256: `{gradle_sbom_digest(args.gradle_sbom)}`",
        "",
        "## Scope and limitations",
        "",
        "- Cargo entries are third-party packages in the resolved Cargo metadata graph. Local ORVEX workspace packages are counted separately and omitted from the third-party table.",
        "- npm entries are the resolved packages recorded in package-lock.json.",
        "- Gradle entries come from the Paper plugin runtime CycloneDX SBOM. Build-time Gradle plugins and compile-only server APIs require separate review.",
        "- An SPDX expression or license label in package metadata is a discovery aid, not proof that the exact license text, copyright notices, or distribution conditions have been satisfied.",
        "- Missing or ambiguous metadata must be reviewed against upstream source and the exact resolved artifact. Do not infer a license from a package name.",
        "- Generate and review the corresponding third-party notices before distributing artifacts. Keep the ORVEX proprietary license separate from third-party licenses.",
        "",
    ])
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text("\n".join(sections), encoding="utf-8")


if __name__ == "__main__":
    main()
