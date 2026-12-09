"""Subsets the pixel font to the characters the game can draw: every
character in src/*.rs plus printable ASCII. Rerun after changing text.

    python3 scripts/fonts.py fusion-pixel-12px-proportional-zh_hans.ttf

The source is Fusion Pixel Font's 12 px proportional Simplified Chinese TTF
(https://github.com/TakWolf/fusion-pixel-font/releases). Needs fonttools
(`pip install fonttools`). Reports characters the font lacks, which raylib
would draw as '?'.
"""

import pathlib
import string
import subprocess
import sys

from fontTools.ttLib import TTFont

root = pathlib.Path(__file__).resolve().parent.parent
chars = set(string.printable) - set("\t\n\r\x0b\x0c")
for source in sorted((root / "src").glob("*.rs")):
    chars |= set(source.read_text(encoding="utf-8")) - set("\t\n\r")
text = "".join(sorted(chars))
out = root / "assets" / "fonts" / "FusionPixel12-subset.ttf"
cmap = TTFont(sys.argv[1]).getBestCmap()
missing = "".join(c for c in text if ord(c) not in cmap and not c.isspace() and ord(c) > 0x7F)
subprocess.run(
    [sys.executable, "-m", "fontTools.subset", sys.argv[1], f"--text={text}", f"--output-file={out}",
     "--layout-features=*", "--notdef-outline"],
    check=True,
)
print(f"{out.name}: {len(text)} characters, {out.stat().st_size // 1024} KB, missing: {missing or 'none'}")
