#!/usr/bin/env python3
"""Audit final runtime filesystem and SPDX SBOM of one ORVEX container image."""
from __future__ import annotations
import argparse, csv, hashlib, io, json, posixpath, re, shutil, sys, tarfile
from collections import Counter
from pathlib import Path

LEGAL_BASENAME = re.compile(r"(^|[._ -])(licenses?|licences?|copy|copying|copyrights?|notices?|patents?|unlicense|legal)([._ -]|$)", re.I)
LEGAL_ROOTS = ("usr/share/doc/", "usr/share/licenses/", "usr/local/share/licenses/")
DEBIAN_COMMON_LICENSE_ROOT = "usr/share/common-licenses/"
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

def unresolved_license_refs(expression, extracted):
    refs = re.findall(r"LicenseRef-[A-Za-z0-9._-]+", expression or "")
    return [ref for ref in refs if extracted.get(ref, "NOASSERTION") in ("", "NOASSERTION")]

def only_unresolved_refs(expression, extracted):
    if not expression or expression in ("NOASSERTION", "NONE"):
        return True
    refs = unresolved_license_refs(expression, extracted)
    residual = re.sub(r"LicenseRef-[A-Za-z0-9._-]+", "", expression)
    residual = re.sub(r"\b(AND|OR|WITH)\b", "", residual)
    residual = re.sub(r"[()\s]", "", residual)
    return bool(refs) and not residual

def normalize_dpkg_package_name(package):
    """Strip a dpkg multiarch qualifier when matching SPDX package names."""
    return package.split(":", 1)[0]


def parse_dpkg_list(content, package, version):
    """Return normalized installed paths from one dpkg .list file."""
    rows = []
    for raw in content.splitlines():
        path = raw.strip()
        if not path or path.endswith("/"):
            continue
        rows.append((package, version, "deb", path.lstrip("/"), "dpkg-info-list"))
    return rows


def parse_dpkg_status(content):
    """Return installed binary package -> source package names from dpkg status."""
    result = {}
    for paragraph in re.split(r"\n\s*\n", content):
        fields = {}
        for line in paragraph.splitlines():
            if not line or line[0].isspace() or ": " not in line:
                continue
            key, value = line.split(": ", 1)
            fields[key] = value
        package = fields.get("Package")
        status = fields.get("Status", "")
        if not package or not status.endswith(" installed"):
            continue
        source_value = fields.get("Source", package)
        source_package = source_value.split(" (", 1)[0].strip() or package
        result[package] = source_package
    return result

def parse_dpkg_source_metadata(content):
    """Return installed Debian binary -> exact source package/version evidence."""
    result = {}
    for paragraph in re.split(r"\n\s*\n", content):
        fields = {}
        for line in paragraph.splitlines():
            if not line or line[0].isspace() or ": " not in line:
                continue
            key, value = line.split(": ", 1)
            fields[key] = value
        package = fields.get("Package")
        status = fields.get("Status", "")
        binary_version = fields.get("Version", "")
        if not package or not status.endswith(" installed"):
            continue
        source_value = fields.get("Source", package).strip()
        match = re.fullmatch(r"([^\s(]+)(?:\s+\(([^()]+)\))?", source_value)
        if not match:
            result[package] = (source_value, binary_version, "SOURCE_FIELD_UNPARSED")
            continue
        source_package = match.group(1)
        source_version = match.group(2) or binary_version
        evidence = "SOURCE_FIELD_VERSION" if match.group(2) else "BINARY_VERSION_EQUALS_SOURCE_VERSION"
        result[package] = (source_package, source_version, evidence)
    return result


def build_debian_source_rows(packages, source_metadata):
    """Build Debian binary-to-source version rows from installed dpkg metadata."""
    rows = []
    for package in packages:
        if not package_purl(package).startswith("pkg:deb/"):
            continue
        name = package.get("name", "UNKNOWN")
        version = package.get("versionInfo", "")
        source_package, source_version, evidence = source_metadata.get(
            name, ("", "", "SOURCE_METADATA_MISSING")
        )
        rows.append((name, version, source_package, source_version, evidence))
    return sorted(rows, key=lambda row: (row[2], row[0], row[1]))


def resolve_image_path(path, image_paths, symlink_targets=None, max_hops=40):
    """Resolve an installed package path through image symlinks to its tar path."""
    symlink_targets = symlink_targets or {}
    pending = path.strip("/")
    seen = set()
    for _ in range(max_hops):
        if pending in image_paths:
            return pending
        parts = pending.split("/") if pending else []
        replaced = False
        for index in range(len(parts)):
            prefix = "/".join(parts[:index + 1])
            target = symlink_targets.get(prefix)
            if target is None:
                continue
            if target.startswith("/"):
                base = target.lstrip("/")
            else:
                base = posixpath.normpath(
                    posixpath.join("/".join(parts[:index]), target)
                ).lstrip("/")
            pending = posixpath.normpath(
                posixpath.join(base, *parts[index + 1:])
            ).lstrip("/")
            if not pending or pending == "." or pending.startswith("../") or pending in seen:
                return None
            seen.add(pending)
            replaced = True
            break
        if not replaced:
            return pending if pending in image_paths else None
    return None


def filter_installed_paths(rows, image_paths, symlink_targets=None):
    """Keep package-list paths present directly or through merged-/usr symlinks."""
    filtered = []
    for row in rows:
        resolved = resolve_image_path(row[3], image_paths, symlink_targets)
        if resolved is not None:
            filtered.append(row)
    return filtered


def package_type_from_purl(purl):
    return purl.split("/", 1)[0].removeprefix("pkg:") if purl else "unknown"


def notice_kind_from_path(path):
    """Classify a legal document from filename tokens, keeping patent files distinct."""
    if path.startswith(DEBIAN_COMMON_LICENSE_ROOT):
        return "LICENSE_TEXT"
    basename = path.rsplit("/", 1)[-1].lower()
    if re.search(r"(^|[._ -])patents?([._ -]|$)", basename):
        return "PATENT_NOTICE"
    if re.search(r"(^|[._ -])(licenses?|licences?|copy|copying|unlicense)([._ -]|$)", basename):
        return "LICENSE_TEXT"
    if re.search(r"(^|[._ -])(copyrights?|notices?)([._ -]|$)", basename):
        return "COPYRIGHT_NOTICE"
    return "OTHER_LEGAL_TEXT"


def build_package_notice_map(packages, installed_rows, notice_paths, package_sources=None, external_source_notices=None, verified_package_notices=None):
    """Correlate package-owned notices and shared source notices, preserving document kind."""
    package_sources = package_sources or {}
    verified_package_notices = verified_package_notices or {}
    direct_by_package = {}
    notices_by_source = {}
    for package, version, ecosystem, path, _source in installed_rows:
        if path not in notice_paths:
            continue
        direct_by_package.setdefault((package, version, ecosystem), set()).add(
            (path, notice_kind_from_path(path))
        )
        if ecosystem in ("deb", "apk"):
            source_package = package_sources.get(package, package if ecosystem == "deb" else "")
            if source_package:
                notices_by_source.setdefault((ecosystem, source_package), set()).add(
                    (path, notice_kind_from_path(path))
                )
    for source_package, candidates in (external_source_notices or {}).items():
        for candidate in candidates:
            if isinstance(candidate, tuple) and len(candidate) == 2:
                path, kind = candidate
            else:
                path, kind = candidate, "OTHER_LEGAL_TEXT"
            if path in notice_paths:
                notices_by_source.setdefault(("apk", source_package), set()).add((path, kind))
    result = []
    for package in packages:
        name, version = package.get("name", "UNKNOWN"), package.get("versionInfo", "")
        ecosystem = package_type_from_purl(package_purl(package))
        source_package = package_sources.get(name, name if ecosystem == "deb" else "") if ecosystem in ("deb", "apk") else ""
        source_key = (ecosystem, source_package)
        direct = sorted(direct_by_package.get((name, version, ecosystem), set()))
        verified = verified_package_notices.get((name, version, ecosystem))
        if direct:
            result.extend(
                (name, version, ecosystem, source_package, path, "DIRECT_PACKAGE_PATH_MATCH", kind)
                for path, kind in direct
            )
        elif verified:
            verified_source, path, kind, _commit, _source_path = verified
            result.append((name, version, ecosystem, verified_source, path, "VERIFIED_SOURCE_NOTICE_CANDIDATE", kind))
        elif source_package and source_key in notices_by_source:
            result.extend(
                (name, version, ecosystem, source_package, path, "SHARED_SOURCE_PACKAGE_CANDIDATE", kind)
                for path, kind in sorted(notices_by_source[source_key])
            )
        else:
            result.append((name, version, ecosystem, source_package, "", "NO_DIRECT_MATCH", "NONE"))
    return result

def package_notice_counts(rows):
    """Count distinct packages by evidence class, not by number of notice paths."""
    direct = {row[0] for row in rows if row[5] == "DIRECT_PACKAGE_PATH_MATCH"}
    shared = {row[0] for row in rows if row[5] in ("SHARED_SOURCE_PACKAGE_CANDIDATE", "VERIFIED_SOURCE_NOTICE_CANDIDATE")}
    unmatched = {row[0] for row in rows if row[5] == "NO_DIRECT_MATCH"}
    return len(direct), len(shared), len(unmatched)


def parse_apk_package_metadata(content):
    """Return Alpine binary package -> (source origin, exact aports commit)."""
    result = {}
    current = {}

    def flush():
        package = current.get("P")
        if not package:
            return
        origin = current.get("o") or package
        commit = current.get("c", "").lower()
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            commit = ""
        result[package] = (origin, commit)

    for raw in content.splitlines() + [""]:
        if not raw:
            flush()
            current = {}
            continue
        if len(raw) < 2 or raw[1] != ":":
            continue
        key, value = raw[0], raw[2:]
        if key == "P":
            current["P"] = value
        elif key == "o":
            current["o"] = value
        elif key == "c":
            current["c"] = value
    return result


def parse_apk_origins(content):
    """Return installed Alpine binary package -> source package (origin) names."""
    return {
        package: metadata[0]
        for package, metadata in parse_apk_package_metadata(content).items()
    }


def build_package_source_rows(packages, package_sources, package_source_commits):
    """Build exact APK binary-to-source recipe revision evidence rows."""
    rows = []
    for package in packages:
        purl = package_purl(package)
        if not purl.startswith("pkg:apk/"):
            continue
        name = package.get("name", "UNKNOWN")
        version = package.get("versionInfo", "")
        source_package = package_sources.get(name, name)
        commit = package_source_commits.get(name, "")
        commit_url = f"https://github.com/alpinelinux/aports/commit/{commit}" if commit else ""
        rows.append((name, version, source_package, commit, commit_url))
    return sorted(rows, key=lambda row: (row[2], row[0], row[1]))


def parse_apk_installed(content):
    """Parse Alpine's installed database (F: directory + R: relative file)."""
    rows = []
    current = {}
    directory = ""
    def flush():
        if not current.get("P"):
            return
        package = current["P"]
        version = current.get("V", "")
        for directory_path, relative_path in current.get("_files", []):
            joined = "/".join(part.strip("/") for part in (directory_path, relative_path) if part.strip("/"))
            if joined:
                rows.append((package, version, "apk", joined, "apk-installed-db"))
    for raw in content.splitlines() + [""]:
        if not raw:
            flush()
            current = {}
            directory = ""
            continue
        if len(raw) < 2 or raw[1] != ":":
            continue
        key, value = raw[0], raw[2:]
        if key == "P":
            current["P"] = value
        elif key == "V":
            current["V"] = value
        elif key == "F":
            directory = value
        elif key == "R":
            current.setdefault("_files", []).append((directory, value))
    return rows


def parse_apk_doc_notice_map(content):
    """Map exact-version Alpine -doc package notices to their APK source origins."""
    result = {}
    if not content or not content.strip():
        return result
    reader = csv.DictReader(io.StringIO(content), delimiter="\t")
    required = {"source_package", "doc_package", "doc_version", "source_path", "bundled_path", "sha256"}
    if not reader.fieldnames or not required.issubset(reader.fieldnames):
        return result
    for row in reader:
        source_package = (row.get("source_package") or "").strip()
        doc_package = (row.get("doc_package") or "").strip()
        doc_version = (row.get("doc_version") or "").strip()
        source_path = (row.get("source_path") or "").strip().lstrip("/")
        bundled_path = (row.get("bundled_path") or "").strip().lstrip("/")
        digest = (row.get("sha256") or "").strip().lower()
        basename = source_path.rsplit("/", 1)[-1]
        legal_source_path = (
            source_path.startswith(("usr/share/licenses/", "usr/local/share/licenses/"))
            or (source_path.startswith("usr/share/doc/") and LEGAL_BASENAME.search(basename))
        )
        if not source_package or not doc_package.endswith("-doc") or not doc_version:
            continue
        if not legal_source_path:
            continue
        if not bundled_path.startswith(LEGAL_ROOTS) or not LEGAL_BASENAME.search(bundled_path.rsplit("/", 1)[-1]):
            continue
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            continue
        result.setdefault(source_package, set()).add((bundled_path, notice_kind_from_path(source_path)))
    return result


def parse_curated_runtime_notice_map(content, notice_hashes, package_source_commits=None):
    """Accept only package/version-specific source notices whose bundled bytes match."""
    result = {}
    package_source_commits = package_source_commits or {}
    if not content or not content.strip():
        return result
    reader = csv.DictReader(io.StringIO(content), delimiter="\t")
    required = {
        "package", "version", "ecosystem", "source_package", "source_commit",
        "source_path", "bundled_path", "sha256", "notice_kind",
    }
    if not reader.fieldnames or not required.issubset(reader.fieldnames):
        return result
    for row in reader:
        package = (row.get("package") or "").strip()
        version = (row.get("version") or "").strip()
        ecosystem = (row.get("ecosystem") or "").strip()
        source_package = (row.get("source_package") or "").strip()
        commit = (row.get("source_commit") or "").strip().lower()
        source_path = (row.get("source_path") or "").strip().lstrip("/")
        bundled_path = (row.get("bundled_path") or "").strip().lstrip("/")
        digest = (row.get("sha256") or "").strip().lower()
        kind = (row.get("notice_kind") or "").strip()
        if not package or not version or ecosystem != "apk" or not source_package:
            continue
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            continue
        if package_source_commits.get(package) != commit:
            continue
        if not source_path.endswith("/LICENSE") and source_path != "LICENSE":
            continue
        if not bundled_path.startswith(LEGAL_ROOTS) or not LEGAL_BASENAME.search(bundled_path.rsplit("/", 1)[-1]):
            continue
        if kind != "LICENSE_TEXT" or not re.fullmatch(r"[0-9a-f]{64}", digest):
            continue
        if notice_hashes.get(bundled_path) != digest:
            continue
        result[(package, version, ecosystem)] = (source_package, bundled_path, kind, commit, source_path)
    return result



def parse_debian_copyright(content):
    """Parse DEP-5 copyright paragraphs without interpreting license compatibility.

    Returns a document header, file-pattern stanzas, and standalone license
    paragraphs. Continuation lines are retained as newline-separated values.
    """
    paragraphs = []
    current = []
    start_line = 1
    for line_number, raw in enumerate(content.splitlines() + [""], 1):
        if not raw.strip():
            if current:
                paragraphs.append((start_line, current))
                current = []
            start_line = line_number + 1
            continue
        if not current:
            start_line = line_number
        current.append(raw.rstrip())

    parsed = []
    for line_start, lines in paragraphs:
        fields = {}
        active_field = None
        for raw in lines:
            if raw.startswith((" ", "\t")):
                if active_field is not None:
                    fields[active_field] += "\n" + raw[1:].lstrip(" \t")
                continue
            match = re.match(r"^([A-Za-z0-9][A-Za-z0-9-]*):[ \t]*(.*)$", raw)
            if not match:
                active_field = None
                continue
            active_field = match.group(1).lower()
            fields[active_field] = match.group(2)
        if not fields:
            continue
        files_value = fields.get("files", "")
        file_patterns = files_value.split()
        parsed.append({
            "line_start": line_start,
            "fields": fields,
            "file_patterns": file_patterns,
            "license_expression": fields.get("license", ""),
            "copyright": fields.get("copyright", ""),
            "is_file_stanza": bool(file_patterns),
        })

    header = parsed[0] if parsed and not parsed[0]["is_file_stanza"] and "format" in parsed[0]["fields"] else None
    file_stanzas = [item for item in parsed if item["is_file_stanza"]]
    license_paragraphs = [
        item for item in parsed
        if not item["is_file_stanza"] and item is not header and "license" in item["fields"]
    ]
    return {
        "header": header,
        "file_stanzas": file_stanzas,
        "license_paragraphs": license_paragraphs,
        "paragraph_count": len(parsed),
    }


def debian_copyright_license_references(document):
    """Index standalone DEP-5 License paragraphs by their License field value."""
    references = {}
    for paragraph in document.get("license_paragraphs", []):
        key = paragraph["license_expression"].strip()
        if key:
            references.setdefault(key, []).append(paragraph["fields"].get("license", ""))
    return references




def classify_debian_copyright(content):
    """Classify DEP-5 versus legacy/unstructured Debian copyright documents."""
    document = parse_debian_copyright(content)
    format_uri = document["header"]["fields"].get("format", "") if document.get("header") else ""
    if format_uri.rstrip("/").endswith("copyright-format/1.0") or document["file_stanzas"]:
        status = "DEP5_FORMAT"
    else:
        status = "LEGACY_UNSTRUCTURED"
    return {
        "status": status,
        "format_uri": format_uri,
        "paragraph_count": document["paragraph_count"],
        "line_count": len(content.splitlines()),
        "byte_count": len(content.encode("utf-8")),
        "sha256": hashlib.sha256(content.encode("utf-8")).hexdigest(),
    }


def build_debian_copyright_document_rows(package_notice_rows, notice_files):
    """Record format/status and immutable digest for every mapped Debian copyright document."""
    rows = []
    seen = set()
    for package, version, ecosystem, source_package, notice_path, mapping_status, notice_kind in package_notice_rows:
        if ecosystem != "deb" or not notice_path or notice_kind != "COPYRIGHT_NOTICE":
            continue
        key = (package, version, notice_path)
        if key in seen or notice_path not in notice_files:
            continue
        seen.add(key)
        metadata = classify_debian_copyright(notice_files[notice_path])
        rows.append((
            package, version, source_package, notice_path, mapping_status,
            metadata["status"], metadata["format_uri"], metadata["paragraph_count"],
            metadata["line_count"], metadata["byte_count"], metadata["sha256"],
        ))
    return rows


def build_debian_copyright_stanza_rows(package_notice_rows, notice_files):
    """Expand mapped Debian copyright documents into auditable DEP-5 rows."""
    rows = []
    for package, version, ecosystem, source_package, notice_path, mapping_status, notice_kind in package_notice_rows:
        if ecosystem != "deb" or not notice_path or notice_kind != "COPYRIGHT_NOTICE":
            continue
        content = notice_files.get(notice_path)
        if content is None:
            continue
        document = parse_debian_copyright(content)
        format_uri = document["header"]["fields"].get("format", "") if document.get("header") else ""
        digest = hashlib.sha256(content.encode("utf-8")).hexdigest()
        for stanza in document["file_stanzas"]:
            rows.append((package, version, source_package, notice_path, mapping_status, "FILES", stanza["line_start"], " ".join(stanza["file_patterns"]), stanza["license_expression"], stanza["copyright"], "", format_uri, digest))
        for paragraph in document["license_paragraphs"]:
            rows.append((package, version, source_package, notice_path, mapping_status, "LICENSE_REFERENCE", paragraph["line_start"], "", paragraph["license_expression"], "", paragraph["fields"].get("license", ""), format_uri, digest))
    return rows

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--sbom", type=Path, required=True)
    parser.add_argument("--image", required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--rootfs-tar", default="-")
    args = parser.parse_args()
    sbom = json.loads(args.sbom.read_text(encoding="utf-8"))
    packages = sbom.get("packages", [])
    extracted = {item.get("licenseId"): item.get("extractedText", "NOASSERTION")
                 for item in sbom.get("hasExtractedLicensingInfos", [])}
    args.output_dir.mkdir(parents=True, exist_ok=True)
    notices_dir = args.output_dir / "notices"
    notices_dir.mkdir(exist_ok=True)
    shutil.copy2(args.sbom, args.output_dir / "sbom.spdx.json")
    distro, notice_rows = "Not identified", []
    dpkg_lists, apk_database, dpkg_status = {}, None, None
    apk_doc_notice_manifest, apk_doc_file_inventory, curated_notice_manifest, image_paths, image_symlinks = None, None, None, set(), {}
    with tarfile.open(fileobj=sys.stdin.buffer if args.rootfs_tar == "-" else None,
                      name=None if args.rootfs_tar == "-" else args.rootfs_tar,
                      mode="r|*" if args.rootfs_tar == "-" else "r:*") as archive:
        for member in archive:
            path = member.name.removeprefix("./").lstrip("/")
            if member.isfile() or member.issym() or member.islnk():
                image_paths.add(path)
            if member.issym():
                image_symlinks[path] = member.linkname
            elif member.islnk():
                image_symlinks[path] = member.linkname.lstrip("./")
            if member.isfile() and path.startswith("var/lib/dpkg/info/") and path.endswith(".list"):
                package_name = path.rsplit("/", 1)[-1][:-5]
                source = archive.extractfile(member)
                if source:
                    dpkg_lists[package_name] = source.read(16 * 1024 * 1024).decode("utf-8", "replace")
            if member.isfile() and path == "var/lib/dpkg/status":
                source = archive.extractfile(member)
                if source:
                    dpkg_status = source.read(64 * 1024 * 1024).decode("utf-8", "replace")
            if member.isfile() and path in ("lib/apk/db/installed", "var/lib/apk/db/installed"):
                source = archive.extractfile(member)
                if source:
                    apk_database = source.read(64 * 1024 * 1024).decode("utf-8", "replace")
            if member.isfile() and path == "usr/share/doc/ORVEX/apk-doc-notice-map.tsv":
                source = archive.extractfile(member)
                if source:
                    apk_doc_notice_manifest = source.read(16 * 1024 * 1024).decode("utf-8", "replace")
            if member.isfile() and path == "usr/share/doc/ORVEX/curated-runtime-notice-map.tsv":
                source = archive.extractfile(member)
                if source:
                    curated_notice_manifest = source.read(1024 * 1024).decode("utf-8", "replace")
            if member.isfile() and path == "usr/share/doc/ORVEX/apk-doc-file-inventory.tsv":
                source = archive.extractfile(member)
                if source:
                    apk_doc_file_inventory = source.read(32 * 1024 * 1024).decode("utf-8", "replace")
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
            if path in (
                "usr/share/doc/ORVEX/apk-doc-notice-map.tsv",
                "usr/share/doc/ORVEX/apk-doc-file-inventory.tsv",
            ):
                continue
            if not member.isfile():
                continue
            basename = path.rsplit("/", 1)[-1]
            in_license_directory = path.startswith(("usr/share/licenses/", "usr/local/share/licenses/"))
            in_debian_common_licenses = path.startswith(DEBIAN_COMMON_LICENSE_ROOT)
            named_legal_doc = path.startswith("usr/share/doc/") and LEGAL_BASENAME.search(basename)
            if not (in_license_directory or in_debian_common_licenses or named_legal_doc) or member.size > MAX_NOTICE_BYTES:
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
    image_subjects, declared_missing, unresolved_ref_packages = [], [], []
    for package in sorted(packages, key=lambda item: (item.get("name", "").lower(), item.get("versionInfo", ""))):
        purl = package_purl(package)
        package_type = purl.split("/", 1)[0].removeprefix("pkg:") if purl else "unknown"
        if package_type == "oci":
            image_subjects.append(package)
            continue
        declared = package.get("licenseDeclared") or "NOASSERTION"
        concluded = package.get("licenseConcluded") or "NOASSERTION"
        license_value = declared if declared not in ("NOASSERTION", "NONE") else concluded
        unresolved_refs = unresolved_license_refs(license_value, extracted)
        unusable = only_unresolved_refs(license_value, extracted)
        review_markers = ("GPL", "LGPL", "MPL", "LICENSEREF", "BEERWARE", "CURL", "LIBPNG", "LIBTIFF", "BZIP2", "FTL", "IJG", "GD", "X11")
        review = "UNRESOLVED LICENSE" if unusable else ("MANUAL REVIEW" if any(marker in license_value.upper() for marker in review_markers) else "Metadata review")
        type_counts[package_type] += 1
        license_counts[license_value] += 1
        if declared in ("NOASSERTION", "NONE"):
            declared_missing.append(package)
        if unresolved_refs:
            unresolved_ref_packages.append(package)
        if unusable:
            missing.append(package)
        if review != "Metadata review":
            review_rows.append((package, license_value, review))
        rows.append({"name": package.get("name", "UNKNOWN"), "version": package.get("versionInfo", ""),
                     "type": package_type, "license_declared": declared, "license_concluded": concluded,
                     "unresolved_license_refs": ";".join(unresolved_refs), "review": review, "purl": purl})
    installed_rows = []
    for package_name, content in sorted(dpkg_lists.items()):
        normalized_name = normalize_dpkg_package_name(package_name)
        package = next((item for item in packages
                        if item.get("name", "").lower() == normalized_name.lower()
                        and package_purl(item).startswith("pkg:deb/")), None)
        if package:
            installed_rows.extend(parse_dpkg_list(content, package.get("name", normalized_name), package.get("versionInfo", "")))
    if apk_database is not None:
        installed_rows.extend(parse_apk_installed(apk_database))
    installed_rows = filter_installed_paths(installed_rows, image_paths, image_symlinks)
    notice_paths = {path for path, _filename, _size, _digest in notice_rows}
    package_sources = parse_dpkg_status(dpkg_status or "")
    package_source_commits = {}
    if apk_database is not None:
        apk_metadata = parse_apk_package_metadata(apk_database)
        package_sources.update({name: metadata[0] for name, metadata in apk_metadata.items()})
        package_source_commits.update({
            name: metadata[1] for name, metadata in apk_metadata.items() if metadata[1]
        })
    package_source_rows = build_package_source_rows(
        packages, package_sources, package_source_commits
    )
    apk_doc_notice_sources = parse_apk_doc_notice_map(apk_doc_notice_manifest or "")
    notice_hashes = {path: digest for path, _filename, _size, digest in notice_rows}
    curated_package_notices = parse_curated_runtime_notice_map(
        curated_notice_manifest or "", notice_hashes, package_source_commits
    )
    package_notice_rows = build_package_notice_map(
        [p for p in packages if package_purl(p).startswith(("pkg:deb/", "pkg:apk/"))],
        installed_rows,
        notice_paths,
        package_sources,
        apk_doc_notice_sources,
        curated_package_notices,
    )
    if apk_doc_notice_manifest is not None:
        (args.output_dir / "apk-doc-notice-map.tsv").write_text(apk_doc_notice_manifest, encoding="utf-8")
    indexed_apk_doc_files = 0
    if apk_doc_file_inventory is not None:
        (args.output_dir / "apk-doc-file-inventory.tsv").write_text(apk_doc_file_inventory, encoding="utf-8")
        indexed_apk_doc_files = max(0, len(apk_doc_file_inventory.splitlines()) - 1)
    with (args.output_dir / "package-notice-map.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow(["package", "version", "ecosystem", "source_package", "notice_path", "mapping_status", "notice_kind"])
        writer.writerows(package_notice_rows)
    with (args.output_dir / "package-source-map.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow(["package", "version", "source_package", "source_commit", "source_commit_url"])
        writer.writerows(package_source_rows)
    notice_file_contents = {
        path: (notices_dir / filename).read_text(encoding="utf-8", errors="replace")
        for path, filename, _size, _digest in notice_rows
    }
    debian_document_rows = build_debian_copyright_document_rows(
        package_notice_rows, notice_file_contents
    )
    with (args.output_dir / "debian-copyright-document-status.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow([
            "binary_package", "binary_version", "source_package", "notice_path",
            "mapping_status", "document_format_status", "format_uri", "paragraph_count",
            "line_count", "byte_count", "notice_sha256",
        ])
        writer.writerows(debian_document_rows)
    debian_copyright_rows = build_debian_copyright_stanza_rows(
        package_notice_rows, notice_file_contents
    )
    with (args.output_dir / "debian-copyright-stanzas.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow([
            "binary_package", "binary_version", "source_package", "notice_path",
            "mapping_status", "stanza_type", "line_start", "file_patterns",
            "license_expression", "copyright", "license_text", "format_uri",
            "notice_sha256",
        ])
        writer.writerows(debian_copyright_rows)
    debian_source_rows = build_debian_source_rows(
        [p for p in packages if package_purl(p).startswith("pkg:deb/")],
        parse_dpkg_source_metadata(dpkg_status or ""),
    )
    with (args.output_dir / "debian-source-map.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow(["binary_package", "binary_version", "source_package", "source_version", "version_evidence"])
        writer.writerows(debian_source_rows)
    with (args.output_dir / "package-files.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow(["package", "version", "ecosystem", "installed_path", "evidence_source"])
        writer.writerows(sorted(set(installed_rows)))
    with (args.output_dir / "package-inventory.csv").open("w", newline="", encoding="utf-8") as handle:
        writer = csv.DictWriter(handle, fieldnames=["name", "version", "type", "license_declared", "license_concluded", "unresolved_license_refs", "review", "purl"])
        writer.writeheader()
        writer.writerows(rows)
    direct_notice_packages, shared_source_notice_packages, unmatched_notice_packages = package_notice_counts(package_notice_rows)
    notice_kind_package_counts = {
        kind: len({row[0] for row in package_notice_rows if row[6] == kind})
        for kind in ("LICENSE_TEXT", "PATENT_NOTICE", "COPYRIGHT_NOTICE", "OTHER_LEGAL_TEXT")
    }
    patent_only_packages = {
        row[0] for row in package_notice_rows
        if row[6] == "PATENT_NOTICE"
        and not any(other[0] == row[0] and other[6] in ("LICENSE_TEXT", "COPYRIGHT_NOTICE") for other in package_notice_rows)
    }
    pinned_source_packages = sum(bool(row[3]) for row in package_source_rows)
    unique_source_commits = {row[3] for row in package_source_rows if row[3]}
    lines = [
        f"# Container image license audit: {args.image}", "",
        f"- Image reference: {args.image}", f"- Runtime distribution: {distro}",
        f"- SBOM format: {sbom.get('spdxVersion', 'unknown')}",
        f"- SBOM package records: {len(packages)}",
        f"- Image subject records excluded from dependency counts: {len(image_subjects)}",
        f"- Runtime dependency package records: {len(rows)}",
        f"- Packages with a declared license expression: {len(rows) - len(declared_missing)}",
        f"- Packages with declared NOASSERTION: {len(declared_missing)}",
        f"- Packages with unresolved LicenseRef terms: {len(unresolved_ref_packages)}",
        f"- Packages without a usable license expression: {len(missing)}",
        f"- Packages flagged for manual license review: {len(review_rows)}",
        f"- Runtime legal-text files extracted: {len(notice_rows)}",
        f"- Debian common-license texts extracted: {sum(path.startswith(DEBIAN_COMMON_LICENSE_ROOT) for path, _filename, _size, _digest in notice_rows)}",
        f"- Packages with direct installed-path notice matches: {direct_notice_packages}",
        f"- Packages with shared-source notice candidates: {shared_source_notice_packages}",
        f"- Packages without direct or shared-source notice matches: {unmatched_notice_packages}",
        f"- APK source packages with exact recipe commits: {pinned_source_packages} (see package-source-map.csv)",
        f"- Distinct APK source recipe commits: {len(unique_source_commits)}",
        f"- Packages mapped to license/copying texts: {notice_kind_package_counts['LICENSE_TEXT']}",
        f"- Packages mapped to patent notices: {notice_kind_package_counts['PATENT_NOTICE']}",
        f"- Packages mapped to copyright notices: {notice_kind_package_counts['COPYRIGHT_NOTICE']}",
        f"- Packages with patent-only notice candidates: {len(patent_only_packages)}", "",
        f"- Alpine source origins with extracted -doc notices: {len(apk_doc_notice_sources)}",
        f"- Files indexed from exact-version Alpine -doc packages: {indexed_apk_doc_files} (see apk-doc-file-inventory.tsv)", "",
        "This audit scans the final runtime image, not intermediate builder stages. It records detected metadata and copies legal-text files found under /usr/share/doc, /usr/share/licenses, /usr/local/share/licenses, and Debian /usr/share/common-licenses. Debian common-license texts are bundled as shared reference texts and are not automatically attributed to every package. A missing expression or notice file requires manual investigation. Detection does not establish legal compatibility or release approval.",
        "", "## Packages by ecosystem", "", "| Ecosystem | Package records |", "|---|---:|"
    ]
    lines.extend(f"| {markdown(kind)} | {count} |" for kind, count in sorted(type_counts.items()))
    lines += ["", "## License expressions", "", "| Expression | Package records |", "|---|---:|"]
    lines.extend(f"| {markdown(expression)} | {count} |" for expression, count in sorted(license_counts.items()))
    lines += ["", "## Packages without a usable license expression", ""]
    if missing:
        lines.extend(f"- {p.get('name', 'UNKNOWN')}@{p.get('versionInfo', 'unknown')} ({package_purl(p) or 'no purl'})" for p in missing)
    else:
        lines.append("None reported by this heuristic. This does not mean the license terms were reviewed.")
    lines += ["", "## Packages flagged for manual license review", "",
              "Flags identify copyleft families, custom LicenseRef expressions, or non-standard identifiers. They are not a legal conclusion that a package is incompatible.",
              ""]
    if review_rows:
        lines += ["| Package | Version | License expression | Review status |", "|---|---|---|---|"]
        lines.extend(f"| {markdown(p.get('name', 'UNKNOWN'))} | {markdown(p.get('versionInfo', ''))} | {markdown(value)} | {status} |" for p, value, status in review_rows)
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
              f"- Installed package-file mappings recorded: {len(installed_rows)} (see package-files.csv).",
              "- package-notice-map.csv reports exact notice-path matches from each package manager file list. Its notice_kind column distinguishes LICENSE_TEXT, PATENT_NOTICE and COPYRIGHT_NOTICE; a patent-only candidate is not a substitute for a license text. NO_DIRECT_MATCH means only that no exact package-owned notice path was found; shared source-package notices require manual mapping.",
              "- package-source-map.csv records each APK binary package's source origin and exact aports Git commit from the installed APK database, where available.",
              "- apk-doc-notice-map.tsv records legal-named files harvested from exact-version Alpine -doc packages in a separate build stage and mapped to runtime packages by APK source origin.",
              "", "## Scope limits", "",
              "- SBOM scanners can miss components or fail to determine license expressions.",
              "- License metadata is not a substitute for checking the actual license and notice text. PATENTS files are tracked separately and do not satisfy license-text coverage on their own.",
              "- Debian /usr/share/common-licenses files are bundled as shared reference texts. Their presence does not prove that a particular package or installed file is governed by that license; correlate each reference with the package copyright file and source-file stanza.",
              "- Legal files outside the scanned directories or with non-standard names may not be detected.",
              "- Debian source-package names are read from dpkg status metadata; Alpine source origins and aports Git commit IDs are read from the APK installed database. A commit ID pins the source-recipe repository snapshot, not the license of each installed binary or notice coverage; shared-source notice candidates still require file-level source mapping.",
              "- debian-copyright-document-status.csv classifies mapped Debian copyright documents as DEP5_FORMAT or LEGACY_UNSTRUCTURED. Legacy documents are preserved in the extracted notices bundle and are not converted into inferred file/license stanzas. Their presence is not a license-compatibility conclusion.",
              "- Installed-file mappings are sourced from dpkg .list files or the Alpine installed database. They are package-manager records, not proof of source-file licensing or notice coverage.",
              "- Alpine documentation notices are sourced from exact-version -doc subpackages selected for runtime source origins. The docs meta package supplies the baseline, and matching source-version packages are added separately. Only legal-named files are bundled; unrelated manuals and documentation stay outside the runtime image.",
              "- The image build toolchain and intermediate builder-stage packages are excluded because they are not part of this final runtime image.",
              "- The report is a technical inventory, not legal advice or release clearance.", ""]
    (args.output_dir / "CONTAINER_IMAGE_LICENSE_AUDIT.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"{args.image}: {len(packages)} SBOM packages; {len(missing)} without a usable license expression; {len(notice_rows)} legal files.")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())