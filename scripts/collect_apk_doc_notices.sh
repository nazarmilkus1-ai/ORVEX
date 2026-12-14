#!/bin/sh
set -eu

bundle_file="${1:?bundle output path is required}"
manifest_file="${2:?manifest output path is required}"
bundle_image_path="${3:-usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt}"
database="/lib/apk/db/installed"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT HUP INT TERM

if [ ! -r "$database" ]; then
    echo "APK installed database not found: $database" >&2
    exit 1
fi

mkdir -p "$(dirname "$bundle_file")" "$(dirname "$manifest_file")"
awk '
function emit_package(    i, path, base, lower_base, origin) {
    if (package_name !~ /-doc$/) return
    origin = source_name
    if (origin == "") {
        origin = package_name
        sub(/-doc$/, "", origin)
    }
    for (i = 1; i <= file_count; i++) {
        path = files[i]
        base = path
        sub(/^.*\//, "", base)
        lower_base = tolower(base)
        if (path ~ /^usr\/share\/licenses\// ||
            (path ~ /^usr\/share\/doc\// &&
             lower_base ~ /^(license|licence|copying|notice|copyright|patents|unlicense)([._ -].*)?$/)) {
            printf "%s\t%s\t%s\t%s\n", origin, package_name, version, path
        }
    }
}
{
    if ($0 == "") {
        emit_package()
        package_name = version = source_name = directory = ""
        file_count = 0
        for (i in files) delete files[i]
        next
    }
    key = substr($0, 1, 1)
    value = substr($0, 3)
    if (key == "P") package_name = value
    else if (key == "V") version = value
    else if (key == "o") source_name = value
    else if (key == "F") directory = value
    else if (key == "R") {
        path = (directory == "" ? value : directory "/" value)
        sub(/^\/+/, "", path)
        files[++file_count] = path
    }
}
END { emit_package() }
' "$database" | sort -u > "$work/notice-files.tsv"

: > "$bundle_file"
printf '%s\n' "# Alpine Linux runtime package notices" \
    "Collected from exact-version -doc subpackages matching installed runtime source packages." \
    "Each section preserves its source package, binary doc package, original path and SHA-256." \
    >> "$bundle_file"
printf 'source_package\tdoc_package\tdoc_version\tsource_path\tbundled_path\tsha256\n' > "$manifest_file"

count=0
tab="$(printf '\t')"
while IFS="$tab" read -r source_package doc_package doc_version source_path; do
    file="/$source_path"
    [ -f "$file" ] || continue
    digest="$(sha256sum "$file" | awk '{print $1}')"
    printf '\n\n============================================================\n' >> "$bundle_file"
    printf 'Source package: %s\nDoc package: %s %s\nOriginal path: /%s\nSHA-256: %s\n\n' \
        "$source_package" "$doc_package" "$doc_version" "$source_path" "$digest" >> "$bundle_file"
    cat "$file" >> "$bundle_file"
    printf '\n' >> "$bundle_file"
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' \
        "$source_package" "$doc_package" "$doc_version" "$source_path" "$bundle_image_path" "$digest" \
        >> "$manifest_file"
    count=$((count + 1))
done < "$work/notice-files.tsv"

if [ "$count" -eq 0 ]; then
    echo "No legal files were found in installed Alpine -doc subpackages." >&2
    exit 1
fi

echo "Collected $count Alpine documentation-package legal files."
