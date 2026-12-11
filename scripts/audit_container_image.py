#!/usr/bin/env python3
"""Audit final runtime filesystem and SPDX SBOM of one ORVEX container image."""
from __future__ import annotations
import argparse, csv, hashlib, json, re, shutil, sys, tarfile
from collections import Counter
from pathlib import Path

LEGAL_BASENAME = re.compile(r"^(license|licence|copying|notice|copyright|patents|unlicense)([._ -].*)?$", re.I)
LEGAL_ROOTS = ("usr/share/doc/", "usr/share/licenses/", "usr/local/share/licenses/")
MAX_NOTICE_BYTES = 5 * 1024 * 1024

def package_purl(package):
    for ref in package.get("externalRefs", []) or []:
        locator = ref.get("referenceLocator", "")
        if locator.startswith("pkg:"):
            return locator
    return ""

def package_license(package):
    values = []
    for field in ("licenseDeclared", "licenseConcluded"):
        value = package.get(field)
        if value and value not in ("NOASSERTION", "NONE") and value not in values:
            values.append(value)
    return " / ".join(values) if values else "NOASSERTION"

def safe_name(value):
    return re.sub(r"[^A-Za-z0-9._-]+", "_", value).strip("._")[:100] or "notice"

def markdown(value):
    return value.replace("|", r"\|").replace("\n", " ")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--sbom", type=Path, required=True)
    parser.add_argument("--image", required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--rootfs-tar", default="-")
    args = parser.parse_args()
    sbom = json.loads(args.sbom.read_text(encoding="utf-8"))
    packages = sbom.get("packages", [])
    args.output_dir.mkdir(parents=True, exist_ok=True)
    notices_dir = args.output_dir / "notices"
    notices_dir.mkdir(exist_ok=True)
    shutil.copy2(args.sbom, args.output_dir / "sbom.spdx.json")
    distro, notice_rows = "Not identified", []
    with tarfile.open(fileobj=sys.stdin.buffer if args.rootfs_tar == "-" else None,
                      name=None if args.rootfs_tar == "-" else args.rootfs_tar,
                      mode="r|*" if args.rootfs_tar == "-" else "r:*") as archive:
        for member in archive:
            path = member.name.removeprefix("./").lstrip("/")
            if path in ("etc/os-release", "usr/lib/os-release") and member.isfile():
                source = archive.extractfile(member)
                if source:
                    raw = source.read(65536).decode("utf-8", "replace")
                    values = {}
                    for line in raw.splitlines():
                        if "=" in line and not line.startswith("#"):
                            key, value = line.split("=", 1)
                            values[key] = value.strip().strip('"')
                    distro = " ".join(x for x in (values.get("ID"), values.get("VERSION_ID"), values.get("PRETTY_NAME")) if x) or distro
            if not member.isfile() or not path.startswith(LEGAL_ROOTS):
                continue
            if not LEGAL_BASENAME.match(path.rsplit("/", 1)[-1]) or member.size > MAX_NOTICE_BYTES:
                continue
            source = archive.extractfile(member)
            if source is None:
                continue
            content = source.read(MAX_NOTICE_BYTES + 1)
            if len(content) > MAX_NOTICE_BYTES or b"\x00" in content:
                continue
            digest = hashlib.sha256(content).hexdigest()
            filename = f"{len(notice_rows)+1:04d}_{safe_name(path.replace('/', '_'))}"
            (notices_dir / filename).write_bytes(content)
            notice_rows.append((path, filename, len(content), digest))
    rows, type_counts, missing, license_counts, review_rows = [], Counter(), [], Counter(), []
    image_subjects = []
    for package in sorted(packages, key=lambda item: (item.get("name", "").lower(), item.get("versionInfo", ""))):
        purl = package_purl(package)
        package_type = purl.split("/", 1)[0].removeprefix("pkg:") if purl else "unknown"
        if package_type == "oci":
            image_subjects.append(package)
            continue
        declared = package.get("licenseDeclared") or "NOASSERTION"
        concluded = package.get("licenseConcluded") or "NOASSERTION"
        license_value = declared if declared not in ("NOASSERTION", "NONE") else concluded
        review_markers = ("GPL", "LGPL", "MPL", "LICENSEREF", "BEERWARE", "CURL", "LIBPNG", "LIBTIFF", "BZIP2", "FTL", "IJG", "GD", "X11")
        review = "MANUAL REVIEW" if any(marker in license_value.upper() for marker in review_markers) else "Metadata review"
        type_counts[package_type] += 1
        license_counts[license_value] += 1
        if license_value == "NOASSERTION":
            missing.append(package)
        if review == "MANUAL REVIEW":
            review_rows.append((package, license_value))
        rows.append({"name": package.get("name", "UNKNOWN"), "version": package.get("versionInfo", ""),
                     "type": package_type, "license_declared": declared, "license_concluded": concluded,
                     "review": review, "purl": purl})
    with (args.output_dir / "package-inventory.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.DictWriter(handle, fieldnames=["name", "version", "type", "license_declared", "license_concluded", "review", "purl"])
        writer.writeheader()
        writer.writerows(rows)
    lines = [
        f"# Container image license audit: {args.image}", "",
        f"- Image reference: {args.image}", f"- Runtime distribution: {distro}",
        f"- SBOM format: {sbom.get('spdxVersion', 'unknown')}",
        f"- SBOM package records: {len(packages)}",
        f"- Image subject records excluded from dependency counts: {len(image_subjects)}",
        f"- Runtime dependency package records: {len(rows)}",
        f"- Packages with detected license metadata: {len(rows) - len(missing)}",
        f"- Packages without a detected license expression: {len(missing)}",
        f"- Packages flagged for manual license review: {len(review_rows)}",
        f"- Runtime legal-text files extracted: {len(notice_rows)}", "",
        "This audit scans the final runtime image, not intermediate builder stages. It records detected metadata and copies legal-text files found under /usr/share/doc, /usr/share/licenses, and /usr/local/share/licenses. A missing expression or notice file requires manual investigation. Detection does not establish legal compatibility or release approval.",
        "", "## Packages by ecosystem", "", "| Ecosystem | Package records |", "|---|---:|"
    ]
    lines.extend(f"| {markdown(kind)} | {count} |" for kind, count in sorted(type_counts.items()))
    lines += ["", "## License expressions", "", "| Expression | Package records |", "|---|---:|"]
    lines.extend(f"| {markdown(expression)} | {count} |" for expression, count in sorted(license_counts.items()))
    lines += ["", "## Packages without detected license metadata", ""]
    if missing:
        lines.extend(f"- {p.get('name', 'UNKNOWN')}@{p.get('versionInfo', 'unknown')} ({package_purl(p) or 'no purl'})" for p in missing)
    else:
        lines.append("None reported by the SBOM metadata. This does not mean the license terms were reviewed.")
    lines += ["", "## Packages flagged for manual license review", "",
              "Flags identify copyleft families, custom LicenseRef expressions, or non-standard identifiers. They are not a legal conclusion that a package is incompatible.",
              ""]
    if review_rows:
        lines += ["| Package | Version | License expression |", "|---|---|---|"]
        lines.extend(f"| {markdown(p.get('name', 'UNKNOWN'))} | {markdown(p.get('versionInfo', ''))} | {markdown(value)} |" for p, value in review_rows)
    else:
        lines.append("No packages were flagged by the current heuristic. Manual review of the inventory is still required.")
    lines += ["", "## Runtime legal-text files", ""]
    if notice_rows:
        lines += ["| Image path | Extracted file | Bytes | SHA-256 |", "|---|---|---:|---|"]
        lines.extend(f"| {markdown(path)} | notices/{filename} | {size} | {digest} |" for path, filename, size, digest in notice_rows)
    else:
        lines.append("No matching legal-text files were discovered under the scanned documentation/license directories. Manual review is required.")
    lines += ["", "## Full package inventory", "",
              "The accompanying package-inventory.csv contains detected package name, version, ecosystem, license expression, and package URL.",
              "", "## Scope limits", "",
              "- SBOM scanners can miss components or fail to determine license expressions.",
              "- License metadata is not a substitute for checking the actual license and notice text.",
              "- Legal files outside the scanned directories or with non-standard names may not be detected.",
              "- The image build toolchain and intermediate builder-stage packages are excluded because they are not part of this final runtime image.",
              "- The report is a technical inventory, not legal advice or release clearance.", ""]
    (args.output_dir / "CONTAINER_IMAGE_LICENSE_AUDIT.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"{args.image}: {len(packages)} SBOM packages; {len(missing)} without license metadata; {len(notice_rows)} legal files.")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
