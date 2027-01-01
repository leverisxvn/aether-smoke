# Brief launch of the upstream release's self-contained checklist example.
# Only the example process created here is closed.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$previous=$env:PATH
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ChecklistSmoke {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr wp,IntPtr lp);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h,uint msg,IntPtr wp,IntPtr lp,uint flags,uint timeout,out IntPtr result);
    public static bool Ping(IntPtr h) => h!=IntPtr.Zero && SendMessageTimeoutW(h,0,IntPtr.Zero,IntPtr.Zero,2,500,out _)!=IntPtr.Zero;
    public static IntPtr Find(uint pid) {
        IntPtr hwnd=IntPtr.Zero;
        while((hwnd=FindWindowEx(IntPtr.Zero,hwnd,null,"Release checklist"))!=IntPtr.Zero){
            GetWindowThreadProcessId(hwnd,out uint owner);
            if(owner==pid)return hwnd;
        }
        return IntPtr.Zero;
    }
}
'@
$env:PATH="$root\.research\kit\bin;$root\.research\llvm\bin;$previous"
try {
    Push-Location "$root\.research\release"
    try {
        $rev=git rev-parse HEAD
        if ($rev -ne 'f3fc22cb0beab5bef698feaf274a7d472deb61af') {throw "Expected v0.0.23"}
        blood build ui.checklist.main --release -o ../../out/checklist.exe
        if ($LASTEXITCODE) {throw 'Blood UI build failed'}
    } finally {Pop-Location}
    $p=Start-Process -FilePath "$root\out\checklist.exe" -WorkingDirectory "$root\out" -WindowStyle Hidden -PassThru
    try {
        for ($i=0;$i -lt 30;$i++){
            Start-Sleep -Milliseconds 100
            $p.Refresh()
            $window=[ChecklistSmoke]::Find($p.Id)
            if($p.HasExited -or $window -ne 0){break}
        }
        if ($p.HasExited) {throw "Exited during startup with code $($p.ExitCode)"}
        Start-Sleep -Milliseconds 500
        $p.Refresh()
        [ordered]@{
            source=$rev
            windowDetected=($window -ne 0)
            title=if($window -ne 0){"Release checklist"}
            responsive=[ChecklistSmoke]::Ping($window)
            loaded=@($p.Modules | Where-Object ModuleName -Match '^(d3d12|dwrite|dcomp|dxgi|uiautomationcore)\.dll$' | Select-Object -ExpandProperty ModuleName)
            closeRequested=($window -ne 0 -and [ChecklistSmoke]::PostMessageW($window,0x10,0,0))
            cleanExit=$p.WaitForExit(2500)
            exitCode=if($p.HasExited){$p.ExitCode}else{$null}
        } | ConvertTo-Json | Set-Content "$root\results\blood-ui.json"
    } finally {
        if (!$p.HasExited){$p.Kill();$p.WaitForExit()}
        $p.Dispose()
    }
} finally {$env:PATH=$previous}
