# Dictates into real apps with the release exe, on throwaway data and a WAV file.
#   pwsh -STA tests/apps.ps1 -Wav C:\path\voice.wav
# It presses real hotkeys: hands off the keyboard while it runs.
param([Parameter(Mandatory)][string]$Wav, [string]$Exe = "$PSScriptRoot/../target/release/openfree.exe", [string]$Expect = 'OpenFree board')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class A {
  struct LII { public uint size, time; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII i);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static uint Idle() { var i = new LII(); i.size = 8; GetLastInputInfo(ref i); return (uint)Environment.TickCount - i.time; }
  public static string Title(IntPtr h) { var s = new StringBuilder(1024); GetWindowText(h, s, 1024); return s.ToString(); }
  public static IntPtr Named(string part) { IntPtr found = IntPtr.Zero; EnumWindows((h, l) => { if (IsWindowVisible(h) && Title(h).Contains(part)) { found = h; return false; } return true; }, IntPtr.Zero); return found; }
  public static bool Front(IntPtr h) { uint o = GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero), me = GetCurrentThreadId();
    AttachThreadInput(me, o, true); BringWindowToTop(h); SetForegroundWindow(h); AttachThreadInput(me, o, false); return GetForegroundWindow() == h; }
}
'@
$work = Join-Path ([IO.Path]::GetTempPath()) "openfree-apps-$PID"; New-Item -ItemType Directory -Force "$work/data" | Out-Null
$failed = 0
function Check($name, $ok, $detail = '') { if (-not $ok) { $script:failed++ }; "{0}  {1}  {2}" -f ($ok ? 'PASS' : 'FAIL'), $name, $detail }
function WaitFor($ms, $test) { $end = [Environment]::TickCount64 + $ms; while ([Environment]::TickCount64 -lt $end) { if (& $test) { return $true }; Start-Sleep -Milliseconds 60 }; $false }
function Tap([byte[]]$keys, $hold = 60) { foreach ($k in $keys) { [A]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds $hold; foreach ($k in $keys[($keys.Length - 1)..0]) { [A]::keybd_event($k, 0, 2, [UIntPtr]::Zero) } }
function Window($part) { if (-not (WaitFor 15000 { [A]::Named($part) -ne [IntPtr]::Zero })) { throw "No window '$part'." }; Start-Sleep -Milliseconds 900; [A]::Named($part) }
function Dictate($h) {
    if (-not (WaitFor 40000 { [A]::Idle() -gt 2000 })) { throw 'The computer never went idle.' }
    [void][A]::Front($h); Start-Sleep -Milliseconds 300
    if ([A]::GetForegroundWindow() -ne $h) { throw "Could not bring '$([A]::Title($h))' to the front." }
    Tap @(0x11, 0x10, 0x20) 700
}
if (Get-Process openfree -ErrorAction Ignore) { throw 'OpenFree is already running. Quit it first.' }
$text = [Windows.Forms.Clipboard]::GetText(); $image = [Windows.Forms.Clipboard]::GetImage()
$mine = @()
try {
    @{ speech_prepared = $true } | ConvertTo-Json | Set-Content "$work/data/config.json"
    $env:OPENFREE_DATA_DIR = "$work/data"; $env:OPENFREE_AUDIO_FILE = $Wav
    $app = Start-Process $Exe '--background' -PassThru; $mine += $app; Start-Sleep 2

    # A table cell that edits in place, a plain text box and a rich editor box.
    $chrome = @("$env:ProgramFiles\Google\Chrome\Application\chrome.exe", "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
    foreach ($kind in 'cell', 'textarea') {
        $field = $kind -eq 'cell' ? '<table border=1><tr><td>Your change<td id=f contenteditable style="width:400px">&nbsp;</table>' : '<textarea id=f rows=8 cols=60></textarea>'
        "<meta charset=utf8><title>oftest-$kind</title>$field<script>f.focus();onfocus=()=>f.focus();f.oninput=()=>document.title='oftest-$kind '+(f.value||f.innerText)</script>" | Set-Content "$work/$kind.html"
        $mine += Start-Process $chrome "--user-data-dir=`"$work/profile`"", '--no-first-run', '--no-default-browser-check', "--app=file:///$($work -replace '\\','/')/$kind.html" -PassThru
        $h = Window "oftest-$kind"; Dictate $h
        Check "browser $kind" (WaitFor 15000 { [A]::Title($h) -like "*$Expect*" }) ([A]::Title($h))
        [void][A]::PostMessage($h, 0x10, 0, 0); Start-Sleep -Milliseconds 400
    }

    if (Get-Command wt.exe -ErrorAction Ignore) {
        "`$Host.UI.RawUI.WindowTitle = 'oftest-terminal'; Read-Host 'Say' | Set-Content '$work/said.txt'" | Set-Content "$work/ask.ps1"
        Start-Process wt.exe "-w new --title oftest-terminal --suppressApplicationTitle pwsh -NoProfile -File `"$work/ask.ps1`""
        $h = Window 'oftest-terminal'; Dictate $h; [void](WaitFor 12000 { (Get-Content "$work/data/log.json" -Raw -ErrorAction Ignore | ConvertFrom-Json).Count -ge 3 }); Start-Sleep -Milliseconds 700
        if ([A]::GetForegroundWindow() -eq $h) { Tap @(0x0D) }
        Check 'Windows Terminal' (WaitFor 4000 { (Get-Content "$work/said.txt" -Raw -ErrorAction Ignore) -like "*$Expect*" })
    } else { 'SKIP  Windows Terminal is not installed' }

    if (Get-Process Notepad -ErrorAction Ignore) { 'SKIP  Notepad is open, and this must not touch your notes' } else {
        '' | Set-Content "$work/oftest-notepad.txt"; Start-Process notepad.exe "$work/oftest-notepad.txt"
        $h = Window 'oftest-notepad'; Dictate $h
        $ok = WaitFor 15000 { $root = [Windows.Automation.AutomationElement]::FromHandle($h)
            $doc = $root.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Document)))
            $doc -and $doc.GetCurrentPattern([Windows.Automation.TextPattern]::Pattern).DocumentRange.GetText(400) -like "*$Expect*" }
        Check 'Notepad' $ok
        # Saved, so that closing leaves no unsaved tab behind.
        if ([A]::GetForegroundWindow() -eq $h) { Tap @(0x11, 0x53); Start-Sleep -Milliseconds 700 }
        [void][A]::PostMessage($h, 0x10, 0, 0); Start-Sleep -Milliseconds 500
    }
} catch { $failed++; "STOPPED  $_" } finally {
    foreach ($p in $mine) { if (-not $p.HasExited) { $p.Kill() } }
    if ($text) { [Windows.Forms.Clipboard]::SetText($text) } elseif ($image) { [Windows.Forms.Clipboard]::SetImage($image) }
    Get-Content "$work/data/openfree.log" -ErrorAction Ignore | ForEach-Object { "  log: $_" }
    Start-Sleep 1; Remove-Item $work -Recurse -Force -ErrorAction Ignore
}
"$failed failed"; exit $failed
