#!/usr/bin/env bash
set -euo pipefail

DEMO_DIR="$(cd "$(dirname "$0")" && pwd)"
DEPLOY_TARGET="17.0"
APP_DIR="${DEMO_DIR}/build/LuminaFormDemo.app"
BUNDLE_ID="org.lumina.formdemo"
SIM_NAME="${IOS_SIM_DEVICE:-iPhone 18 Pro}"
OUT_LOG="${DEMO_DIR}/build/stdout.log"
ERR_LOG="${DEMO_DIR}/build/stderr.log"

EXTRA_CARGO_ARGS=()
if [[ -n "${LUMINA_ENGINE_PATH:-}" ]]; then
    EXTRA_CARGO_ARGS+=(--config "patch.crates-io.lumina-engine.path=\"${LUMINA_ENGINE_PATH}\"")
fi

echo "Building lumina-form-demo-ios for aarch64-apple-ios-sim (iOS ${DEPLOY_TARGET}+)..."
IPHONEOS_DEPLOYMENT_TARGET="${DEPLOY_TARGET}" \
    CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow \
    cargo build \
        --manifest-path "${DEMO_DIR}/Cargo.toml" \
        --target aarch64-apple-ios-sim \
        "${EXTRA_CARGO_ARGS[@]}"

BIN_PATH="${DEMO_DIR}/target/aarch64-apple-ios-sim/debug/lumina-form-demo-ios"
rm -rf "${APP_DIR}" "${OUT_LOG}" "${ERR_LOG}"
mkdir -p "${APP_DIR}"
cp "${DEMO_DIR}/Info.plist" "${APP_DIR}/Info.plist"
cp "${BIN_PATH}" "${APP_DIR}/lumina-form-demo-ios"
chmod +x "${APP_DIR}/lumina-form-demo-ios"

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
    UDID="$(xcrun simctl list devices available -j | python3 -c "
import json, sys
name = sys.argv[1]
data = json.load(sys.stdin)
for runtime, devs in sorted(data.get('devices', {}).items(), reverse=True):
    if 'iOS' not in runtime:
        continue
    for d in devs:
        if d.get('isAvailable') and d.get('name') == name:
            print(d['udid'])
            sys.exit(0)
" "${SIM_NAME}")"
    if [[ -z "${UDID}" ]]; then
        echo "No available iOS Simulator named '${SIM_NAME}'" >&2
        exit 1
    fi
    echo "Booting ${SIM_NAME} (${UDID})..."
    xcrun simctl boot "${UDID}"
    xcrun simctl bootstatus "${UDID}" -b
fi

defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool false || true

echo "Installing ${BUNDLE_ID} onto ${UDID}..."
xcrun simctl install "${UDID}" "${APP_DIR}"

echo "Launching ${BUNDLE_ID}..."
xcrun simctl launch \
    --stdout="${OUT_LOG}" \
    --stderr="${ERR_LOG}" \
    --terminate-running-process \
    "${UDID}" "${BUNDLE_ID}"

echo "Logs: ${OUT_LOG} / ${ERR_LOG}"
