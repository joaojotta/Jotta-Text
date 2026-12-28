#!/usr/bin/env python3
"""Capture real X11 windows and compare Rust's chrome to the v0.7.2 workbench."""

import argparse
import ctypes as C
import json
import os
import re
import shutil
import shlex
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import uuid
from urllib.request import urlopen
from PIL import ImageGrab

ROOT = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument(
    "--binary", type=Path, default=ROOT / "dist/rust-target/release/jotta-text"
)
parser.add_argument("--flatpak-build", type=Path)
parser.add_argument("--exercise-preview", action="store_true", help="Check Web Preview startup, unsaved buffers, undo and stop")
parser.add_argument("--exercise-project-search", action="store_true", help="Check Search Project rail, unopened files, selections and unsaved buffers")
parser.add_argument("--exercise-editing", action="store_true", help="Check formatter, themed Find/Replace, highlights and undo")
parser.add_argument(
    "--exercise-zoom",
    action="store_true",
    help="Check editor-only keyboard/wheel zoom and unchanged interface geometry",
)
parser.add_argument(
    "--exercise-warnings",
    action="store_true",
    help="Check tab warnings and recovery after quitting with unsaved edits",
)
parser.add_argument(
    "--exercise-preferences",
    action="store_true",
    help="Check dragging, resizing, theme colors and editor display toggles",
)
parser.add_argument(
    "--exercise-fonts",
    action="store_true",
    help="Select a font from an isolated user-font directory and verify persistence",
)
parser.add_argument(
    "--reference-build",
    type=Path,
    help="Legacy full-editor Flatpak build (the v0.7.2 Lua UI)",
)
options = parser.parse_args()
destination = ROOT / "dist/visual-parity"
destination.mkdir(parents=True, exist_ok=True)
X = C.CDLL("libX11.so.6")
Window = C.c_ulong
X.XOpenDisplay.argtypes = [C.c_char_p]
X.XOpenDisplay.restype = C.c_void_p
ERROR_HANDLER = C.CFUNCTYPE(C.c_int, C.c_void_p, C.c_void_p)
ignore_stale_window = ERROR_HANDLER(lambda display, error: 0)
X.XSetErrorHandler.argtypes = [ERROR_HANDLER]
X.XSetErrorHandler(ignore_stale_window)
display = X.XOpenDisplay(None)
assert display, (
    "An X11 display is required. Run this test with xvfb-run on headless systems."
)
X.XDefaultRootWindow.argtypes = [C.c_void_p]
X.XDefaultRootWindow.restype = Window
root = X.XDefaultRootWindow(display)
X.XQueryTree.argtypes = [
    C.c_void_p,
    Window,
    C.POINTER(Window),
    C.POINTER(Window),
    C.POINTER(C.POINTER(Window)),
    C.POINTER(C.c_uint),
]
X.XFetchName.argtypes = [C.c_void_p, Window, C.POINTER(C.c_char_p)]
X.XFree.argtypes = [C.c_void_p]
X.XMoveResizeWindow.argtypes = [
    C.c_void_p,
    Window,
    C.c_int,
    C.c_int,
    C.c_uint,
    C.c_uint,
]
X.XRaiseWindow.argtypes = [C.c_void_p, Window]
X.XSetInputFocus.argtypes = [C.c_void_p, Window, C.c_int, C.c_ulong]
X.XSync.argtypes = [C.c_void_p, C.c_int]
X.XTranslateCoordinates.argtypes = [
    C.c_void_p,
    Window,
    Window,
    C.c_int,
    C.c_int,
    C.POINTER(C.c_int),
    C.POINTER(C.c_int),
    C.POINTER(Window),
]
X.XKeysymToKeycode.argtypes = [C.c_void_p, C.c_ulong]
X.XKeysymToKeycode.restype = C.c_uint
X.XKeycodeToKeysym.argtypes = [C.c_void_p, C.c_uint, C.c_int]
X.XKeycodeToKeysym.restype = C.c_ulong


class KeyEvent(C.Structure):
    _fields_ = [
        ("type", C.c_int),
        ("serial", C.c_ulong),
        ("send_event", C.c_int),
        ("display", C.c_void_p),
        ("window", Window),
        ("root", Window),
        ("subwindow", Window),
        ("time", C.c_ulong),
        ("x", C.c_int),
        ("y", C.c_int),
        ("x_root", C.c_int),
        ("y_root", C.c_int),
        ("state", C.c_uint),
        ("keycode", C.c_uint),
        ("same_screen", C.c_int),
    ]


class Event(C.Union):
    _fields_ = [("key", KeyEvent), ("pad", C.c_long * 24)]


X.XSendEvent.argtypes = [C.c_void_p, Window, C.c_int, C.c_long, C.POINTER(Event)]


def find_window(window, token):
    title = C.c_char_p()
    if X.XFetchName(display, window, C.byref(title)) and title.value:
        name = title.value.decode(errors="replace")
        X.XFree(title)
        if token in name:
            return window
    parent, ancestor = Window(), Window()
    children = C.POINTER(Window)()
    count = C.c_uint()
    if X.XQueryTree(
        display,
        window,
        C.byref(ancestor),
        C.byref(parent),
        C.byref(children),
        C.byref(count),
    ):
        values = [children[i] for i in range(count.value)]
        if children:
            X.XFree(children)
        for child in values:
            found = find_window(child, token)
            if found:
                return found
    return None


def capture(window):
    x, y = C.c_int(), C.c_int()
    child = Window()
    X.XTranslateCoordinates(
        display, window, root, 0, 0, C.byref(x), C.byref(y), C.byref(child)
    )
    return ImageGrab.grab(
        bbox=(x.value, y.value, x.value + 1100, y.value + 760)
    ).convert("RGB")


def settings_shortcut(window):
    send_key(window, 0x2C, 4)


def send_key(window, symbol, modifier=0):
    modifiers = tuple(key for mask, key in [(4, 0xFFE3), (8, 0xFFE9), (1, 0xFFE1)] if modifier & mask)
    real_key(window, symbol, modifiers)


def click(window, x, y):
    testing = C.CDLL("libXtst.so.6")
    testing.XTestFakeMotionEvent.argtypes = [
        C.c_void_p,
        C.c_int,
        C.c_int,
        C.c_int,
        C.c_ulong,
    ]
    testing.XTestFakeButtonEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
    root_x, root_y = C.c_int(), C.c_int()
    child = Window()
    X.XTranslateCoordinates(
        display, window, root, x, y, C.byref(root_x), C.byref(root_y), C.byref(child)
    )
    testing.XTestFakeMotionEvent(display, -1, root_x.value, root_y.value, 0)
    X.XSync(display, 0)
    time.sleep(0.1)
    for down in [1, 0]:
        testing.XTestFakeButtonEvent(display, 1, down, 0)
        X.XSync(display, 0)
        time.sleep(0.1)


def move_pointer(window, x, y):
    testing = C.CDLL("libXtst.so.6")
    testing.XTestFakeMotionEvent.argtypes = [
        C.c_void_p,
        C.c_int,
        C.c_int,
        C.c_int,
        C.c_ulong,
    ]
    testing.XTestFakeButtonEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
    root_x, root_y = C.c_int(), C.c_int()
    child = Window()
    X.XTranslateCoordinates(
        display, window, root, x, y, C.byref(root_x), C.byref(root_y), C.byref(child)
    )
    testing.XTestFakeMotionEvent(display, -1, root_x.value, root_y.value, 0)
    X.XSync(display, 0)
    time.sleep(0.07)
    return testing


def drag(window, start, end):
    testing = move_pointer(window, *start)
    testing.XTestFakeButtonEvent(display, 1, 1, 0)
    X.XSync(display, 0)
    time.sleep(0.1)
    for step in range(1, 11):
        move_pointer(
            window,
            round(start[0] + (end[0] - start[0]) * step / 10),
            round(start[1] + (end[1] - start[1]) * step / 10),
        )
    testing.XTestFakeButtonEvent(display, 1, 0, 0)
    X.XSync(display, 0)
    time.sleep(0.2)


def wheel(window, x, y, down=True, count=16):
    testing = move_pointer(window, x, y)
    for _ in range(count):
        for state in [1, 0]:
            testing.XTestFakeButtonEvent(display, 5 if down else 4, state, 0)
        X.XSync(display, 0)
        time.sleep(0.04)
    time.sleep(0.5)


def type_text(window, text):
    for ch in text:
        symbol = ord(ch)
        code = X.XKeysymToKeycode(display, symbol)
        shift = (
            1
            if X.XKeycodeToKeysym(display, code, 0) != symbol
            and X.XKeycodeToKeysym(display, code, 1) == symbol
            else 0
        )
        send_key(window, symbol, shift)


def font_preferences(data):
    return stored_json(data, "jotta-rust-appearance-v1")


def stored_json(data, key):
    path = data / "io.github.joaojotta.jottatext/app.ron"
    if not path.is_file():
        return {}
    match = re.search(rf'"{re.escape(key)}":\s*("(?:\\.|[^"\\])*")', path.read_text())
    return json.loads(json.loads(match[1])) if match else {}


def wait_preferences(data, predicate):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        prefs = font_preferences(data)
        if predicate(prefs):
            return prefs
        time.sleep(0.2)
    raise AssertionError(f"Preferences did not persist: {prefs}")


def real_key(window, symbol, modifiers=()):
    testing = C.CDLL("libXtst.so.6")
    testing.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
    X.XSetInputFocus(display, window, 1, 0)
    codes = [X.XKeysymToKeycode(display, key) for key in [*modifiers, symbol]]
    for code in codes:
        testing.XTestFakeKeyEvent(display, code, 1, 0)
    for code in reversed(codes):
        testing.XTestFakeKeyEvent(display, code, 0, 0)
    X.XSync(display, 0)
    time.sleep(0.06)


def real_text(window, text):
    for ch in text:
        symbol = ord(ch)
        code = X.XKeysymToKeycode(display, symbol)
        shift = X.XKeycodeToKeysym(display, code, 0) != symbol
        real_key(window, symbol, (0xFFE1,) if shift else ())


def wait_document(data, expected):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        session = stored_json(data, "jotta-rust-session-v1")
        if session and session["documents"][session["active"]]["text"] == expected:
            return session["documents"][session["active"]]
        time.sleep(0.15)
    raise AssertionError(f"Unexpected editor contents: {session}")


def exercise_preview(window, data, source, original):
    def wait_for(predicate):
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            try:
                result = predicate()
                if result:
                    return result
            except OSError:
                pass
            time.sleep(0.1)
        raise AssertionError("Web Preview did not update")
    def read(url):
        with urlopen(url, timeout=2) as response:
            return response.read().decode()
    capture_path = data / "preview-url"
    real_key(window, ord("p"), (0xFFE3, 0xFFE9))
    url = wait_for(lambda: capture_path.read_text() if capture_path.exists() else None)
    assert "Preview fixture" in read(url)
    file_url = url.rstrip("/") + "/" + source.name
    real_key(window, 0xFF57, (0xFFE3,))
    real_text(window, "x")
    wait_for(lambda: read(file_url).split("<script data-litefront-reload>")[0] == original + "x")
    assert source.read_text() == original, "Preview saved an editor buffer"
    real_key(window, ord("z"), (0xFFE3,))
    wait_for(lambda: read(file_url).split("<script data-litefront-reload>")[0] == original)
    # Reopening from the sidebar keeps one server and opens the same origin.
    capture_path.unlink()
    click(window, 18, 176)
    reopened = wait_for(lambda: capture_path.read_text() if capture_path.exists() else None)
    assert reopened == url
    real_key(window, ord("p"), (0xFFE3, 0xFFE9, 0xFFE1))
    def stopped():
        try:
            read(url)
            return False
        except OSError:
            return True
    wait_for(stopped)


def exercise_project_search(window, data, source, original, mode):
    # The search icon is the second action in the rail, and must focus its field.
    click(window, 18, 95)
    real_text(window, "search_project_marker")
    time.sleep(0.8)
    capture(window).save(destination / f"rust-{mode}-project-search.png")
    click(window, 140, 207)
    wait_document(data, "prefix search_project_marker suffix\n")
    real_text(window, "x")
    wait_document(data, "prefix x suffix\n")
    real_key(window, ord("z"), (0xFFE3,))
    wait_document(data, "prefix search_project_marker suffix\n")
    real_key(window, 0xFF57, (0xFFE3,))
    real_text(window, "q")
    wait_document(data, "prefix search_project_marker suffix\nq")
    real_key(window, ord("f"), (0xFFE3, 0xFFE1))
    real_key(window, ord("a"), (0xFFE3,))
    real_text(window, "q")
    time.sleep(0.8)
    click(window, 140, 207)
    real_text(window, "y")
    wait_document(data, "prefix search_project_marker suffix\ny")
    real_key(window, ord("z"), (0xFFE3,))
    wait_document(data, "prefix search_project_marker suffix\nq")
    real_key(window, ord("z"), (0xFFE3,))
    wait_document(data, "prefix search_project_marker suffix\n")
    real_key(window, ord("w"), (0xFFE3,))
    click(window, 350, 43)
    wait_document(data, original)
    # Refresh the same query after a new file appears outside the editor.
    real_key(window, ord("f"), (0xFFE3, 0xFFE1))
    real_key(window, ord("a"), (0xFFE3,))
    real_text(window, "freshmarker")
    time.sleep(0.6)
    added = source.parent / "fresh.txt"
    added.write_text("freshmarker on disk\n")
    real_key(window, 0xFF0D)
    time.sleep(0.6)
    click(window, 140, 207)
    wait_document(data, "freshmarker on disk\n")
    real_key(window, ord("w"), (0xFFE3,))
    click(window, 350, 43)
    wait_document(data, original)
    added.unlink()
    real_key(window, 0xFF1B)
    assert (source.parent / "search-result.txt").read_text() == "prefix search_project_marker suffix\n"


def exercise_editing(window, data, mode, original):
    real_key(window, ord("n"), (0xFFE3,))
    real_text(window, "const value=42")
    wait_document(data, "const value=42")
    real_key(window, ord("f"), (0xFFE3, 0xFFE9, 0xFFE1))
    doc = wait_document(data, "const value = 42;\n")
    assert doc["dirty"] and doc["key"] is None, "Formatter saved the untitled buffer"
    real_key(window, ord("z"), (0xFFE3,))
    wait_document(data, "const value=42")
    click(window, 1050, 43)
    wait_document(data, "const value = 42;\n")
    click(window, 350, 43)
    wait_document(data, original)
    # The tab click itself must restore typing focus. Request suggestions
    # below the automatic trigger length, then undo after moving elsewhere.
    real_key(window, 0xFF57, (0xFFE3,))
    real_text(window, "c")
    real_key(window, ord(" "), (0xFFE3,))
    time.sleep(0.25)
    capture(window).save(destination / f"jotta-{mode}-completion.png")
    real_key(window, 0xFF09)
    wait_document(data, original + "console")
    real_key(window, 0xFF50, (0xFFE3,))
    real_key(window, ord("z"), (0xFFE3,))
    real_text(window, "!")
    wait_document(data, original + "c!")
    real_key(window, ord("z"), (0xFFE3,))
    real_key(window, ord("z"), (0xFFE3,))
    wait_document(data, original)
    before = capture(window)
    real_key(window, ord("f"), (0xFFE3,))
    real_text(window, "welcome")
    time.sleep(0.5)
    found = capture(window)
    found.save(destination / f"jotta-{mode}-find.png")
    panel = (36, 37, 41) if mode == "dark" else (245, 245, 246)
    assert found.getpixel((555, 100)) == panel, "Find widget does not follow the workbench palette"
    assert found.getpixel((100, 500)) == before.getpixel((100, 500)), "Find dimmed the editor workspace"
    real_key(window, 0xFF0D)
    time.sleep(0.3)
    next_match = capture(window)
    next_match.save(destination / f"jotta-{mode}-find-next.png")
    assert found.crop((280, 57, 1000, 125)).tobytes() != next_match.crop((280, 57, 1000, 125)).tobytes() or found.crop((280, 270, 1000, 400)).tobytes() != next_match.crop((280, 270, 1000, 400)).tobytes(), "Found-word highlight did not move"
    real_key(window, 0xFF1B)
    real_key(window, ord("h"), (0xFFE3,))
    time.sleep(0.2)
    click(window, 700, 122)
    real_text(window, "hello")
    capture(window).save(destination / f"jotta-{mode}-replace.png")
    click(window, 1045, 122)
    wait_document(data, original.replace("welcome", "hello"))
    real_key(window, 0xFF1B)
    real_key(window, ord("z"), (0xFFE3,))
    wait_document(data, original)


def exercise_zoom(window, data, mode):
    move_pointer(window, 700, 200)
    before = capture(window)
    initial = font_preferences(data)["code_size"]
    for _ in range(3):
        send_key(window, ord("="), 4)
    wait_preferences(data, lambda prefs: prefs.get("code_size") == initial + 3)
    larger = capture(window)
    larger.save(destination / f"jotta-{mode}-editor-zoom.png")
    assert before.crop((0, 0, 1100, 57)).tobytes() == larger.crop(
        (0, 0, 1100, 57)
    ).tobytes(), "Editor zoom resized the menu or tabs"
    assert before.crop((500, 760 - 27, 1100, 760)).tobytes() == larger.crop(
        (500, 760 - 27, 1100, 760)
    ).tobytes(), "Editor zoom resized the status bar"
    small, big = comment_bounds(before), comment_bounds(larger)
    assert big[3] - big[1] > small[3] - small[1], "Code text did not grow"

    testing = C.CDLL("libXtst.so.6")
    testing.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
    control = X.XKeysymToKeycode(display, 0xFFE3)
    testing.XTestFakeKeyEvent(display, control, 1, 0)
    X.XSync(display, 0)
    try:
        wheel(window, 700, 200, down=False, count=1)
        enlarged = wait_preferences(
            data, lambda prefs: prefs.get("code_size", 0) > initial + 3
        )["code_size"]
        wheel(window, 700, 200, down=True, count=1)
        wait_preferences(data, lambda prefs: prefs.get("code_size", 72) < enlarged)
        # Wheel input over app chrome must leave the code size alone too.
        time.sleep(0.5)
        previous = font_preferences(data)["code_size"]
        wheel(window, 700, 12, down=False, count=1)
        time.sleep(2.5)
        assert abs(font_preferences(data)["code_size"] - previous) < 0.02
    finally:
        testing.XTestFakeKeyEvent(display, control, 0, 0)
        X.XSync(display, 0)
    for _ in range(3):
        send_key(window, ord("-"), 4)
    wait_preferences(
        data, lambda prefs: abs(prefs.get("code_size", 72) - initial) < 0.02
    )


def pixel_count(image, color):
    return sum(
        count
        for count, existing in image.getcolors(image.width * image.height)
        if existing == color
    )


def exercise_preferences(window, data):
    settings_shortcut(window)
    time.sleep(0.3)
    click(window, 275, 93)
    time.sleep(0.3)
    capture(window).save(destination / "rust-theme-editor.png")
    drag(window, (1027, 745), (700, 600))
    drag(window, (250, 32), (350, 82))
    resized = capture(window)
    resized.save(destination / "rust-preferences-resized.png")
    assert resized.getpixel((175, 400)) == (36, 37, 41), (
        "Preferences did not move to the dragged position"
    )
    assert resized.getpixel((850, 400)) != (36, 37, 41), "Preferences did not shrink"
    send_key(window, 0xFF1B)
    settings_shortcut(window)
    time.sleep(0.2)
    assert capture(window).getpixel((175, 400)) == (36, 37, 41), (
        "Preferences lost its position when reopened"
    )
    drag(window, (350, 82), (250, 32))
    drag(window, (700, 600), (1027, 745))
    restored = capture(window)
    restored.save(destination / "rust-preferences-restored.png")
    assert restored.getpixel((75, 400)) == (36, 37, 41), (
        "Preferences geometry was not restored"
    )
    click(window, 430, 262)
    send_key(window, ord("a"), 4)
    type_text(window, "#123456")
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: prefs.get("color_overrides", {}).get("jotta-dark:background")
        == [18, 52, 86],
    )
    send_key(window, 0xFF1B)
    time.sleep(0.3)
    assert capture(window).getpixel((700, 500)) == (18, 52, 86), (
        "Theme Editor did not apply the color"
    )
    settings_shortcut(window)
    time.sleep(0.3)
    click(window, 521, 262)
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: "jotta-dark:background" not in prefs.get("color_overrides", {}),
    )
    click(window, 115, 93)
    click(window, 620, 677)
    send_key(window, ord("a"), 4)
    type_text(window, "40")
    click(window, 966, 721)
    send_key(window, 0xFF1B)
    time.sleep(0.3)
    enabled = capture(window)
    enabled.save(destination / "rust-editor-decorations-enabled.png")
    assert pixel_count(enabled.crop((278, 57, 1000, 700)), (240, 23, 172)) >= 100, (
        "Inline color square was not rendered"
    )
    guide = [x for x in range(620, 680) if enabled.getpixel((x, 500)) == (53, 54, 59)]
    assert guide, "Column guide was not rendered at the selected column"
    wheel(window, 700, 400)
    scrolled = capture(window)
    scrolled.save(destination / "rust-scroll-past-end-enabled.png")
    assert (
        scrolled.crop((340, 65, 600, 90)).tobytes()
        != enabled.crop((340, 65, 600, 90)).tobytes()
    ), "Scroll past end did not allow scrolling a short document"
    settings_shortcut(window)
    time.sleep(0.3)
    wheel(window, 500, 500, count=35)
    capture(window).save(destination / "rust-editor-display-options.png")
    click(window, 694, 385)
    for y in [615, 661]:
        click(window, 555, y)
    click(window, 966, 721)
    prefs = wait_preferences(
        data,
        lambda prefs: prefs.get("show_column_guide") is False
        and prefs.get("scroll_past_end") is False
        and prefs.get("color_swatches") is False,
    )
    assert prefs["line_limit"] == 0, "Preferred width Off did not disable the guide"
    send_key(window, 0xFF1B)
    wheel(window, 700, 400)
    disabled = capture(window)
    disabled.save(destination / "rust-editor-decorations-disabled.png")
    assert pixel_count(disabled.crop((278, 57, 1000, 700)), (240, 23, 172)) == 0, (
        "Disabling inline color squares left decorations visible"
    )
    assert all(disabled.getpixel((x, 500)) == (31, 32, 35) for x in guide), (
        "Hiding the column guide did not remove the line"
    )
    assert (
        disabled.crop((340, 65, 600, 90)).tobytes()
        == enabled.crop((340, 65, 600, 90)).tobytes()
    ), "Disabling scroll past end still allowed scrolling a short document"
    exercise_preference_fixes(window, data, disabled, guide)


def exercise_preference_fixes(window, data, before, guide):
    settings_shortcut(window)
    time.sleep(0.2)
    wheel(window, 500, 500, down=False, count=35)
    click(window, 620, 631)
    send_key(window, ord("a"), 4)
    type_text(window, "1.0")
    click(window, 620, 677)
    send_key(window, ord("a"), 4)
    type_text(window, "40")
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: prefs.get("line_height") == 1.0 and prefs.get("line_limit") == 40,
    )
    click(window, 470, 93)
    time.sleep(0.2)
    click(window, 555, 241)
    click(window, 555, 287)
    click(window, 620, 333)
    send_key(window, ord("a"), 4)
    type_text(window, "4")
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: prefs.get("diagnostics") is False
        and prefs.get("hover") is False
        and prefs.get("completion_chars") == 4,
    )
    send_key(window, 0xFF1B)
    settings_shortcut(window)
    time.sleep(0.2)
    capture(window).save(destination / "rust-language-preferences.png")
    click(window, 660, 93)
    time.sleep(0.2)
    click(window, 555, 261)
    click(window, 555, 345)
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: prefs.get("restore_folders") is False
        and prefs.get("github_trial") is True,
    )
    capture(window).save(destination / "rust-general-preferences.png")
    click(window, 160, 721)
    click(window, 966, 721)
    prefs = wait_preferences(
        data,
        lambda prefs: prefs.get("restore_folders") is True
        and prefs.get("github_trial") is False,
    )
    assert prefs["diagnostics"] is False and prefs["line_height"] == 1.0, (
        "Reset General changed another section"
    )
    click(window, 555, 261)
    click(window, 555, 345)
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: prefs.get("restore_folders") is False
        and prefs.get("github_trial") is True,
    )
    click(window, 115, 93)
    time.sleep(0.2)
    click(window, 620, 677)
    send_key(window, ord("a"), 4)
    type_text(window, "0")
    click(window, 966, 721)
    wait_preferences(
        data,
        lambda prefs: prefs.get("line_limit") == 0 and prefs.get("line_height") == 1.0,
    )
    send_key(window, 0xFF1B)
    time.sleep(0.3)
    after = capture(window)
    after.save(destination / "rust-line-spacing-one.png")
    assert all(after.getpixel((x, 500)) == (31, 32, 35) for x in guide), (
        "Width zero left the line visible"
    )

    def relative_baseline(image):
        green = []
        blue = []
        for y in range(57, 125):
            for x in range(340, 365):
                r, g, b = image.getpixel((x, y))
                if g > 60 and g > r * 1.2 and g > b * 1.2:
                    green.append(y)
                if b > 100 and b > r * 1.3 and b > g * 1.15:
                    blue.append(y)
        assert green and blue, "Code baselines were not visible"
        return min(blue) - min(green)

    assert relative_baseline(before) - relative_baseline(after) >= 7, (
        "Line spacing 1.0 did not tighten rendered rows"
    )


def exercise_fonts(window, data, mode):
    settings_shortcut(window)
    background = (36, 37, 41) if mode == "dark" else (245, 245, 246)
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        area = capture(window).crop((800, 350, 1000, 380))
        if area.getextrema() == tuple((channel, channel) for channel in background):
            break
        time.sleep(0.2)
    else:
        raise AssertionError("System font discovery did not complete")
    original = capture(window)
    click(window, 750, 178)
    time.sleep(0.3)
    capture(window).save(destination / "rust-system-fonts.png")
    click(window, 650, 212)
    for character in "jottafontfixturefirst":
        send_key(window, ord(character))
    time.sleep(0.3)
    capture(window).save(destination / "rust-system-font-search.png")
    click(window, 650, 244)
    time.sleep(0.3)
    preview = capture(window)
    preview.save(destination / "rust-system-font-preview.png")
    assert (
        preview.crop((90, 400, 600, 440)).tobytes()
        != original.crop((90, 400, 600, 440)).tobytes()
    ), "Font choice did not change the editor font preview"
    assert (
        preview.crop((90, 350, 600, 385)).tobytes()
        == original.crop((90, 350, 600, 385)).tobytes()
    ), "Editor font preview changed the interface specimen"
    assert font_preferences(data).get("code_font") is None, (
        "Preview applied a font before Apply"
    )
    click(window, 966, 721)
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        prefs = font_preferences(data)
        if prefs.get("code_font", {}):
            break
        time.sleep(0.2)
    assert (prefs.get("code_font") or {}).get("path") == str(
        data / "fonts/jottafontfixturefirst.ttf"
    ), prefs
    assert prefs["ui_font"] is None, "Editor font selection changed the interface font"
    send_key(window, 0xFF1B)


def exercise_warnings(window, mode, data, original):
    click(window, 500, 100)
    testing = move_pointer(window, 500, 100)
    testing.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
    key = X.XKeysymToKeycode(display, ord("x"))
    for down in [1, 0]:
        testing.XTestFakeKeyEvent(display, key, down, 0)
        X.XSync(display, 0)
        time.sleep(0.1)
    send_key(window, ord("w"), 4)
    time.sleep(0.4)
    close = capture(window)
    close.save(destination / f"jotta-{mode}-close-warning.png")
    surface = (36, 37, 41) if mode == "dark" else (245, 245, 246)
    assert pixel_count(close.crop((300, 200, 800, 600)), surface) > 20_000, (
        "Close warning did not use the theme surface"
    )
    assert pixel_count(close, (255, 193, 7)) > 1_000, (
        "Close warning did not use the accent button"
    )
    send_key(window, 0xFF1B)
    send_key(window, ord("z"), 4)
    wait_document(data, original)


def exercise_quit(window, child, data, source):
    original = source.read_text()
    click(window, 500, 100)
    send_key(window, 0xFF57, 4)  # Ctrl+End
    real_text(window, "x")
    send_key(window, ord("n"), 4)
    real_text(window, "y")
    # File → Quit immediately, before the next periodic snapshot.
    send_key(window, ord("f"), 8)
    send_key(window, 0xFF52)
    send_key(window, 0xFF0D)
    assert child.wait(timeout=10) == 0, "Quit failed"
    assert source.read_text() == original, "Quit wrote unsaved edits to disk"
    session = stored_json(data, "jotta-rust-session-v1")
    named = next(doc for doc in session["documents"] if doc["name"] == source.name)
    assert named["dirty"] and named["text"] == original + "x", named
    draft = session["documents"][session["active"]]
    assert draft["dirty"] and draft["key"] is None and draft["text"] == "y", draft
    return draft["name"]


def stop_editor(child):
    try:
        os.killpg(child.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        child.wait(timeout=10)
    except subprocess.TimeoutExpired:
        os.killpg(child.pid, signal.SIGKILL)
        child.wait(timeout=10)


def restart_editor(child, command, env, output, token):
    stop_editor(child)
    time.sleep(0.2)
    child = subprocess.Popen(
        command, env=env, stdout=output, stderr=output, start_new_session=True
    )
    try:
        end = time.monotonic() + 20
        window = None
        while time.monotonic() < end:
            window = find_window(root, token)
            if window or child.poll() is not None:
                break
            time.sleep(0.1)
        assert window, "Restarted editor window did not appear"
        X.XMoveResizeWindow(display, window, 60, 60, 1100, 760)
        X.XRaiseWindow(display, window)
        X.XSetInputFocus(display, window, 1, 0)
        X.XSync(display, 0)
        time.sleep(0.6)
        return child, window
    except BaseException:
        stop_editor(child)
        raise


def render(temp, project, source, mode, legacy=False):
    fixture = project / f"parity-{mode}-{uuid.uuid4().hex[:6]}.js"
    fixture.write_text(source.read_text())
    source = fixture
    data = temp / ("legacy" if legacy else "rust") / mode
    data.mkdir(parents=True)
    env = dict(os.environ)
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    if options.exercise_preview and not legacy:
        helper = data / "preview-browser"
        helper.write_text("#!/bin/sh\nprintf '%s' \"$2\" > " + shlex.quote(str(data / "preview-url")) + "\n")
        helper.chmod(0o755)
        env.update(LITEFRONT_PREVIEW_BROWSER=str(helper), LITEFRONT_PREVIEW_PORT="0")
    if legacy:
        (data / "appearance.txt").write_text(f"{mode}\nauto\nauto\nauto\n")
        command = [
            "flatpak",
            "build",
            "--runtime",
            "--readonly",
            "--die-with-parent",
            "--socket=x11",
            "--share=ipc",
            f"--filesystem={temp}",
            "--env=SDL_VIDEODRIVER=x11",
            f"--env=LITE_USERDIR={data}",
            str(options.reference_build.resolve()),
            "/app/bin/lite-xl",
            str(project),
            str(source),
        ]
    else:
        state = data / "io.github.joaojotta.jottatext"
        state.mkdir()
        if options.exercise_fonts and mode == "dark":
            fonts = data / "fonts"
            fonts.mkdir()
            for name in [
                "jottafontfixturefirst",
                *[f"jottafontfixture{index:02d}" for index in range(40)],
            ]:
                shutil.copyfile(
                    ROOT / "fonts/Rubik-VariableFont_wght.ttf", fonts / f"{name}.ttf"
                )
        # Pin the visual fixture, independently of the user's migrated preferences.
        (state / "app.ron").write_text(
            json.dumps(
                {
                    "jotta-rust-appearance-v1": json.dumps({"light": mode == "light"}),
                    "jotta-rust-session-v1": json.dumps({"documents": [], "active": 0}),
                }
            )
        )
        if options.flatpak_build:
            command = [
                "flatpak",
                "build",
                "--runtime",
                "--readonly",
                "--die-with-parent",
                "--socket=x11",
                "--share=ipc",
                *(["--share=network", f"--env=LITEFRONT_PREVIEW_BROWSER={data}/preview-browser", "--env=LITEFRONT_PREVIEW_PORT=0"] if options.exercise_preview else []),
                f"--filesystem={temp}",
                "--unset-env=WAYLAND_DISPLAY",
                "--unset-env=WAYLAND_SOCKET",
                f"--env=XDG_DATA_HOME={data}",
                f"--env=XDG_CONFIG_HOME={data}/config",
                "--env=LIBGL_ALWAYS_SOFTWARE=1",
                str(options.flatpak_build.resolve()),
                "/app/bin/jotta-text",
                str(project),
                str(source),
            ]
        else:
            env.update(
                XDG_DATA_HOME=str(data),
                XDG_CONFIG_HOME=str(data / "config"),
                LIBGL_ALWAYS_SOFTWARE="1",
            )
            command = [str(options.binary.resolve()), str(project), str(source)]
    log = destination / f"{'legacy' if legacy else 'rust'}-{mode}.log"
    with log.open("wb") as output:
        child = subprocess.Popen(
            command, env=env, stdout=output, stderr=output, start_new_session=True
        )
        try:
            end = time.monotonic() + 20
            window = None
            while time.monotonic() < end:
                window = find_window(root, source.stem)
                if window or child.poll() is not None:
                    break
                time.sleep(0.1)
            assert window, (
                f"Editor window did not appear: {log.read_text(errors='replace')}"
            )
            X.XMoveResizeWindow(display, window, 60, 60, 1100, 760)
            X.XRaiseWindow(display, window)
            X.XSetInputFocus(display, window, 1, 0)
            X.XSync(display, 0)
            time.sleep(1)
            image = capture(window)
            image.save(destination / f"{'legacy' if legacy else 'rust'}-{mode}.png")
            settings_shortcut(window)
            time.sleep(0.7)
            preferences = capture(window)
            preferences.save(
                destination / f"{'legacy' if legacy else 'rust'}-{mode}-preferences.png"
            )
            send_key(window, 0xFF1B)
            send_key(window, ord("h"), 8)
            send_key(window, 0xFF54)
            send_key(window, 0xFF0D)
            time.sleep(0.5)
            about = capture(window)
            about.save(
                destination / f"{'legacy' if legacy else 'rust'}-{mode}-about.png"
            )
            if not legacy:
                send_key(window, 0xFF51)
                send_key(window, 0xFF0D)
                time.sleep(0.2)
                copied = capture(window)
                copied.save(destination / f"rust-{mode}-about-copied.png")
                assert (
                    copied.crop((310, 625, 455, 660)).tobytes()
                    != about.crop((310, 625, 455, 660)).tobytes()
                ), "Copy Details did not update its label"
                send_key(window, 0xFF53)
                send_key(window, 0xFF0D)
                time.sleep(0.2)
                assert capture(window).getpixel((300, 400)) != about.getpixel(
                    (300, 400)
                ), "About Close did not dismiss the card"
                if options.exercise_editing:
                    exercise_editing(window, data, mode, source.read_text())
                if options.exercise_preview:
                    exercise_preview(window, data, source, source.read_text())
                if options.exercise_project_search:
                    exercise_project_search(window, data, source, source.read_text(), mode)
                if options.exercise_zoom:
                    exercise_zoom(window, data, mode)
                if options.exercise_fonts and mode == "dark":
                    exercise_fonts(window, data, mode)
                if options.exercise_warnings:
                    exercise_warnings(window, mode, data, source.read_text())
                if options.exercise_preferences and mode == "dark":
                    exercise_preferences(window, data)
                session = stored_json(data, "jotta-rust-session-v1")
                assert (
                    session["documents"][session["active"]]["text"]
                    == source.read_text()
                ), "Dialog typing leaked into the document"
                if options.exercise_preferences and mode == "dark":
                    # A file-only launch must respect Restore folders; an explicit
                    # folder on the command line continues to open unconditionally.
                    file_only = command[:-2] + [str(source)]
                    child, window = restart_editor(
                        child, file_only, env, output, source.stem
                    )
                    closed = capture(window)
                    closed.save(destination / "rust-folder-restore-disabled.png")
                    assert closed.getpixel((100, 500)) == (31, 32, 35), (
                        "Disabled folder restoration reopened the explorer"
                    )
                    prefs = font_preferences(data)
                    assert (
                        prefs["diagnostics"] is False
                        and prefs["hover"] is False
                        and prefs["github_trial"] is True
                        and prefs["line_height"] == 1.0
                    ), "Toggle choices did not survive restart"
                    settings_shortcut(window)
                    time.sleep(0.2)
                    click(window, 660, 93)
                    time.sleep(0.2)
                    click(window, 555, 261)
                    click(window, 966, 721)
                    wait_preferences(
                        data, lambda prefs: prefs.get("restore_folders") is True
                    )
                    child, window = restart_editor(
                        child, file_only, env, output, source.stem
                    )
                    opened = capture(window)
                    opened.save(destination / "rust-folder-restore-enabled.png")
                    assert opened.getpixel((100, 500)) == (36, 37, 41), (
                        "Enabled folder restoration did not reopen the explorer"
                    )
                if options.exercise_warnings:
                    untitled = exercise_quit(window, child, data, source)
                    child, window = restart_editor(child, command[:-2], env, output, untitled)
                    send_key(window, 0xFF57, 4)
                    real_text(window, "z")
                    assert wait_document(data, "yz")["dirty"]
            return image, preferences, about
        finally:
            stop_editor(child)
            fixture.unlink()


def comment_bounds(image):
    pixels = []
    for y in range(60, 94):
        for x in range(300, 650):
            r, g, b = image.getpixel((x, y))
            if g > 60 and g > r * 1.2 and g > b * 1.2:
                pixels.append((x, y))
    assert pixels, "Syntax-highlighted comment was not rendered"
    return (
        min(x for x, y in pixels),
        min(y for x, y in pixels),
        max(x for x, y in pixels),
        max(y for x, y in pixels),
    )


with tempfile.TemporaryDirectory(prefix="jotta-workbench-") as name:
    temp = Path(name)
    project = temp / "parity-project"
    project.mkdir()
    source = project / f"parity-sample-{uuid.uuid4().hex[:6]}.js"
    text = '// Jotta Text visual reference\nconst greeting = "Hello, world!";\n\nfunction welcome(name) {\n  const count = 42;\n  return `${greeting} ${name}`;\n}\n\nconsole.log(welcome("Jotta"));\n'
    source.write_text(text)
    if options.exercise_preferences:
        text += '\nconst primary = "#f017ac";\n'
        source.write_text(text)
    (project / "style.css").write_text("body { color: red; }\n")
    (project / "README.md").write_text("# Jotta Text\n")
    if options.exercise_preview:
        (project / "index.html").write_text("<!doctype html><h1>Preview fixture</h1>")
    if options.exercise_project_search:
        (project / "search-result.txt").write_text("prefix search_project_marker suffix\n")
    for mode in ["dark", "light"]:
        rust, preferences, about = render(temp, project, source, mode)
        expected = {
            "dark": [
                (700, 12, (32, 33, 37)),
                (25, 400, (36, 37, 41)),
                (100, 500, (36, 37, 41)),
                (500, 500, (31, 32, 35)),
                (276, 400, (53, 54, 59)),
                (320, 56, (255, 193, 7)),
                (700, 70, (41, 42, 46)),
            ],
            "light": [
                (700, 12, (238, 238, 240)),
                (25, 400, (245, 245, 246)),
                (100, 500, (246, 246, 247)),
                (500, 500, (255, 255, 255)),
                (276, 400, (225, 226, 229)),
                (320, 56, (255, 193, 7)),
                (700, 70, (240, 240, 242)),
            ],
        }[mode]
        for x, y, color in expected:
            assert rust.getpixel((x, y)) == color, (
                mode,
                (x, y),
                rust.getpixel((x, y)),
                color,
            )
        panel_color = (36, 37, 41) if mode == "dark" else (245, 245, 246)
        assert preferences.getpixel((75, 400)) == panel_color, (
            f"{mode} preferences panel geometry changed"
        )
        assert preferences.getpixel((500, 500)) != rust.getpixel((500, 500)), (
            f"{mode} preferences did not open"
        )
        if options.reference_build:
            legacy, legacy_preferences, legacy_about = render(
                temp, project, source, mode, legacy=True
            )
            for x, y, _ in expected:
                assert legacy.getpixel((x, y)) == rust.getpixel((x, y)), (
                    mode,
                    (x, y),
                    "legacy mismatch",
                )
            assert all(
                abs(a - b) <= 3
                for a, b in zip(
                    comment_bounds(legacy), comment_bounds(rust), strict=True
                )
            ), (mode, comment_bounds(legacy), comment_bounds(rust))
            for point in [
                (75, 400),
                (540, 180),
                (900, 400),
                (750, 300),
                (550, 515),
                (550, 565),
                (100, 715),
            ]:
                assert legacy_preferences.getpixel(point) == preferences.getpixel(
                    point
                ), (mode, point, "Preferences layout mismatch")
            for point in [(300, 400), (550, 125), (550, 285), (720, 635), (500, 613)]:
                assert legacy_about.getpixel(point) == about.getpixel(point), (
                    mode,
                    point,
                    "About layout mismatch",
                )
    assert source.read_text() == text, "Visual checks modified the fixture"
print(
    "PASS: dark/light workbench, Preferences and About; requested font and Preferences interactions, color/guide toggles and scrolling"
)
if options.exercise_zoom:
    print("PASS: editor-only keyboard/wheel zoom, fixed chrome and saved code size")
if options.exercise_warnings:
    print("PASS: tab-close warning and prompt-free quit with unsaved file and draft recovery")
if options.exercise_editing:
    print("PASS: bundled formatter from keyboard/toolbar, Find/Replace palette, match highlights, Replace All and undo")
if options.exercise_preview:
    print("PASS: Web Preview shortcut/sidebar, unsaved live updates, undo, server reuse and shutdown")
if options.exercise_project_search:
    print("PASS: Search Project icon/shortcut, unopened files, exact selections, unsaved buffers, tab reuse and undo")
