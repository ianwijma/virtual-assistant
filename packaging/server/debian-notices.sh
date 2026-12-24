#!/bin/sh
# Writes the notices of the Debian packages of the system it runs on: each
# package with its version, a link to its exact source and its copyright file.
# The container image runs it during its build (decision 2171). It fails when a
# package has no copyright file.
#
#   debian-notices.sh <output-file>
set -eu

out="${1:?usage: debian-notices.sh <output-file>}"
sources=https://snapshot.debian.org/package
list="$(mktemp)"
trap 'rm -f "$list"' EXIT
# Built-Using is last: it is mostly empty, and empty tab fields are merged.
dpkg-query -W -f '${db:Status-Abbrev}\t${Package}\t${Version}\t${source:Package}\t${source:Version}\t${Built-Using}\n' > "$list"

{
  echo "Debian packages in this image."
  echo "The licence texts they point to are in /usr/share/common-licenses."
  while IFS="$(printf '\t')" read -r status package version source source_version built_using; do
    # Installed packages only, not the configuration left by a removed one.
    case "$status" in
      ?i*) ;;
      *) continue ;;
    esac
    copyright="/usr/share/doc/${package}/copyright"
    if [ ! -f "$copyright" ]; then
      echo "no copyright file for the package ${package}" >&2
      exit 1
    fi
    printf '\n================================================================\n'
    echo "${package} ${version}"
    # Not "Source:", which many copyright files hold themselves.
    echo "Exact source: ${sources}/${source}/${source_version}/"
    # The sources of what is linked into the package: "name (= version), ...".
    printf '%s\n' "$built_using" | tr ',' '\n' |
      sed -n "s|^ *\([^ ]*\) (= \([^)]*\))\$|Built using: ${sources}/\1/\2/|p"
    echo
    cat "$copyright"
  done < "$list"
} > "$out"
chmod 644 "$out"
