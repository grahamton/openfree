# Clicks a tab and drags the window with the real mouse, for about 2 seconds, once
# you have been idle for 3. The tabs share the title bar with the drag area, and only
# a real pointer shows whether both work.
param([string]$Exe = "$PSScriptRoot/../target/release/openfree.exe")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class T {
  public struct Rect { public int L, T, R, B; } public struct Pt { public int X, Y; } struct LII { public uint size, time; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII i);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out Pt p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Pt p);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  public static uint Idle() { var i = new LII(); i.size = 8; GetLastInputInfo(ref i); return (uint)Environment.TickCount - i.time; }
}
'@
[void][T]::SetProcessDPIAware()
$data = Join-Path ([IO.Path]::GetTempPath()) "openfree-bar-$PID"; New-Item -ItemType Directory -Force $data | Out-Null
$env:OPENFREE_DATA_DIR = $data; $failed = 0; $app = $null
function Check($name, $ok) { if (-not $ok) { $script:failed++ }; "{0}  {1}" -f ($ok ? 'PASS' : 'FAIL'), $name }
function Find($name) { [Windows.Automation.AutomationElement]::FromHandle($h).FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $name)) }
function Point-At($x, $y) {
    [void][T]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 120
    $p = New-Object T+Pt; $p.X = $x; $p.Y = $y
    if ([T]::GetAncestor([T]::WindowFromPoint($p), 2) -ne $h) { throw 'Another window is in the way.' }
}
try {
    $app = Start-Process $Exe -PassThru
    foreach ($i in 1..80) { $app.Refresh(); if ($app.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 100 }
    $h = $app.MainWindowHandle; Start-Sleep -Milliseconds 900
    # In front of everything, so that no press can land in another app.
    [void][T]::SetWindowPos($h, -1, 0, 0, 0, 0, 0x13)
    $end = [Environment]::TickCount64 + 40000
    while ([T]::Idle() -lt 3000) { if ([Environment]::TickCount64 -gt $end) { throw 'The computer never went idle.' }; Start-Sleep -Milliseconds 100 }
    $home0 = New-Object T+Pt; [void][T]::GetCursorPos([ref]$home0)
    try {
        $r = (Find 'Settings').Current.BoundingRectangle
        Point-At ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
        [T]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [T]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
        Check 'a click on a tab opens it' ($null -ne (Find 'Corrections'))
        $a = New-Object T+Rect; [void][T]::GetWindowRect($h, [ref]$a)
        # Between the tabs, which are in the middle, and the window's own buttons.
        $x = [int]($r.Right + ($a.R - $r.Right) / 3); $y = [int]($r.Y + $r.Height / 2)
        Point-At $x $y; [T]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
        try { foreach ($i in 1..8) { Start-Sleep -Milliseconds 30; [void][T]::SetCursorPos($x + 8 * $i, $y + 4 * $i) } } finally { [T]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
        Start-Sleep -Milliseconds 300; $b = New-Object T+Rect; [void][T]::GetWindowRect($h, [ref]$b)
        Check 'the empty part of the bar drags the window' ($b.L - $a.L -gt 30)
    } finally { [void][T]::SetCursorPos($home0.X, $home0.Y) }
} catch { $failed++; "STOPPED  $_" } finally {
    if ($app -and -not $app.HasExited) { $app.Kill() }; Start-Sleep -Milliseconds 300
    Remove-Item $data -Recurse -Force -ErrorAction Ignore
}
"$failed failed"; exit $failed
