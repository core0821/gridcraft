#!/usr/bin/env bash
# Builds the installer of this modified GridCraft on Linux (needs makensis, package `nsis`).
# usage: build.sh SOURCE OUTFILE
#   SOURCE  folder with gridcraft.exe, ATTRIBUTION.md, LICENSE-*, NOTICE and licenses/
set -euo pipefail

source_dir=$(realpath "$1")
outfile=$(realpath -m "$2")
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)

# The uninstaller deletes exactly the licence files this build packs.
licence_list=$(mktemp)
trap 'rm -f "$licence_list"' EXIT
for file in "$source_dir"/licenses/*; do
  printf 'Delete "$INSTDIR\\licenses\\%s"\n' "$(basename "$file")" >>"$licence_list"
done

makensis -V2 -WX -INPUTCHARSET UTF8 \
  "-DVERSION=$version" "-DSOURCE=$source_dir" "-DOUTFILE=$outfile" \
  "-DICON=$root/assets/app-icon/gridcraft.ico" "-DLICENCE_LIST=$licence_list" \
  "$here/installer.nsi"
