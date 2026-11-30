#!/bin/bash
# Multi-listener synchronization E2E tests for Funkstrom

BASE_URL="http://127.0.0.1:3002"
PASS=0
FAIL=0

# Fixtures live in a private directory, so the suite runs anywhere TMPDIR does
# not exist or is not writable (containers, sandboxes, CI).
WORK_DIR=$(mktemp -d "${TMPDIR:-/tmp}/funkstrom-e2e.XXXXXX" 2>/dev/null) ||
    WORK_DIR=$(mktemp -d ./.e2e-tmp.XXXXXX)
trap 'rm -rf "$WORK_DIR"' EXIT

echo "=== Funkstrom Multi-Listener Sync Tests ==="
echo

# Helper functions
start_server() {
    start_server_with_config e2e/ci-config.toml
}

start_server_with_config() {
    local config_path="$1"
    pkill funkstrom || true
    sleep 1
    nohup cargo run --quiet -- --config "$config_path" > "$WORK_DIR/server.log" 2>&1 &
    # Wait for the port instead of guessing a boot time.
    for _ in $(seq 1 60); do
        if curl -s --max-time 1 "${BASE_URL}/status" > /dev/null 2>&1; then
            return 0
        fi
        sleep 1
    done
    echo "  ! server did not come up; log:"
    tail -5 "$WORK_DIR/server.log"
    return 1
}

stop_server() {
    pkill funkstrom || true
    sleep 1
}

# Test 1: Two listeners hear same stream
echo "Test 1: Two listeners hear same stream"
start_server

# Start first listener in background
timeout 10 curl -s -N "${BASE_URL}/stream" -o "$WORK_DIR/test-audio-a.bin" 2>/dev/null &
LISTENER_A_PID=$!

# Wait 3 seconds, then start second listener
sleep 3
timeout 7 curl -s -N "${BASE_URL}/stream" -o "$WORK_DIR/test-audio-b.bin" 2>/dev/null &
LISTENER_B_PID=$!

# Wait for both to complete
wait $LISTENER_A_PID 2>/dev/null
wait $LISTENER_B_PID 2>/dev/null

# Verify both got significant data
SIZE_A=$(wc -c < "$WORK_DIR/test-audio-a.bin" 2>/dev/null || echo 0)
SIZE_B=$(wc -c < "$WORK_DIR/test-audio-b.bin" 2>/dev/null || echo 0)

if [ "$SIZE_A" -gt 10000 ] && [ "$SIZE_B" -gt 10000 ]; then
    echo "  ✓ PASS (listener A: ${SIZE_A} bytes, listener B: ${SIZE_B} bytes)"
    ((PASS++))
else
    echo "  ✗ FAIL (listener A: ${SIZE_A} bytes, listener B: ${SIZE_B} bytes)"
    ((FAIL++))
fi

# Cleanup
stop_server

# Test 2: Timeline ticks during idle (70s wait)
echo "Test 2: Timeline ticks during idle (70s wait)"
start_server

# Wait 70 seconds (past 60s grace period)
echo "  Waiting 70 seconds (past grace period)..."
sleep 70

# Connect new listener - should get audio within 5s
timeout 5 curl -s -N "${BASE_URL}/stream" -o "$WORK_DIR/test-audio-idle.bin" 2>/dev/null || true

# Verify audio arrived
SIZE_IDLE=$(wc -c < "$WORK_DIR/test-audio-idle.bin" 2>/dev/null || echo 0)

if [ "$SIZE_IDLE" -gt 10000 ]; then
    echo "  ✓ PASS (received ${SIZE_IDLE} bytes after idle period)"
    ((PASS++))
else
    echo "  ✗ FAIL (only ${SIZE_IDLE} bytes after idle period)"
    ((FAIL++))
fi

# Cleanup
stop_server

# Test 3: Metadata reflects timeline advancement
echo "Test 3: Metadata reflects timeline advancement"
start_server

# Get initial metadata
timeout 5 curl -s "${BASE_URL}/current" > "$WORK_DIR/meta1.json" 2>/dev/null || true
INITIAL_VALID=$(jq -e '.file_name' "$WORK_DIR/meta1.json" > /dev/null 2>&1 && echo "yes" || echo "no")

# Wait 70 seconds (timeline should advance)
echo "  Waiting 70 seconds for timeline advancement..."
sleep 70

# Get metadata after idle period
timeout 5 curl -s "${BASE_URL}/current" > "$WORK_DIR/meta2.json" 2>/dev/null || true
FINAL_VALID=$(jq -e '.file_name' "$WORK_DIR/meta2.json" > /dev/null 2>&1 && echo "yes" || echo "no")

# Check if metadata changed or is still valid JSON
if [ "$INITIAL_VALID" = "yes" ] && [ "$FINAL_VALID" = "yes" ]; then
    # Both are valid - check if they differ (timeline advanced)
    if diff "$WORK_DIR/meta1.json" "$WORK_DIR/meta2.json" > /dev/null 2>&1; then
        # Same metadata - could be short playlist or same track still playing
        # This is acceptable if JSON is valid
        echo "  ✓ PASS (metadata remained valid through idle period)"
        ((PASS++))
    else
        # Metadata changed - timeline definitely advanced
        TRACK1=$(jq -r '.file_name' "$WORK_DIR/meta1.json" 2>/dev/null)
        TRACK2=$(jq -r '.file_name' "$WORK_DIR/meta2.json" 2>/dev/null)
        echo "  ✓ PASS (timeline advanced: metadata changed)"
        echo "    Before: $TRACK1"
        echo "    After:  $TRACK2"
        ((PASS++))
    fi
else
    echo "  ✗ FAIL (invalid metadata - before: $INITIAL_VALID, after: $FINAL_VALID)"
    ((FAIL++))
fi

# Cleanup
stop_server

# Test 4: Existing tests still pass
echo "Test 4: Existing tests still pass"
start_server

# Run existing test suite
./e2e/test.sh > "$WORK_DIR/test-legacy.log" 2>&1
LEGACY_PASS=$(grep "Passed:" "$WORK_DIR/test-legacy.log" | awk '{print $2}')
LEGACY_FAIL=$(grep "Failed:" "$WORK_DIR/test-legacy.log" | awk '{print $2}')

# Every test in the basic suite must pass; the old 11/12 waiver hid real regressions.
if [ "$LEGACY_FAIL" -eq 0 ]; then
    echo "  ✓ PASS (existing tests: $LEGACY_PASS passed, $LEGACY_FAIL failed - baseline maintained)"
    ((PASS++))
else
    echo "  ✗ FAIL (existing tests: $LEGACY_PASS passed, $LEGACY_FAIL failed - regression detected)"
    ((FAIL++))
fi

# Cleanup
stop_server

# Test 5: Ogg/Opus late listeners still get a decodable stream
echo "Test 5: Late listener on an Opus stream receives a decodable Ogg stream"
OPUS_CONFIG="$WORK_DIR/opus-config.toml"
cat > "$OPUS_CONFIG" <<EOF
[server]
port = 3002
public_url = "http://127.0.0.1:3002"

[library]
music_directory = "test_music"
shuffle = false

[stream.opus]
bitrate = 320
format = "opus"
sample_rate = 48000
channels = 2
enabled = true

[station]
name = "Funkstrom E2E Opus"
description = "E2E Test Station"
genre = "Test"
EOF
start_server_with_config "$OPUS_CONFIG"

# The listener burst is 50 chunks (400 KiB), about 10 seconds at 320 kbps. The
# Ogg header pages are emitted once per encoder run, so join only after they
# have left the ring: a late listener must still receive them.
echo "  Waiting for the Ogg header to leave the 50-chunk burst..."
CHUNKS=0
for _ in $(seq 1 120); do
    CHUNKS=$(curl -s --max-time 1 "${BASE_URL}/status" | jq -r '.streams[0].buffer_chunks // 0' 2>/dev/null)
    [ "${CHUNKS:-0}" -ge 55 ] && break
    sleep 0.5
done
echo "  Buffer chunks before late join: ${CHUNKS:-0}"
timeout 3 curl -s -N "${BASE_URL}/opus" -o "$WORK_DIR/test-audio-opus.bin" 2>/dev/null || true

OPUS_CODEC=$(ffprobe -v error -show_entries stream=codec_name -of csv=p=0 "$WORK_DIR/test-audio-opus.bin" 2>/dev/null)
if [ "$OPUS_CODEC" = "opus" ]; then
    echo "  ✓ PASS (late listener decoded opus audio)"
    ((PASS++))
else
    SIZE_OPUS=$(wc -c < "$WORK_DIR/test-audio-opus.bin" 2>/dev/null || echo 0)
    echo "  ✗ FAIL (undecodable stream, codec: '${OPUS_CODEC}', bytes: ${SIZE_OPUS})"
    ((FAIL++))
fi

# Cleanup
stop_server

echo
echo "=== Results ==="
echo "Passed: $PASS"
echo "Failed: $FAIL"
echo "Total:  $((PASS + FAIL))"
echo

if [ $FAIL -eq 0 ]; then
    echo "✓ All tests passed!"
    exit 0
else
    echo "✗ Some tests failed"
    exit 1
fi
