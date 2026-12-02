#!/usr/bin/env bash
DIR="$(cd "$(dirname "$0")" && pwd)"
export PATH="/usr/local/bin:/usr/bin:/bin:$PATH"

if [ ! -x "$DIR/_build/src/neso" ]; then
    meson setup "$DIR/_build"
    ninja -C "$DIR/_build"
fi

if [ ! -f "$DIR/_build/schemas/gschemas.compiled" ]; then
    mkdir -p "$DIR/_build/schemas"
    cp "$DIR/data/"*.gschema.xml "$DIR/_build/schemas/" 2>/dev/null || true
    glib-compile-schemas "$DIR/_build/schemas"
fi

export GSETTINGS_SCHEMA_DIR="$DIR/_build/schemas"
export LD_LIBRARY_PATH="$DIR/_build/libbrasero-media:$DIR/_build/libbrasero-burn:$DIR/_build/libbrasero-utils${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

exec "$DIR/_build/src/neso" "$@"
