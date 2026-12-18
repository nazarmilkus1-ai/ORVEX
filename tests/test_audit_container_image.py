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


class ExternalRuntimeNoticeManifestTests(unittest.TestCase):
    def setUp(self):
        self.njs_path = "usr/share/licenses/ORVEX/nginx-njs-0.8.10/LICENSE"
        self.quickjs_path = "usr/share/licenses/ORVEX/quickjs-2024.07.24/LICENSE"
        self.njs_hash = "26192c1e96c52677ae18b31c6c4b8a86c88ae9f1845da31684f769585f71822b"
        self.quickjs_hash = "598fd7fc928e4350abce36e337ba5a1346923c5c692f5be92c3d8e29ddd7c18d"
        self.header = (
            "package\tversion\tecosystem\tsource_repository\tsource_ref\tsource_commit"
            "\tpackage_recipe_repository\tpackage_recipe_ref\tpackage_recipe_commit"
            "\tsource_path\tbundled_path\tsha256\tnotice_kind\n"
        )
        self.rows = (
            "nginx-module-njs\t1.27.5.0.8.10-r1\tapk\tnginx/njs\t0.8.10"
            "\t9d3e71ca656b920e3e63b0e647aca8e91669d29a\tnginx/pkg-oss\t1.27.5-1"
            "\t45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa\tLICENSE\t"
            + self.njs_path + "\t" + self.njs_hash + "\tLICENSE_TEXT\n"
            + "nginx-module-njs\t1.27.5.0.8.10-r1\tapk\tbellard/quickjs"
            "\t2024.07.24\t6e2e68fd0896957f92eb6c242a2e048c1ef3cae0"
            "\tnginx/pkg-oss\t1.27.5-1\t45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa"
            "\tLICENSE\t" + self.quickjs_path + "\t" + self.quickjs_hash
            + "\tLICENSE_TEXT\n"
        )

    def test_maps_xz_runtime_library_to_exact_0bsd_notice(self):
        source_commit = "9331ce4009ddc839f5191d234cc41b2d4797376d"
        recipe_commit = "65d7de3fa8abb17af34345199476cd7f91d05715"
        package = ("xz-libs", "5.6.3-r1")
        notices = (
            (
                "COPYING",
                "usr/share/licenses/ORVEX/xz-5.6.3/COPYING",
                "ee3b35b82f7bb0ba5fd9f13ca34ebbe757a59c05bfde5ab9d50ff4188ed33396",
            ),
            (
                "COPYING.0BSD",
                "usr/share/licenses/ORVEX/xz-5.6.3/COPYING.0BSD",
                "0b01625d853911cd0e2e088dcfb743261034a091bb379246cb25a14cc4c74bf1",
            ),
        )
        rows = []
        hashes = {}
        for source_path, bundled_path, digest in notices:
            rows.append(
                f"{package[0]}\\t{package[1]}\\tapk\\ttukaani-project/xz\\tv5.6.3"
                f"\\t{source_commit}\\talpinelinux/aports\\tv3.21.4"
                f"\\t{recipe_commit}\\t{source_path}\\t{bundled_path}"
                f"\\t{digest}\\tLICENSE_TEXT\\n"
            )
            hashes[bundled_path] = digest
        manifest = self.header + "".join(rows)
        verified = AUDIT.parse_external_runtime_notice_map(manifest, hashes)
        self.assertEqual(set(verified), {(package[0], package[1], "apk")})
        self.assertEqual(len(verified[(package[0], package[1], "apk")]), 2)
        wrong_recipe = manifest.replace(recipe_commit, "0" * 40, 1)
        self.assertNotIn(
            (package[0], package[1], "apk"),
            AUDIT.parse_external_runtime_notice_map(wrong_recipe, hashes),
        )

    def test_maps_nginx_core_and_builtin_modules_to_exact_release_license(self):
        path = "usr/share/licenses/ORVEX/nginx-1.27.5/LICENSE"
        digest = "77c01620abf36ed747b7eca4bd271e49023fe3a8e2b3525bcf4b09c8e3aa28e4"
        source_commit = "6ac8b69f06bc10d5503f636da888fa70095b151c"
        recipe_commit = "45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa"
        packages = (
            ("nginx", "1.27.5-r1"),
            ("nginx-module-geoip", "1.27.5-r1"),
            ("nginx-module-image-filter", "1.27.5-r1"),
            ("nginx-module-xslt", "1.27.5-r1"),
        )
        rows = []
        for package, version in packages:
            rows.append(
                f"{package}\t{version}\tapk\tnginx/nginx\trelease-1.27.5"
                f"\t{source_commit}\tnginx/pkg-oss\t1.27.5-1"
                f"\t{recipe_commit}\tLICENSE\t{path}\t{digest}\tLICENSE_TEXT\n"
            )
        manifest = self.header + "".join(rows)
        verified = AUDIT.parse_external_runtime_notice_map(manifest, {path: digest})
        expected = {(name, version, "apk") for name, version in packages}
        self.assertEqual(set(verified), expected)
        self.assertTrue(all(item[0] == "nginx/nginx" for values in verified.values() for item in values))
        wrong_source = manifest.replace(source_commit, "0" * 40, 1)
        self.assertNotEqual(
            set(AUDIT.parse_external_runtime_notice_map(wrong_source, {path: digest})),
            expected,
        )

    def test_accepts_exact_njs_and_quickjs_notices_for_pinned_package_recipe(self):
        verified = AUDIT.parse_external_runtime_notice_map(
            self.header + self.rows,
            {self.njs_path: self.njs_hash, self.quickjs_path: self.quickjs_hash},
        )
        key = ("nginx-module-njs", "1.27.5.0.8.10-r1", "apk")
        self.assertEqual(len(verified[key]), 2)
        self.assertEqual({item[0] for item in verified[key]}, {"nginx/njs", "bellard/quickjs"})
        packages = [{
            "name": key[0], "versionInfo": key[1],
            "externalRefs": [{"referenceLocator": "pkg:apk/alpine/nginx-module-njs@1.27.5.0.8.10-r1"}],
        }]
        direct_path = "usr/share/licenses/nginx-module-njs/COPYRIGHT"
        rows = AUDIT.build_package_notice_map(
            packages,
            [
                ("nginx-module-njs", key[1], "apk", "usr/lib/nginx/modules/ngx_http_js_module.so", "apk-installed-db"),
                ("nginx-module-njs", key[1], "apk", direct_path, "apk-installed-db"),
            ],
            {self.njs_path, self.quickjs_path, direct_path},
            verified_package_notices=verified,
        )
        self.assertEqual(len(rows), 3)
        self.assertEqual({row[3] for row in rows if row[5] == "VERIFIED_SOURCE_NOTICE_CANDIDATE"},
                         {"nginx/njs", "bellard/quickjs"})
        self.assertTrue(any(row[5] == "DIRECT_PACKAGE_PATH_MATCH" for row in rows))

    def test_rejects_unapproved_recipe_or_changed_notice_bytes(self):
        altered = self.rows.replace("45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa", "0" * 40, 1)
        self.assertEqual(
            AUDIT.parse_external_runtime_notice_map(
                self.header + altered,
                {self.njs_path: self.njs_hash, self.quickjs_path: self.quickjs_hash},
            ),
            {("nginx-module-njs", "1.27.5.0.8.10-r1", "apk"): [
                ("bellard/quickjs", self.quickjs_path, "LICENSE_TEXT",
                 "6e2e68fd0896957f92eb6c242a2e048c1ef3cae0", "LICENSE")
            ]},
        )
        self.assertEqual(
            AUDIT.parse_external_runtime_notice_map(
                self.header + self.rows,
                {self.njs_path: "0" * 64, self.quickjs_path: self.quickjs_hash},
            )[("nginx-module-njs", "1.27.5.0.8.10-r1", "apk")],
            [("bellard/quickjs", self.quickjs_path, "LICENSE_TEXT",
              "6e2e68fd0896957f92eb6c242a2e048c1ef3cae0", "LICENSE")],
        )

    def test_rejects_other_package_versions(self):
        changed = self.rows.replace("1.27.5.0.8.10-r1", "1.27.5.0.8.11-r1")
        self.assertEqual(
            AUDIT.parse_external_runtime_notice_map(
                self.header + changed,
                {self.njs_path: self.njs_hash, self.quickjs_path: self.quickjs_hash},
            ),
            {},
        )


    def test_accepts_exact_libwebp_copying_notice_for_both_runtime_packages(self):
        digest = "74f2f210f57ec2ccd823d0d0cbcd39d8e11fb939c71df447ededd5f9790d8a3d"
        path = "usr/share/licenses/ORVEX/libwebp-1.4.0/COPYING"
        manifest = self.header + (
            "libwebp\t1.4.0-r0\tapk\twebmproject/libwebp\tv1.4.0"
            "\t845d5476a866141ba35ac133f856fa62f0b7445f"
            "\talpinelinux/aports\tmain/libwebp/APKBUILD"
            "\t9e9632efda29b66bba6f82b0010a94660831760e"
            "\tCOPYING\t" + path + "\t" + digest + "\tLICENSE_TEXT\n"
            + "libsharpyuv\t1.4.0-r0\tapk\twebmproject/libwebp\tv1.4.0"
            "\t845d5476a866141ba35ac133f856fa62f0b7445f"
            "\talpinelinux/aports\tmain/libwebp/APKBUILD"
            "\t9e9632efda29b66bba6f82b0010a94660831760e"
            "\tCOPYING\t" + path + "\t" + digest + "\tLICENSE_TEXT\n"
        )
        verified = AUDIT.parse_external_runtime_notice_map(manifest, {path: digest})
        self.assertEqual(set(verified), {
            ("libwebp", "1.4.0-r0", "apk"),
            ("libsharpyuv", "1.4.0-r0", "apk"),
        })
        for package_name in ("libwebp", "libsharpyuv"):
            key = (package_name, "1.4.0-r0", "apk")
            package = {
                "name": package_name, "versionInfo": "1.4.0-r0",
                "externalRefs": [{"referenceLocator": f"pkg:apk/alpine/{package_name}@1.4.0-r0"}],
            }
            rows = AUDIT.build_package_notice_map(
                [package],
                [(package_name, "1.4.0-r0", "apk", "usr/lib/runtime.so", "apk-installed-db")],
                {path},
                verified_package_notices=verified,
            )
            self.assertEqual(rows, [(
                package_name, "1.4.0-r0", "apk", "webmproject/libwebp", path,
                "VERIFIED_SOURCE_NOTICE_CANDIDATE", "LICENSE_TEXT"
            )])

    def test_rejects_libwebp_notice_when_recipe_commit_or_hash_changes(self):
        path = "usr/share/licenses/ORVEX/libwebp-1.4.0/COPYING"
        digest = "74f2f210f57ec2ccd823d0d0cbcd39d8e11fb939c71df447ededd5f9790d8a3d"
        manifest = self.header + (
            "libwebp\t1.4.0-r0\tapk\twebmproject/libwebp\tv1.4.0"
            "\t845d5476a866141ba35ac133f856fa62f0b7445f"
            "\talpinelinux/aports\tmain/libwebp/APKBUILD"
            "\t9e9632efda29b66bba6f82b0010a94660831760e"
            "\tCOPYING\t" + path + "\t" + digest + "\tLICENSE_TEXT\n"
        )
        changed_recipe = manifest.replace("9e9632efda29b66bba6f82b0010a94660831760e", "0" * 40)
        self.assertEqual(AUDIT.parse_external_runtime_notice_map(changed_recipe, {path: digest}), {})
        self.assertEqual(AUDIT.parse_external_runtime_notice_map(manifest, {path: "0" * 64}), {})


    def test_maps_tzdata_public_domain_and_bsd_strftime_notices(self):
        public_domain_path = "usr/share/licenses/ORVEX/tzdata-2025b/LICENSE"
        bsd_path = "usr/share/licenses/ORVEX/tzdata-2025b/STRFTIME-BSD-3-CLAUSE-NOTICE.txt"
        public_domain_hash = "0613408568889f5739e5ae252b722a2659c02002839ad970a63dc5e9174b27cf"
        bsd_hash = "ecf727189404c85c3a63d9c0e8d826f14e9c489cb1c6d7653573115a04849afd"
        rows = []
        for source_path, bundled_path, digest in (
            ("LICENSE", public_domain_path, public_domain_hash),
            ("strftime.c", bsd_path, bsd_hash),
        ):
            rows.append(
                "tzdata\t2025b-r0\tapk\teggert/tz\t2025b"
                "\t7e1145bfdb9630c127841dc8ce808a937a300938"
                "\talpinelinux/aports\tmain/tzdata/APKBUILD"
                "\tc4a545b4457088daf2edfe933fecbaa8eeb774a4"
                "\t" + source_path + "\t" + bundled_path + "\t" + digest
                + "\tLICENSE_TEXT\n"
            )
        manifest = self.header + "".join(rows)
        verified = AUDIT.parse_external_runtime_notice_map(
            manifest, {public_domain_path: public_domain_hash, bsd_path: bsd_hash}
        )
        key = ("tzdata", "2025b-r0", "apk")
        self.assertEqual(len(verified[key]), 2)
        self.assertEqual({item[4] for item in verified[key]}, {"LICENSE", "strftime.c"})
        package = {
            "name": "tzdata", "versionInfo": "2025b-r0",
            "externalRefs": [{"referenceLocator": "pkg:apk/alpine/tzdata@2025b-r0"}],
        }
        notice_rows = AUDIT.build_package_notice_map(
            [package],
            [("tzdata", "2025b-r0", "apk", "usr/share/zoneinfo/Europe/Kyiv", "apk-installed-db")],
            {public_domain_path, bsd_path},
            verified_package_notices=verified,
        )
        self.assertEqual(len(notice_rows), 2)
        self.assertEqual({row[4] for row in notice_rows}, {public_domain_path, bsd_path})
        self.assertTrue(all(row[5] == "VERIFIED_SOURCE_NOTICE_CANDIDATE" for row in notice_rows))

    def test_rejects_tzdata_notice_when_source_recipe_or_notice_hash_changes(self):
        path = "usr/share/licenses/ORVEX/tzdata-2025b/LICENSE"
        digest = "0613408568889f5739e5ae252b722a2659c02002839ad970a63dc5e9174b27cf"
        manifest = self.header + (
            "tzdata\t2025b-r0\tapk\teggert/tz\t2025b"
            "\t7e1145bfdb9630c127841dc8ce808a937a300938"
            "\talpinelinux/aports\tmain/tzdata/APKBUILD"
            "\tc4a545b4457088daf2edfe933fecbaa8eeb774a4"
            "\tLICENSE\t" + path + "\t" + digest + "\tLICENSE_TEXT\n"
        )
        wrong_recipe = manifest.replace("c4a545b4457088daf2edfe933fecbaa8eeb774a4", "0" * 40)
        self.assertEqual(AUDIT.parse_external_runtime_notice_map(wrong_recipe, {path: digest}), {})
        self.assertEqual(AUDIT.parse_external_runtime_notice_map(manifest, {path: "0" * 64}), {})


if __name__ == "__main__":
    unittest.main()
