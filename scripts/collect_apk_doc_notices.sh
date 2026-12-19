#!/bin/sh
set -eu

bundle_file="${1:?bundle output path is required}"
manifest_file="${2:?manifest output path is required}"
bundle_image_path="${3:-usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt}"
inventory_file="${4:-$(dirname "$manifest_file")/apk-doc-file-inventory.tsv}"
database="${APK_INSTALLED_DB:-/lib/apk/db/installed}"
root="${APK_DOC_ROOT:-/}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT HUP INT TERM

if [ ! -r "$database" ]; then
    echo "APK installed database not found: $database" >&2
    exit 1
fi

mkdir -p "$(dirname "$bundle_file")" "$(dirname "$manifest_file")" "$(dirname "$inventory_file")"
: > "$work/notice-files.tsv"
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
        if (path ~ /^usr\/share\/(doc|licenses)\//) {
            printf "%s\t%s\t%s\t%s\n", origin, package_name, version, path
        }
        if (path ~ /^usr\/share\/licenses\// ||
            (path ~ /^usr\/share\/doc\// &&
             lower_base ~ /(^|[._ -])(licenses?|licences?|copy|copying|copyrights?|notices?|patents?|unlicense|legal)([._ -]|$)/)) {
            printf "%s\t%s\t%s\t%s\n", origin, package_name, version, path >> notice_output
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
' notice_output="$work/notice-files.tsv" "$database" | sort -u > "$work/doc-files.tsv"
sort -u "$work/notice-files.tsv" -o "$work/notice-files.tsv"

: > "$bundle_file"
printf '%s\n' "# Alpine Linux runtime package notices" \
    "Collected from exact-version -doc subpackages matching installed runtime source packages." \
    "Each section preserves its source package, binary doc package, original path and SHA-256." \
    >> "$bundle_file"
printf 'source_package\tdoc_package\tdoc_version\tsource_path\tbundled_path\tsha256\n' > "$manifest_file"
printf 'source_package\tdoc_package\tdoc_version\tdoc_path\tfile_class\tsize_bytes\tsha256\n' > "$inventory_file"

root_prefix="${root%/}"
[ -n "$root_prefix" ] || root_prefix="/"
resolved_root="$(readlink -f "$root_prefix")"
if [ ! -d "$resolved_root" ]; then
    echo "APK documentation root is not a directory: $root" >&2
    exit 1
fi

# Resolve candidates and permit symlinks only when their final target remains
# inside the image's usr/share/doc or usr/share/licenses tree.
path_is_within_root() {
    candidate_path=$1
    if [ "$resolved_root" = "/" ]; then
        case "$candidate_path" in /*) return 0 ;; esac
    else
        case "$candidate_path" in "$resolved_root"/*) return 0 ;; esac
    fi
    return 1
}

path_is_in_doc_tree() {
    candidate_path=$1
    doc_prefix="${resolved_root%/}/usr/share/doc"
    licenses_prefix="${resolved_root%/}/usr/share/licenses"
    case "$candidate_path" in
        "$doc_prefix"|"$doc_prefix"/*|"$licenses_prefix"|"$licenses_prefix"/*) return 0 ;;
    esac
    return 1
}

safe_file_path() {
    candidate=$1
    package_path=$2
    [ -f "$candidate" ] || return 1

    case "$package_path" in
        usr/share/doc/*)
            if [ "$resolved_root" = "/" ]; then base_dir="/usr/share/doc"; else base_dir="$resolved_root/usr/share/doc"; fi
            ;;
        usr/share/licenses/*)
            if [ "$resolved_root" = "/" ]; then base_dir="/usr/share/licenses"; else base_dir="$resolved_root/usr/share/licenses"; fi
            ;;
        *) return 1 ;;
    esac

    [ -d "$base_dir" ] || return 1
    resolved_base="$(readlink -f "$base_dir")" || return 1
    path_is_within_root "$resolved_base" || return 1
    path_is_in_doc_tree "$resolved_base" || return 1

    resolved_file="$(readlink -f "$candidate")" || return 1
    path_is_within_root "$resolved_file" || return 1
    path_is_in_doc_tree "$resolved_file" || return 1
    printf '%s\n' "$resolved_file"
}

tab="$(printf '\t')"
while IFS="$tab" read -r source_package doc_package doc_version doc_path; do
    if [ "$root_prefix" = "/" ]; then file="/$doc_path"; else file="$root_prefix/$doc_path"; fi
    file="$(safe_file_path "$file" "$doc_path")" || continue
    base="${doc_path##*/}"
    lower_base="$(printf '%s' "$base" | tr '[:upper:]' '[:lower:]')"
    digest=""
    size="$(wc -c < "$file" | tr -d '[:space:]')"
    case "$doc_path" in
        usr/share/licenses/*)
            file_class="LICENSE_DIRECTORY_FILE"
            digest="$(sha256sum "$file" | awk '{print $1}')"
            ;;
        *)
            case "$lower_base" in
                *license*|*licence*|copy|copying*|*copyright*|*notice*|*patent*|*unlicense*|*legal*)
                    file_class="LEGAL_NAME_CANDIDATE"
                    digest="$(sha256sum "$file" | awk '{print $1}')"
                    ;;
                *)
                    file_class="OTHER_DOC_FILE"
                    ;;
            esac
            ;;
    esac
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
        "$source_package" "$doc_package" "$doc_version" "$doc_path" "$file_class" "$size" "$digest" \
        >> "$inventory_file"
done < "$work/doc-files.tsv"

count=0
while IFS="$tab" read -r source_package doc_package doc_version source_path; do
    if [ "$root_prefix" = "/" ]; then file="/$source_path"; else file="$root_prefix/$source_path"; fi
    file="$(safe_file_path "$file" "$source_path")" || continue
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
    echo "Resolved APK root: $resolved_root" >&2
    echo "Selected notice paths:" >&2
    cat "$work/notice-files.tsv" >&2
    echo "Selected documentation paths:" >&2
    cat "$work/doc-files.tsv" >&2
    while IFS="$tab" read -r source_package doc_package doc_version source_path; do
        candidate="/$source_path"
        if [ -L "$candidate" ]; then link_state="symlink"; else link_state="regular"; fi
        echo "Path check: $candidate type=$link_state is_file=$([ -f "$candidate" ] && echo yes || echo no) resolved=$(readlink -f "$candidate" 2>/dev/null || true)" >&2
    done < "$work/notice-files.tsv"
    echo "Doc root: $(readlink -f /usr/share/doc 2>/dev/null || true)" >&2
    echo "License root: $(readlink -f /usr/share/licenses 2>/dev/null || true)" >&2
    exit 1
fi

inventory_count="$(awk 'END { if (NR > 0) print NR - 1; else print 0 }' "$inventory_file")"
echo "Collected $count Alpine documentation-package legal files."
echo "Indexed $inventory_count files across exact-version Alpine -doc packages."
