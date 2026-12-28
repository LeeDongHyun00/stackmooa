"""From the drawn card into the large window: is there a moment with neither, or with an empty window? Usage: handover.py <ready|early|asleep>"""
import psutil
from PIL import Image, ImageDraw
from lib import *
part = sys.argv[1]; tell('where', where()); editor = Editor(); app = App(); app.do('native'); time.sleep(1); wide, high = 1024, 716; eye = Eye(0, 0, wide, high); rounds = []
def used():
    try: root = psutil.Process(app.process.pid); return sum(sum(p.cpu_times()[:2]) for p in [root, *root.children(recursive=True)])
    except psutil.Error: return 0
near = lambda p, c: all(abs(a - b) < 10 for a, b in zip(p, c))
# Points of the window that the card does not cover, and points of the card that the window does not cover.
WINDOW = [(x, y) for x in range(80, 600, 40) for y in range(140, 620, 40)] + [(x, y) for x in range(620, 940, 40) for y in range(140, 440, 40)]
CARD = [(x, 690) for x in range(660, 940, 20)] + [(990, y) for y in range(490, 640, 20)]
def look_at(data):
    at = lambda x, y: tuple(data[(y * wide + x) * 4 + i] for i in (2, 1, 0)); seen = [at(*p) for p in WINDOW]
    count = lambda c: round(sum(near(p, c) for p in seen) / len(seen), 2)
    return {'page': count((0xcf, 0xe6, 0xdf)), 'empty': count((255, 0, 255)), 'white': count((255, 255, 255)), 'card': round(sum(near(at(*p), (255, 255, 255)) for p in CARD) / len(CARD), 2)}
for turn in range(6):
    app.do('native-card open'); time.sleep(.6); cpu = used(); lines = len(app.lines)
    typed = len(editor.heard('key a'))
    if part != 'asleep' or turn == 0: app.do('large')
    if part != 'early':
        for _ in range(20): tap(0x41); time.sleep(.05)
        time.sleep(1.5)
    letters = len(editor.heard('key a')) - typed; painted = app.heard('large painted', lines)
    frames = []; start = time.perf_counter(); worker = threading.Thread(target=app.do, args=('hand-over',)); worker.start(); most = 6 if part == 'early' else 1.3
    done = None
    while time.perf_counter() - start < most:
        at = (time.perf_counter() - start) * 1000; data = eye.look()
        if not frames or data != frames[-1][1]: frames.append((at, data))
        if done is None and not worker.is_alive(): done = time.perf_counter()
        if done and time.perf_counter() - done > .8: break
        if len(frames) > 150: break
    worker.join(); seen = [(round(at), look_at(d)) for at, d in frames]
    gap = [s for s in seen if s[1]['card'] < .9 and s[1]['page'] < .9]; blank = [s for s in seen if s[1]['empty'] > 0 or s[1]['white'] > .05]
    whole = next((at for at, s in seen if s['page'] >= .97), None)
    rounds.append({'neither card nor page': gap[:3], 'empty window': blank[:4], 'page whole after ms': whole, 'card gone after ms': next((at for at, s in seen if s['card'] < .5), None), 'pictures': len(frames), 'letters that arrived of 20': letters, 'cpu s to make the page': round(used() - cpu, 2), 'painted out of sight': bool(painted), 'front': front()})
    if turn in (0, 1):
        few = frames[:16]; sheet = Image.new('RGB', (4 * 520, 4 * 380), '#666'); pen = ImageDraw.Draw(sheet)
        for i, (at, d) in enumerate(few): x, y = i % 4 * 520, i // 4 * 380; sheet.paste(picture(eye, d).resize((512, 358)), (x, y)); pen.text((x + 4, y + 362), f'{at:.0f} ms', fill='white')
        sheet.save(os.path.join(OUT, f'handover-{part}-{turn}.png'))
    app.do('hide main' if part == 'asleep' else 'drop main'); time.sleep(3 if part == 'early' else 1.2); click(200, 300); time.sleep(.3)
for i, r in enumerate(rounds): tell(f'round {i}', r)
tell('app said', [w for _, w in app.lines if 'handover' in w or 'FAIL' in w][:8]); app.end(); editor.end(); save(f'handover-{part}')
