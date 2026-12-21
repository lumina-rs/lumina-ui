#!/usr/bin/env python3
"""Automated behavioral & adversarial touch/IME test suite for form_demo_android.

Drives `org.lumina.formdemo` on an Android emulator (or connected device) via
`adb` and verifies OS-level IME visibility (`dumpsys input_method`), window
focus/ANR health (`dumpsys window`), real Gboard key taps, Back dismissal,
background/resume lifecycle, and negative touch-scroll invariants (ensuring
scrolling over a text field never focuses it or pops up the soft keyboard).

Usage:
    python3 scripts/android_emu_test.py [--serial emulator-5554] [--apk path/to.apk]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

PACKAGE = "org.lumina.formdemo"
ACTIVITY = f"{PACKAGE}/android.app.NativeActivity"


@dataclass
class DeviceState:
    input_shown: bool
    served_view: str
    current_focus: str
    pid: str


def run_adb(serial: str, *args: str, check: bool = True) -> str:
    cmd = ["adb", "-s", serial, *args]
    res = subprocess.run(cmd, capture_output=True, text=True)
    if check and res.returncode != 0:
        raise RuntimeError(f"adb {' '.join(args)} failed ({res.returncode}): {res.stderr.strip()}")
    return res.stdout


def pick_serial(explicit: str | None) -> str:
    if explicit:
        return explicit
    out = subprocess.run(["adb", "devices"], capture_output=True, text=True, check=True).stdout
    devices = [
        line.split()[0]
        for line in out.splitlines()[1:]
        if line.strip() and "\tdevice" in line
    ]
    if not devices:
        raise SystemExit(
            "No online Android device/emulator found. Start one with `android emulator start medium_phone`."
        )
    for dev in devices:
        if dev.startswith("emulator-"):
            return dev
    return devices[0]


def screen_size(serial: str) -> tuple[int, int]:
    out = run_adb(serial, "shell", "wm", "size")
    m = re.search(r"Physical size:\s*(\d+)x(\d+)", out)
    if not m:
        raise RuntimeError(f"could not parse wm size: {out!r}")
    return int(m.group(1)), int(m.group(2))


def query_state(serial: str) -> DeviceState:
    ime_out = run_adb(serial, "shell", "dumpsys", "input_method")
    win_out = run_adb(serial, "shell", "dumpsys", "window")
    shown_m = re.search(r"mInputShown=(\w+)", ime_out)
    view_m = re.search(r"(?m)^\s+mServedView=([^\n]+)", ime_out)
    focus_m = re.search(r"mCurrentFocus=([^\n]+)", win_out)
    pid = run_adb(serial, "shell", "pidof", PACKAGE, check=False).strip()
    return DeviceState(
        input_shown=(shown_m.group(1) == "true") if shown_m else False,
        served_view=view_m.group(1).strip() if view_m else "",
        current_focus=focus_m.group(1).strip() if focus_m else "",
        pid=pid,
    )


def assert_healthy_foreground(state: DeviceState, step: str) -> None:
    if "Application Not Responding" in state.current_focus:
        raise AssertionError(f"[{step}] ANR dialog shown: {state.current_focus}")
    if ACTIVITY not in state.current_focus:
        raise AssertionError(f"[{step}] app lost foreground focus: {state.current_focus}")
    if not state.pid:
        raise AssertionError(f"[{step}] {PACKAGE} process is not running")


def wait_for_first_frame(serial: str, timeout_s: float = 45.0) -> None:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        logs = run_adb(serial, "logcat", "-d", "-s", "LuminaFormDemo:I", check=False)
        if "Creating glyph atlas" in logs:
            time.sleep(1.5)
            return
        time.sleep(0.5)
    raise RuntimeError(f"timed out after {timeout_s}s waiting for first frame in logcat")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", help="adb device serial (defaults to first running emulator)")
    parser.add_argument("--apk", type=Path, help="APK path to install before running")
    args = parser.parse_args()

    serial = pick_serial(args.serial)
    w, h = screen_size(serial)
    # Fractional coordinates matching form_demo on portrait phone screens
    # (1080x2400 reference: header=200,150; Name=540,540; Notes=540,1250; ReadOnly=540,1590).
    pt = lambda fx, fy: (str(int(w * fx)), str(int(h * fy)))
    blank_header = pt(0.18, 0.062)
    name_field = pt(0.50, 0.225)
    notes_field = pt(0.50, 0.520)
    readonly_field = pt(0.50, 0.662)
    # Typical Gboard 'g'/'h' key center near bottom third of screen.
    gboard_key = pt(0.50, 0.78)

    if args.apk:
        print(f"Installing {args.apk} on {serial}...")
        run_adb(serial, "install", "-r", str(args.apk))

    run_adb(serial, "shell", "am", "force-stop", PACKAGE)
    run_adb(serial, "logcat", "-c")
    run_adb(serial, "shell", "am", "start", "-W", "-n", ACTIVITY)
    wait_for_first_frame(serial)

    results: list[tuple[str, bool, str]] = []

    def check(name: str, fn) -> None:
        try:
            detail = fn()
            results.append((name, True, detail))
            print(f"  PASS  {name}: {detail}")
        except AssertionError as exc:
            results.append((name, False, str(exc)))
            print(f"  FAIL  {name}: {exc}")

    initial_pid = query_state(serial).pid

    def t_initial_idle() -> str:
        st = query_state(serial)
        assert_healthy_foreground(st, "initial_idle")
        assert not st.input_shown, f"expected mInputShown=false at launch, got true ({st.served_view})"
        return f"pid={st.pid} mInputShown=false"

    def t_tap_blank_header() -> str:
        run_adb(serial, "shell", "input", "tap", *blank_header)
        time.sleep(0.8)
        st = query_state(serial)
        assert_healthy_foreground(st, "tap_blank_header")
        assert not st.input_shown, f"blank header tap opened keyboard ({st.served_view})"
        return "mInputShown=false"

    def t_swipe_scroll_over_name() -> str:
        x1, y1 = name_field
        x2, y2 = pt(0.50, 0.08)
        run_adb(serial, "shell", "input", "swipe", x1, y1, x2, y2, "300")
        time.sleep(1.0)
        st = query_state(serial)
        assert_healthy_foreground(st, "swipe_scroll_over_name")
        if st.input_shown:
            run_adb(serial, "shell", "input", "keyevent", "KEYCODE_BACK")
            time.sleep(0.6)
            raise AssertionError(
                f"swipe-scroll starting on Name popped up keyboard (served={st.served_view})"
            )
        # Scroll back to top cleanly before next step.
        run_adb(serial, "shell", "input", "swipe", *pt(0.50, 0.16), *pt(0.50, 0.50), "300")
        time.sleep(0.8)
        return "mInputShown=false after scroll starting on Name"

    def t_tap_name_opens_keyboard() -> str:
        run_adb(serial, "shell", "input", "tap", *name_field)
        time.sleep(1.0)
        st = query_state(serial)
        assert_healthy_foreground(st, "tap_name_opens_keyboard")
        assert st.input_shown, f"clean tap on Name did not open keyboard (served={st.served_view})"
        assert "TextInputView" in st.served_view, f"expected TextInputView served, got {st.served_view}"
        return "mInputShown=true, TextInputView served"

    def t_gboard_key_tap() -> str:
        run_adb(serial, "shell", "input", "tap", *gboard_key)
        time.sleep(0.5)
        run_adb(serial, "shell", "input", "keyevent", "KEYCODE_DEL")
        time.sleep(0.5)
        st = query_state(serial)
        assert_healthy_foreground(st, "gboard_key_tap")
        assert st.input_shown, "keyboard unexpectedly closed after Gboard key tap"
        return "Gboard key tap + backspace stayed responsive"

    def t_back_dismisses_keyboard() -> str:
        run_adb(serial, "shell", "input", "keyevent", "KEYCODE_BACK")
        time.sleep(0.8)
        st = query_state(serial)
        assert_healthy_foreground(st, "back_dismisses_keyboard")
        assert not st.input_shown, "KEYCODE_BACK did not dismiss keyboard"
        return "mInputShown=false, app remained foreground"

    def t_swipe_scroll_over_notes_after_back() -> str:
        x1, y1 = notes_field
        x2, y2 = pt(0.50, 0.34)
        run_adb(serial, "shell", "input", "swipe", x1, y1, x2, y2, "300")
        time.sleep(1.0)
        st = query_state(serial)
        assert_healthy_foreground(st, "swipe_scroll_over_notes_after_back")
        if st.input_shown:
            run_adb(serial, "shell", "input", "keyevent", "KEYCODE_BACK")
            time.sleep(0.6)
            raise AssertionError(
                f"swipe-scroll starting on Notes re-opened keyboard (served={st.served_view})"
            )
        run_adb(serial, "shell", "input", "swipe", *pt(0.50, 0.16), *pt(0.50, 0.55), "300")
        time.sleep(0.8)
        return "mInputShown=false after scroll starting on Notes"

    def t_clean_tap_resummons_keyboard() -> str:
        run_adb(serial, "shell", "input", "tap", *name_field)
        time.sleep(1.0)
        st = query_state(serial)
        assert_healthy_foreground(st, "clean_tap_resummons_keyboard")
        assert st.input_shown, "clean tap on already-focused Name did not re-summon keyboard"
        return "mInputShown=true on re-tap"

    def t_tap_outside_blurs() -> str:
        run_adb(serial, "shell", "input", "tap", *blank_header)
        time.sleep(1.0)
        st = query_state(serial)
        assert_healthy_foreground(st, "tap_outside_blurs")
        assert not st.input_shown, f"tap outside did not dismiss keyboard (served={st.served_view})"
        return "mInputShown=false after tap outside"

    def t_tap_readonly() -> str:
        run_adb(serial, "shell", "input", "tap", *readonly_field)
        time.sleep(0.8)
        st = query_state(serial)
        assert_healthy_foreground(st, "tap_readonly")
        assert not st.input_shown, f"tapping read-only field opened keyboard ({st.served_view})"
        return "mInputShown=false on read-only field"

    def t_background_and_resume() -> str:
        run_adb(serial, "shell", "input", "keyevent", "KEYCODE_HOME")
        time.sleep(1.0)
        run_adb(serial, "shell", "am", "start", "-W", "-n", ACTIVITY)
        time.sleep(1.5)
        st = query_state(serial)
        assert_healthy_foreground(st, "background_and_resume")
        assert st.pid == initial_pid, f"expected same PID {initial_pid}, relaunched as {st.pid}"
        assert not st.input_shown, "keyboard unexpectedly opened on resume"
        return f"resumed cleanly on same pid={st.pid}"

    print(f"Running Android emulator behavioral suite on {serial} ({w}x{h}):")
    check("1. initial_idle", t_initial_idle)
    check("2. tap_blank_header", t_tap_blank_header)
    check("3. swipe_scroll_over_name_no_keyboard", t_swipe_scroll_over_name)
    check("4. tap_name_opens_keyboard", t_tap_name_opens_keyboard)
    check("5. gboard_key_tap", t_gboard_key_tap)
    check("6. back_dismisses_keyboard_stays_in_app", t_back_dismisses_keyboard)
    check("7. swipe_scroll_over_notes_after_back", t_swipe_scroll_over_notes_after_back)
    check("8. clean_tap_resummons_keyboard", t_clean_tap_resummons_keyboard)
    check("9. tap_outside_blurs", t_tap_outside_blurs)
    check("10. tap_readonly_no_keyboard", t_tap_readonly)
    check("11. background_and_resume", t_background_and_resume)

    passed = sum(1 for _, ok, _ in results if ok)
    failed = len(results) - passed
    print(f"\nSummary: {passed}/{len(results)} passed, {failed} failed")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
