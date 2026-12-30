# Run as administrator. Turns administrator mode on, moves administrator windows, turns it off, and on again.
param($Exe, $Log)
$copy = "$env:ProgramFiles\ScreenHop\ScreenHop.exe"
$src = (Get-Content "$PSScriptRoot\clicks.ps1" -Raw) -split "'@", 2
Invoke-Expression ($src[0].Substring($src[0].IndexOf('Add-Type -AssemblyName')) + "'@")
[void][T]::SetProcessDpiAwarenessContext([IntPtr](-4))
function Say($t) { Add-Content $Log $t -Encoding utf8 }
function State {
  $p = Get-CimInstance Win32_Process -Filter "Name='ScreenHop.exe'"
  "running: $($p.ExecutablePath -join ' + ') | task: $([bool](Get-ScheduledTask ScreenHop -ErrorAction SilentlyContinue)) | run key: $((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).ScreenHop) | copy exists: $(Test-Path $copy)"
}
function Press($h) { $b = [T]::Btn($h); [void][T]::PostMessage($b, 0x201, [IntPtr]1, [IntPtr]0x50005); [void][T]::PostMessage($b, 0x202, [IntPtr]0, [IntPtr]0x50005); Start-Sleep -Milliseconds 700 }
Set-Content $Log "start" -Encoding utf8
try {
  $c = Start-Process charmap.exe -PassThru; Start-Sleep 2; $h = $c.MainWindowHandle
  $n = Start-Process powershell.exe "-NoProfile -Command `"Add-Type -AssemblyName System.Windows.Forms; `$f=New-Object Windows.Forms.Form; `$f.Text='HopTest Admin'; [Windows.Forms.Application]::Run(`$f)`"" -PassThru -WindowStyle Hidden
  Start-Sleep 2; $f = [T]::FindWindow([NullString]::Value, 'HopTest Admin')
  Say "before: $(State)"; Say "  charmap $([T]::St($h))"
  Start-Process $Exe '--admin-on' -Wait; Start-Sleep 2
  Say "on: $(State)"; Say "  charmap $([T]::St($h))"
  Press $h; Say "  charmap moved: $([T]::St($h))"
  [void][T]::ShowWindow($f, 9); [void][T]::SetWindowPos($f, [IntPtr]::Zero, 300, 150, 900, 500, 0x14); Start-Sleep 1
  [void][T]::ShowWindow($f, 3); Start-Sleep 1; Press $f; Say "  form maximized, moved: $([T]::St($f))"
  [void][T]::ShowWindow($f, 9); Start-Sleep 1; Say "  form restored (want 2220,150 900x500): $([T]::St($f))"
  Start-Process $copy '--admin-off' -Wait; Start-Sleep 5
  Say "off: $(State)"; Say "  charmap $([T]::St($h))"
  Start-Process $Exe '--admin-on' -Wait; Start-Sleep 2
  Say "on again: $(State)"; Say "  charmap $([T]::St($h))"
  Say "file rights: $((Get-Acl $copy).Access | Where-Object { $_.FileSystemRights -match 'Write|Modify|FullControl' } | ForEach-Object { "$($_.IdentityReference)" } | Select-Object -Unique)"
} catch { Say "ERROR $_" } finally { Stop-Process -Id $c.Id, $n.Id -ErrorAction SilentlyContinue; Say "done" }
