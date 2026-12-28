"""A program in front, as an editor would be: dark, striped, with a menu. Tells which keys and clicks it gets."""
import sys, time, tkinter as tk, ctypes
ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
say = lambda what: print(f'{time.time() * 1000:.3f} {what}', flush=True)
root = tk.Tk(); root.title('corner-editor'); wide, high = root.winfo_screenwidth(), root.winfo_screenheight()
root.geometry(f'{wide}x{high - 80}+0+0')
if 'full' in sys.argv: root.attributes('-fullscreen', True)
menu = tk.Menu(root); menu.add_cascade(label='File', menu=tk.Menu(menu), underline=0); root.config(menu=menu)
area = tk.Text(root, bg='#203040', fg='#8090a0', insertbackground='#8090a0', borderwidth=0); area.pack(fill='both', expand=True); area.focus_force()
for i in range(60): area.insert('end', f'{i:3} ' + '. : ' * 60 + '\n')
root.bind_all('<Key>', lambda e: say(f'key {e.keysym}')); root.bind_all('<Button-1>', lambda e: say(f'click {e.x_root},{e.y_root}'))
root.bind('<FocusOut>', lambda e: say('lost the keyboard')); root.bind('<FocusIn>', lambda e: say('has the keyboard'))
root.bind('<<MenuSelect>>', lambda e: say('menu'))
def ready(): root.lift(); area.focus_force(); say('ready')
root.after(600, ready)
import threading
threading.Thread(target=lambda: (sys.stdin.read(), root.after(0, root.destroy)), daemon=True).start()
root.mainloop()
