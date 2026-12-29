# Clicks through the workspace of the real release exe, on throwaway data. It sends
# its clicks to the window itself, so it never moves your mouse or takes over the keyboard,
# and it can run while your own copy of OpenFree is open.
#   pwsh tests/workspace.ps1 [-Shots dir] [-Models]     -Models also runs a real cleanup
param([string]$Exe = "$PSScriptRoot/../target/release/openfree.exe", [string]$Shots = '', [switch]$Models)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class V {
  public struct Rect { public int L, T, R, B; } public struct Pt { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref Pt p);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  static void Mouse(IntPtr h, uint m, int held, int x, int y) { PostMessage(h, m, (IntPtr)held, (IntPtr)((y << 16) | (x & 0xFFFF))); Thread.Sleep(40); }
  public static void Click(IntPtr h, int x, int y) { Mouse(h, 0x200, 0, x, y); Mouse(h, 0x201, 1, x, y); Mouse(h, 0x202, 0, x, y); Mouse(h, 0x200, 0, x + 1, y); }
  public static void Key(IntPtr h, int vk) { PostMessage(h, 0x100, (IntPtr)vk, (IntPtr)1); Thread.Sleep(30); PostMessage(h, 0x101, (IntPtr)vk, unchecked((IntPtr)(int)0xC0000001)); Thread.Sleep(60); }
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  public static void Text(IntPtr h, string s) { foreach (var c in s) { PostMessage(h, 0x102, (IntPtr)c, (IntPtr)1); Thread.Sleep(8); } }
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Pt p);
  public static void Wheel(IntPtr h, int d) { Rect r; GetClientRect(h, out r); Pt p; p.X = r.R - 60; p.Y = r.B / 2; Mouse(h, 0x200, 0, p.X, p.Y); ClientToScreen(h, ref p); PostMessage(h, 0x20A, (IntPtr)(d << 16), (IntPtr)((p.Y << 16) | (p.X & 0xFFFF))); Thread.Sleep(60); }
}
'@
[void][V]::SetProcessDPIAware()
$data = Join-Path ([IO.Path]::GetTempPath()) "openfree-ui-$PID"; New-Item -ItemType Directory -Force $data | Out-Null
$failed = 0
function Check($name, $ok, $detail = '') { if (-not $ok) { $script:failed++ }; "{0}  {1}  {2}" -f ($ok ? 'PASS' : 'FAIL'), $name, $detail }
function WaitFor($ms, $test) { $end = [Environment]::TickCount64 + $ms; while ([Environment]::TickCount64 -lt $end) { if (& $test) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
function All { [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current } }
function Find($name) { All | Where-Object { $_.Name -like $name -and -not $_.BoundingRectangle.IsEmpty } | Select-Object -First 1 }
function Click($name) {
    $e = Find $name; if (-not $e) { throw "Nothing named '$name'. There are: $((All).Name -join ' | ')" }
    $r = $e.BoundingRectangle; $p = New-Object V+Pt; $p.X = $r.X + $r.Width / 2; $p.Y = $r.Y + $r.Height / 2
    [void][V]::ScreenToClient($h, [ref]$p); [V]::Click($h, $p.X, $p.Y); Start-Sleep -Milliseconds 250
}
function Shot($name) {
    if (-not $Shots) { return }
    $r = New-Object V+Rect; [void][V]::GetClientRect($h, [ref]$r); $b = New-Object Drawing.Bitmap $r.R, $r.B
    $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc(); [void][V]::PrintWindow($h, $dc, 3); $g.ReleaseHdc($dc); $b.Save("$Shots/$name.png"); $g.Dispose(); $b.Dispose()
}
function Log { Get-Content "$data/log.json" -Raw | ConvertFrom-Json -NoEnumerate }
function Config { Get-Content "$data/config.json" -Raw | ConvertFrom-Json }
function Open-App { $script:app = Start-Process $Exe -PassThru; if (-not (WaitFor 8000 { $app.Refresh(); $app.MainWindowHandle -ne 0 })) { throw 'No window.' }; $script:h = $app.MainWindowHandle; Start-Sleep -Milliseconds 900 }
function Entry($text, $ago, $pinned = $false) { @{ id = [guid]::NewGuid().ToString(); at = [DateTime]::UtcNow.AddDays(-$ago).ToString('o'); heard = $text; text = $text; level = 'Raw'; edited = $false; pinned = $pinned; before = $null } }

$env:OPENFREE_DATA_DIR = $data; $app = $null
$savedText = [Windows.Forms.Clipboard]::GetText(); $savedImage = [Windows.Forms.Clipboard]::GetImage()
try {
    Open-App; Shot 'empty'
    $app.Kill(); $app.WaitForExit()
    $long = "um so we should, we should tell the client that that the invoice is, no wait, the, the estimate goes out on Tuesday, sorry, Wednesday and uh ask them to sign it"
    ConvertTo-Json @((Entry $long 0), (Entry 'Pick up the walnut boards after lunch.' 1), (Entry 'Too old to keep.' 9), (Entry 'Old but pinned.' 20 $true)) | Set-Content "$data/log.json"
    Open-App; Shot 'dictations'
    Check 'old dictations go, pinned ones stay' ((Log).Count -eq 3 -and (Log)[2].pinned)

    Click 'Light'; $light = (Log)[0].text
    Check 'Light cleanup works without a model' ($light -ne $long -and $light -notmatch '\bum\b') $light
    Check 'the original is kept' ((Log)[0].heard -eq $long)
    Click 'Copy'; Check 'Copy says that it worked' ($null -ne (Find 'Copied')); Check 'then offers to copy again' (WaitFor 3000 { Find 'Copy' })
    Click 'Undo cleanup'; Check 'undo brings the text back' ((Log)[0].text -eq $long)
    Click 'Dictation text'; [V]::Text($h, 'ZZ'); Start-Sleep -Milliseconds 400
    Check 'typing edits the log' ((Log)[0].text -match 'ZZ' -and (Log)[0].edited)
    Click 'Raw'; Check 'Raw goes back to what was heard' ((Log)[0].text -eq $long)
    if ($Models) {
        foreach ($level in 'Clean', 'Polished', 'Email') {
            $clock = [Diagnostics.Stopwatch]::StartNew(); Click $level; Start-Sleep -Milliseconds 300; if ($level -eq 'Clean') { Shot 'cleaning' }
            $ok = WaitFor 60000 { (Log)[0].level -eq $level }
            Check "$level cleanup" $ok "$($clock.ElapsedMilliseconds) ms: $((Log)[0].text)"
        }
        Check 'the cleanup model is gone right after' (WaitFor 3000 { -not (Get-CimInstance Win32_Process -Filter "Name='llama-server.exe'" | Where-Object ParentProcessId -eq $app.Id) })
        Shot 'cleaned'
    }
    Click 'Pin'; Check 'pin' ((Log)[0].pinned); Click 'Pinned'; Check 'unpin' (-not (Log)[0].pinned)
    Click 'Search dictations'; [V]::Text($h, 'walnut'); Start-Sleep -Milliseconds 500; Shot 'search'
    Check 'search narrows the list' ((Find 'Pick up the walnut*') -and -not (Find 'Old but pinned*'))
    Click 'Pick up the walnut*'; Click 'Delete'; Shot 'delete'
    [V]::Key($h, 27); Start-Sleep -Milliseconds 400; Check 'Escape cancels a delete' ((Log).Count -eq 3)
    Click 'Delete'; Start-Sleep -Milliseconds 300
    $button = All | Where-Object Name -EQ 'Delete' | Select-Object -Last 1; $r = $button.BoundingRectangle
    $p = New-Object V+Pt; $p.X = $r.X + $r.Width / 2; $p.Y = $r.Y + $r.Height / 2; [void][V]::ScreenToClient($h, [ref]$p); [V]::Click($h, $p.X, $p.Y); Start-Sleep -Milliseconds 500
    Check 'delete removes the chosen one' ((Log).Count -eq 2 -and -not ((Log).text -match 'walnut'))

    Click 'Search dictations'; foreach ($i in 1..6) { [V]::Key($h, 8) }; Start-Sleep -Milliseconds 300
    Check 'clearing the search brings the rest back' ($null -ne (Find 'Old but pinned*'))

    Click 'Settings'; Start-Sleep -Milliseconds 300; Shot 'settings'
    foreach ($i in 1..6) { [V]::Wheel($h, -360) }; Start-Sleep -Milliseconds 400; Shot 'settings-app'
    Click 'Light'; Check 'light theme' ((Config).appearance -eq 'light'); Shot 'settings-light'; Click 'Dictations'; Shot 'dictations-light'; Click 'Settings'; foreach ($i in 1..6) { [V]::Wheel($h, -360) }; Start-Sleep -Milliseconds 400
    Click 'Dark'; Check 'dark theme' ((Config).appearance -eq 'dark')
    Click '14 days'; Check 'days kept' ((Config).keep_days -eq 14)
    Click 'Show the pill while dictating'; Check 'the pill can be turned off' ((Config).show_pill -eq $false)
    $was = (Config).start_on_login; Click 'Start when you sign in to Windows'; Check 'start on login switch' ((Config).start_on_login -ne $was)
    foreach ($i in 1..6) { [V]::Wheel($h, 360) }; Start-Sleep -Milliseconds 400
    Click 'Paste last dictation*'; [V]::Key($h, 0x78); Start-Sleep -Milliseconds 300; Check 'change a hotkey' ((Config).paste_last_hotkey -eq 'F9') (Config).paste_last_hotkey
    Click 'Paste last dictation*'; [V]::Key($h, 27); Start-Sleep -Milliseconds 300; Check 'Escape keeps the hotkey' ((Config).paste_last_hotkey -eq 'F9')
    Click 'Corrections'; [V]::Text($h, 'Zed'); Start-Sleep -Milliseconds 300; Check 'corrections save' ((Config).corrections -match 'Zed')
    # The window refuses to go below its smallest size, so 1 by 1 asks for exactly that.
    [void][V]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, 1, 1, 0x16); Start-Sleep -Milliseconds 500; Shot 'settings-small'
    Click 'Dictations'; Start-Sleep -Milliseconds 300; Shot 'dictations-small'
    $edge = New-Object V+Rect; [void][V]::GetClientRect($h, [ref]$edge); $corner = New-Object V+Pt; [void][V]::ScreenToClient($h, [ref]$corner)
    $cut = 'Raw', 'Polished', 'Email', 'Undo cleanup', 'Copy', 'Pin', 'Delete' | Where-Object { $e = Find $_; -not $e -or $e.BoundingRectangle.Right + $corner.X -gt $edge.R -or $e.BoundingRectangle.Bottom + $corner.Y -gt $edge.B }
    Check 'the smallest window cuts nothing off' (-not $cut) "$cut"
    Click 'Close'; Start-Sleep -Milliseconds 500; $app.Refresh()
    Check 'closing the window keeps the app running' (-not $app.HasExited)

    # A prompt named Polished replaces that level, and a line that cannot be used says so.
    $app.Kill(); $app.WaitForExit()
    $config = Config; $config.prompts = "Raw: mine`nPolished: Translate this into French."; $config | ConvertTo-Json | Set-Content "$data/config.json"
    Open-App; Click 'Settings'; foreach ($i in 1..6) { [V]::Wheel($h, -360) }; Start-Sleep -Milliseconds 500; Shot 'settings-prompts'
    Check 'an unused prompt line is explained' ($null -ne (Find '*have its own prompt*'))
    if ($Models) {
        Click 'Dictations'; Click 'Polished'; $ok = WaitFor 60000 { (Log)[0].level -eq 'Polished' }
        Check 'your own Polished prompt is used' ($ok -and (Log)[0].text -match '\b(le|la|les|nous|mercredi)\b') (Log)[0].text
    }
} catch { $failed++; "STOPPED  $_"; Shot 'stopped' } finally {
    if ($app -and -not $app.HasExited) { $app.Kill() }
    if ($savedText) { [Windows.Forms.Clipboard]::SetText($savedText) } elseif ($savedImage) { [Windows.Forms.Clipboard]::SetImage($savedImage) }
    if (Test-Path "$data/openfree.log") { Get-Content "$data/openfree.log" | ForEach-Object { "  log: $_" } }
    Remove-Item $data -Recurse -Force -ErrorAction Ignore
}
"$failed failed"; exit $failed
