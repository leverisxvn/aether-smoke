# Run in the test account after a login into Aether. Opens a few things, sees whether
# their windows come, and writes that down. Reads no personal file, changes no setting.
param([string]$Out = (Join-Path $PSScriptRoot 'login-check.txt'))
Add-Type @'
using System;using System.Text;using System.Collections.Generic;using System.Runtime.InteropServices;
public static class Win{
  delegate bool Each(IntPtr h,IntPtr l);
  [DllImport("user32")]static extern bool EnumWindows(Each f,IntPtr l);
  [DllImport("user32")]static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32",CharSet=CharSet.Unicode)]static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
  [DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowW(string c,string t);
  [DllImport("user32")]public static extern IntPtr GetShellWindow();
  [DllImport("dwmapi")]static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int n);
  public static string[] All(){var o=new List<string>();EnumWindows((h,l)=>{int c;DwmGetWindowAttribute(h,14,out c,4);
    if(IsWindowVisible(h)&&c==0){var s=new StringBuilder(256);GetClassNameW(h,s,256);o.Add(h+" "+s);}return true;},IntPtr.Zero);return o.ToArray();}
}
'@
$lines = New-Object System.Collections.Generic.List[string]
function Say($name, $ok, $note) {
    $word = if ($ok) { 'OK  ' } else { 'FAIL' }
    $line = "$word $name $note"; $lines.Add($line); Write-Host $line
}
$session = (Get-Process -Id $PID).SessionId
$running = Get-Process | Where-Object SessionId -eq $session | Select-Object -Expand ProcessName -Unique
Say 'No Explorer in this session' ($running -notcontains 'explorer') ''
Say 'Taskbar window exists' ([Win]::FindWindowW('Shell_TrayWnd', $null) -ne 0) ''
foreach ($p in 'sihost', 'ctfmon', 'ShellExperienceHost', 'StartMenuExperienceHost', 'RuntimeBroker', 'TextInputHost') {
    Say "Process $p" ($running -contains $p) ''
}
function Try-Open($name, $what) {
    $before = [Win]::All(); $t = [Diagnostics.Stopwatch]::StartNew(); $new = @()
    try { Start-Process $what -ErrorAction Stop } catch { Say "Open $name" $false $_.Exception.Message; return }
    while ($t.Elapsed.TotalSeconds -lt 12 -and -not $new) {
        Start-Sleep -Milliseconds 200
        $new = @([Win]::All() | Where-Object { $before -notcontains $_ })
    }
    Say "Open $name" ([bool]$new) ('{0:n1}s' -f $t.Elapsed.TotalSeconds)
}
Try-Open 'Notepad' 'notepad.exe'
Try-Open 'Settings' 'ms-settings:about'
Try-Open 'Calculator from the Store' 'calculator:'
Try-Open 'a folder' $env:PUBLIC
Try-Open 'Task Manager' 'taskmgr.exe'
try {
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    $x = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent(1)
    $x.GetElementsByTagName('text').Item(0).AppendChild($x.CreateTextNode('Aether login check')) | Out-Null
    $id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show([Windows.UI.Notifications.ToastNotification]::new($x))
    Say 'Send a notification' $true 'look whether it was shown'
} catch { Say 'Send a notification' $false $_.Exception.Message }
try {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $n = New-Object System.Windows.Forms.NotifyIcon
    $n.Icon = [System.Drawing.SystemIcons]::Information; $n.Text = 'Aether login check'; $n.Visible = $true
    Start-Sleep 6; $n.Dispose()
    Say 'Tray icon' $true 'look whether it was shown for 6 s'
} catch { Say 'Tray icon' $false $_.Exception.Message }
$lines | Set-Content -Encoding UTF8 $Out
Write-Host "`nWritten to $Out"
