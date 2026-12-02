#!/usr/bin/env bash
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"

if [ ! -d "$DIR/_build" ]; then
    meson setup "$DIR/_build"
    ninja -C "$DIR/_build"
fi

mkdir -p "$DIR/_build/schemas"
cp "$DIR/data/"*.gschema.xml "$DIR/_build/schemas/" 2>/dev/null || true
glib-compile-schemas "$DIR/_build/schemas"

export GSETTINGS_SCHEMA_DIR="$DIR/_build/schemas"
export LD_LIBRARY_PATH="$DIR/_build/libbrasero-media:$DIR/_build/libbrasero-burn:$DIR/_build/libbrasero-utils:$LD_LIBRARY_PATH"

exec "$DIR/_build/src/neso" "$@"
