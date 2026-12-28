"""The drawn ring and card at other scales, beside the same things as pages."""
from PIL import Image
from lib import *
tell('where', where()); shcore = ctypes.windll.shcore
class MODE(ctypes.Structure): _fields_ = [('name', t.WCHAR * 32), ('v', t.WORD * 4), ('fields', t.DWORD), ('rest', ctypes.c_byte * 16), ('more', ctypes.c_short * 5), ('form', t.WCHAR * 32), ('px', t.WORD), ('bits', t.DWORD), ('w', t.DWORD), ('h', t.DWORD), ('tail', ctypes.c_byte * 40)]
mode = MODE(); mode.v[2] = ctypes.sizeof(MODE); sizes = set(); i = 0
while user.EnumDisplaySettingsW(None, i, ctypes.byref(mode)): sizes.add((mode.w, mode.h)); i += 1
size = max(sizes, key=lambda s: s[0] * s[1]); tell('largest screen', size); user.EnumDisplaySettingsW(None, -1, ctypes.byref(mode)); mode.w, mode.h = size; mode.fields = 0x180000; user.ChangeDisplaySettingsW(ctypes.byref(mode), 0); time.sleep(2)
def dpi(): x = ctypes.c_uint(); shcore.GetDpiForMonitor(user.MonitorFromPoint(t.POINT(1, 1), 1), 0, ctypes.byref(x), ctypes.byref(x)); return x.value
app = App(); app.do('native'); done = set()
for step in range(6):
    user.SystemParametersInfoW(0x9F, step, None, 1); time.sleep(3); scale = dpi() * 100 // 96
    if scale in done: continue
    done.add(scale); editor = Editor(); ring = rect('corner-native'); area = t.RECT(); user.SystemParametersInfoW(0x30, 0, ctypes.byref(area), 0); own = {'ring': ring, 'free area': [area.left, area.top, area.right, area.bottom]}
    want = round(64 * scale / 100); own['size right'] = abs(ring[2] - ring[0] - want) <= 1; own['corner right'] = abs(area.right - ring[2] - round(16 * scale / 100)) <= 1 and abs(area.bottom - ring[3] - round(16 * scale / 100)) <= 1
    clicks = len(editor.heard('click')); mark = len(app.lines); click((ring[0] + ring[2]) // 2, (ring[1] + ring[3]) // 2); click(ring[0] + 4, ring[1] + 4); time.sleep(.4); own['ring hit'] = len(app.heard('native clicked', mark)); own['beside goes below'] = len(editor.heard('click')) - clicks
    w, h = int(420 * scale / 100), int(290 * scale / 100); box = (area.right - w, area.bottom - h, w, h); shot(f'scale-{scale}-ring', (area.right - want * 3 // 2, area.bottom - want * 3 // 2, want * 3 // 2, want * 3 // 2))
    mark = len(app.lines); app.do('native-card open'); time.sleep(.5); shot(f'scale-{scale}-card', box); own['drawn'] = [x for _, x in app.heard('native card drawn', mark)]; app.do('native-card shut')
    app.do('card full seen'); time.sleep(2.5); shot(f'scale-{scale}-page', box); app.do('drop card'); editor.end(); tell(f'{scale} %', own)
user.SystemParametersInfoW(0x9F, 0, None, 1); app.end(); save('scale')
