import importlib.util
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "audit_container_image.py"
SPEC = importlib.util.spec_from_file_location("audit_container_image", SCRIPT)
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)


class DpkgListTests(unittest.TestCase):
    def test_parses_paths_and_normalizes_leading_slash(self):
        rows = AUDIT.parse_dpkg_list(
            "/usr/bin/example\n/usr/share/doc/example/copyright\n\n",
            "example", "1.2.3"
        )
        self.assertEqual(rows, [
            ("example", "1.2.3", "deb", "usr/bin/example", "dpkg-info-list"),
            ("example", "1.2.3", "deb", "usr/share/doc/example/copyright", "dpkg-info-list"),
        ])

    def test_strips_multiarch_qualifier_for_sbom_matching(self):
        self.assertEqual(AUDIT.normalize_dpkg_package_name("libc6:amd64"), "libc6")
        self.assertEqual(AUDIT.normalize_dpkg_package_name("libc6"), "libc6")

    def test_ignores_empty_lines_and_directory_entries(self):
        self.assertEqual(AUDIT.parse_dpkg_list("/usr/share/example/\n\n", "example", "1"), [])


class DpkgStatusTests(unittest.TestCase):
    def test_maps_binary_packages_to_source_packages(self):
        status = """Package: gcc-12-base
Status: install ok installed
Version: 12.2.0-14+deb12u1
Architecture: amd64

Package: libgcc-s1
Status: install ok installed
Version: 12.2.0-14+deb12u1
Architecture: amd64
Source: gcc-12 (12.2.0-14+deb12u1)

Package: not-installed
Status: deinstall ok config-files
Version: 1.0
"""
        self.assertEqual(AUDIT.parse_dpkg_status(status), {
            "gcc-12-base": "gcc-12-base",
            "libgcc-s1": "gcc-12",
        })

    def test_records_exact_source_version_and_binary_version_fallback(self):
        status = """Package: gcc-12-base
Status: install ok installed
Version: 12.2.0-14+deb12u1

Package: libgcc-s1
Status: install ok installed
Version: 12.2.0-14+deb12u1
Source: gcc-12 (12.2.0-14+deb12u1)

Package: renamed-source
Status: install ok installed
Version: 1:2.0-3
Source: source-name
"""
        self.assertEqual(AUDIT.parse_dpkg_source_metadata(status), {
            "gcc-12-base": ("gcc-12-base", "12.2.0-14+deb12u1", "BINARY_VERSION_EQUALS_SOURCE_VERSION"),
            "libgcc-s1": ("gcc-12", "12.2.0-14+deb12u1", "SOURCE_FIELD_VERSION"),
            "renamed-source": ("source-name", "1:2.0-3", "BINARY_VERSION_EQUALS_SOURCE_VERSION"),
        })

    def test_builds_debian_source_rows_and_keeps_missing_metadata_visible(self):
        packages = [
            {"name": "libgcc-s1", "versionInfo": "12.2.0-14+deb12u1",
             "externalRefs": [{"referenceLocator": "pkg:deb/debian/libgcc-s1@12.2.0-14+deb12u1"}]},
            {"name": "unknown", "versionInfo": "1.0",
             "externalRefs": [{"referenceLocator": "pkg:deb/debian/unknown@1.0"}]},
        ]
        self.assertEqual(AUDIT.build_debian_source_rows(packages, {
            "libgcc-s1": ("gcc-12", "12.2.0-14+deb12u1", "SOURCE_FIELD_VERSION")
        }), [
            ("unknown", "1.0", "", "", "SOURCE_METADATA_MISSING"),
            ("libgcc-s1", "12.2.0-14+deb12u1", "gcc-12", "12.2.0-14+deb12u1", "SOURCE_FIELD_VERSION"),
        ])


class InstalledPathFilteringTests(unittest.TestCase):
    def test_filters_directory_entries_and_uninstalled_paths(self):
        rows = [
            ("demo", "1", "deb", "usr/bin/demo", "dpkg-info-list"),
            ("demo", "1", "deb", "usr/bin", "dpkg-info-list"),
            ("demo", "1", "deb", "usr/share/doc/demo/copyright", "dpkg-info-list"),
        ]
        self.assertEqual(
            AUDIT.filter_installed_paths(rows, {"usr/bin/demo", "usr/share/doc/demo/copyright"}),
            [rows[0], rows[2]],
        )

    def test_resolves_merged_usr_lib_symlink_for_debian_package_files(self):
        row = ("libgcc-s1", "12.2.0", "deb", "lib/x86_64-linux-gnu/libgcc_s.so.1", "dpkg-info-list")
        image_paths = {"lib", "usr/lib/x86_64-linux-gnu/libgcc_s.so.1"}
        symlink_targets = {"lib": "usr/lib"}
        self.assertEqual(
            AUDIT.filter_installed_paths([row], image_paths, symlink_targets),
            [row],
        )

    def test_resolves_relative_nested_symlinks(self):
        row = ("demo", "1", "deb", "lib/x86_64-linux-gnu/demo.so", "dpkg-info-list")
        image_paths = {"lib", "usr/lib", "usr/lib/x86_64-linux-gnu/demo.so.1"}
        symlink_targets = {"lib": "usr/lib", "usr/lib/x86_64-linux-gnu/demo.so": "demo.so.1"}
        self.assertEqual(
            AUDIT.resolve_image_path(row[3], image_paths, symlink_targets),
            "usr/lib/x86_64-linux-gnu/demo.so.1",
        )

    def test_rejects_symlink_cycles(self):
        self.assertIsNone(
            AUDIT.resolve_image_path("lib/demo.so", {"lib", "usr/lib"}, {
                "lib": "usr/lib", "usr/lib": "../lib"
            })
        )

    def test_preserves_package_owned_symlink_when_it_is_listed_in_image(self):
        path = "usr/lib/x86_64-linux-gnu/libc.so.6"
        self.assertEqual(
            AUDIT.resolve_image_path(
                path,
                {path, "usr/lib/x86_64-linux-gnu/libc-2.36.so"},
                {path: "libc-2.36.so"},
            ),
            path,
        )


class PackageNoticeMapTests(unittest.TestCase):
    def test_counts_distinct_packages_not_multiple_notice_paths(self):
        rows = [
            ("ca-certificates", "1", "deb", "ca-certificates", "usr/share/doc/ca-certificates/copyright", "DIRECT_PACKAGE_PATH_MATCH"),
            ("ca-certificates", "1", "deb", "ca-certificates", "usr/share/doc/ca-certificates/examples/copyright", "DIRECT_PACKAGE_PATH_MATCH"),
            ("libgcc-s1", "1", "deb", "gcc-12", "", "NO_DIRECT_MATCH"),
        ]
        self.assertEqual(AUDIT.package_notice_counts(rows), (1, 0, 1))

    def test_maps_binary_package_to_shared_source_notice_candidate(self):
        packages = [
            {"name": "gcc-12-base", "versionInfo": "12.2", "externalRefs": [{"referenceLocator": "pkg:deb/debian/gcc-12-base@12.2"}]},
            {"name": "libgcc-s1", "versionInfo": "12.2", "externalRefs": [{"referenceLocator": "pkg:deb/debian/libgcc-s1@12.2"}]},
        ]
        installed = [
            ("gcc-12-base", "12.2", "deb", "usr/share/doc/gcc-12-base/copyright", "dpkg-info-list"),
            ("libgcc-s1", "12.2", "deb", "usr/lib/x86_64-linux-gnu/libgcc_s.so.1", "dpkg-info-list"),
        ]
        rows = AUDIT.build_package_notice_map(
            packages, installed, {"usr/share/doc/gcc-12-base/copyright"},
            {"gcc-12-base": "gcc-12", "libgcc-s1": "gcc-12"}
        )
        self.assertEqual(rows[1], (
            "libgcc-s1", "12.2", "deb", "gcc-12",
            "usr/share/doc/gcc-12-base/copyright", "SHARED_SOURCE_PACKAGE_CANDIDATE", "COPYRIGHT_NOTICE"
        ))
        self.assertEqual(AUDIT.package_notice_counts(rows), (1, 1, 0))

    def test_maps_apk_subpackage_to_shared_origin_notice_candidate(self):
        packages = [
            {"name": "nginx", "versionInfo": "1.27.5-r1", "externalRefs": [{"referenceLocator": "pkg:apk/alpine/nginx@1.27.5-r1"}]},
            {"name": "nginx-module-geoip", "versionInfo": "1.27.5-r1", "externalRefs": [{"referenceLocator": "pkg:apk/alpine/nginx-module-geoip@1.27.5-r1"}]},
        ]
        installed = [
            ("nginx", "1.27.5-r1", "apk", "usr/share/licenses/nginx/COPYRIGHT", "apk-installed-db"),
            ("nginx-module-geoip", "1.27.5-r1", "apk", "usr/lib/nginx/modules/ngx_http_geoip_module.so", "apk-installed-db"),
        ]
        rows = AUDIT.build_package_notice_map(
            packages, installed, {"usr/share/licenses/nginx/COPYRIGHT"},
            {"nginx": "nginx", "nginx-module-geoip": "nginx"}
        )
        self.assertEqual(rows[1], (
            "nginx-module-geoip", "1.27.5-r1", "apk", "nginx",
            "usr/share/licenses/nginx/COPYRIGHT", "SHARED_SOURCE_PACKAGE_CANDIDATE", "COPYRIGHT_NOTICE"
        ))
        self.assertEqual(AUDIT.package_notice_counts(rows), (1, 1, 0))


    def test_maps_apk_runtime_package_to_exact_source_doc_notice_bundle(self):
        packages = [
            {"name": "libcurl", "versionInfo": "8.12.1-r1",
             "externalRefs": [{"referenceLocator": "pkg:apk/alpine/libcurl@8.12.1-r1"}]},
        ]
        bundle = "usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt"
        rows = AUDIT.build_package_notice_map(
            packages,
            [("libcurl", "8.12.1-r1", "apk", "usr/lib/libcurl.so.4", "apk-installed-db")],
            {bundle},
            {"libcurl": "curl"},
            {"curl": {(bundle, "LICENSE_TEXT")}},
        )
        self.assertEqual(rows, [(
            "libcurl", "8.12.1-r1", "apk", "curl", bundle,
            "SHARED_SOURCE_PACKAGE_CANDIDATE", "LICENSE_TEXT"
        )])

    def test_reports_direct_notice_path_match_and_unmatched_package(self):
        packages = [
            {
                "name": "demo",
                "versionInfo": "1.0",
                "externalRefs": [{"referenceLocator": "pkg:deb/debian/demo@1.0"}],
            },
            {
                "name": "other",
                "versionInfo": "2.0",
                "externalRefs": [{"referenceLocator": "pkg:deb/debian/other@2.0"}],
            },
        ]
        installed = [
            ("demo", "1.0", "deb", "usr/share/doc/demo/copyright", "dpkg-info-list"),
            ("demo", "1.0", "deb", "usr/bin/demo", "dpkg-info-list"),
        ]
        rows = AUDIT.build_package_notice_map(
            packages, installed, {"usr/share/doc/demo/copyright"}
        )
        self.assertEqual(rows, [
            ("demo", "1.0", "deb", "demo", "usr/share/doc/demo/copyright", "DIRECT_PACKAGE_PATH_MATCH", "COPYRIGHT_NOTICE"),
            ("other", "2.0", "deb", "other", "", "NO_DIRECT_MATCH", "NONE"),
        ])


class ApkDocNoticeManifestTests(unittest.TestCase):
    def test_maps_doc_notices_by_source_origin(self):
        manifest = """source_package\tdoc_package\tdoc_version\tsource_path\tbundled_path\tsha256
curl\tcurl-doc\t8.12.1-r1\tusr/share/licenses/curl/COPYING\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\taaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
openssl\topenssl-doc\t3.3.3-r0\tusr/share/doc/openssl/LICENSE\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\tbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
"""
        self.assertEqual(AUDIT.parse_apk_doc_notice_map(manifest), {
            "curl": {("usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", "LICENSE_TEXT")},
            "openssl": {("usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", "LICENSE_TEXT")},
        })

    def test_maps_plural_and_embedded_legal_name_paths(self):
        manifest = """source_package\tdoc_package\tdoc_version\tsource_path\tbundled_path\tsha256
demo\tdemo-doc\t1.0\tusr/share/doc/demo/LICENSES\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\taaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
other\tother-doc\t2.0\tusr/share/doc/other/README.license\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\tbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
third\tthird-doc\t3.0\tusr/share/doc/third/copyrights.txt\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\tcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
"""
        rows = AUDIT.parse_apk_doc_notice_map(manifest)
        self.assertEqual(rows, {
            "demo": {("usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", "LICENSE_TEXT")},
            "other": {("usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", "LICENSE_TEXT")},
            "third": {("usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", "COPYRIGHT_NOTICE")},
        })

    def test_rejects_nonlegal_paths_invalid_hashes_and_non_doc_packages(self):
        manifest = """source_package\tdoc_package\tdoc_version\tsource_path\tbundled_path\tsha256
demo\tdemo-doc\t1.0\tusr/share/doc/demo/README.md\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\taaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
other\tother-doc\t1.0\tusr/share/licenses/other/LICENSE\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\tnot-a-digest
third\tthird-tools\t1.0\tusr/share/licenses/third/COPYING\tusr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt\tcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
"""
        self.assertEqual(AUDIT.parse_apk_doc_notice_map(manifest), {})


class CuratedRuntimeNoticeManifestTests(unittest.TestCase):
    def test_maps_only_exact_package_version_when_runtime_bytes_match(self):
        bundle = "usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE"
        digest = "3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94"
        manifest = """package\tversion\tecosystem\tsource_package\tsource_commit\tsource_path\tbundled_path\tsha256\tnotice_kind
brotli-libs\t1.1.0-r2\tapk\tbrotli\tbdeb5ac39445d803f7d97bb9b3cf9171d9a35f52\tLICENSE\tusr/share/licenses/ORVEX/brotli-1.1.0/LICENSE\t3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94\tLICENSE_TEXT
"""
        verified = AUDIT.parse_curated_runtime_notice_map(manifest, {bundle: digest}, {"brotli-libs": "bdeb5ac39445d803f7d97bb9b3cf9171d9a35f52"})
        self.assertEqual(verified[("brotli-libs", "1.1.0-r2", "apk")], (
            "brotli", bundle, "LICENSE_TEXT",
            "bdeb5ac39445d803f7d97bb9b3cf9171d9a35f52", "LICENSE"
        ))
        packages = [{
            "name": "brotli-libs", "versionInfo": "1.1.0-r2",
            "externalRefs": [{"referenceLocator": "pkg:apk/alpine/brotli-libs@1.1.0-r2"}]
        }]
        rows = AUDIT.build_package_notice_map(
            packages, [], {bundle}, {"brotli-libs": "brotli"},
            verified_package_notices=verified
        )
        self.assertEqual(rows, [(
            "brotli-libs", "1.1.0-r2", "apk", "brotli", bundle,
            "VERIFIED_SOURCE_NOTICE_CANDIDATE", "LICENSE_TEXT"
        )])

    def test_rejects_curated_notice_when_installed_source_commit_differs(self):
        manifest = """package\tversion\tecosystem\tsource_package\tsource_commit\tsource_path\tbundled_path\tsha256\tnotice_kind
brotli-libs\t1.1.0-r2\tapk\tbrotli\tbdeb5ac39445d803f7d97bb9b3cf9171d9a35f52\tLICENSE\tusr/share/licenses/ORVEX/brotli-1.1.0/LICENSE\t3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94\tLICENSE_TEXT
"""
        self.assertEqual(
            AUDIT.parse_curated_runtime_notice_map(
                manifest,
                {"usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE": "3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94"},
                {"brotli-libs": "0" * 40},
            ),
            {},
        )

    def test_rejects_curated_notice_when_runtime_hash_does_not_match(self):
        manifest = """package\tversion\tecosystem\tsource_package\tsource_commit\tsource_path\tbundled_path\tsha256\tnotice_kind
brotli-libs\t1.1.0-r2\tapk\tbrotli\tbdeb5ac39445d803f7d97bb9b3cf9171d9a35f52\tLICENSE\tusr/share/licenses/ORVEX/brotli-1.1.0/LICENSE\t3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94\tLICENSE_TEXT
"""
        self.assertEqual(
            AUDIT.parse_curated_runtime_notice_map(
                manifest, {"usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE": "0" * 64},
                {"brotli-libs": "bdeb5ac39445d803f7d97bb9b3cf9171d9a35f52"}
            ),
            {},
        )


class ApkOriginTests(unittest.TestCase):
    def test_maps_binary_packages_to_source_origins(self):
        database = """P:nginx-module-geoip
V:1.27.5-r1
o:nginx

P:libssl3
V:3.3.3-r0
o:openssl
"""
        self.assertEqual(AUDIT.parse_apk_origins(database), {
            "nginx-module-geoip": "nginx",
            "libssl3": "openssl",
        })

    def test_defaults_missing_origin_to_package_name(self):
        self.assertEqual(AUDIT.parse_apk_origins("P:tzdata\nV:2025b-r0\n"), {
            "tzdata": "tzdata",
        })


class ApkPackageMetadataTests(unittest.TestCase):
    def test_maps_source_origin_and_exact_aports_commit(self):
        commit = "a" * 40
        database = f"""P:libssl3
V:3.3.3-r0
o:openssl
c:{commit}

P:libcrypto3
V:3.3.3-r0
o:openssl
c:{commit.upper()}
"""
        self.assertEqual(AUDIT.parse_apk_package_metadata(database), {
            "libssl3": ("openssl", commit),
            "libcrypto3": ("openssl", commit),
        })

    def test_rejects_missing_or_malformed_commit_without_losing_origin(self):
        database = """P:busybox-binsh
V:1.37.0-r12
o:busybox
c:not-a-git-commit

P:tzdata
V:2025b-r0
"""
        self.assertEqual(AUDIT.parse_apk_package_metadata(database), {
            "busybox-binsh": ("busybox", ""),
            "tzdata": ("tzdata", ""),
        })
        self.assertEqual(AUDIT.parse_apk_origins(database), {
            "busybox-binsh": "busybox",
            "tzdata": "tzdata",
        })


class PackageSourceMapTests(unittest.TestCase):
    def test_builds_exact_apk_source_commit_rows_only_for_apk_packages(self):
        commit = "b" * 40
        packages = [
            {"name": "libssl3", "versionInfo": "3.3.3-r0",
             "externalRefs": [{"referenceLocator": "pkg:apk/alpine/libssl3@3.3.3-r0"}]},
            {"name": "demo", "versionInfo": "1.0",
             "externalRefs": [{"referenceLocator": "pkg:deb/debian/demo@1.0"}]},
        ]
        rows = AUDIT.build_package_source_rows(
            packages, {"libssl3": "openssl"}, {"libssl3": commit}
        )
        self.assertEqual(rows, [(
            "libssl3", "3.3.3-r0", "openssl", commit,
            f"https://github.com/alpinelinux/aports/commit/{commit}"
        )])

    def test_keeps_rows_when_apk_commit_is_unavailable(self):
        packages = [{
            "name": "tzdata", "versionInfo": "2025b-r0",
            "externalRefs": [{"referenceLocator": "pkg:apk/alpine/tzdata@2025b-r0"}]
        }]
        self.assertEqual(AUDIT.build_package_source_rows(packages, {}, {}), [
            ("tzdata", "2025b-r0", "tzdata", "", "")
        ])


class ApkInstalledDatabaseTests(unittest.TestCase):
    def test_maps_files_to_current_directory_and_package_version(self):
        database = """P:nginx
V:1.27.5-r1
A:x86_64
F:usr/sbin
R:nginx
F:etc/nginx
R:nginx.conf

P:tzdata
V:2025b-r0
A:x86_64
F:usr/share/zoneinfo
R:UTC
"""
        rows = AUDIT.parse_apk_installed(database)
        self.assertEqual(rows, [
            ("nginx", "1.27.5-r1", "apk", "usr/sbin/nginx", "apk-installed-db"),
            ("nginx", "1.27.5-r1", "apk", "etc/nginx/nginx.conf", "apk-installed-db"),
            ("tzdata", "2025b-r0", "apk", "usr/share/zoneinfo/UTC", "apk-installed-db"),
        ])

    def test_ignores_records_without_package_name(self):
        self.assertEqual(AUDIT.parse_apk_installed("V:1\nF:usr/bin\nR:tool\n"), [])

    def test_classifies_patent_and_license_documents_separately(self):
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/doc/aom/LICENSE"), "LICENSE_TEXT")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/doc/aom/LICENSES"), "LICENSE_TEXT")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/doc/aom/README.license"), "LICENSE_TEXT")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/doc/aom/COPY"), "LICENSE_TEXT")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/doc/aom/PATENTS"), "PATENT_NOTICE")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/doc/aom/copyrights.txt"), "COPYRIGHT_NOTICE")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/licenses/nginx/COPYRIGHT"), "COPYRIGHT_NOTICE")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/common-licenses/GPL-2"), "LICENSE_TEXT")
        self.assertEqual(AUDIT.notice_kind_from_path("usr/share/common-licenses/LGPL-2.1"), "LICENSE_TEXT")

    def test_patent_only_shared_source_candidate_is_not_a_license_text(self):
        package = {
            "name": "libsharpyuv", "versionInfo": "1.4.0-r0",
            "externalRefs": [{"referenceLocator": "pkg:apk/alpine/libsharpyuv@1.4.0-r0"}],
        }
        bundle = "usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt"
        rows = AUDIT.build_package_notice_map(
            [package],
            [("libsharpyuv", "1.4.0-r0", "apk", "usr/lib/libsharpyuv.so.0", "apk-installed-db")],
            {bundle},
            {"libsharpyuv": "libwebp"},
            {"libwebp": {(bundle, "PATENT_NOTICE")}},
        )
        self.assertEqual(rows, [(
            "libsharpyuv", "1.4.0-r0", "apk", "libwebp", bundle,
            "SHARED_SOURCE_PACKAGE_CANDIDATE", "PATENT_NOTICE"
        )])

if __name__ == "__main__":
    unittest.main()


class DebianCopyrightFormatTests(unittest.TestCase):
    def test_parses_header_multiple_file_patterns_and_multiline_fields(self):
        content = """Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Demo

Files: src/*.c debian/*
Copyright: 2024 Example Authors
           2025 Example Contributors
License: GPL-2+

Files: third_party/lib/*
Copyright: Upstream Authors
License: MIT

License: GPL-2+
 This program is free software.
 .
 You may redistribute it under the terms of GPL version 2 or later.

License: MIT
 Permission is hereby granted, free of charge, to any person obtaining a copy.
"""
        document = AUDIT.parse_debian_copyright(content)
        self.assertEqual(document["header"]["fields"]["format"],
                         "https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/")
        self.assertEqual(document["file_stanzas"][0]["file_patterns"], ["src/*.c", "debian/*"])
        self.assertEqual(
            document["file_stanzas"][0]["copyright"],
            "2024 Example Authors\n2025 Example Contributors",
        )
        self.assertEqual(document["file_stanzas"][0]["license_expression"], "GPL-2+")
        self.assertEqual(document["file_stanzas"][1]["file_patterns"], ["third_party/lib/*"])
        self.assertEqual(len(document["license_paragraphs"]), 2)

    def test_preserves_license_text_and_dot_continuation_lines(self):
        content = """Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/

Files: *
Copyright: Example
License: Expat

License: Expat
 Permission is hereby granted.
 .
 THE SOFTWARE IS PROVIDED AS IS.
"""
        document = AUDIT.parse_debian_copyright(content)
        license = document["license_paragraphs"][0]["fields"]["license"]
        self.assertIn("\n.\n", license)
        self.assertIn("THE SOFTWARE IS PROVIDED AS IS.", license)

    def test_does_not_treat_paragraph_without_files_as_file_scope(self):
        content = """Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/

Comment: Global project note
 This paragraph is descriptive only.
"""
        document = AUDIT.parse_debian_copyright(content)
        self.assertEqual(document["file_stanzas"], [])
        self.assertEqual(document["license_paragraphs"], [])




class DebianCopyrightStanzaEvidenceTests(unittest.TestCase):
    def test_expands_package_notice_map_into_file_and_license_reference_rows(self):
        content = """Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n\nFiles: src/*.c debian/*\nCopyright: Example Authors\nLicense: GPL-2+\n\nLicense: GPL-2+\n This program is free software.\n .\n License terms follow.\n"""
        notice_path = "usr/share/doc/demo/copyright"
        package_rows = [("demo", "1.0", "deb", "demo", notice_path, "DIRECT_PACKAGE_PATH_MATCH", "COPYRIGHT_NOTICE")]
        rows = AUDIT.build_debian_copyright_stanza_rows(package_rows, {notice_path: content})
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[0][5:9], ("FILES", 3, "src/*.c debian/*", "GPL-2+"))
        self.assertEqual(rows[1][5], "LICENSE_REFERENCE")
        self.assertIn("License terms follow.", rows[1][10])
        self.assertEqual(len(rows[0][12]), 64)

    def test_ignores_non_debian_and_non_copyright_notice_rows(self):
        package_rows = [
            ("demo", "1", "apk", "demo", "notice", "DIRECT_PACKAGE_PATH_MATCH", "COPYRIGHT_NOTICE"),
            ("demo", "1", "deb", "demo", "notice", "DIRECT_PACKAGE_PATH_MATCH", "LICENSE_TEXT"),
            ("demo", "1", "deb", "demo", "", "NO_DIRECT_MATCH", "NONE"),
        ]
        self.assertEqual(AUDIT.build_debian_copyright_stanza_rows(package_rows, {"notice": "Files: *\\nLicense: MIT\\n"}), [])

class DebianLegacyCopyrightFormatTests(unittest.TestCase):
    def test_classifies_legacy_document_without_inventing_file_scope(self):
        content = """This package was debianized by Example.
Copyright 2001-2024 Example Authors.

The GCC runtime libraries are covered by their respective upstream
license terms. This document is retained as legacy copyright text.
"""
        metadata = AUDIT.classify_debian_copyright(content)
        self.assertEqual(metadata["status"], "LEGACY_UNSTRUCTURED")
        self.assertEqual(metadata["format_uri"], "")
        self.assertEqual(metadata["line_count"], 5)
        self.assertEqual(metadata["byte_count"], len(content.encode("utf-8")))
        self.assertEqual(len(metadata["sha256"]), 64)
        document = AUDIT.parse_debian_copyright(content)
        self.assertEqual(document["file_stanzas"], [])
        self.assertEqual(document["license_paragraphs"], [])

    def test_classifies_dep5_even_when_file_stanzas_are_empty(self):
        content = """Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/

Comment: No package-specific file stanza is declared.
"""
        metadata = AUDIT.classify_debian_copyright(content)
        self.assertEqual(metadata["status"], "DEP5_FORMAT")
        self.assertTrue(metadata["format_uri"].endswith("copyright-format/1.0/"))

    def test_builds_status_rows_for_legacy_documents_without_claiming_license_mapping(self):
        notice_path = "usr/share/doc/gcc-12-base/copyright"
        content = "Legacy copyright text." + chr(10) + "Copyright 2024 Example." + chr(10)
        package_rows = [
            ("gcc-12-base", "12.2.0", "deb", "gcc-12", notice_path,
             "DIRECT_PACKAGE_PATH_MATCH", "COPYRIGHT_NOTICE"),
            ("libgcc-s1", "12.2.0", "deb", "gcc-12", notice_path,
             "SHARED_SOURCE_PACKAGE_CANDIDATE", "COPYRIGHT_NOTICE"),
        ]
        rows = AUDIT.build_debian_copyright_document_rows(
            package_rows, {notice_path: content}
        )
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[0][5], "LEGACY_UNSTRUCTURED")
        self.assertEqual(rows[1][4], "SHARED_SOURCE_PACKAGE_CANDIDATE")
        self.assertEqual(rows[0][10], rows[1][10])

    def test_ignores_non_copyright_notice_kinds(self):
        rows = AUDIT.build_debian_copyright_document_rows(
            [("demo", "1", "deb", "demo", "license", "DIRECT_PACKAGE_PATH_MATCH", "LICENSE_TEXT")],
            {"license": "License text"},
        )
        self.assertEqual(rows, [])