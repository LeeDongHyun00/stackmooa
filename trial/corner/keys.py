"""Question 2: from the key to the card. Usage: keys.py <native|alive|asleep|gone|gone-main|which>"""
import statistics
from lib import *
part = sys.argv[1]; tell('where', where())
ALT, S, TIMES = 0x12, 0x53, 10
import psutil
if part == 'which':
    app = App()
    tell('free or not', app.do('keys ' + ' '.join('Alt+S Alt+Space Alt+Tab Alt+Escape Alt+F4 Alt+D Alt+Q Ctrl+Space Ctrl+Alt+S Ctrl+Shift+S Ctrl+Alt+Space Ctrl+Shift+Space Alt+Shift+S Super+S Super+Shift+S Super+Alt+S Super+Ctrl+S Super+Space Super+W Super+N Super+A Super+J Super+Alt+Space Super+C Super+Shift+A Super+Shift+Space Super+Ctrl+Space Super+Y Super+F9 Ctrl+Alt+Delete F12 PrintScreen'.split())))
    app.do('free-keys'); app.do('keys Alt+S')
    second = App(); tell('a second program asks for the same', second.do('keys Alt+S')); second.end(); app.end(); save('keys-which'); sys.exit()
editor = Editor(); app = App()
if part == 'native': app.do('native')
if part in ('alive', 'asleep'):
    app.do('card full unseen'); app.wait('card painted'); 
    if part == 'asleep': app.do('hide card')
if part == 'gone-main': app.do('main'); app.do('hide main')
app.do('hold ' + part.split('-')[0]); app.do('keys Alt+S'); time.sleep(2)
area = t.RECT(); user.SystemParametersInfoW(0x30, 0, ctypes.byref(area), 0)
eye = Eye(area.right - 16 - 60, area.bottom - 16 - 240 + 14, 4, 4)
# Text well inside the card: it shows that the page is there and not only its plate.
words = Eye(area.right - 16 - 380 + 24, area.bottom - 16 - 240 + 70, 200, 60)
is_white = lambda: eye.look()[:3] == b'\xff\xff\xff'
def until(want, seconds=6):
    start = time.perf_counter(); last = start; gap = 0
    while time.perf_counter() - start < seconds:
        if want(): return time.time() * 1000
        gap = max(gap, time.perf_counter() - last); last = time.perf_counter()
def has_words():
    data = words.look(); return data[0:3] == b'\xff\xff\xff' and any(data[i] < 90 for i in range(0, len(data), 4))
class GUI(ctypes.Structure): _fields_ = [('size', t.DWORD), ('flags', t.DWORD), ('w', t.HWND * 6), ('caret', t.RECT)]
def in_menu():
    info = GUI(ctypes.sizeof(GUI)); user.GetGUIThreadInfo(0, ctypes.byref(info)); return bool(info.flags & 4)
rows, menus, fronts = [], 0, []
for i in range(TIMES):
    left = len(psutil.Process(app.process.pid).children(recursive=True)); heard = len(app.lines); key(ALT, True); time.sleep(.03); pressed = time.time() * 1000; key(S, True)
    white = until(is_white, 15); full = until(has_words, 2)
    if i == 1: shot(f'keys-{part}')
    fronts.append(front()); time.sleep(.5); released = time.time() * 1000; key(S, False); gone = until(lambda: not is_white()); key(ALT, False); time.sleep(.15); menus += in_menu(); tap(0x1B)
    told = app.heard('key down', heard)
    rows.append({'processes before': left, 'app_knows': told and round(told[0][0] - pressed, 1), 'plate': white and round(white - pressed, 1), 'words': full and round(full - pressed, 1), 'gone': gone and round(gone - released, 1)}); time.sleep(3 if part == 'gone' else .9)
tell('each (ms)', rows)
for what in ('app_knows', 'plate', 'words', 'gone'):
    values = sorted(r[what] for r in rows[1:] if r[what]); tell(what, {'first': rows[0][what], 'n': len(values), 'median': statistics.median(values) if values else None, 'least': values and values[0], 'most': values and values[-1]})
tell('in front while the card was open', sorted(set(fronts))); tell('times the editor was left in its menu', f'{menus} of {TIMES}')
seen = len(editor.lines)
# The person lets go of Alt first while S repeats: does an "s" land in the text?
key(ALT, True); key(S, True); time.sleep(.4); key(ALT, False); time.sleep(.05)
for _ in range(5): key(S, True); time.sleep(.03)
tell('card still open after Alt went first', is_white()); key(S, False); time.sleep(.4); tell('editor got then', [w for _, w in editor.lines[seen:]])
tell('native card at once', [w for _, w in app.lines if 'drawn' in w][:3]); tell('app said', [w for _, w in app.lines if 'fail' in w.lower() or 'drawn' in w][:6]); app.end()
if part == 'gone':
    # The program started again: its folder for the browser is there, no process is.
    again = []
    for _ in range(4):
        time.sleep(2); app = App(); app.do('hold gone'); app.do('keys Alt+S'); time.sleep(1.5); key(ALT, True); pressed = time.time() * 1000; key(S, True); full = until(has_words, 15); again.append(full and round(full - pressed)); time.sleep(.3); key(S, False); key(ALT, False); time.sleep(1); app.end()
    tell('words, program started again (ms)', again)
editor.end(); save(f'keys-{part}')
