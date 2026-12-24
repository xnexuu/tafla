#!/usr/bin/env python3

import json
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "assets/icons"
BASE = "lucide"
API = "https://api.iconify.design"

PACKS = {
    "iconoir": "iconoir",
    "solar": "solar",
    "remix": "ri",
}
LATER = {
    "material": "material-symbols",
    "phosphor": "ph",
}

MAP = {
    "audio-lines": ("voice", "soundwave-linear", "voiceprint-line"),
    "arrow-right-left": (None, "transfer-horizontal-linear", "arrow-left-right-line"),
    "arrow-up-down": ("sort", "sort-linear", "arrow-up-down-line"),
    "bell": ("bell", "bell-linear", "notification-3-line"),
    "blend": ("color-filter", None, "color-filter-line"),
    "check": ("check", None, "check-line"),
    "chevron-down": ("nav-arrow-down", "alt-arrow-down-linear", "arrow-down-s-line"),
    "chevron-left": ("nav-arrow-left", "alt-arrow-left-linear", "arrow-left-s-line"),
    "chevron-right": ("nav-arrow-right", "alt-arrow-right-linear", "arrow-right-s-line"),
    "chevron-up": ("nav-arrow-up", "alt-arrow-up-linear", "arrow-up-s-line"),
    "chevrons-up-down": ("expand-lines", "sort-vertical-linear", "expand-up-down-line"),
    "circle-alert": ("warning-circle", "danger-circle-linear", "error-warning-line"),
    "circle-check": ("check-circle", "check-circle-linear", "checkbox-circle-line"),
    "circle-user-round": ("profile-circle", "user-circle-linear", "account-circle-line"),
    "clipboard-paste": ("paste-clipboard", "clipboard-linear", "clipboard-line"),
    "clock": ("clock", "clock-circle-linear", "time-line"),
    "columns-3": ("view-columns-3", None, "layout-column-line"),
    "copy": ("copy", "copy-linear", "file-copy-line"),
    "disc-3": ("compact-disc", "vinyl-record-linear", "disc-line"),
    "download": ("download", "download-minimalistic-linear", "download-2-line"),
    "ellipsis": ("more-horiz", "menu-dots-linear", "more-line"),
    "external-link": ("open-new-window", "square-top-down-linear", "external-link-line"),
    "file-music": (None, "music-library-2-linear", "file-music-line"),
    "folder-open": ("folder", "folder-open-linear", "folder-open-line"),
    "folder-plus": ("folder-plus", "add-folder-linear", "folder-add-line"),
    "funnel": ("filter", "filter-linear", "filter-3-line"),
    "gauge": ("dashboard-speed", "speedometer-middle-linear", "dashboard-3-line"),
    "grip-vertical": (None, None, "draggable"),
    "guitar": (None, None, None),
    "hat-glasses": ("glasses", "glasses-linear", "glasses-line"),
    "headphones": ("headset", "headphones-round-linear", "headphone-line"),
    "heart": ("heart", "heart-linear", "heart-3-line"),
    "heart-filled": ("heart-solid", "heart-bold", "heart-3-fill"),
    "heart-off": (None, None, None),
    "house": ("home-simple", "home-linear", "home-4-line"),
    "info": ("info-circle", "info-circle-linear", "information-line"),
    "key": ("key", "key-linear", "key-2-line"),
    "layout-grid": ("view-grid", "widget-linear", "layout-grid-line"),
    "library-big": ("book-stack", "library-linear", "book-shelf-line"),
    "link": ("link", "link-linear", "link"),
    "list": ("list", "list-linear", "list-unordered"),
    "list-end": (None, "list-arrow-down-linear", None),
    "list-music": ("playlist", "playlist-linear", "play-list-line"),
    "list-plus": ("playlist-plus", "list-arrow-up-linear", "play-list-add-line"),
    "list-start": (None, None, None),
    "loader-circle": ("refresh-circle", "loader-linear", "loader-4-line"),
    "lock": ("lock", "lock-linear", "lock-line"),
    "log-out": ("log-out", "logout-2-linear", "logout-box-r-line"),
    "maximize": ("expand", "maximize-square-3-linear", "fullscreen-line"),
    "message-circle": ("chat-bubble", "chat-round-line-linear", "chat-3-line"),
    "minimize": ("collapse", "minimize-square-3-linear", "fullscreen-exit-line"),
    "mic-off": ("microphone-mute", None, "mic-off-line"),
    "mic-vocal": ("microphone", "microphone-linear", "mic-2-line"),
    "monitor": ("computer", "monitor-linear", "computer-line"),
    "monitor-speaker": (None, "devices-linear", "device-line"),
    "moon": ("half-moon", "moon-linear", "moon-line"),
    "minus": ("minus", None, "subtract-line"),
    "music": ("music-double-note", "music-note-linear", "music-2-line"),
    "music-2": ("music-note", "music-note-2-linear", "music-line"),
    "octagon-x": ("xmark-circle", "close-circle-linear", "close-circle-line"),
    "palette": ("palette", "palette-2-linear", "palette-line"),
    "panel-left-close": ("sidebar-collapse", "sidebar-minimalistic-linear", "menu-fold-line"),
    "panel-left-open": ("sidebar-expand", "sidebar-linear", "menu-unfold-line"),
    "pause": ("pause", "pause-linear", "pause-line"),
    "pause-filled": ("pause-solid", "pause-bold", "pause-fill"),
    "pencil": ("edit-pencil", "pen-linear", "pencil-line"),
    "picture-in-picture-2": (None, "pip-linear", "picture-in-picture-line"),
    "pin": ("pin", "pin-linear", "pushpin-line"),
    "play": ("play", "play-linear", "play-line"),
    "play-filled": ("play-solid", "play-bold", "play-fill"),
    "play-off": (None, None, None),
    "plus": ("plus", None, "add-line"),
    "qr-code": ("qr-code", "qr-code-linear", "qr-code-line"),
    "radio": ("antenna-signal", "radio-linear", "radio-line"),
    "refresh-cw": ("refresh", "refresh-linear", "refresh-line"),
    "repeat": ("repeat", "repeat-linear", "repeat-2-line"),
    "repeat-one": ("repeat-once", "repeat-one-linear", "repeat-one-line"),
    "rotate-ccw-clock": ("clock-rotate-right", "history-linear", "history-line"),
    "scissors": ("scissor", "scissors-linear", "scissors-line"),
    "search": ("search", "magnifier-linear", "search-line"),
    "send": ("send", "plain-linear", "send-plane-line"),
    "settings": ("settings", "settings-linear", "settings-3-line"),
    "shuffle": ("shuffle", "shuffle-linear", "shuffle-line"),
    "skip-back": ("skip-prev", "skip-previous-linear", "skip-back-line"),
    "skip-forward": ("skip-next", "skip-next-linear", "skip-forward-line"),
    "sliders-horizontal": ("control-slider", "slider-horizontal-linear", "equalizer-line"),
    "smartphone": ("smartphone-device", "smartphone-linear", "smartphone-line"),
    "speaker": (None, "speaker-linear", "speaker-line"),
    "sparkles": ("sparks", "stars-minimalistic-linear", "sparkling-line"),
    "square-plus": ("plus-square", "add-square-linear", "add-box-line"),
    "tablet": (None, "tablet-linear", "tablet-line"),
    "text-select": (None, "text-selection-linear", None),
    "trash-2": ("trash", "trash-bin-minimalistic-linear", "delete-bin-line"),
    "tv": ("tv", "tv-linear", "tv-line"),
    "triangle-alert": ("warning-triangle", "danger-triangle-linear", "alert-line"),
    "undo-2": ("undo", "undo-left-round-linear", "arrow-go-back-line"),
    "user": ("user", "user-linear", "user-line"),
    "user-round": ("profile-circle", "user-rounded-linear", "user-3-line"),
    "users-round-collaboration": ("group", "users-group-rounded-linear", "group-line"),
    "volume": ("sound-min", "volume-small-linear", "volume-down-line"),
    "volume-1": ("sound-low", "volume-linear", "volume-down-line"),
    "volume-2": ("sound-high", "volume-loud-linear", "volume-up-line"),
    "volume-off": ("sound-off", "volume-cross-linear", "volume-mute-line"),
    "volume-x": ("sound-off", "volume-cross-linear", "volume-mute-line"),
    "wifi-off": ("wifi-off", None, "wifi-off-line"),
    "x": ("xmark", "close-linear", "close-line"),
}

ADDED = {
    "arrow-right-left": ("swap-horiz-rounded", "arrows-left-right-light"),
    "arrow-up-down": ("swap-vert-rounded", "arrows-down-up-light"),
    "audio-lines": ("graphic-eq-rounded", "waveform-light"),
    "bell": ("notifications-rounded", "bell-light"),
    "blend": ("opacity-rounded", "circles-three-light"),
    "chart-column": ("bar-chart-rounded", "chart-bar-light"),
    "check": ("check-rounded", "check-light"),
    "chevron-down": ("keyboard-arrow-down-rounded", "caret-down-light"),
    "chevron-left": ("chevron-left-rounded", "caret-left-light"),
    "chevron-right": ("chevron-right-rounded", "caret-right-light"),
    "chevron-up": ("keyboard-arrow-up-rounded", "caret-up-light"),
    "chevrons-up-down": ("unfold-more-rounded", "caret-up-down-light"),
    "circle-alert": ("error-rounded", "warning-circle-light"),
    "circle-arrow-down": ("arrow-circle-down-rounded", "arrow-circle-down-light"),
    "circle-check": ("check-circle-rounded", "check-circle-light"),
    "circle-user-round": ("account-circle", "user-circle-light"),
    "clipboard-paste": ("content-paste-rounded", "clipboard-text-light"),
    "clock": ("schedule-rounded", "clock-light"),
    "columns-3": ("view-column", "columns-light"),
    "copy": ("content-copy-rounded", "copy-light"),
    "disc-3": ("album", "vinyl-record-light"),
    "download": ("download-rounded", "download-simple-light"),
    "ellipsis": ("more-horiz", "dots-three-bold"),
    "external-link": ("open-in-new-rounded", "arrow-square-out-light"),
    "file-music": ("audio-file-rounded", "file-audio-light"),
    "folder": ("folder-rounded", "folder-light"),
    "folder-open": ("folder-open-rounded", "folder-open-light"),
    "folder-plus": ("create-new-folder-rounded", "folder-plus-light"),
    "funnel": ("filter-alt", "funnel-light"),
    "gauge": ("speed-rounded", "gauge-light"),
    "grip-vertical": ("drag-indicator", "dots-six-vertical-bold"),
    "guitar": (None, "guitar-light"),
    "hat-glasses": (None, "detective-light"),
    "headphones": ("headphones-rounded", "headphones-light"),
    "heart": ("favorite-outline-rounded", "heart-light"),
    "heart-filled": ("favorite-rounded", "heart-fill"),
    "heart-off": ("heart-minus-rounded", "heart-break-light"),
    "house": ("home-rounded", "house-simple-light"),
    "image": ("image-rounded", "image-light"),
    "image-off": ("hide-image-rounded", None),
    "info": ("info-rounded", "info-light"),
    "key": ("key-rounded", "key-light"),
    "keyboard": ("keyboard-rounded", "keyboard-light"),
    "layout-grid": ("grid-view-rounded", "squares-four-light"),
    "library-big": ("library-books-rounded", "books-light"),
    "link": ("link-rounded", "link-simple-light"),
    "list": ("format-list-bulleted-rounded", "list-bullets-light"),
    "list-music": ("queue-music-rounded", "playlist-light"),
    "list-plus": ("playlist-add-rounded", "list-plus-light"),
    "loader-circle": ("progress-activity", "circle-notch-light"),
    "lock": ("lock", "lock-simple-light"),
    "log-out": ("logout-rounded", "sign-out-light"),
    "maximize": ("fullscreen-rounded", "corners-out-light"),
    "message-circle": ("chat-bubble-rounded", "chat-circle-light"),
    "mic-off": ("mic-off-rounded", "microphone-slash-light"),
    "mic-vocal": ("mic-rounded", "microphone-stage-light"),
    "minimize": ("fullscreen-exit-rounded", "corners-in-light"),
    "minus": ("remove-rounded", "minus-light"),
    "monitor": ("desktop-windows-rounded", "monitor-light"),
    "monitor-speaker": ("speaker-group-rounded", "devices-light"),
    "moon": ("dark-mode-rounded", "moon-light"),
    "music": ("music-note-2-rounded", "music-notes-light"),
    "music-2": ("music-note-rounded", "music-note-light"),
    "octagon-x": ("dangerous-rounded", "x-circle-light"),
    "palette": ("palette", "palette-light"),
    "panel-left-close": ("left-panel-close-rounded", "caret-line-left-light"),
    "panel-left-open": ("left-panel-open-rounded", "caret-line-right-light"),
    "pause": ("pause-outline-rounded", "pause-light"),
    "pause-filled": ("pause-rounded", "pause-fill"),
    "pencil": ("edit-rounded", "pencil-simple-light"),
    "picture-in-picture-2": ("picture-in-picture-alt-rounded", "picture-in-picture-light"),
    "pin": ("keep-rounded", "push-pin-light"),
    "play": ("play-arrow-outline-rounded", "play-light"),
    "play-filled": ("play-arrow-rounded", "play-fill"),
    "play-off": ("play-disabled-rounded", None),
    "plus": ("add-rounded", "plus-light"),
    "qr-code": ("qr-code-rounded", "qr-code-light"),
    "radio": ("radio-rounded", "radio-light"),
    "rectangle-ellipsis": ("password-rounded", "password-light"),
    "refresh-cw": ("refresh-rounded", "arrows-clockwise-light"),
    "repeat": ("repeat-rounded", "repeat-light"),
    "repeat-one": ("repeat-one-rounded", "repeat-once-light"),
    "rotate-ccw-clock": ("history-rounded", "clock-counter-clockwise-light"),
    "scissors": ("content-cut-rounded", "scissors-light"),
    "search": ("search-rounded", "magnifying-glass-light"),
    "send": ("send-rounded", "paper-plane-tilt-light"),
    "settings": ("settings-rounded", "gear-light"),
    "shuffle": ("shuffle-rounded", "shuffle-light"),
    "skip-back": ("skip-previous-rounded", "skip-back-light"),
    "skip-forward": ("skip-next-rounded", "skip-forward-light"),
    "sliders-horizontal": ("tune-rounded", "sliders-horizontal-light"),
    "smartphone": ("mobile", "device-mobile-light"),
    "sparkles": ("auto-awesome-rounded", "sparkle-light"),
    "speaker": ("speaker", "speaker-hifi-light"),
    "square-arrow-out-up-right": ("open-in-new-rounded", "arrow-square-out-light"),
    "square-plus": ("add-box-rounded", "plus-square-light"),
    "stop": ("stop-outline-rounded", "stop-light"),
    "stop-filled": ("stop-rounded", "stop-fill"),
    "tablet": ("tablet", "device-tablet-light"),
    "text-select": ("text-select-start-rounded", "selection-all-light"),
    "trash-2": ("delete-rounded", "trash-light"),
    "triangle-alert": ("warning-rounded", "warning-light"),
    "tv": ("tv-rounded", "television-simple-light"),
    "undo-2": ("undo-rounded", "arrow-u-up-left-light"),
    "upload": ("upload-rounded", "upload-simple-light"),
    "user": ("person-rounded", "user-light"),
    "user-round": ("person-rounded", "user-light"),
    "users-round-collaboration": ("group-rounded", "users-three-light"),
    "volume": ("volume-mute-rounded", "speaker-none-light"),
    "volume-1": ("volume-down-rounded", "speaker-low-light"),
    "volume-2": ("volume-up-rounded", "speaker-high-light"),
    "volume-off": ("volume-off-rounded", "speaker-slash-light"),
    "volume-x": ("no-sound-rounded", "speaker-x-light"),
    "wifi-off": ("wifi-off-rounded", "wifi-slash-light"),
    "x": ("close-rounded", "x-light"),
}

MIRROR = {
    "panel-right-close": "panel-left-close",
    "panel-right-open": "panel-left-open",
    "redo-2": "undo-2",
}

# Lucide icons the pack has no counterpart for, redrawn at the pack's own stroke width.
RESTROKE = {"guitar", "picture-in-picture-2"}
THINNED = {
    "phosphor": {
        "image-off",
        "list-end",
        "list-start",
        "play-off",
        "repost",
        "shuffle-smart",
    },
}

STROKE = {
    "iconoir": 1.5,
    "solar": 1.5,
    "phosphor": 1.125,
}

SLASH = {
    "library-big-off": "library-big",
    "mic-off": "mic-vocal",
}

GAP = 1.6

TEMPLATE = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"'
    ' viewBox="{left} {top} {width} {height}" fill="none">{body}</svg>\n'
)


def wanted(pack):
    sources, packs = (MAP, PACKS) if pack in PACKS else (ADDED, LATER)
    slot = list(packs).index(pack)
    return {name: found[slot] for name, found in sources.items() if found[slot]}


def fetch(prefix, names):
    query = urllib.parse.urlencode({"icons": ",".join(sorted(set(names)))})
    ask = urllib.request.Request(
        f"{API}/{prefix}.json?{query}", headers={"User-Agent": "sonora-fetch-icons"}
    )
    with urllib.request.urlopen(ask, timeout=60) as answer:
        return json.load(answer)


def crossed(sheet, icon, pen):
    width = icon.get("width", sheet.get("width", 24))
    height = icon.get("height", sheet.get("height", 24))
    left = icon.get("left", sheet.get("left", 0))
    top = icon.get("top", sheet.get("top", 0))
    inset = width / 8
    line = f"M{left + inset} {top + inset}L{left + width - inset} {top + height - inset}"
    stroke = re.search(r'stroke-width="([\d.]+)"', icon["body"])
    unit = width / 24
    stroke = float(stroke.group(1)) if stroke else pen * unit
    gap = GAP * unit

    body = (
        f'<mask id="cut">'
        f'<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="white"/>'
        f'<path d="{line}" stroke="black" stroke-width="{stroke + 2 * gap}" stroke-linecap="round"/>'
        f"</mask>"
        f'<g mask="url(#cut)">{icon["body"]}</g>'
        f'<path d="{line}" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round"/>'
    )
    return render(sheet, {**icon, "body": body})


def flipped(sheet, icon):
    width = icon.get("width", sheet.get("width", 24))
    left = icon.get("left", sheet.get("left", 0))
    axis = 2 * left + width
    body = f'<g transform="translate({axis} 0) scale(-1 1)">{icon["body"]}</g>'
    return render(sheet, {**icon, "body": body})


def restroked(name, width):
    """The Lucide icon `name` with its stroke width set to `width`."""
    lucide = (ICONS / BASE / f"{name}.svg").read_text(encoding="utf-8")
    return re.sub(r'stroke-width="2"', f'stroke-width="{width}"', lucide, count=1)


def render(sheet, icon):
    return TEMPLATE.format(
        width=icon.get("width", sheet.get("width", 24)),
        height=icon.get("height", sheet.get("height", 24)),
        left=icon.get("left", sheet.get("left", 0)),
        top=icon.get("top", sheet.get("top", 0)),
        body=icon["body"],
    )


def main():
    kept = {path.stem for path in (ICONS / BASE).glob("*.svg")}
    stray = (set(MAP) | set(ADDED)) - kept
    if stray:
        sys.exit(f"not in {BASE}: {', '.join(sorted(stray))}")

    for sources, packs in ((MAP, PACKS), (ADDED, LATER)):
        short = [name for name, found in sources.items() if len(found) != len(packs)]
        if short:
            sys.exit(f"every name needs {len(packs)} sources: {', '.join(sorted(short))}")

    known = {**PACKS, **LATER}

    asked = sys.argv[1:] or list(known)
    strangers = set(asked) - set(known)
    if strangers:
        sys.exit(f"no such pack: {', '.join(sorted(strangers))}")

    for pack, prefix in known.items():
        if pack not in asked:
            continue
        picked = wanted(pack)
        answer = fetch(prefix, picked.values())
        icons = answer.get("icons", {})
        missing = sorted(answer.get("not_found", []))

        folder = ICONS / pack
        folder.mkdir(parents=True, exist_ok=True)
        for path in folder.glob("*.svg"):
            path.unlink()

        written = 0
        for name, source in sorted(picked.items()):
            icon = icons.get(source)
            if icon is None:
                continue
            (folder / f"{name}.svg").write_text(render(answer, icon), encoding="utf-8", newline="\n")
            written += 1

        for name, source in SLASH.items():
            if name in picked:
                continue
            icon = icons.get(picked.get(source, ""))
            if icon is None:
                continue
            (folder / f"{name}.svg").write_text(
                crossed(answer, icon, STROKE.get(pack, 1.5)), encoding="utf-8", newline="\n"
            )
            written += 1

        for name, source in MIRROR.items():
            icon = icons.get(picked.get(source, ""))
            if icon is None:
                continue
            (folder / f"{name}.svg").write_text(flipped(answer, icon), encoding="utf-8", newline="\n")
            written += 1

        width = STROKE.get(pack)
        for name in sorted(RESTROKE | THINNED.get(pack, set())):
            if width is None or name in picked:
                continue
            (folder / f"{name}.svg").write_text(restroked(name, width), encoding="utf-8", newline="\n")
            written += 1

        print(f"{pack}: {written}/{len(kept)} icons, {len(kept) - written} fall back to {BASE}")
        if missing:
            print(f"  unknown to {prefix}: {', '.join(missing)}")


if __name__ == "__main__":
    main()
