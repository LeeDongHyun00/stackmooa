"""Cuts Wanted Sans down to one weight and to the letters the small window needs: Latin, the 2,350 usual Korean syllables, and whatever the texts use.
Needs `pip install fonttools brotli`. Run it here after a new letter comes into the texts (the test `every_letter_of_the_texts_is_in_the_font` tells)."""
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HERE = Path(__file__).parent
ROOT = HERE.parents[3]
WEIGHT = 650

font = instantiateVariableFont(TTFont(ROOT / "src/assets/fonts/WantedSansVariable.woff2", recalcTimestamp=False), {"wght": WEIGHT})
font.flavor = None
usual = {bytes([row, cell]).decode("euc-kr") for row in range(0xB0, 0xC9) for cell in range(0xA1, 0xFF)}
latin = {chr(code) for code in [*range(0x20, 0x7F), *range(0xA0, 0x180)]}
texts = {letter for language in ("ko", "en") for letter in (ROOT / f"docs/stage1/locales/{language}.json").read_text("utf-8")}

options = subset.Options(hinting=False, notdef_outline=True, layout_features=["kern"], name_IDs=[0, 1, 2, 13, 14])
cutter = subset.Subsetter(options)
cutter.populate(unicodes=[ord(letter) for letter in usual | latin | texts | set("…")])
cutter.subset(font)
font.save(HERE / "WantedSans-edge.ttf")
