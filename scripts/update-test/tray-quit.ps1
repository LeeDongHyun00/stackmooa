# 트레이의 메뉴를 열어 마지막 줄(끝내기)을 고른다. 마우스는 움직이지 않는다. 쓰기: tray-quit.ps1 <프로세스 번호>
param([Parameter(Mandatory)][uint32]$Process)
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Native -Name Tray -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string name, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
'@
$TrayMessage = 6002; $RightButtonUp = 0x205; $KeyDown = 0x100; $Up = 0x26; $Enter = 0x0D
$window = [IntPtr]::Zero
do {
  $window = [Native.Tray]::FindWindowEx([IntPtr]::Zero, $window, 'tray_icon_app', [NullString]::Value)
  $owner = [uint32]0
  if ($window -ne [IntPtr]::Zero) { [void][Native.Tray]::GetWindowThreadProcessId($window, [ref]$owner) }
} while ($window -ne [IntPtr]::Zero -and $owner -ne $Process)
if ($window -eq [IntPtr]::Zero) { throw '트레이 창이 없다' }
[void][Native.Tray]::PostMessage($window, $TrayMessage, [IntPtr]::Zero, [IntPtr]$RightButtonUp)
Start-Sleep -Milliseconds 1500
foreach ($key in $Up, $Enter) {
  [void][Native.Tray]::PostMessage($window, $KeyDown, [IntPtr]$key, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 300
}
