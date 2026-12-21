#!/usr/bin/env bash
set -euo pipefail

# Builds and launches `form_demo_ios` on an iOS Simulator, verifies iOS system
# font loading in the startup log, and runs the 11-check XCUITest interactive
# touch/scroll/soft-keyboard suite. Shuts down the simulator on exit unless
# `KEEP_SIM_BOOTED=1` is set.

DEMO_DIR="$(cd "$(dirname "$0")" && pwd)"
OUT_LOG="${DEMO_DIR}/build/stdout.log"
DERIVED_DATA="${DEMO_DIR}/build/DerivedData"
SHOTS_DIR="${DEMO_DIR}/build/uitest_shots"

cleanup() {
    if [[ "${KEEP_SIM_BOOTED:-0}" != "1" ]]; then
        xcrun simctl shutdown all >/dev/null 2>&1 || true
    fi
}
trap cleanup EXIT

"${DEMO_DIR}/run_sim.sh"

UDID="$(xcrun simctl list devices booted -j | python3 -c '
import json, sys
data = json.load(sys.stdin)
for devs in data.get("devices", {}).values():
    for d in devs:
        if d.get("state") == "Booted":
            print(d["udid"])
            sys.exit(0)
')"

if [[ -z "${UDID}" ]]; then
    echo "error: no booted iOS Simulator found after run_sim.sh" >&2
    exit 1
fi

# Give startup a moment to flush the font-load log line.
for _ in $(seq 1 30); do
    if [[ -f "${OUT_LOG}" ]] && rg -q 'Loaded iOS system fonts faces=[1-9]' "${OUT_LOG}"; then
        break
    fi
    sleep 0.2
done

if ! rg -q 'Loaded iOS system fonts faces=[1-9]' "${OUT_LOG}"; then
    echo "error: expected non-zero iOS system font faces in ${OUT_LOG}" >&2
    cat "${OUT_LOG}" >&2 || true
    exit 1
fi
rg 'Loaded iOS system fonts' "${OUT_LOG}"

rm -rf "${SHOTS_DIR}"
mkdir -p "${SHOTS_DIR}"

echo "Running FormDemoUITests against Simulator ${UDID}..."
TEST_RUNNER_LUMINA_UITEST_SCREENSHOT_DIR="${SHOTS_DIR}" \
    xcodebuild test \
        -project "${DEMO_DIR}/uitests/LuminaIosUITests.xcodeproj" \
        -scheme FormDemoUITests \
        -destination "id=${UDID}" \
        -derivedDataPath "${DERIVED_DATA}" \
        CODE_SIGNING_ALLOWED=NO

echo "Screenshots saved to ${SHOTS_DIR}"
