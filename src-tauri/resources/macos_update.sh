#!/bin/bash
# replaces the installed app with the downloaded one and opens it. the app starts this right before
# it quits, since it can't replace itself while it runs.
#
# $1  private folder with this script and magnolia-update.zip, deleted at the end
# $2  the installed .app
# $3  process id of the app

set -u

folder="$1"
installed="$2"
app_pid="$3"

exec >>"${TMPDIR:-/tmp}/magnolia-update.log" 2>&1
echo "=== $(date) updating $installed"
trap 'rm -rf "$folder"' EXIT

fail() {
    echo "failed: $1"
    [ -d "$installed" ] && open "$installed"
    exit 1
}

# up to 20 seconds
for _ in $(seq 100); do
    kill -0 "$app_pid" 2>/dev/null || break
    sleep 0.2
done
kill -0 "$app_pid" 2>/dev/null && fail "the app is still running"
[ -d "$installed" ] || fail "the app isn't there anymore"

ditto -x -k "$folder/magnolia-update.zip" "$folder/unpacked" || fail "the zip can't be unpacked"
new="$(find "$folder/unpacked" -maxdepth 2 -name '*.app' -type d -prune | head -n 1)"
[ -n "$new" ] || fail "the zip has no app in it"
# or macos asks whether the app may be opened
xattr -dr com.apple.quarantine "$new" 2>/dev/null

# $1 is the new app and $2 the installed one. the old app is only gone once the new one is in place
read -r -d '' swap <<'SWAP'
rm -rf "$2.new" "$2.old" &&
ditto "$1" "$2.new" &&
mv "$2" "$2.old" &&
{ mv "$2.new" "$2" || { mv "$2.old" "$2"; false; }; } &&
rm -rf "$2.old"
SWAP

if ! /bin/bash -c "$swap" swap "$new" "$installed"; then
    echo "asking for administrator rights"
    osascript - "$swap" "$new" "$installed" <<'ASK' || fail "the app can't be replaced"
on run {swap, newApp, installedApp}
    do shell script "/bin/bash -c " & quoted form of swap & " swap " & quoted form of newApp & " " & quoted form of installedApp with administrator privileges
end run
ASK
fi

echo "done"
open "$installed"
