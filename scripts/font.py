"""Build the bundled Gizlet Sans fallback subset. Use fonttools 4.69.1."""
from pathlib import Path
import sys
from fontTools import subset
from fontTools.ttLib import TTFont
chars = set(range(32, 127))
for source in Path('src').glob('*.rs'):
    chars.update(ord(c) for c in source.read_text(encoding='utf-8') if ord(c) > 126)
font = TTFont(sys.argv[1], recalcTimestamp=False)
missing = chars - set(font.getBestCmap())
if missing:
    raise SystemExit('Font missing ' + str([chr(c) for c in missing]))
options = subset.Options()
options.hinting = False
job = subset.Subsetter(options=options)
job.populate(unicodes=chars)
job.subset(font)
font.save('assets/fonts/GizletSans-Bold.ttf')
Path('assets/fonts/glyphs.txt').write_text(''.join(map(chr, sorted(chars))), encoding='utf-8')
