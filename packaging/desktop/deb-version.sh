#!/usr/bin/env bash
# Repacks a .deb with `~rc.` in place of `-rc.` in its version. Debian sorts
# 0.0.1-rc.4 after 0.0.1, and 0.0.1~rc.4 before it: without this the stable
# release would be a downgrade from its own candidate.
#
# Usage: deb-version.sh <input.deb> <output.deb>
set -euo pipefail
umask 022

input="${1:?usage: deb-version.sh <input.deb> <output.deb>}"
output="${2:?usage: deb-version.sh <input.deb> <output.deb>}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

dpkg-deb -R "$input" "$work/root"
version="$(dpkg-deb -f "$input" Version)"
sed -i "s/^Version: .*/Version: ${version//-rc./\~rc.}/" "$work/root/DEBIAN/control"
dpkg-deb --root-owner-group -b "$work/root" "$output"
