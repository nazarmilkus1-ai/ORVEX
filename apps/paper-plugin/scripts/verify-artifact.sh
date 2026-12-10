#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
libs_dir="${project_dir}/build/libs"
report_dir="${project_dir}/build/reports"
report_file="${report_dir}/paper-artifact-inspection.txt"

mkdir -p "${report_dir}"

mapfile -t jars < <(find "${libs_dir}" -maxdepth 1 -type f -name 'orvex-paper-plugin-*.jar' ! -name '*-plain.jar' | sort)
if [[ "${#jars[@]}" -ne 1 ]]; then
  printf 'Expected exactly one shaded ORVEX plugin JAR, found %s\n' "${#jars[@]}" >&2
  exit 1
fi

jar_file="${jars[0]}"
entries_file="$(mktemp)"
trap 'rm -f "${entries_file}"' EXIT
jar tf "${jar_file}" | sort > "${entries_file}"

require_entry() {
  local entry="$1"
  if ! grep -Fqx "${entry}" "${entries_file}"; then
    printf 'Required JAR entry is missing: %s\n' "${entry}" >&2
    exit 1
  fi
}

require_entry "plugin.yml"
require_entry "META-INF/ORVEX-THIRD-PARTY-NOTICES.md"
require_entry "dev/orvex/paper/OrvexPlugin.class"
require_entry "com/google/gson/Gson.class"
require_entry "net/kyori/adventure/text/serializer/plain/PlainTextComponentSerializer.class"

if grep -Eq '^org/bukkit/' "${entries_file}" || grep -Eq '^io/papermc/paper/' "${entries_file}"; then
  echo "Paper/Bukkit API classes were packaged into the plugin JAR." >&2
  exit 1
fi

if grep -Eq '^com/mojang/brigadier/' "${entries_file}" || grep -Eq '^net/md_5/bungee/api/chat/' "${entries_file}"; then
  echo "Compile-only Minecraft command/chat API classes were packaged into the plugin JAR." >&2
  exit 1
fi

if grep -Eiq '^META-INF/[^/]+\.(SF|RSA|DSA|EC)$' "${entries_file}"; then
  echo "Signature metadata from a dependency is present in the shaded JAR." >&2
  exit 1
fi

{
  echo "ORVEX Paper plugin artifact inspection"
  echo "Artifact: $(basename "${jar_file}")"
  echo "SHA-256: $(sha256sum "${jar_file}" | awk '{print $1}')"
  echo
  echo "Required entries: OK"
  echo "- plugin.yml"
  echo "- META-INF/ORVEX-THIRD-PARTY-NOTICES.md"
  echo "- dev/orvex/paper/OrvexPlugin.class"
  echo "- com/google/gson/Gson.class"
  echo "- net/kyori/adventure/text/serializer/plain/PlainTextComponentSerializer.class"
  echo
  echo "Server API packaging check: OK (no org/bukkit or io/papermc/paper classes)"
  echo "Dependency signature metadata check: OK"
  echo
  echo "Bundled license/notice files:"
  if ! grep -Ei '(^|/)(LICENSE|NOTICE)([-_.][^/]*)?$|ORVEX-THIRD-PARTY-NOTICES' "${entries_file}"; then
    echo "NONE FOUND"
  fi
  echo
  echo "Complete JAR entry list:"
  cat "${entries_file}"
} > "${report_file}"

cat "${report_file}"
