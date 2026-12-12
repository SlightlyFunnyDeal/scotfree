#!/bin/sh
# Installs the APK at $1 on the one running emulator or device, starts it,
# and fails if within 30 s it has crashed, is gone or is no longer in front,
# as when the planner could not start; the screen and the log it leaves in
# target/android/ say what it came to.
set -eu
apk=$1
app=io.github.slightlyfunnydeal.scotfree
out=$(dirname "$0")/../target/android
mkdir -p "$out"

adb install -r "$apk"
adb logcat -c
adb shell am start -W -n "$app/android.app.NativeActivity"
sleep 30
adb exec-out screencap -p > "$out/smoke.png"
adb logcat -d > "$out/smoke.log"

if ! adb shell pidof "$app" > /dev/null; then
    echo "smoke.sh: $app is not running after 30 s" >&2
    exit 1
fi
if ! adb shell dumpsys activity activities | grep -q "topResumedActivity=.*$app/"; then
    echo "smoke.sh: $app is not in front after 30 s" >&2
    exit 1
fi
if grep -E "Fatal signal|FATAL EXCEPTION|panicked at" "$out/smoke.log"; then
    echo "smoke.sh: the log holds a crash" >&2
    exit 1
fi
echo "smoke.sh: $app is up after 30 s"
