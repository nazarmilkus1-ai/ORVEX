#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checksums_file="${project_dir}/gradle/paper-api-checksums.sha256"
gradle_home="${GRADLE_USER_HOME:-${HOME}/.gradle}"
cache_dir="${gradle_home}/caches/modules-2/files-2.1/io.papermc.paper/paper-api/26.3.build.277-stable"

if [[ ! -d "${cache_dir}" ]]; then
  echo "Paper API dependency cache not found: ${cache_dir}" >&2
  exit 1
fi

for extension in jar module pom; do
  mapfile -t files < <(find "${cache_dir}" -type f -name "*.${extension}" | sort)
  if [[ "${#files[@]}" -ne 1 ]]; then
    printf 'Expected exactly one cached Paper API .%s file, found %s\n' "${extension}" "${#files[@]}" >&2
    printf '%s\n' "${files[@]}" >&2
    exit 1
  fi

  expected="$(awk -v key="${extension}" '$1 == key { print $2 }' "${checksums_file}")"
  if [[ -z "${expected}" ]]; then
    echo "Expected SHA-256 for Paper API .${extension} is missing." >&2
    exit 1
  fi

  actual="$(sha256sum "${files[0]}" | awk '{ print $1 }')"
  if [[ "${actual}" != "${expected}" ]]; then
    printf 'Paper API .%s checksum mismatch.\nExpected: %s\nActual:   %s\nFile:     %s\n' \
      "${extension}" "${expected}" "${actual}" "${files[0]}" >&2
    exit 1
  fi

  printf 'Verified Paper API .%s SHA-256: %s\n' "${extension}" "${actual}"
done
