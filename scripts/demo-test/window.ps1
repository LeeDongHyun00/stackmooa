# Tells how a window stands, or moves it without giving it the keyboard. Usage: window.ps1 <process id> look | place <x> <y> <width> <height> | maximize | minimize | restore | close
param([Parameter(Mandatory)][uint32]$Process, [string]$Do = 'look', [int]$X, [int]$Y, [int]$Width, [int]$Height)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  public struct Rect { public int Left, Top, Right, Bottom; }
  public struct Monitor { public int Size; public Rect Whole, Work; public int Flags; }
  delegate bool Each(IntPtr window, IntPtr more);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr more);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr window);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr window, uint otherwise);
  [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr monitor, ref Monitor info);
  public static Rect Work(IntPtr window) {
    var info = new Monitor(); info.Size = Marshal.SizeOf(typeof(Monitor));
    GetMonitorInfo(MonitorFromWindow(window, 2), ref info); return info.Work;
  }
  /// The app has more windows than the one people see, so the title decides.
  public static IntPtr Find(uint process) {
    var found = IntPtr.Zero;
    EnumWindows((window, more) => {
      uint owner; GetWindowThreadProcessId(window, out owner);
      var title = new StringBuilder(64); GetWindowText(window, title, 64);
      if (owner != process || title.ToString() != "StackMooa") return true;
      found = window; return false;
    }, IntPtr.Zero);
    return found;
  }
}
'@
[void][Win]::SetProcessDpiAwarenessContext([IntPtr](-4))
$window = [Win]::Find($Process)
if ($window -eq [IntPtr]::Zero) { '{ "gone": true }'; exit }
$NoOrderNoFocus = 0x14; $Close = 0x10
switch ($Do) {
  'place' { [void][Win]::SetWindowPos($window, [IntPtr]::Zero, $X, $Y, $Width, $Height, $NoOrderNoFocus) }
  'maximize' { [void][Win]::ShowWindow($window, 3) }
  'minimize' { [void][Win]::ShowWindow($window, 7) }
  'restore' { [void][Win]::ShowWindow($window, 4) }
  'close' { [void][Win]::PostMessage($window, $Close, [IntPtr]::Zero, [IntPtr]::Zero) }
}
if ($Do -ne 'look') { Start-Sleep -Milliseconds 300 }
$rect = New-Object Win+Rect; [void][Win]::GetWindowRect($window, [ref]$rect); $work = [Win]::Work($window)
@{ gone = $false; rect = @($rect.Left, $rect.Top, $rect.Right, $rect.Bottom); work = @($work.Left, $work.Top, $work.Right, $work.Bottom)
  maximized = [Win]::IsZoomed($window); minimized = [Win]::IsIconic($window); visible = [Win]::IsWindowVisible($window) } | ConvertTo-Json -Compress
