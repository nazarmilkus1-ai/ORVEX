#!/usr/bin/env python3
"""Generate distribution notices from exact resolved API, Worker and Dashboard graphs."""
from __future__ import annotations
import argparse, hashlib, json, re, subprocess
from pathlib import Path
from typing import Any

LEGAL_NAME = re.compile(r"^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT|PATENTS|UNLICENSE|AUTHORS|APACHE-2[.]0|MIT|BSD-3-CLAUSE|ISC|UNICODE-3[.]0|CDLA-PERMISSIVE-2[.]0|ZLIB|0BSD|BSL-1[.]0|CC-BY-4[.]0)([._ -].*)?$", re.I)

def read_text(path: Path) -> str | None:
    try:
        if path.is_file() and path.stat().st_size <= 1_000_000:
            return path.read_text(encoding="utf-8", errors="replace").strip()
    except OSError:
        pass
    return None

def legal_files(root: Path, explicit: str | None = None):
    candidates: set[Path] = set()
    if explicit:
        candidates.add((root / explicit).resolve())
    try:
        candidates.update(p.resolve() for p in root.rglob("*") if p.is_file() and LEGAL_NAME.match(p.name) and not any(part in {".git", "target"} for part in p.parts))
    except OSError:
        pass
    return [(p, text) for p in sorted(candidates) if (text := read_text(p))]

def cargo_tree_packages(name: str) -> set[tuple[str, str]]:
    cmd = ["cargo", "tree", "--locked", "--package", name, "--edges", "normal,build", "--prefix", "none", "--format", "{p}"]
    result = subprocess.run(cmd, check=True, capture_output=True, text=True)
    found = set()
    for line in result.stdout.splitlines():
        m = re.match(r"^([A-Za-z0-9_.+-]+) v([^ ]+)", line.strip())
        if m:
            found.add((m.group(1), m.group(2)))
    return found

def cargo_rows(metadata: dict[str, Any], name: str):
    all_packages = {(p.get("name"), p.get("version")): p for p in metadata.get("packages", [])}
    rows = []
    for key in sorted(cargo_tree_packages(name)):
        p = all_packages.get(key)
        if p is not None and p.get("source") is None:
            continue
        if p is None:
            rows.append({"name": key[0], "version": key[1], "license": "UNRESOLVED", "files": [], "problem": "Cargo tree entry is absent from cargo metadata."})
            continue
        files = legal_files(Path(p["manifest_path"]).parent, p.get("license_file"))
        rows.append({"name": p["name"], "version": p["version"], "license": p.get("license") or "UNDECLARED", "files": files,
                     "problem": None if files else "No packaged license/notice text found; manual review required."})
    return rows

def npm_tree_packages(tree: dict[str, Any]):
    found = set()
    def visit(deps):
        for name, node in (deps or {}).items():
            if not isinstance(node, dict):
                continue
            if node.get("version"):
                found.add((name, str(node["version"])))
            visit(node.get("dependencies", {}))
    visit(tree.get("dependencies", {}))
    return found

def npm_rows(lock: dict[str, Any], tree: dict[str, Any], root: Path):
    selected = npm_tree_packages(tree)
    rows = []
    for package_path, p in sorted(lock.get("packages", {}).items()):
        if not package_path.startswith("node_modules/") or not p.get("version"):
            continue
        name = p.get("name") or package_path.rsplit("node_modules/", 1)[-1]
        if (name, str(p["version"])) not in selected:
            continue
        files = legal_files(root / package_path)
        rows.append({"name": name, "version": str(p["version"]), "license": p.get("license") or "UNDECLARED", "files": files,
                     "problem": None if files else "No packaged license/notice text found; manual review required."})
    return rows

def render_section(title: str, rows: list[dict[str, Any]]):
    out = [f"## {title}", ""]
    if not rows:
        return out + ["No third-party packages were resolved.", ""]
    out += [f"Resolved third-party package records: {len(rows)}.", "",
            "| Package | Version | License metadata | Notice status |", "|---|---:|---|---|"]
    for r in rows:
        out.append(f"| {r['name']} | {r['version']} | {r['license']} | {'Included below' if r['files'] else 'MANUAL REVIEW REQUIRED'} |")
    out.append("")
    texts, unresolved = {}, []
    for r in rows:
        if not r["files"]:
            unresolved.append(r)
        for path, content in r["files"]:
            digest = hashlib.sha256(content.encode("utf-8")).hexdigest()
            entry = texts.setdefault(digest, {"path": path.name, "content": content, "packages": set()})
            entry["packages"].add(f"{r['name']} {r['version']}")
    if texts:
        out += ["### License and notice texts", ""]
        for digest, item in sorted(texts.items(), key=lambda x: (x[1]["path"].lower(), x[0])):
            out += [f"#### {item['path']}", "", "Applies to: " + ", ".join(sorted(item["packages"])) + ".",
                    "", "<details>", f"<summary>Full text, SHA-256 {digest}</summary>", "",
                    "<pre>", item["content"].replace("</pre>", "&lt;/pre&gt;"), "</pre>", "", "</details>", ""]
    if unresolved:
        out += ["### Packages requiring manual notice review", ""]
        for r in unresolved:
            out.append(f"- {r['name']} {r['version']}. License metadata: {r['license']}. {r['problem']}")
        out.append("")
    return out

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cargo-metadata", type=Path, required=True)
    ap.add_argument("--npm-lock", type=Path, required=True)
    ap.add_argument("--npm-tree", type=Path, required=True)
    ap.add_argument("--dashboard-root", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    a = ap.parse_args()
    metadata = json.loads(a.cargo_metadata.read_text(encoding="utf-8"))
    lock = json.loads(a.npm_lock.read_text(encoding="utf-8"))
    npm_tree = json.loads(a.npm_tree.read_text(encoding="utf-8"))
    api, worker = cargo_rows(metadata, "orvex-api"), cargo_rows(metadata, "orvex-worker")
    dashboard = npm_rows(lock, npm_tree, a.dashboard_root)
    lines = ["# ORVEX third-party notices", "",
        "Generated from committed Cargo/npm lockfiles and resolved production dependency graphs.",
        "This file covers API, Worker and Dashboard application dependencies. The Paper plugin has a separate notice embedded in its JAR at META-INF/ORVEX-THIRD-PARTY-NOTICES.md.", "",
        "ORVEX's proprietary license applies only to ORVEX-owned material. It does not replace, narrow or relicense any third-party component license.", "",
        "## Scope", "",
        "- API and Worker use Cargo normal and build dependency edges for each release package. Development-only dependencies are excluded.",
        "- Cargo dependency graphs reflect the Linux CI runner target. Target-specific dependencies for other operating systems or architectures are not included; generate and review notices separately for every supported release target.",
        "- Dashboard uses the production dependency graph reported by npm ls --omit=dev --all.",
        "- Legal files are copied from the exact resolved package source directories in the build environment. Identical texts are deduplicated within each artifact section.",
        "- Packages without a discoverable legal text are explicitly marked for manual review. Metadata alone does not satisfy a notice requirement.",
        "- Base-image operating-system packages, Debian/Alpine packages, nginx, ca-certificates, curl and Rust/Node build toolchains are outside this application notice and need a separate container-image SBOM and review.",
        "- This file is a compliance aid, not a legal opinion or release clearance.", ""]
    lines += render_section("API binary dependencies", api)
    lines += render_section("Worker binary dependencies", worker)
    lines += render_section("Dashboard production dependencies", dashboard)
    a.output.parent.mkdir(parents=True, exist_ok=True)
    a.output.write_text("\n".join(lines).rstrip() + "\n", encoding="utf-8")

if __name__ == "__main__":
    main()
