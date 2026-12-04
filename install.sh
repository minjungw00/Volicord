#!/bin/sh
set -eu

prefix="${HOME}/.local"
runtime_dir="${XDG_DATA_HOME:-${HOME}/.local/share}/volicord"
uninstall=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --prefix) prefix=$2; shift 2 ;;
        --runtime-dir) runtime_dir=$2; shift 2 ;;
        --uninstall) uninstall=1; shift ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done

case "$prefix" in /*) ;; *) echo "--prefix must be absolute" >&2; exit 2 ;; esac
case "$runtime_dir" in /*) ;; *) echo "--runtime-dir must be absolute" >&2; exit 2 ;; esac

bin_dir="$prefix/bin"
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ "$uninstall" -eq 1 ]; then
    rm -f "$bin_dir/volicord" "$bin_dir/volicord-viewer" "$bin_dir/volicord-mcp"
    python3 "$script_dir/validation/shared/build_boundary.py" uninstall-notices "$prefix"
    echo "Removed Volicord executables. Canonical data remains at $runtime_dir"
    exit 0
fi

python3 "$script_dir/validation/shared/build_boundary.py" install "$prefix"
mkdir -p "$runtime_dir"
VOLICORD_RUNTIME_DIR="$runtime_dir" "$bin_dir/volicord" doctor check >/dev/null

echo "Installed Volicord executables in $bin_dir"
echo "Runtime data: $runtime_dir"
case ":${PATH}:" in *":$bin_dir:"*) ;; *) echo "Add $bin_dir to PATH" ;; esac
