"""Question 1: memory and processor time of the ways to have a ring all day. Usage: cost.py <group>"""
import sys, time, psutil
from lib import *
SETTLE, WATCH = 10, 25
GPU_OFF = {'CORNER_BROWSER_ARGS': '--disable-gpu --in-process-gpu --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --renderer-process-limit=1'}
ways = {
 'tray': [('tray only', [], None)],
 'web': [('web still', ['web'], None), ('web 35 smooth', ['web', 'web-beat 35 smooth'], None), ('web 35 jump', ['web', 'web-beat 35 jump'], None)],
 'web-tuned': [('web tuned still', ['web'], GPU_OFF), ('web tuned 35 smooth', ['web', 'web-beat 35 smooth'], GPU_OFF)],
 'native': [('native still', ['native'], None), ('native 35 smooth', ['native', 'native-beat 35 smooth'], None), ('native 35 jump', ['native', 'native-beat 35 jump'], None), ('native after a card', ['native', 'native-card open', 'native-card shut'], None)],
 'main': [('main hidden', ['main', 'hide main'], None), ('main hidden + web 35 smooth', ['main', 'hide main', 'web', 'web-beat 35 smooth'], None), ('main dropped + native 35 smooth', ['native', 'native-beat 35 smooth', 'main', 'drop main'], None), ('card asleep', ['card full unseen', 'hide card'], None)],
}
tell('where', where())
dwm = next((p for p in psutil.process_iter(['name']) if p.info['name'] == 'dwm.exe'), None)
def kind(p):
    try: return next((a[7:] for a in p.cmdline() if a.startswith('--type=')), 'browser' if 'webview' in p.name().lower() else 'app')
    except psutil.Error: return 'gone'
cpu = lambda ps: {p.pid: sum(p.cpu_times()[:2]) for p in ps if p.is_running()}
for name, commands, env in ways[sys.argv[1]]:
    app = App(env)
    for line in commands: app.do(line); time.sleep(.5)
    time.sleep(SETTLE)
    root = psutil.Process(app.process.pid); family = [root, *root.children(recursive=True)]
    before, d0, started = cpu(family), sum(dwm.cpu_times()[:2]) if dwm else 0, time.time()
    time.sleep(WATCH)
    took, after, d1 = time.time() - started, cpu(family), sum(dwm.cpu_times()[:2]) if dwm else 0
    parts = {}
    for p in family:
        m = p.memory_full_info(); part = parts.setdefault(kind(p), {'n': 0, 'private_ws_mb': 0, 'commit_mb': 0, 'ws_mb': 0, 'cpu_pct': 0}); part['n'] += 1
        part['private_ws_mb'] += m.uss / 2**20; part['commit_mb'] += m.private / 2**20; part['ws_mb'] += m.rss / 2**20
        part['cpu_pct'] += (after[p.pid] - before[p.pid]) / took * 100
    total = {k: round(sum(p[k] for p in parts.values()), 2) for k in ('n', 'private_ws_mb', 'commit_mb', 'ws_mb', 'cpu_pct')}
    tell(name, {'all': total, 'dwm_cpu_pct': round((d1 - d0) / took * 100, 2), 'parts': {k: {a: round(b, 2) for a, b in v.items()} for k, v in parts.items()}})
    shot(f'cost-{name.replace(" ", "-")}', (user.GetSystemMetrics(0) - 300, user.GetSystemMetrics(1) - 300, 300, 300))
    app.end()
save(f'cost-{sys.argv[1]}')
