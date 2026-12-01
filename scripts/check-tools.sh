#!/usr/bin/env bash
# Prints the table of installed tools against the wanted versions. Installs nothing.
exec "$(dirname "${BASH_SOURCE[0]}")/install-tools.sh" --check "$@"
