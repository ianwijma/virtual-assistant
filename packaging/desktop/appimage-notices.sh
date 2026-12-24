#!/usr/bin/env bash
# Writes the notices file of the AppImage: every file in it that comes from an
# Ubuntu package, with that package's version, a link to its exact source and
# its copyright text. Run it where the AppImage was built: the packages are
# looked up in this system's dpkg.
#
# It fails when a bundled file belongs to no package and is neither Heem's
# own, made by the build, nor listed by hand (notices-by-hand.txt).
#
# Usage: appimage-notices.sh <AppDir> <output file>
set -euo pipefail
export LC_ALL=C

appdir="${1:?usage: appimage-notices.sh <AppDir> <output file>}"
output="${2:?usage: appimage-notices.sh <AppDir> <output file>}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The GNU build id of an ELF file, which stripping and patching keep.
build_id() {
  readelf -n "$1" 2>/dev/null | sed -n 's/.*Build ID: //p'
}

# The package that the bundled file $1 (a path inside the AppDir) comes from.
package_of() {
  local name="${1##*/}" found path id documented
  # A copyright file that the bundler copied, named after its package. Its
  # folder can be a link, which `dpkg -S` does not follow.
  if [[ "$1" == usr/share/doc/*/copyright ]]; then
    documented="${1%/copyright}"
    documented="${documented##*/}"
    if dpkg-query -W "$documented" >/dev/null 2>&1; then
      echo "$documented"
      return
    fi
  fi
  # Lines of `dpkg -S` are "package[:arch][, package]: path". First the same
  # place as in the AppImage, with and without /usr.
  found="$(dpkg -S "/$1" "/${1#usr/}" 2>/dev/null | grep -v '^diversion' || true)"
  # A library may have moved: then its name is looked for. Not for a data
  # file, whose name says too little.
  if [ -z "$found" ] &&
    { [[ "$1" == *.typelib ]] || [ "$(head -c 4 "$appdir/$1" | tail -c 3)" = ELF ]; }; then
    found="$(dpkg -S "*/$name" 2>/dev/null |
      grep -E ': /(usr/)?(lib|libexec|bin)/' || true)"
  fi
  if [ "$(cut -d: -f1 <<<"$found" | sort -u | wc -l)" -gt 1 ]; then
    # Several packages have a file of this name: take the one at the same
    # place, else the one with the same build id.
    local same=""
    same="$(grep -E "/${1#usr/lib/}\$" <<<"$found" || true)"
    if [ "$(cut -d: -f1 <<<"$same" | sort -u | grep -c .)" -ne 1 ]; then
      id="$(build_id "$appdir/$1")"
      same=""
      while IFS= read -r line; do
        path="${line##*: }"
        if [ -n "$id" ] && [ "$(build_id "$path")" = "$id" ]; then
          same="$line"
          break
        fi
      done <<<"$found"
    fi
    found="$same"
  fi
  head -n 1 <<<"$found" | cut -d: -f1 | cut -d, -f1
}

: >"$work/files"
missing=0
while IFS= read -r file; do
  relative="${file#"$appdir"/}"
  case "$relative" in
    # Heem itself.
    usr/bin/heem-client | usr/share/doc/heem/* | Heem.desktop | Heem.png | heem-client.png) continue ;;
    usr/share/applications/Heem.desktop | usr/share/icons/*/heem-client.png) continue ;;
    # What notices-by-hand.txt covers.
    AppRun | AppRun.wrapped | apprun-hooks/* | usr/lib/gstreamer-1.0/libgsttauriasset.so) continue ;;
    # Caches the build makes from files that are listed.
    usr/lib/gdk-pixbuf-2.0/*/loaders.cache | usr/lib/gio/modules/giomodule.cache) continue ;;
    usr/lib/gtk-3.0/*/immodules.cache | usr/share/glib-2.0/schemas/gschemas.compiled) continue ;;
  esac
  package="$(package_of "$relative")"
  if [ -z "$package" ]; then
    echo "no Ubuntu package for the bundled file $relative" >&2
    missing=1
    continue
  fi
  read -r source version < <(dpkg-query -W -f '${source:Package} ${source:Version}\n' "$package")
  printf '%s\t%s\t%s\t%s\n' "$source" "$version" "$package" "$relative" >>"$work/files"
done < <(find "$appdir" -type f | sort)
[ "$missing" -eq 0 ] || exit 1
sort -o "$work/files" "$work/files"

{
  cat <<'END'
Notices for the system libraries inside the Heem AppImage, and the other files
of the system in it.

The files below come unchanged, apart from their library search paths, from
packages of Ubuntu. Each source link holds the exact source of that version.
The cache files the build made from them are not listed.
The licences of the parts built into Heem itself are in THIRD-PARTY.txt.

END
  cat "$here/notices-by-hand.txt"
  printf '\n\n==== Ubuntu packages ====\n'
  : >"$work/common"
  : >"$work/printed"
  while IFS=$'\t' read -r source version; do
    printf '\n-- %s %s\n' "$source" "$version"
    printf 'Source: https://launchpad.net/ubuntu/+source/%s/%s\n' "$source" "$version"
    awk -F '\t' -v s="$source" -v v="$version" \
      '$1 == s && $2 == v { print "  " $4 " (" $3 ")" }' "$work/files"
    for package in $(awk -F '\t' -v s="$source" -v v="$version" \
      '$1 == s && $2 == v { print $3 }' "$work/files" | sort -u); do
      copyright="/usr/share/doc/$package/copyright"
      if [ ! -r "$copyright" ]; then
        echo "no copyright file for the package $package" >&2
        exit 1
      fi
      # Packages of one source often share the text: it is printed once.
      sum="$source $(sha256sum <"$copyright")"
      grep -qxF "$sum" "$work/printed" && continue
      echo "$sum" >>"$work/printed"
      printf '\nCopyright file of %s:\n\n' "$package"
      cat "$copyright"
      grep -o '/usr/share/common-licenses/[A-Za-z0-9.+-]*' "$copyright" >>"$work/common" || true
    done
  done < <(cut -f1,2 "$work/files" | sort -u)

  # The copyright files point at these texts of the system: carry them too.
  printf '\n\n==== Licence texts the copyright files name ====\n'
  sed 's/\.$//' "$work/common" | sort -u | while IFS= read -r licence; do
    [ -f "$licence" ] || continue
    printf '\n-- %s\n\n' "$licence"
    cat "$licence"
  done
} >"$work/notices"

mkdir -p "$(dirname "$output")"
cp "$work/notices" "$output"
echo "notices: $(cut -f1 "$work/files" | sort -u | wc -l) source packages, $(wc -l <"$work/files") files"
