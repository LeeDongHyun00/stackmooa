"""Questions 5 to 7. Every step may fail on a runner; then it says so and the next one goes on."""
import traceback, winreg
from lib import *
tell('where', where())
def step(what):
    def run(work):
        try: tell(what, work())
        except Exception as error: traceback.print_exc(); tell(what, f'NOT TRIED: {error!r}')
    return run
def taskbar():
    l, top, r, b = (lambda x: (x.left, x.top, x.right, x.bottom))(bar()); area = t.RECT(); user.SystemParametersInfoW(0x30, 0, ctypes.byref(area), 0); return {'bar': [l, top, r, b], 'work': [area.left, area.top, area.right, area.bottom]}
def bar():
    r = t.RECT(); user.GetWindowRect(user.FindWindowW('Shell_TrayWnd', None), ctypes.byref(r)); return r
app = App(); app.do('native'); app.do('web'); time.sleep(3); sense = lambda: next(w for w in app.do('sense') if w.startswith('sense'))
def ring_seen(title):
    """Is it the ring that one sees and hits at its middle?"""
    l, top, r, b = rect(title); hit = user.WindowFromPoint(t.POINT((l + r) // 2, (top + b) // 2)); root = user.GetAncestor(t.HWND(hit), 2) if hit else 0
    return {'rect': [l, top, r, b], 'on top': root == user.FindWindowW(None, title)}
app.do('drop ring')
@step('desktop in front')
def _(): return sense()
@step('maximized-like editor')
def _():
    e = Editor(); time.sleep(1); found = sense(); e.end(); return found
@step('full screen')
def _():
    e = Editor('full'); time.sleep(2); found = [sense(), ring_seen('corner-native')]; shot('places-full-screen'); e.end(); return found
@step('presentation settings')
def _():
    path = r'C:\Windows\System32\PresentationSettings.exe'
    if not os.path.exists(path): return 'the program is not there'
    subprocess.run([path, '/start'], timeout=20); time.sleep(2); found = sense(); subprocess.run([path, '/stop'], timeout=20); return found
@step('input: keys, then only the mouse')
def _():
    time.sleep(1.5); rest = sense(); tap(0x10); typed = sense(); time.sleep(1); user.SetCursorPos(300, 300); jumped = sense(); send(INPUT(0, EITHER(mouse=MOUSE(5, 5, 0, 1, 0, 0)))); return [rest, typed, 'SetCursorPos: ' + jumped, 'mouse moved: ' + sense()]
@step('another screen size')
def _():
    class MODE(ctypes.Structure): _fields_ = [('name', t.WCHAR * 32), ('v', t.WORD * 4), ('fields', t.DWORD), ('rest', ctypes.c_byte * 16), ('more', ctypes.c_short * 5), ('form', t.WCHAR * 32), ('px', t.WORD), ('bits', t.DWORD), ('w', t.DWORD), ('h', t.DWORD), ('tail', ctypes.c_byte * 40)]
    old = (user.GetSystemMetrics(0), user.GetSystemMetrics(1)); mode = MODE(); mode.v[2] = ctypes.sizeof(MODE); size = (1280, 800) if old[0] != 1280 else (1024, 768)
    user.EnumDisplaySettingsW(None, -1, ctypes.byref(mode)); mode.w, mode.h = size; mode.fields = 0x180000; code = user.ChangeDisplaySettingsW(ctypes.byref(mode), 0); time.sleep(2)
    found = {'code': code, 'from': old, 'to': (user.GetSystemMetrics(0), user.GetSystemMetrics(1)), 'ring': ring_seen('corner-native'), 'heard': [w for _, w in app.heard('native heard')]}
    mode.w, mode.h = old; user.ChangeDisplaySettingsW(ctypes.byref(mode), 0); time.sleep(2); return found
@step('another scale')
def _():
    class MODE(ctypes.Structure): _fields_ = [('name', t.WCHAR * 32), ('v', t.WORD * 4), ('fields', t.DWORD), ('rest', ctypes.c_byte * 16), ('more', ctypes.c_short * 5), ('form', t.WCHAR * 32), ('px', t.WORD), ('bits', t.DWORD), ('w', t.DWORD), ('h', t.DWORD), ('tail', ctypes.c_byte * 40)]
    mode = MODE(); mode.v[2] = ctypes.sizeof(MODE); user.EnumDisplaySettingsW(None, -1, ctypes.byref(mode)); mode.w, mode.h, mode.fields = 1920, 1080, 0x180000; user.ChangeDisplaySettingsW(ctypes.byref(mode), 0); time.sleep(2)
    def own(title):
        x = ctypes.c_uint(); ctypes.windll.shcore.GetDpiForMonitor(user.MonitorFromPoint(t.POINT(1, 1), 1), 0, ctypes.byref(x), ctypes.byref(x)); window = user.FindWindowW(None, title)
        return {'screen says': x.value, 'window says': user.GetDpiForWindow(window), 'rect': rect(title)}
    app.do('web'); time.sleep(2); both = lambda: {k: own(k) for k in ('corner-native', 'corner-ring')}
    mark = len(app.lines); before = both(); user.SystemParametersInfoW(0x9F, 2, None, 1); time.sleep(3); after = both(); shot('places-scale'); second = App(); app.do('drop ring'); app.do('native-card open'); time.sleep(1); shot('places-scale-card'); second.do('web'); time.sleep(2); fresh = own('corner-ring'); second.end()
    user.SystemParametersInfoW(0x9F, 0, None, 1); time.sleep(2); app.do('native-card shut')
    return {'before': before, 'after': after, 'a page made after': fresh, 'heard': [w for _, w in app.heard('native heard', mark)][:8]}
@step('do not disturb')
def _():
    import uiautomation as ui
    found = [sense()]
    for turn in range(2):
        tap(0x5B, 0x4E); time.sleep(3); shot(f'places-quiet-{turn}')
        button = ui.Control(searchDepth=12, RegexName='(?i).*do not disturb.*')
        if not button.Exists(6): return found + ['no such button']
        found.append(button.Name)
        try: button.GetPattern(ui.PatternId.TogglePattern).Toggle()
        except Exception: button.Click(simulateMove=False)
        time.sleep(1.5); tap(0x1B); time.sleep(1.5); found.append(sense())
    return found
def desktops(title, open_line):
    app.do(open_line) if open_line else None; time.sleep(1.5); before = ring_seen(title); tap(0x5B, 0x11, 0x44); time.sleep(3); shot(f'places-desktop-{title}'); cloaked = ctypes.c_int()
    ctypes.windll.dwmapi.DwmGetWindowAttribute(t.HWND(user.FindWindowW(None, title)), 14, ctypes.byref(cloaked), 4); after = ring_seen(title); tap(0x5B, 0x11, 0x73); time.sleep(2)
    return {'before': before, 'on the new desktop': after, 'cloaked': cloaked.value}
@step('virtual desktop, native')
def _(): return desktops('corner-native', None)
@step('virtual desktop, web')
def _(): found = desktops('corner-ring', 'web'); app.do('drop ring'); return found
def restart_explorer():
    subprocess.run(['taskkill', '/f', '/im', 'explorer.exe'], capture_output=True); time.sleep(3)
    if not user.FindWindowW('Shell_TrayWnd', None): subprocess.Popen(['explorer.exe'])
    time.sleep(9); clear()
@step('explorer again')
def _(): before = taskbar(); restart_explorer(); shot('places-explorer-again'); return {'before': before, 'after': taskbar(), 'ring': ring_seen('corner-native')}
PATH = r'Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3'
def set_bar(state, edge):
    # Explorer writes its own state when it ends in order, so it is ended hard.
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, PATH, 0, winreg.KEY_ALL_ACCESS) as place:
        data = bytearray(winreg.QueryValueEx(place, 'Settings')[0]); data[8], data[12] = state, edge; winreg.SetValueEx(place, 'Settings', 0, winreg.REG_BINARY, bytes(data))
    restart_explorer(); shot(f'places-bar-{state}-{edge}'); return {**taskbar(), 'ring': ring_seen('corner-native')}
for name, state, edge in (('taskbar at the top', 2, 1), ('taskbar at the right', 2, 2), ('taskbar hides itself', 3, 3)):
    @step(name)
    def _(): return set_bar(state, edge)
tell('heard in all', [w for _, w in app.heard('native heard')][-12:]); app.end(); save('places')
