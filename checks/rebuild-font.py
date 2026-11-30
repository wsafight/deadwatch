#!/usr/bin/env python3
"""Rebuild the subsetted NotoSansSC-UI.ttf from a full NotoSansCJKsc source font.

Scans apps/deadwatch/src and apps/deadwatch/assets/config for all used characters
so no UI text ever renders as a missing-glyph box while keeping WASM font size lean.
"""

import glob
import os
import sys
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont

DEFAULT_SOURCES = [
    os.path.expanduser("~/Library/Fonts/NotoSansCJKsc-Medium.otf"),
    os.path.expanduser("~/Library/Fonts/NotoSansCJKsc-Regular.otf"),
]
OUT_PATH = "apps/deadwatch/assets/fonts/NotoSansSC-UI.ttf"


def collect_chars() -> set[str]:
    chars = {chr(cp) for cp in range(0x20, 0x7F)}
    chars.update("·—…×≥≤−•★✦◆▲▼→←↑↓【】（）《》「」『』、。，！？：；·～")
    for root in ["apps/deadwatch/src", "apps/deadwatch/assets/config"]:
        for path in glob.glob(root + "/**/*", recursive=True):
            if os.path.isfile(path) and path.endswith((".rs", ".ron")):
                with open(path, encoding="utf-8", errors="ignore") as f:
                    for ch in f.read():
                        if ord(ch) >= 0x20:
                            chars.add(ch)
    return chars


def main() -> None:
    src = sys.argv[1] if len(sys.argv) > 1 else next((p for p in DEFAULT_SOURCES if os.path.exists(p)), None)
    if not src or not os.path.exists(src):
        sys.exit(f"Source NotoSansCJKsc font not found. Pass path as argv[1]. Tried: {DEFAULT_SOURCES}")

    chars = collect_chars()
    font = TTFont(src)
    options = Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    subsetter = Subsetter(options=options)
    subsetter.populate(unicodes=[ord(c) for c in chars])
    subsetter.subset(font)

    if "CFF " in font:
        try:
            from fontTools.cu2qu.otf2ttf import otf_to_ttf

            otf_to_ttf(font)
        except Exception as exc:
            print(f"Note: keeping CFF outlines ({exc})")

    font.save(OUT_PATH)
    cmap = set(font.getBestCmap().keys())
    cjk = [c for c in chars if "\u4e00" <= c <= "\u9fff"]
    missing = sorted(c for c in cjk if ord(c) not in cmap)
    size_kb = os.path.getsize(OUT_PATH) / 1024.0
    print(f"Rebuilt {OUT_PATH} ({size_kb:.1f} KiB, {len(cmap)} glyphs in cmap, {len(missing)} missing CJK)")
    if missing:
        print("Missing:", "".join(missing))
        sys.exit(1)


if __name__ == "__main__":
    main()
