#!/bin/bash
# Build the DMG and both NSH update archives from the same universal app.
set -euo pipefail
# Use Apple tools even if the runner prepends GNU coreutils to PATH.
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 022

die() { echo "macOS release: $*" >&2; exit 1; }
adhoc=false
if [[ ${1:-} == --ad-hoc ]]; then adhoc=true; shift; fi
[[ $# == 2 ]] || die "usage: $0 [--ad-hoc] INPUT.app NEW_OUTPUT_DIRECTORY"
source_app=$1
out=$2
[[ ! -e "$out" ]] || die "Output already exists: $out"
info="$source_app/Contents/Info.plist"
[[ $(plutil -extract CFBundleIdentifier raw "$info") == com.projectlauncher.app ]] || die "Wrong app"
version=$(plutil -extract CFBundleShortVersionString raw "$info")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "Invalid version"
[[ "$version" == "${VERSION:-$version}" ]] || die "Unexpected version: $version"
[[ -s "$source_app/Contents/Resources/AppIcon.icns" ]] || die "Missing app icon"
architectures=$(lipo -archs "$source_app/Contents/MacOS/ProjectLauncher")
for arch in arm64 x86_64; do
    [[ " $architectures " == *" $arch "* ]] || die "Missing $arch binary"
done
codesign --verify --deep --strict "$source_app"

work=$(mktemp -d "${TMPDIR:-/tmp}/project-launcher.XXXXXXXX")
keychain=
cleanup() {
    if [[ -n "$keychain" ]]; then
        security delete-keychain "$keychain" >/dev/null 2>&1 || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

# An existing Developer ID in the user's keychain also works without a P12.
prepare_signing() {
    umask 077
    local p12=${APPLE_CERTIFICATE_PATH:-} password identities
    if [[ -n ${APPLE_CERTIFICATE_BASE64:-} ]]; then
        p12="$work/signing.p12"
        printf '%s' "$APPLE_CERTIFICATE_BASE64" | base64 -D > "$p12"
        unset APPLE_CERTIFICATE_BASE64
    fi
    if [[ -n "$p12" ]]; then
        : "${APPLE_CERTIFICATE_PASSWORD:?Missing signing certificate password}"
        keychain="$work/signing.keychain-db"
        password=$(openssl rand -hex 32)
        # Put this key first when the same identity exists in a locked login
        # keychain (e.g. SSH). Deleting it removes only this temporary entry.
        local search=() entry
        while IFS= read -r entry; do
            [[ -z "$entry" ]] || search+=("$entry")
        done < <(security list-keychains -d user | sed -E 's/^[[:space:]]*"//;s/"[[:space:]]*$//')
        security create-keychain -p "$password" "$keychain"
        if (( ${#search[@]} )); then
            security list-keychains -d user -s "$keychain" "${search[@]}"
        fi
        security set-keychain-settings -lut 7200 "$keychain"
        security unlock-keychain -p "$password" "$keychain"
        security import "$p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
        unset APPLE_CERTIFICATE_PASSWORD
        if [[ -n ${APPLE_INTERMEDIATE_PATH:-} ]]; then
            security import "$APPLE_INTERMEDIATE_PATH" -k "$keychain"
        fi
        security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
        security unlock-keychain -p "$password" "$keychain"
        identities=$(security find-identity -v -p codesigning "$keychain")
        sign_args+=(--keychain "$keychain")
    else
        identities=$(security find-identity -v -p codesigning)
    fi
    identity=$(awk -v id="${APPLE_SIGNING_IDENTITY:-}" '/"Developer ID Application: / && (!id || $2 == id) {print $2}' <<< "$identities")
    [[ "$identity" =~ ^[0-9A-Fa-f]{40}$ ]] || die "Select one valid Developer ID Application identity with APPLE_SIGNING_IDENTITY (SHA-1)"
    sign_args+=(--sign "$identity" --timestamp)
    if [[ -n ${APPLE_API_KEY_BASE64:-} ]]; then
        APPLE_API_KEY_PATH="$work/AuthKey.p8"
        printf '%s' "$APPLE_API_KEY_BASE64" | base64 -D > "$APPLE_API_KEY_PATH"
        unset APPLE_API_KEY_BASE64
    fi
    if [[ -n ${APPLE_API_KEY_PATH:-} ]]; then
        auth=(--key "$APPLE_API_KEY_PATH" --key-id "${APPLE_API_KEY:?Missing key ID}" --issuer "${APPLE_API_ISSUER:?Missing issuer ID}")
    else
        auth=(--keychain-profile "${NOTARY_PROFILE:?Missing notarytool profile or team API key}")
    fi
    # Ticket, app resources, and DMG must also be readable by other Mac users.
    umask 022
}

notarize() {
    local payload=$1 item=$2 id status attempt
    echo "Submitting $(basename "$payload") to the Apple notary service"
    xcrun notarytool submit "$payload" "${auth[@]}" --output-format json > "$work/submission.json"
    id=$(plutil -extract id raw "$work/submission.json")
    echo "Apple submission $id"
    if ! xcrun notarytool wait "$id" "${auth[@]}" --timeout 45m --output-format json > "$work/result.json"; then
        xcrun notarytool log "$id" "${auth[@]}" >&2 || true
        die "Apple request failed or timed out: $id"
    fi
    status=$(plutil -extract status raw "$work/result.json")
    if [[ "$status" != Accepted ]]; then
        xcrun notarytool log "$id" "${auth[@]}" >&2 || true
        die "Apple returned $status for $id"
    fi
    echo "Accepted: $id"
    for attempt in 1 2 3; do
        if xcrun stapler staple "$item"; then break; fi
        sleep $((attempt * 5))
    done
    xcrun stapler validate "$item"
}

name="Project Launcher.app"
app="$work/image/$name"
prefix="Project-Launcher-$version-macos"
assets="$work/assets"
dmg="$assets/$prefix-universal.dmg"
mkdir "$work/image" "$assets"
ditto "$source_app" "$app"
if "$adhoc"; then
    echo 'Test packages only. No Apple notarization requested.'
else
    sign_args=()
    prepare_signing
    codesign --force --options runtime "${sign_args[@]}" "$app"
    codesign --verify --strict --deep --all-architectures "$app"
    ditto -c -k --keepParent "$app" "$work/Project-Launcher-$version.zip"
    notarize "$work/Project-Launcher-$version.zip" "$app"
    spctl --assess --type execute --verbose=2 "$app"
fi

ln -s /Applications "$work/image/Applications"
hdiutil create -volname "Project Launcher" -srcfolder "$work/image" -fs HFS+ -format UDZO "$dmg"
if ! "$adhoc"; then
    codesign "${sign_args[@]}" --identifier com.projectlauncher.app.dmg "$dmg"
    codesign --verify --strict "$dmg"
    notarize "$dmg" "$dmg"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
fi

# NSH's original tarballs were created before stapling. Keep the ticket in both.
archive="$assets/$prefix-aarch64.tar.gz"
COPYFILE_DISABLE=1 tar -czf "$archive" -C "$work/image" "$name"
mkdir "$work/check"
tar -xzf "$archive" -C "$work/check"
codesign --verify --deep --strict --all-architectures "$work/check/$name"
if ! "$adhoc"; then xcrun stapler validate "$work/check/$name"; fi
cp "$archive" "$assets/$prefix-x86_64.tar.gz"
mkdir -p "$(dirname "$out")"
mkdir "$out"
ditto "$app" "$out/$name"
ditto "$assets" "$out/assets"
echo "Created $out/$name and $out/assets"
