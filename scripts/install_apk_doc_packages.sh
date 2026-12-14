#!/bin/sh
set -eu

database="/lib/apk/db/installed"
if [ "$#" -gt 0 ]; then database="$1"; fi
apk_bin="$(printenv APK_BIN 2>/dev/null || printf apk)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT HUP INT TERM

if [ ! -r "$database" ]; then
    echo "APK installed database not found: $database" >&2
    exit 1
fi

awk '
function emit_package(    origin) {
    if (package_name == "" || package_name ~ /-doc$/ || version == "") return
    origin = source_name
    if (origin == "") origin = package_name
    printf "%s\t%s\n", origin, version
}
{
    if ($0 == "") {
        emit_package()
        package_name = version = source_name = ""
        next
    }
    key = substr($0, 1, 1)
    value = substr($0, 3)
    if (key == "P") package_name = value
    else if (key == "V") version = value
    else if (key == "o") source_name = value
}
END { emit_package() }
' "$database" | sort -u > "$work/source-packages.tsv"

: > "$work/doc-package-constraints.txt"
tab="$(printf '\t')"
while IFS="$tab" read -r source_package source_version; do
    [ -n "$source_package" ] || continue
    doc_package="$source_package-doc"
    expected="$doc_package-$source_version"
    available="$("$apk_bin" -q search --exact --all "$doc_package" 2>/dev/null || true)"
    if printf '%s\n' "$available" | grep -Fqx "$expected"; then
        printf '%s=%s\n' "$doc_package" "$source_version" >> "$work/doc-package-constraints.txt"
    fi
done < "$work/source-packages.tsv"

sort -u -o "$work/doc-package-constraints.txt" "$work/doc-package-constraints.txt"
if [ -s "$work/doc-package-constraints.txt" ]; then
    echo "Installing exact-version Alpine -doc packages for runtime source origins:"
    cat "$work/doc-package-constraints.txt"
    set --
    while IFS= read -r constraint; do
        [ -n "$constraint" ] && set -- "$@" "$constraint"
    done < "$work/doc-package-constraints.txt"
    "$apk_bin" add --no-cache "$@"
fi

while IFS= read -r constraint; do
    [ -n "$constraint" ] || continue
    doc_package="$(printf '%s' "$constraint" | cut -d= -f1)"
    doc_version="$(printf '%s' "$constraint" | cut -d= -f2-)"
    found="$(awk -v wanted_package="$doc_package" -v wanted_version="$doc_version" '
        /^P:/ { package = substr($0, 3) }
        /^V:/ { version = substr($0, 3) }
        /^$/ {
            if (package == wanted_package && version == wanted_version) found = 1
            package = version = ""
        }
        END {
            if (package == wanted_package && version == wanted_version) found = 1
            exit !found
        }
    ' "$database" && printf yes || true)"
    if [ "$found" != "yes" ]; then
        echo "Exact Alpine documentation package was not installed: $constraint" >&2
        exit 1
    fi
done < "$work/doc-package-constraints.txt"

selected_count="$(awk 'END { print NR + 0 }' "$work/doc-package-constraints.txt")"
echo "Verified $selected_count exact-version Alpine -doc packages."
