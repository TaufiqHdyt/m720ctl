#!/bin/bash
# Build, sign, and install m720ctl as a launchd login agent.
#
# Signing: by default the binary is ad-hoc signed. macOS ties an ad-hoc
# binary's event-posting grant to its exact hash, so a
# *changed* binary needs re-granting. To keep the grant across rebuilds, sign
# with a real identity from your keychain (an Apple Development cert or a
# self-signed code-signing cert):
#   M720CTL_SIGN_IDENTITY="Apple Development: you@example.com" ./dist/install.sh
set -euo pipefail

LABEL=com.user.m720ctl
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN_DIR="$HOME/.local/bin"
BIN="$BIN_DIR/m720ctl"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
LOG="$HOME/Library/Logs/m720ctl.log"
DOMAIN="gui/$(id -u)"
IDENTITY="${M720CTL_SIGN_IDENTITY:--}"

[[ "$(uname -s)/$(uname -m)" == "Darwin/arm64" ]] || { echo "Apple Silicon macOS only" >&2; exit 1; }

echo "==> Building"
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "==> Signing (identity: $IDENTITY)"
STAGED="$ROOT/target/release/m720ctl.signed"
cp "$ROOT/target/release/m720ctl" "$STAGED"
codesign --sign "$IDENTITY" --force --identifier "$LABEL" "$STAGED"

mkdir -p "$BIN_DIR" "$(dirname "$PLIST")" "$(dirname "$LOG")"
PLIST_STAGED="$(mktemp "${PLIST}.XXXXXX")"
trap 'rm -f "$PLIST_STAGED"' EXIT
cp "$ROOT/dist/$LABEL.plist" "$PLIST_STAGED"
plutil -replace Program -string "$BIN" "$PLIST_STAGED"
plutil -replace StandardOutPath -string "$LOG" "$PLIST_STAGED"
plutil -replace StandardErrorPath -string "$LOG" "$PLIST_STAGED"
plutil -lint -s "$PLIST_STAGED"

if launchctl print "$DOMAIN/$LABEL" >/dev/null 2>&1; then
    echo "==> Stopping running agent"
    launchctl bootout "$DOMAIN/$LABEL" 2>/dev/null || launchctl unload "$PLIST" 2>/dev/null || true
fi

CHANGED=1
if [[ -f "$BIN" ]] && cmp -s "$STAGED" "$BIN"; then
    CHANGED=0
    echo "==> Binary unchanged, keeping the installed copy"
else
    echo "==> Installing $BIN"
    # Replace (not overwrite in place) so the kernel's signature cache sees a new file.
    rm -f "$BIN"
    cp "$STAGED" "$BIN"
fi

echo "==> Installing $PLIST"
mv -f "$PLIST_STAGED" "$PLIST"

echo "==> Loading agent"
launchctl bootstrap "$DOMAIN" "$PLIST" 2>/dev/null || launchctl load -w "$PLIST"

cat <<MSG

Installed. Logs: $LOG
MSG
IFS=. read -r major minor _ <<< "$(sw_vers -productVersion)"
echo "If the agent needs access, open System Settings -> Privacy & Security."
if (( major > 27 || (major == 27 && minor >= 3) )); then
    cat <<MSG
Under System & App Protection Override, click + and select m720ctl.
Look under Recently Requested or use Choose App and press Command-Shift-G
to enter $BIN.
Choose Apps limits control to specific apps and may prevent global remapping.
Only approve system-wide control if you trust this build and need that access.
MSG
elif (( major == 27 )); then
    echo "Under Device Control and Data Access, enable m720ctl ($BIN)."
else
    echo "Under Accessibility, enable m720ctl ($BIN)."
fi
cat <<MSG
The agent retries automatically. Check the log for "event tap active".
If an ad-hoc rebuild lost access, remove the stale entry and add it again.
Input Monitoring is for --watch. No Full Disk Access is needed.
MSG
if [[ $CHANGED == 1 ]]; then
    # The historical deep link is best effort. The pane name above is the
    # fallback if Settings opens at the top level or in a different pane.
    open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility" ||
        open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension" || true
fi
echo "Status: launchctl print $DOMAIN/$LABEL"
