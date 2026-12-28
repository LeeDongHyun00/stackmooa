"""What every part of the trial needs: the small app, an editor to watch, keys, clicks and pictures. Runs on GitHub's Windows runners only."""
import ctypes, json, os, subprocess, sys, threading, time, platform
from ctypes import wintypes as t
user, gdi = ctypes.WinDLL('user32', use_last_error=True), ctypes.WinDLL('gdi32')
if os.environ.get('GITHUB_ACTIONS') != 'true': sys.exit('Opens windows: only on a runner.')
user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
for name in ('GetDC', 'GetForegroundWindow', 'FindWindowW', 'WindowFromPoint'): getattr(user, name).restype = ctypes.c_void_p
user.GetForegroundWindow.restype = user.FindWindowW.restype = user.WindowFromPoint.restype = t.HWND
user.WindowFromPoint.argtypes = [t.POINT]
user.GetDC.argtypes = [t.HWND]; user.GetDC.restype = t.HDC
gdi.CreateCompatibleDC.argtypes = [t.HDC]; gdi.CreateCompatibleDC.restype = t.HDC
gdi.SelectObject.argtypes = [t.HDC, t.HGDIOBJ]; gdi.SelectObject.restype = t.HGDIOBJ
gdi.CreateDIBSection.argtypes = [t.HDC, ctypes.c_void_p, t.UINT, ctypes.c_void_p, t.HANDLE, t.DWORD]; gdi.CreateDIBSection.restype = t.HBITMAP
gdi.BitBlt.argtypes = [t.HDC] + [ctypes.c_int] * 4 + [t.HDC, ctypes.c_int, ctypes.c_int, t.DWORD]
user.GetWindowThreadProcessId.argtypes = [t.HWND, ctypes.c_void_p]
user.GetWindowRect.argtypes = [t.HWND, ctypes.c_void_p]
user.GetClassNameW.argtypes = user.GetWindowTextW.argtypes = [t.HWND, t.LPWSTR, ctypes.c_int]
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.environ.get('CORNER_OUT', os.path.join(HERE, 'out')); os.makedirs(OUT, exist_ok=True)
now = lambda: time.time() * 1000
results = {}

def tell(what, value):
    results[what] = value
    print(f'{what}: {json.dumps(value, ensure_ascii=False)}', flush=True)
def save(part):
    with open(os.path.join(OUT, f'{part}.json'), 'w', encoding='utf-8') as file: json.dump(results, file, indent=1, ensure_ascii=False)

class Talk:
    """A process that answers with `<ms> <words>` lines."""
    def __init__(self, command, env=None):
        self.lines = []
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace', env={**os.environ, **(env or {})})
        threading.Thread(target=self._read, daemon=True).start()
        self.wait('ready')
    def _read(self):
        for line in self.process.stdout:
            at, _, words = line.strip().partition(' ')
            try: self.lines.append((float(at), words))
            except ValueError: self.lines.append((now(), line.strip()))
    def wait(self, *starts, since=0, seconds=25):
        end = time.time() + seconds
        while time.time() < end:
            for at, words in self.lines[since:]:
                if words.startswith(starts): return at, words
            time.sleep(.004)
        raise RuntimeError(f'waited for {starts}, heard {self.lines[since:]}')
    def do(self, line):
        since = len(self.lines)
        self.process.stdin.write(line + '\n'); self.process.stdin.flush()
        at, words = self.wait('done ' + line, 'FAILED ' + line, since=since)
        if words.startswith('FAILED'): print(words, flush=True)
        return [w for _, w in self.lines[since:]]
    def heard(self, start, since=0): return [(a, w) for a, w in self.lines[since:] if w.startswith(start)]
    def end(self):
        try: self.process.stdin.close(); self.process.wait(8)
        except Exception: self.process.kill()
        time.sleep(1)
App = lambda env=None: Talk([os.environ['CORNER_EXE']], env)
def clear():
    """A new Windows 11 opens a set-up page over everything. It goes, or nothing can be seen."""
    for _ in range(8):
        window = user.GetForegroundWindow(); name = ctypes.create_unicode_buffer(99); user.GetClassNameW(window, name, 99)
        if name.value != 'Windows.UI.Core.CoreWindow': break
        for exe in ('WWAHost.exe', 'CloudExperienceHost.exe', 'UserOOBEBroker.exe', 'CloudExperienceHostBroker.exe', 'SearchHost.exe', 'StartMenuExperienceHost.exe', 'ShellExperienceHost.exe'): subprocess.run(['taskkill', '/f', '/im', exe], capture_output=True)
        time.sleep(1)
    return front()
Editor = lambda *more: Talk([sys.executable, os.path.join(HERE, 'editor.py'), *more])

class KEY(ctypes.Structure): _fields_ = [('vk', t.WORD), ('scan', t.WORD), ('flags', t.DWORD), ('time', t.DWORD), ('extra', ctypes.c_size_t)]
class MOUSE(ctypes.Structure): _fields_ = [('dx', t.LONG), ('dy', t.LONG), ('data', t.DWORD), ('flags', t.DWORD), ('time', t.DWORD), ('extra', ctypes.c_size_t)]
class EITHER(ctypes.Union): _fields_ = [('key', KEY), ('mouse', MOUSE)]
class INPUT(ctypes.Structure): _fields_ = [('type', t.DWORD), ('u', EITHER)]
def send(one): return user.SendInput(1, ctypes.byref(one), ctypes.sizeof(INPUT))
def key(vk, down): return send(INPUT(1, EITHER(key=KEY(vk, user.MapVirtualKeyW(vk, 0), 0 if down else 2, 0, 0))))
def tap(*vks):
    for vk in vks: key(vk, True)
    for vk in reversed(vks): key(vk, False)
def click(x, y):
    user.SetCursorPos(x, y); time.sleep(.08)
    for flag in (2, 4): send(INPUT(0, EITHER(mouse=MOUSE(0, 0, 0, flag, 0, 0)))); time.sleep(.04)

class Eye:
    """Reads a piece of the screen, as people see it."""
    def __init__(self, x, y, width, height):
        self.at, self.size = (x, y), (width, height)
        self.screen = user.GetDC(None); self.dc = gdi.CreateCompatibleDC(self.screen)
        head = (ctypes.c_int32 * 11)(40, width, -height, 1 | 32 << 16, 0, 0, 0, 0, 0, 0, 0); self.bits = ctypes.c_void_p()
        self.bitmap = gdi.CreateDIBSection(self.screen, ctypes.byref(head), 0, ctypes.byref(self.bits), None, 0); gdi.SelectObject(self.dc, self.bitmap)
    def look(self):
        gdi.BitBlt(self.dc, 0, 0, *self.size, self.screen, *self.at, 0x00CC0020); gdi.GdiFlush()
        return ctypes.string_at(self.bits, self.size[0] * self.size[1] * 4)
def picture(eye, data=None):
    from PIL import Image
    return Image.frombytes('RGB', eye.size, data or eye.look(), 'raw', 'BGRX')
def shot(name, box=None):
    x, y, w, h = box or (0, 0, user.GetSystemMetrics(0), user.GetSystemMetrics(1))
    picture(Eye(x, y, w, h)).save(os.path.join(OUT, name + '.png'))
def rect(title):
    window = user.FindWindowW(None, title); r = t.RECT(); user.GetWindowRect(window, ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def front():
    window = user.GetForegroundWindow(); text = ctypes.create_unicode_buffer(200); user.GetWindowTextW(window, text, 200); return text.value
def where():
    v = sys.getwindowsversion(); dc = user.GetDC(None)
    return f'{platform.machine()} build {v.build}, {os.cpu_count()} cores, {user.GetSystemMetrics(0)}x{user.GetSystemMetrics(1)}, {user.GetDpiForSystem()} dpi, explorer {"runs" if user.FindWindowW("Shell_TrayWnd", None) else "MISSING"}'

print('in front at the start:', clear(), flush=True)
