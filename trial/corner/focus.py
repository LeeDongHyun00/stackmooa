"""Question 3: who has the keyboard, who gets the click. Usage: focus.py <native|web|web-cut|web-through>"""
from lib import *
part = sys.argv[1]; tell('where', where()); kind = 'native' if part == 'native' else 'web'
editor = Editor(); time.sleep(1); app = App(); typing = threading.Event(); sent = [0]
def type_on():
    while not typing.is_set(): tap(0x41); sent[0] += 1; time.sleep(.03)
def during(what, action, wait=1.2):
    typing.clear(); sent[0] = 0; mark, own = len(editor.lines), len(app.lines); thread = threading.Thread(target=type_on); thread.start(); time.sleep(.2)
    action(); time.sleep(wait); typing.set(); thread.join(); time.sleep(.3); lines = [w for _, w in editor.lines[mark:]]
    tell(what, {'sent': sent[0], 'got': sum(w == 'key a' for w in lines), 'lost_keyboard': lines.count('lost the keyboard'), 'front': front(), 'editor_clicks': sum(w.startswith('click') for w in lines), 'app_clicks': [w for _, w in app.lines[own:] if 'clicked' in w]}); 
    if front() != 'corner-editor': click(200, 300); time.sleep(.5)
during('ring appears', lambda: app.do(kind), 2.5)
title = 'corner-native' if part == 'native' else 'corner-ring'
if part == 'web-cut': app.do('cut corner-ring 3 64')
if part == 'web-through': app.do('let-through ring yes')
time.sleep(.5); left, top, right, bottom = rect(title); tell('ring at', [left, top, right, bottom])
shot(f'focus-{part}', (left - 18, top - 18, 100, 100))
during('click on the ring', lambda: click((left + right) // 2, (top + bottom) // 2))
during('click in the corner beside the circle', lambda: click(left + 4, top + 4))
during('click 1 px outside the circle', lambda: click(left + 32 - 21, top + 32 - 21))
if part == 'native':
    during('card grows', lambda: app.do('native-card grow')); left, top, right, bottom = rect(title); during('click in the card', lambda: click(left + 150, top + 120)); during('card shuts', lambda: app.do('native-card shut'))
if part == 'web':
    during('card window appears', lambda: app.do('card small seen'), 2.5); during('card grows', lambda: app.do('grow-inside')); left, top, right, bottom = rect('corner-card')
    during('click in the card', lambda: click(left + 150, top + 120)); during('card grows by size', lambda: app.do('grow-window'))
app.end(); editor.end(); save(f'focus-{part}')
