#!/bin/bash
# Library scan robustness E2E.
#
# Runs the real binary with an isolated working directory, database, library,
# and port, then asserts on the scan log:
#   1. full scan survives a symlink cycle, a broken symlink, and a non-UTF8 name
#   2. delete protection keeps indexed tracks when the library looks empty
#   3. restoring the library reports no changes (nothing was deleted)

set -u
export RUST_LOG=info

PASS=0
FAIL=0
PORT=3013
BASE_URL="http://127.0.0.1:${PORT}"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK_DIR=$(mktemp -d "${TMPDIR:-/tmp}/funkstrom-scan-e2e.XXXXXX")
LIBRARY="$WORK_DIR/library"
BACKUP="$WORK_DIR/backup"
CONFIG="$WORK_DIR/config.toml"
LOG="$WORK_DIR/server.log"
PID=""

cleanup() {
    stop_server
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

check() {
    local description="$1"
    local command="$2"
    if eval "$command"; then
        echo "  ✓ PASS ($description)"
        ((PASS++))
    else
        echo "  ✗ FAIL ($description)"
        ((FAIL++))
    fi
}

stop_server() {
    if [ -n "$PID" ]; then
        kill "$PID" 2>/dev/null || true
        wait "$PID" 2>/dev/null || true
        PID=""
    fi
}

start_server() {
    stop_server
    ( cd "$WORK_DIR" && exec "$BIN" --config "$CONFIG" > "$LOG" 2>&1 ) &
    PID=$!
    for _ in $(seq 1 60); do
        if curl -s --max-time 1 "${BASE_URL}/status" > /dev/null 2>&1; then
            return 0
        fi
        sleep 0.5
    done
    echo "  ! server did not come up; log:"
    tail -20 "$LOG"
    return 1
}

if [ -x "$ROOT/target/debug/funkstrom" ]; then
    BIN="$ROOT/target/debug/funkstrom"
elif [ -x "$ROOT/target/release/funkstrom" ]; then
    BIN="$ROOT/target/release/funkstrom"
else
    BIN="$ROOT/target/debug/funkstrom"
    ( cd "$ROOT" && cargo build --quiet ) || exit 1
fi

mkdir -p "$LIBRARY" "$BACKUP"
for index in $(seq 1 10); do
    ln "$ROOT/test_music/song-1.mp3" "$LIBRARY/song-${index}.mp3" 2>/dev/null ||
        cp "$ROOT/test_music/song-1.mp3" "$LIBRARY/song-${index}.mp3"
done
ln -s . "$LIBRARY/loop"
ln -s "$LIBRARY/missing.mp3" "$LIBRARY/broken.mp3"
: > "$LIBRARY/"$'\xff'".mp3"

cat > "$CONFIG" <<EOF
[server]
port = ${PORT}
public_url = "${BASE_URL}"

[library]
music_directory = "${LIBRARY}"
shuffle = false

[stream.stream]
bitrate = 128
format = "mp3"
sample_rate = 44100
channels = 2
enabled = true

[station]
name = "Funkstrom Scan E2E"
description = "Scan robustness"
genre = "Test"
EOF

echo "=== Funkstrom Library Scan E2E ==="
echo

echo "Test 1: full scan tolerates a symlink cycle, broken symlink, and non-UTF8 name"
start_server || exit 1
check "full scan added 10 tracks" "grep -q 'Full scan complete: +10 added' '$LOG'"
check "symlink cycle skipped" "grep -q 'Skipping symlink cycle' '$LOG'"
check "broken symlink reported" "grep -q 'Skipping unreadable entry' '$LOG'"
check "non-UTF8 path reported" "grep -q 'non-UTF8' '$LOG'"
check "server responds after scan" "curl -s --max-time 2 '${BASE_URL}/status' | grep -q 'listeners'"

echo
echo "Test 2: delete protection when the library looks empty"
stop_server
mv "$LIBRARY"/*.mp3 "$BACKUP"/
rm -f "$LIBRARY/loop"
start_server || exit 1
check "deletion phase skipped" "grep -q 'Skipping deletion of 10 tracks' '$LOG'"

echo
echo "Test 3: restoring the library reports no changes"
stop_server
mv "$BACKUP"/* "$LIBRARY"/
start_server || exit 1
check "no library changes detected" "grep -q 'No library changes detected' '$LOG'"

echo
echo "Scan E2E: ${PASS} passed, ${FAIL} failed"
[ "$FAIL" -eq 0 ]
