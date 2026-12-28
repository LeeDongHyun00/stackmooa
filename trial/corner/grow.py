"""Question 4: a series of pictures of the growing card. Usage: grow.py <native|inside|window>"""
from PIL import Image, ImageDraw
from lib import *
part = sys.argv[1]; tell('where', where()); editor = Editor(); app = App()
if part == 'native': app.do('native')
if part == 'inside': app.do('card small seen')
if part == 'window': app.do('card full seen'); time.sleep(1); app.do('fill')
time.sleep(3); area = t.RECT(); user.SystemParametersInfoW(0x30, 0, ctypes.byref(area), 0)
wide, high = 420, 280; eye = Eye(area.right - wide, area.bottom - high, wide, high); eye.look(); empty_bug = 0; faults = []
line = {'native': 'native-card grow', 'inside': 'grow-inside', 'window': 'grow-window'}[part]
back = {'native': 'native-card shut', 'inside': None, 'window': 'fill'}[part]
def ring_at(data):
    """Where the middle of the teal ring is; the ring must not move while the card grows."""
    xs, ys = [], []
    for y in range(0, high, 2):
        for x in range(0, wide, 2):
            b, g, r = data[(y * wide + x) * 4:(y * wide + x) * 4 + 3]
            if abs(r - 0x1d) < 12 and abs(g - 0x9a) < 12 and abs(b - 0x8f) < 12: xs.append(x); ys.append(y)
    return ((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, len(xs)) if xs else None
for turn in range(5):
    if turn:
        if back: app.do(back)
        else: app.do('drop card'); time.sleep(.5); app.do('card small seen')
        time.sleep(2)
    frames = []; start = time.perf_counter(); worker = threading.Thread(target=app.do, args=(line,)); worker.start()
    while time.perf_counter() - start < .7: at = (time.perf_counter() - start) * 1000; frames.append((at, eye.look()))
    worker.join(); kept = [frames[0]] + [f for last, f in zip(frames, frames[1:]) if f[1] != last[1]]
    spots = [ring_at(f[1]) for f in kept]; rest = next((s for s in spots if s), (0, 0))
    away = [round(max(abs(s[0] - rest[0]), abs(s[1] - rest[1])), 1) if s else 'no ring' for s in spots]
    faults.append({'looks': len(frames), 'pictures': len(kept), 'ring away by px': away, 'at ms': [round(f[0]) for f in kept]})
    if turn == 1:
        chosen = kept[:20]; sheet = Image.new('RGB', (5 * (wide + 8), 4 * (high + 24)), '#666'); pen = ImageDraw.Draw(sheet)
        for i, (at, data) in enumerate(chosen): x, y = i % 5 * (wide + 8), i // 5 * (high + 24); sheet.paste(picture(eye, data), (x, y)); pen.text((x + 4, y + high + 4), f'{at:.0f} ms', fill='white')
        sheet.save(os.path.join(OUT, f'grow-{part}.png'))
tell('each', faults); tell('app said', [w for _, w in app.lines if 'grown' in w or 'fail' in w.lower()]); app.end(); editor.end(); save(f'grow-{part}')
