#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

INSTALL_APP=false
for arg in "$@"; do
    case "$arg" in
        --install)
            INSTALL_APP=true
            ;;
        -h|--help)
            echo "Usage: $0 [--install]"
            echo "  --install   Copy dist/AgyTokenMonitor.app to /Applications/AgyTokenMonitor.app"
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            exit 1
            ;;
    esac
done

APP_NAME="AgyTokenMonitor"
BUNDLE_DIR="${PROJECT_ROOT}/dist/${APP_NAME}.app"
CONTENTS_DIR="${BUNDLE_DIR}/Contents"
MACOS_DIR="${CONTENTS_DIR}/MacOS"
RESOURCES_DIR="${CONTENTS_DIR}/Resources"
INFO_PLIST="${PROJECT_ROOT}/Resources/Info.plist"
ICON_ICNS="${PROJECT_ROOT}/Resources/AppIcon.icns"

cd "${PROJECT_ROOT}"

if [[ ! -f "${ICON_ICNS}" ]]; then
    echo "AppIcon.icns not found, generating via scripts/generate_icon.swift..."
    swift "${SCRIPT_DIR}/generate_icon.swift" "${ICON_ICNS}"
fi

echo "Building ${APP_NAME} (release)..."
swift build -c release

BIN_DIR="$(swift build -c release --show-bin-path)"
RELEASE_BIN="${BIN_DIR}/${APP_NAME}"

if [[ ! -x "${RELEASE_BIN}" ]]; then
    echo "Error: release binary not found at ${RELEASE_BIN}" >&2
    exit 1
fi

echo "Assembling ${BUNDLE_DIR}..."
rm -rf "${BUNDLE_DIR}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

cp "${RELEASE_BIN}" "${MACOS_DIR}/${APP_NAME}"
cp "${INFO_PLIST}" "${CONTENTS_DIR}/Info.plist"
cp "${ICON_ICNS}" "${RESOURCES_DIR}/AppIcon.icns"

echo "Stripping debug symbols..."
strip -x "${MACOS_DIR}/${APP_NAME}"

echo "Ad-hoc signing app bundle..."
codesign --force --deep --sign - "${BUNDLE_DIR}"

BIN_BYTES="$(stat -f%z "${MACOS_DIR}/${APP_NAME}")"
BIN_HUMAN="$(ls -lh "${MACOS_DIR}/${APP_NAME}" | awk '{print $5}')"
BUNDLE_HUMAN="$(du -sh "${BUNDLE_DIR}" | awk '{print $1}')"

echo "Build complete:"
echo "  Binary: ${MACOS_DIR}/${APP_NAME} (${BIN_HUMAN}, ${BIN_BYTES} bytes)"
echo "  Bundle: ${BUNDLE_DIR} (${BUNDLE_HUMAN})"

if [[ "${INSTALL_APP}" == "true" ]]; then
    TARGET_APP="/Applications/${APP_NAME}.app"
    echo "Installing to ${TARGET_APP}..."
    rm -rf "${TARGET_APP}"
    cp -R "${BUNDLE_DIR}" "${TARGET_APP}"
    echo "Installed: ${TARGET_APP}"
fi
