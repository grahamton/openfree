# Runs the real release exe on throwaway data, with a WAV file in place of the
# microphone, and dictates into a text box of its own. PowerShell 7, Windows.
#
#   pwsh tests/drive.ps1 -Wav C:\path\voice.wav            every check
#   pwsh tests/drive.ps1 -Wav C:\path\voice.wav -Shots dir  also saves pictures
#
# It presses real hotkeys, so keep your hands off the keyboard for a moment. It waits
# until you have been idle for 3 seconds before each press.
param(
    [Parameter(Mandatory)][string]$Wav,
    [string]$Silence = '',
    [string]$Exe = "$PSScriptRoot/../target/release/openfree.exe",
    [string]$Shots = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class W {
  public struct Rect { public int L, T, R, B; }
  struct LII { public uint size, time; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII i);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  public static uint Idle() { var i = new LII(); i.size = 8; GetLastInputInfo(ref i); return (uint)Environment.TickCount - i.time; }
  public static IntPtr[] Of(int pid) { var all = new System.Collections.Generic.List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) all.Add(h); return true; }, IntPtr.Zero); return all.ToArray(); }
  public static bool Front(IntPtr h) { uint p; uint other = GetWindowThreadProcessId(GetForegroundWindow(), out p), me = GetCurrentThreadId();
    AttachThreadInput(me, other, true); SetForegroundWindow(h); AttachThreadInput(me, other, false); return GetForegroundWindow() == h; }
}
'@
[void][W]::SetProcessDPIAware()
$data = Join-Path ([IO.Path]::GetTempPath()) "openfree-test-$PID"
New-Item -ItemType Directory -Force $data | Out-Null
$script:failed = 0
function Check($name, $ok, $detail = '') { if (-not $ok) { $script:failed++ }; "{0}  {1}  {2}" -f ($ok ? 'PASS' : 'FAIL'), $name, $detail }
function Pump($ms) { $end = [Environment]::TickCount64 + $ms; while ([Environment]::TickCount64 -lt $end) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function WaitFor($ms, $test) { $end = [Environment]::TickCount64 + $ms; while ([Environment]::TickCount64 -lt $end) { Pump 30; if (& $test) { return $true } }; $false }
function Down($k) { [W]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
function Up($k) { [W]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
$Ctrl = 0x11; $Shift = 0x10; $Alt = 0x12; $Space = 0x20
function Press([byte[]]$keys, $hold = 60) {
    if (-not (WaitFor 60000 { [W]::Idle() -gt 3000 })) { throw 'The computer never went idle.' }
    [void][W]::Front($form.Handle); $box.Focus() | Out-Null; Pump 120
    if ([W]::GetForegroundWindow() -ne $form.Handle) { throw 'The test window could not come to the front.' }
    foreach ($k in $keys) { Down $k }; Pump $hold
    foreach ($k in $keys[($keys.Length - 1)..0]) { Up $k }
}
function Log { (Get-Content "$data/log.json" -Raw -ErrorAction Ignore | ConvertFrom-Json -NoEnumerate) ?? @() }
function Engines { @(Get-CimInstance Win32_Process -Filter "Name='llama-server.exe'" | Where-Object ParentProcessId -eq $app.Id) }
function Shot($h, $name) {
    if (-not $Shots) { return }
    $r = New-Object W+Rect; [void][W]::GetWindowRect($h, [ref]$r)
    $bmp = New-Object Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); $g = [Drawing.Graphics]::FromImage($bmp)
    $dc = $g.GetHdc(); [void][W]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $bmp.Save("$Shots/$name.png"); $g.Dispose(); $bmp.Dispose()
}
function Start-App([string[]]$with = @('--background')) {
    $env:OPENFREE_DATA_DIR = $data; $env:OPENFREE_AUDIO_FILE = $script:audio
    Start-Process $Exe -ArgumentList $with -PassThru
}

if (Get-Process openfree -ErrorAction Ignore) { throw 'OpenFree is already running. Quit it first.' }
$savedText = [Windows.Forms.Clipboard]::GetText(); $savedImage = [Windows.Forms.Clipboard]::GetImage()
$form = New-Object Windows.Forms.Form -Property @{ Text = 'OpenFree test'; Width = 520; Height = 240; TopMost = $true; StartPosition = 'CenterScreen' }
$box = New-Object Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = 'Fill' }
$form.Controls.Add($box); $form.Show(); Pump 200
$app = $null
try {
    # A short idle time, so the unload can be checked without a minute's wait.
    @{ speech_idle_secs = 6; speech_prepared = $true; corrections = "OpenFree" } | ConvertTo-Json | Set-Content "$data/config.json"
    $script:audio = $Wav; $app = Start-App
    Pump 2500
    Check 'starts in the background with no window' (-not $app.HasExited -and [W]::Of($app.Id).Count -eq 0)
    Check 'no model in memory before dictating' ((Engines).Count -eq 0)

    [Windows.Forms.Clipboard]::Clear()
    Press $Ctrl, $Shift, $Space 1500
    $pill = [W]::Of($app.Id) | Select-Object -First 1
    Check 'overlay shows' ($null -ne $pill)
    Check 'overlay leaves focus alone' ([W]::GetForegroundWindow() -eq $form.Handle)
    if ($pill) { Shot $pill 'overlay-working' }
    $ok = WaitFor 25000 { $box.Text.Length -gt 0 }
    if ($pill) { Shot $pill 'overlay-pasted' }
    Check 'hold hotkey pastes at the cursor' $ok $box.Text
    $first = $box.Text
    Check 'text stays on the clipboard' ([Windows.Forms.Clipboard]::GetText() -eq $first -and $first)
    Pump 300
    Check 'dictation is in the log' ((Log).Count -eq 1 -and (Log)[0].text -eq $first)

    $box.Clear(); Press $Ctrl, $Shift, $Alt, $Space 60; Pump 1200
    $clock = [Diagnostics.Stopwatch]::StartNew(); Press $Ctrl, $Shift, $Alt, $Space 60
    $ok = WaitFor 20000 { $box.Text.Length -gt 0 }
    Check 'toggle hotkey pastes at the cursor' ($ok -and $box.Text -eq $first) "$($clock.ElapsedMilliseconds) ms after the second press, with idle wait"

    $box.Clear(); [Windows.Forms.Clipboard]::SetText('something else')
    Press $Ctrl, $Shift, $Alt, 0x56 60
    Check 'paste last dictation' (WaitFor 5000 { $box.Text -eq $first })

    Check 'overlay closes by itself' (WaitFor 6000 { [W]::Of($app.Id).Count -eq 0 })
    Check 'model unloads when idle' (WaitFor 12000 { (Engines).Count -eq 0 })

    # The taskbar has nowhere to paste, so the text must wait on the clipboard.
    $box.Clear(); [Windows.Forms.Clipboard]::Clear()
    if (-not (WaitFor 60000 { [W]::Idle() -gt 3000 })) { throw 'The computer never went idle.' }
    if ([W]::Front([W]::FindWindow('Shell_TrayWnd', $null))) {
        foreach ($k in $Ctrl, $Shift, $Space) { Down $k }; Pump 300; foreach ($k in $Space, $Shift, $Ctrl) { Up $k }
        Check 'nowhere to paste leaves it on the clipboard' (WaitFor 15000 { [Windows.Forms.Clipboard]::GetText() -eq $first })
        if ($Shots) { Pump 200; Shot ([W]::Of($app.Id) | Select-Object -First 1) 'overlay-copied' }
    } else { 'SKIP  the taskbar would not take focus' }
    Start-App @() | Wait-Process -Timeout 10
    Check 'a second launch opens the workspace' (WaitFor 8000 { [W]::Of($app.Id).Count -ge 1 })
    Pump 1500; Shot ([W]::Of($app.Id) | Select-Object -Last 1) 'workspace'
    Check 'only one copy runs' (@(Get-Process openfree).Count -eq 1)

    $app.Kill(); [void]$app.WaitForExit(5000); Pump 300
    if ($Silence) {
        $script:audio = $Silence; $app = Start-App; Pump 2500
        $before = (Log).Count; [Windows.Forms.Clipboard]::SetText('untouched')
        Press $Ctrl, $Shift, $Space 600; Pump 4000
        Check 'silence pastes nothing and keeps the clipboard' ($box.Text -eq '' -and (Log).Count -eq $before -and [Windows.Forms.Clipboard]::GetText() -eq 'untouched') "box '$($box.Text)', log $before to $((Log).Count), clipboard same: $([Windows.Forms.Clipboard]::GetText() -eq 'untouched')"
        Press $Ctrl, $Shift, $Space 600; Pump 300
        $engine = Engines | Select-Object -First 1
        $app.Kill(); Pump 1500
        Check 'no model is left behind after a crash' ($engine -and -not (Get-Process -Id $engine.ProcessId -ErrorAction Ignore))
    }
} catch { $script:failed++; "STOPPED  $_" } finally {
    foreach ($k in $Ctrl, $Shift, $Alt, $Space) { if ([Windows.Forms.Control]::ModifierKeys) { Up $k } }
    if ($app -and -not $app.HasExited) { $app.Kill() }
    if ($savedText) { [Windows.Forms.Clipboard]::SetText($savedText) } elseif ($savedImage) { [Windows.Forms.Clipboard]::SetImage($savedImage) }
    $form.Close(); if (Test-Path "$data/openfree.log") { Get-Content "$data/openfree.log" | ForEach-Object { "  log: $_" } }
    Remove-Item $data -Recurse -Force -ErrorAction Ignore
}
"$script:failed failed"; exit $script:failed
