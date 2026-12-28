"""Opens the real app out of sight and looks at its small window from outside: place, mouse, keyboard, restart, switch, full screen, screen reader, cost."""
import ctypes, ctypes.wintypes as W, json, os, pathlib, sqlite3, subprocess, sys, time, tkinter, traceback
import psutil
from PIL import ImageGrab

u = ctypes.WinDLL("user32", use_last_error=True)
ctypes.windll.shcore.SetProcessDpiAwareness(2)
u.FindWindowW.restype = u.GetForegroundWindow.restype = W.HWND
u.GetWindowLongPtrW.restype = ctypes.c_ssize_t
OUT = pathlib.Path("out"); OUT.mkdir(exist_ok=True)
DB = pathlib.Path(os.environ["LOCALAPPDATA"]) / "io.github.stackmooa.desktop" / "stackmooa.db"
EXE = next(pathlib.Path("src-tauri/target/debug").glob("stackmooa.exe")).resolve()
results = []

def check(name, ok, told=""):
    results.append((bool(ok), name, str(told)))
    print("ok  " if ok else "FAIL", name, told, flush=True)

def edge():
    return u.FindWindowW("stackmooa-edge", None)

def rect(h):
    r = W.RECT(); u.GetWindowRect(W.HWND(h), ctypes.byref(r)); return r.left, r.top, r.right, r.bottom

def visible():
    h = edge(); return bool(h) and bool(u.IsWindowVisible(W.HWND(h)))

def until(what, seconds=8):
    end = time.time() + seconds
    while time.time() < end:
        if what(): return True
        time.sleep(0.03)
    return bool(what())

def shot(name):
    ImageGrab.grab().crop((1000 if size[0] > 1100 else 0, max(0, size[1] - 420), size[0], size[1])).save(OUT / f"{name}.png")

refused = []
def input_desktop():
    u.OpenInputDesktop.restype = W.HANDLE; d = u.OpenInputDesktop(0, False, 1)
    if not d: return f"none, error {ctypes.get_last_error()}"
    name = ctypes.create_unicode_buffer(100); u.GetUserObjectInformationW(W.HANDLE(d), 2, name, 200, None); u.CloseDesktop(W.HANDLE(d)); return name.value
def mouse(x, y):
    x, y = int(x), int(y); ctypes.set_last_error(0); done = u.SetCursorPos(x, y); error = ctypes.get_last_error(); u.mouse_event(1, 0, 0, 0, 0)
    at = W.POINT(); u.GetCursorPos(ctypes.byref(at))
    if (at.x, at.y) != (x, y):
        clip = W.RECT(); u.GetClipCursor(ctypes.byref(clip))
        told = {"wanted": (x, y), "at": (at.x, at.y), "set": done, "error": error, "clip": (clip.left, clip.top, clip.right, clip.bottom), "desktop": input_desktop(), "front": front()}
        if len(refused) < 12: print("mouse refused:", told, flush=True)
        refused.append(told)
def down(): u.mouse_event(2, 0, 0, 0, 0)
def up(): u.mouse_event(4, 0, 0, 0, 0)
def setting(name, value):
    with sqlite3.connect(DB, timeout=10) as db:
        db.execute("INSERT INTO setting (name, value_json) VALUES (?, ?) ON CONFLICT (name) DO UPDATE SET value_json = excluded.value_json", (name, json.dumps(value)))
def main_window():
    found = []
    @ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def each(h, _):
        pid = W.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(pid)); r = rect(h)
        if pid.value == app.pid and u.IsWindowVisible(h) and r[2] - r[0] > 600: found.append(h)
        return True
    u.EnumWindows(each, 0); return found
def start():
    global app
    app = subprocess.Popen([str(EXE), "--hidden"])
    return until(visible, 30)
def app_starts():
    global app
    app = subprocess.Popen([str(EXE), "--hidden"])
def animations(wanted=None):
    if wanted is not None: u.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(int(wanted)), 3)
    now = W.BOOL(); u.SystemParametersInfoW(0x1042, 0, ctypes.byref(now), 0); return bool(now.value)
def stop(): app.kill(); app.wait(); time.sleep(1)

size = (u.GetSystemMetrics(0), u.GetSystemMetrics(1))
free = W.RECT(); u.SystemParametersInfoW(48, 0, ctypes.byref(free), 0)
def corner(): return free.right - 18, free.bottom - 18

def clear():
    for _ in range(4):
        for exe in ("WWAHost.exe", "CloudExperienceHost.exe", "UserOOBEBroker.exe", "CloudExperienceHostBroker.exe"): subprocess.run(["taskkill", "/f", "/im", exe], capture_output=True)
        time.sleep(1)
def front():
    h = u.GetForegroundWindow(); c = ctypes.create_unicode_buffer(200); u.GetClassNameW(W.HWND(h), c, 200); return c.value, rect(h) if h else None
def shell(name, *keys):
    """The start menu and Alt+Tab, held for a while"""
    for k in keys: u.keybd_event(k, 0, 0, 0)
    if name != "alt-tab":
        for k in reversed(keys): u.keybd_event(k, 0, 2, 0)
    seen, fronts = [], set()
    for _ in range(30): time.sleep(.1); seen.append(visible()); fronts.add(str(front()))
    if name == "alt-tab":
        for k in reversed(keys): u.keybd_event(k, 0, 2, 0)
    else: u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0)
    time.sleep(.5); check(f"stays through {name}", all(seen), fronts)

class MODE(ctypes.Structure): _fields_ = [('name', W.WCHAR * 32), ('v', W.WORD * 4), ('fields', W.DWORD), ('rest', ctypes.c_byte * 16), ('more', ctypes.c_short * 5), ('form', W.WCHAR * 32), ('px', W.WORD), ('bits', W.DWORD), ('w', W.DWORD), ('h', W.DWORD), ('tail', ctypes.c_byte * 40)]
def run():
    clear()
    mouse(200, 200)
    typed = tkinter.Tk(); typed.geometry("500x200+100+100"); text = tkinter.Text(typed); text.pack(); typed.update(); typed.focus_force(); text.focus_set(); typed.update()
    before = u.GetForegroundWindow()
    app_starts(); time.sleep(10); check("off as long as nobody switched it on", not visible() and app.poll() is None)
    setting("edge_window", True); check("it is there", until(visible, 15))
    time.sleep(2); typed.update()
    h = edge(); ex = u.GetWindowLongPtrW(W.HWND(h), -20); r = rect(h)
    check("layered, never active, on top, not in the taskbar", all(ex & b for b in (0x80000, 0x8000000, 8, 0x80)), hex(ex))
    check("56 points large in the corner above the taskbar", (r[2] - r[0], r[3] - r[1], r[2], r[3]) == (56, 56, *corner()), (r, size, corner()))
    check("the other program keeps the keyboard", u.GetForegroundWindow() == before)
    check("no large window", not main_window()); shot("1-point")

    mouse((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
    check("pointing opens the line", until(lambda: rect(h)[2] - rect(h)[0] > 100)); time.sleep(.1); shot("2-grows"); time.sleep(.5); shot("3-line")
    line = rect(h); check("it grows to the left only", line[1:] == r[1:], line)
    mouse(200, 200); check("leaving closes it", until(lambda: rect(h) == r), rect(h))
    check("still the keyboard of the other program", u.GetForegroundWindow() == before)

    # Beside the plate a click goes below.
    hit = u.WindowFromPoint(W.POINT(r[0] + 1, r[1] + 1)); check("the corner beside the ring belongs to what lies below", hit != h)

    # Screen reader
    try:
        import comtypes.client
        comtypes.client.GetModule("UIAutomationCore.dll")
        from comtypes.gen import UIAutomationClient as A
        uia = comtypes.client.CreateObject("{ff48dba4-60ef-4201-aa87-54103eef594e}", interface=A.IUIAutomation)
        root = uia.ElementFromHandle(h)
        button = root.FindFirst(4, uia.CreatePropertyCondition(30003, 50000))
        told = (root.CurrentName, button.CurrentName if button else None)
        check("a screen reader finds a button with the sentence", button and "StackMooa" not in button.CurrentName and len(button.CurrentName) > 5, ascii(told))
        first = button.CurrentName
    except Exception: check("screen reader", False, traceback.format_exc()); button = None

    # Cost, still
    p = psutil.Process(app.pid); a = p.cpu_times(); t = time.time(); time.sleep(20); b = p.cpu_times()
    check("cost of the whole app while still, % of a core", (b.user + b.system - a.user - a.system) / (time.time() - t) * 100 < 0.5, round((b.user + b.system - a.user - a.system) / (time.time() - t) * 100, 3))
    print("memory MB", round(p.memory_info().private / 1e6, 1), "threads", p.num_threads())

    # Dragging
    mouse((r[0] + r[2]) / 2, (r[1] + r[3]) / 2); time.sleep(.5); down(); time.sleep(.1)
    for i in range(20): mouse(r[0] + 28 - i * (r[0] - 60) / 19, r[1] - i * 15); time.sleep(.02)
    time.sleep(.1); held = rect(h); check("follows the mouse as a ring", held[2] - held[0] == 56, held); up()
    check("jumps to the side", until(lambda: rect(h)[0] == 18), rect(h)); left = rect(h); mouse(500, 200); time.sleep(.3)
    check("a drag opens no window", not main_window()); shot("4-left")
    stop(); check("there again after a restart", start()); time.sleep(1.5); h = edge()
    check("at the same place", rect(h) == left, (rect(h), left))
    mouse(left[0] + 28, left[1] + 28); time.sleep(.8); check("grows to the right here", rect(h)[0] == 18 and rect(h)[2] > 100, rect(h))
    ImageGrab.grab(bbox=(0, left[1] - 60, 500, left[1] + 120)).save(OUT / "5-line-left.png"); mouse(500, 200)

    # Switch
    check("still seen", visible()); setting("edge_window", False); check("switched off it goes", until(lambda: not visible()))
    setting("edge_window", True); check("switched on it comes", until(visible))

    shell("the start menu", 0x5B); shell("the search", 0x5B, 0x53); shell("alt-tab", 0x12, 0x09); shell("all windows", 0x5B, 0x09)
    typed.focus_force(); typed.update()
    # Full screen
    full = tkinter.Toplevel(typed); full.overrideredirect(True); full.geometry(f"{size[0]}x{size[1]}+0+0"); full.configure(bg="black"); full.update(); full.focus_force(); full.update()
    own = u.GetAncestor(full.winfo_id(), 2); u.SetForegroundWindow(own)
    def gone(): full.update(); return not visible()
    check("seen before full screen", visible()); check("steps aside for full screen", until(gone), u.GetForegroundWindow() == own); full.destroy(); typed.update()
    def back(): typed.update(); return visible()
    check("comes back", until(back))

    # A game: it changes the resolution and fills the screen in the same moment
    def mode_of(which): m = MODE(); m.v[2] = ctypes.sizeof(MODE); u.EnumDisplaySettingsW(None, which, ctypes.byref(m)); return m
    usual, modes, i = mode_of(-1), set(), 0
    while (m := mode_of(i)).w: modes.add((m.w, m.h)); i += 1
    others = [one for one in sorted(modes) if one != (usual.w, usual.h) and one[0] >= 1024]; results = []
    for turn in range(3):
        m = mode_of(-1); m.w, m.h = others[turn % len(others)]; m.fields = 0x180000
        full = tkinter.Toplevel(typed); full.overrideredirect(True); full.configure(bg="black"); full.geometry(f"{m.w}x{m.h}+0+0"); full.update()
        u.ChangeDisplaySettingsW(ctypes.byref(m), 0); full.geometry(f"{m.w}x{m.h}+0+0"); full.focus_force(); full.update(); own = u.GetAncestor(full.winfo_id(), 2); u.SetForegroundWindow(own); full.update()
        until(gone, 6); t = time.time()
        while time.time() - t < 4: full.update(); time.sleep(.1)
        results.append((m.w, m.h, not visible(), u.GetForegroundWindow() == own)); u.ChangeDisplaySettingsW(ctypes.byref(usual), 0); full.destroy(); typed.update(); until(back, 10); time.sleep(3)
    check("steps aside for a game that changes the resolution", all(one[2] for one in results), results)
    # Switched off in the same moment as Windows tells of a change
    off = []
    for _ in range(3):
        setting("edge_window", False)
        for _ in range(12): u.SendMessageTimeoutW(W.HWND(0xffff), 0x1A, 0, None, 2, 200, None); time.sleep(.5)
        off.append(not visible()); setting("edge_window", True); until(visible, 12)
    check("goes when switched off while Windows changes something", all(off), off); time.sleep(3)
    check("and is back at its place", rect(h) == left, (rect(h), left))

    # Explorer started again
    subprocess.run(["taskkill", "/f", "/im", "explorer.exe"], capture_output=True); time.sleep(3)
    subprocess.Popen(["explorer.exe"]); time.sleep(6); clear(); check("there after Explorer started again", visible() and rect(h)[0] == 18, rect(h))
    u.SystemParametersInfoW(48, 0, ctypes.byref(free), 0)

    # Press
    u.WindowFromPoint.argtypes = [W.POINT]; u.WindowFromPoint.restype = W.HWND; u.GetAncestor.restype = W.HWND; below = []
    for _ in range(6):
        mouse(left[0] + 28, left[1] + 28); time.sleep(.5); at = W.POINT(); u.GetCursorPos(ctypes.byref(at)); under = u.GetAncestor(W.HWND(u.WindowFromPoint(at)), 2)
        name = ctypes.create_unicode_buffer(200); u.GetClassNameW(W.HWND(under), name, 200); below.append((name.value, at.x, at.y, under == h, front()))
        down(); time.sleep(.05); up()
        if until(main_window, 10): break
        mouse(500, 10); time.sleep(1)
    print("under the mouse at each press:", below)
    check("the first press that reaches the ring opens the large window", main_window() and all(not one[3] for one in below[:-1]) and below[-1][3], below); time.sleep(2); check("and the line is closed", rect(h)[2] - rect(h)[0] == 56, rect(h))
    ImageGrab.grab().save(OUT / "6-open.png"); mouse(500, 10)
    try:
        def words(): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30003, 50000)).CurrentName
        def demo(): return uia.ElementFromHandle(main_window()[0]).FindFirst(4, uia.CreatePropertyCondition(30005, "Look around with demo data"))
        check("the page has its demo button", until(demo, 30)); presses = 0
        while presses < 4 and demo():
            presses += 1; demo().GetCurrentPattern(10000).QueryInterface(A.IUIAutomationInvokePattern).Invoke(); until(lambda: not demo(), 8)
        check("the page is in the demo", not demo(), f"after {presses} presses")
        check("the demo reaches the small window and is called one", until(lambda: words().startswith("Demo data"), 5), ascii(words()))
    except Exception: check("demo", False, traceback.format_exc())
    if main_window(): u.PostMessageW(main_window()[0], 0x10, 0, 0)
    check("the large window closes", until(lambda: not main_window())); time.sleep(2)
    check("closing it leaves the ring", visible() and rect(h) == left, (visible(), rect(h), left))
    try:
        root = uia.ElementFromHandle(h); button = root.FindFirst(4, uia.CreatePropertyCondition(30003, 50000))
        button.GetCurrentPattern(10000).QueryInterface(A.IUIAutomationInvokePattern).Invoke()
        check("a screen reader can press it", until(main_window, 15))
    except Exception: check("a screen reader can press it", False, traceback.format_exc())
    # The small window ends by itself: the switch says so, and pressing it brings the window back.
    try:
        def named(name): return uia.ElementFromHandle(main_window()[0]).FindFirst(4, uia.CreatePropertyCondition(30005, name))
        def is_on(): return bool(named(SWITCH).GetCurrentPattern(10015).QueryInterface(A.IUIAutomationTogglePattern).CurrentToggleState)
        def settings_open(): named("Settings").GetCurrentPattern(10000).QueryInterface(A.IUIAutomationInvokePattern).Invoke(); return until(lambda: named(SWITCH), 10)
        SWITCH = "Small window at the edge of the screen"
        until(lambda: named("Settings"), 15); settings_open(); time.sleep(1); check("the switch says on while the window is there", is_on())
        u.PostThreadMessageW(u.GetWindowThreadProcessId(W.HWND(h), None), 0x12, 0, 0); check("the small window has ended", until(lambda: not edge(), 5) and app.poll() is None)
        u.PostMessageW(main_window()[0], 0x10, 0, 0); until(lambda: not main_window()); subprocess.Popen([str(EXE)]); until(main_window, 20); time.sleep(2)
        if not named(SWITCH): settings_open()
        check("then the switch says off", until(lambda: not is_on(), 8))
        named(SWITCH).GetCurrentPattern(10015).QueryInterface(A.IUIAutomationTogglePattern).Toggle()
        check("pressed it brings the window back", until(visible, 15)); time.sleep(1); h = edge(); check("and says on", is_on())
    except Exception: check("the switch of a window that has ended", False, traceback.format_exc())
    if main_window(): u.PostMessageW(main_window()[0], 0x10, 0, 0)
    until(lambda: not main_window()); clear(); mouse(500, 10); shot("7-demo")
    mode = MODE(); mode.v[2] = ctypes.sizeof(MODE); sizes = set(); i = 0
    while u.EnumDisplaySettingsW(None, i, ctypes.byref(mode)): sizes.add((mode.w, mode.h)); i += 1
    u.EnumDisplaySettingsW(None, -1, ctypes.byref(mode)); mode.w, mode.h = max(sizes, key=lambda one: one[0] * one[1]); mode.fields = 0x180000; u.ChangeDisplaySettingsW(ctypes.byref(mode), 0); time.sleep(2)
    setting("edge_window_spot", {"screen": None, "side": "right", "along": 1.0}); stop(); start(); time.sleep(2); h = edge(); done = set()
    for step in range(6):
        u.SystemParametersInfoW(0x9F, step, None, 1); time.sleep(3); x = ctypes.c_uint()
        ctypes.windll.shcore.GetDpiForMonitor(u.MonitorFromPoint(W.POINT(1, 1), 1), 0, ctypes.byref(x), ctypes.byref(x)); scale = x.value / 96
        if scale in done: continue
        done.add(scale); u.SystemParametersInfoW(48, 0, ctypes.byref(free), 0); want, gap = round(56 * scale + 1e-6), round(18 * scale + 1e-6)
        def right(): r = rect(h); return abs(r[2] - r[0] - want) <= 1 and abs(free.right - gap - r[2]) <= 1 and abs(free.bottom - gap - r[3]) <= 1
        t0 = time.time(); check(f"right at {round(scale * 100)} % without a restart", until(right, 8), (rect(h), want, (free.right, free.bottom), round(time.time() - t0, 1)))
        r = rect(h); mouse(r[0] + want // 2, r[1] + want // 2); time.sleep(.8); r = rect(h); ImageGrab.grab(bbox=(r[0] - 20, r[1] - 20, r[2] + 20, r[3] + 20)).save(OUT / f"8-scale-{round(scale * 100)}.png"); mouse(500, 10); time.sleep(.5)
    u.SystemParametersInfoW(0x9F, 0, None, 1)
    check("the app still runs", app.poll() is None)

def live():
    """The own service: fine, a trouble, fine again, and then nobody reads any more."""
    global uia, A
    import comtypes.client
    comtypes.client.GetModule("UIAutomationCore.dll")
    from comtypes.gen import UIAutomationClient as A
    uia = comtypes.client.CreateObject("{ff48dba4-60ef-4201-aa87-54103eef594e}", interface=A.IUIAutomation)
    # Nobody answers for the window of the first part any more. Windows would put a Ghost in its place.
    if tkinter._default_root: tkinter._default_root.destroy()
    flag = pathlib.Path("tone").resolve(); flag.write_text("calm"); os.environ["EDGE_TRIAL"] = str(flag)
    stop(); start(); time.sleep(1); h = edge()
    def words(): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30003, 50000)).CurrentName
    def demo(): return main_window() and uia.ElementFromHandle(main_window()[0]).FindFirst(4, uia.CreatePropertyCondition(30005, "Look around with demo data"))
    uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30003, 50000)).GetCurrentPattern(10000).QueryInterface(A.IUIAutomationInvokePattern).Invoke()
    until(demo, 40); demo().GetCurrentPattern(10000).QueryInterface(A.IUIAutomationInvokePattern).Invoke()
    fine = "Things look fine right now"
    check("LIVE says fine", until(lambda: words() == fine, 20), ascii(words()))
    if main_window(): u.PostMessageW(main_window()[0], 0x10, 0, 0)
    until(lambda: not main_window()); mouse(500, 10); time.sleep(3)
    def small(name): r = rect(h); ImageGrab.grab(bbox=(r[0] - 20, r[1] - 20, r[2] + 20, r[3] + 20)).save(OUT / name); return ImageGrab.grab(bbox=r).tobytes()
    print("animations of Windows were on:", animations()); animations(False); time.sleep(7); looks = set()
    for _ in range(8): looks.add(small("9-still.png")); time.sleep(1.5)
    check("LIVE without animations a new minute simply stands there", len(looks) <= 2, len(looks))
    animations(True); time.sleep(7)
    p = psutil.Process(app.pid); a = p.cpu_times(); t = time.time(); looks = set()
    while time.time() - t < 125: looks.add(small("9-fine.png")); time.sleep(.5)
    b = p.cpu_times(); cost = (b.user + b.system - a.user - a.system) / (time.time() - t) * 100
    check("LIVE the ring changes with each minute and stands in between", 3 <= len(looks) <= 12, len(looks)); check("LIVE cost with a picture every second, % of a core", cost < 0.5, round(cost, 3)); print("memory", p.memory_info().private / 1e6)
    flag.write_text("critical"); check("LIVE a trouble opens the line by itself", until(lambda: rect(h)[2] - rect(h)[0] > 100, 5)); time.sleep(1); small("10-trouble.png")
    # Six times: a new trouble, the mouse on it, the mouse away. What lay under the mouse tells a fault of the window from a mouse that never came.
    def wide(): return rect(h)[2] - rect(h)[0] > 100
    rounds = []
    for n in range(6):
        if n: flag.write_text("calm"); until(lambda: not wide(), 4); time.sleep(1.2); flag.write_text("critical"); until(wide, 4); time.sleep(.6)
        r = rect(h); mouse(r[2] - 28, r[3] - 28); seen = []
        for _ in range(5):
            time.sleep(.1); at = W.POINT(); u.GetCursorPos(ctypes.byref(at)); under = u.GetAncestor(W.HWND(u.WindowFromPoint(at)), 2)
            name = ctypes.create_unicode_buffer(200); u.GetClassNameW(W.HWND(under), name, 200); seen.append((name.value, at.x, at.y))
        mouse(500, 10); closed = until(lambda: not wide(), 3); rounds.append((closed, all(one == ("stackmooa-edge", r[2] - 28, r[3] - 28) for one in seen), sorted(set(seen)), front()[0]))
    print("rounds:", rounds)
    check("LIVE read once it closes, whenever the mouse was really on it", all(closed for closed, was_on, *_ in rounds if was_on) and sum(one[1] for one in rounds) >= 3, [one[:2] for one in rounds])
    if wide(): r = rect(h); mouse(r[2] - 28, r[3] - 28); time.sleep(.5); mouse(500, 10); until(lambda: not wide(), 3)
    time.sleep(3); check("LIVE and stays closed", rect(h)[2] - rect(h)[0] < 100)
    ImageGrab.grab(bbox=rect(h)).save(OUT / "10-trouble-ring.png"); flag.unlink(); t = time.time()
    lost = until(lambda: rect(h)[2] - rect(h)[0] > 100, 270); said = ascii(words()); small("11-lost.png")
    check("LIVE a trouble that nobody can see any more says so after about four minutes", lost and 225 < time.time() - t < 265, (round(time.time() - t), said))
    flag.write_text("calm"); check("LIVE fine again", until(lambda: words() == fine, 5)); flag.unlink(); t = time.time()
    time.sleep(160); check("LIVE fine for a while", words() == fine)
    gone = until(lambda: words() != fine, 40); check("LIVE takes fine back by itself", gone, (round(time.time() - t), ascii(words()))); small("12-old.png")

try: run(); live()
except Exception: check("the probe itself", False, traceback.format_exc())
finally:
    try: stop()
    except Exception: pass
for log in [p for p in DB.parent.rglob("*") if p.is_file() and "EBWebView" not in p.parts and p.suffix != ".db"] + list((pathlib.Path(os.environ["LOCALAPPDATA"]) / "StackMooa").rglob("*.log*")):
    if log.suffix in (".log", ".txt", ".old"): print("---", log.name, log.read_text("utf-8", "replace")[:6000].encode("ascii", "backslashreplace").decode())
(OUT / "results.json").write_text(json.dumps(results, indent=1))
sys.exit(any(not ok for ok, *_ in results))
