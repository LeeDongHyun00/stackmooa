# Runs a command on a desktop of its own, where nobody sees its windows and none of them takes the keyboard. Ends with the command's exit code.
# Usage: apart.ps1 <the whole command line> <file for its output>
param([Parameter(Mandatory)][string]$Line, [Parameter(Mandatory)][string]$Output)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Apart {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup {
    public int Size; public string Reserved, Desktop, Title; public int X, Y, Width, Height, CharsX, CharsY, Fill, Flags; public short Show, More; public IntPtr MoreData, In, Out, Error;
  }
  struct Made { public IntPtr Process, Thread; public int ProcessId, ThreadId; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);
  [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr desktop);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcess(string program, string line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr environment, string folder, ref Startup startup, out Made made);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr handle, uint within);
  [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr process, out int code);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  public static int Run(string line) {
    var name = "StackMooaDemoTest";
    var desktop = CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (desktop == IntPtr.Zero) throw new Win32Exception();
    try {
      var startup = new Startup(); startup.Size = Marshal.SizeOf(typeof(Startup)); startup.Desktop = name;
      Made made; const uint NoConsoleWindow = 0x08000000;
      if (!CreateProcess(null, line, IntPtr.Zero, IntPtr.Zero, false, NoConsoleWindow, IntPtr.Zero, null, ref startup, out made)) throw new Win32Exception();
      WaitForSingleObject(made.Process, 0xFFFFFFFF);
      int code; GetExitCodeProcess(made.Process, out code);
      CloseHandle(made.Process); CloseHandle(made.Thread);
      return code;
    } finally { CloseDesktop(desktop); }
  }
}
'@
exit [Apart]::Run("cmd /d /s /c `"$Line > `"$Output`" 2>&1`"")
