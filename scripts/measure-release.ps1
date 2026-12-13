param(
    [string]$ExePath = 'target\release\MuscDuck.exe',
    [int]$Cycles = 100
)

$ErrorActionPreference = 'Stop'

$code = @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class MuscDuckProf {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential)]
    public struct MEMORY_BASIC_INFORMATION {
        public IntPtr BaseAddress;
        public IntPtr AllocationBase;
        public uint AllocationProtect;
        public ushort PartitionId;
        public IntPtr RegionSize;
        public uint State;
        public uint Protect;
        public uint Type;
    }

    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr hProcess, uint uiFlags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);

    [DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr OpenProcess(uint dwDesiredAccess, bool bInheritHandle, int dwProcessId);
    [DllImport("kernel32.dll", SetLastError = true)] public static extern bool CloseHandle(IntPtr hObject);
    [DllImport("kernel32.dll", SetLastError = true)] public static extern UIntPtr VirtualQueryEx(IntPtr hProcess, IntPtr lpAddress, out MEMORY_BASIC_INFORMATION lpBuffer, UIntPtr dwLength);

    public static IntPtr FindVisibleMainWindow(int pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hWnd, lParam) => {
            uint wpid;
            GetWindowThreadProcessId(hWnd, out wpid);
            if (wpid == (uint)pid && IsWindowVisible(hWnd)) {
                var sb = new StringBuilder(64);
                GetWindowText(hWnd, sb, sb.Capacity);
                if (sb.ToString() == "MuscDuck") {
                    found = hWnd;
                    return false;
                }
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static void SendCtrlTab(IntPtr hWnd) {
        SetForegroundWindow(hWnd);
        keybd_event(0x11, 0, 0, UIntPtr.Zero);
        keybd_event(0x09, 0, 0, UIntPtr.Zero);
        keybd_event(0x09, 0, 2, UIntPtr.Zero);
        keybd_event(0x11, 0, 2, UIntPtr.Zero);
    }

    public static string DumpTopPrivateCommit(int pid, int topN) {
        IntPtr h = OpenProcess(0x0410, false, pid);
        if (h == IntPtr.Zero) return "OpenProcess failed";
        try {
            long privCommit = 0;
            var regions = new List<Tuple<long, long>>();
            ulong addr = 0;
            MEMORY_BASIC_INFORMATION mbi;
            UIntPtr sz = (UIntPtr)Marshal.SizeOf(typeof(MEMORY_BASIC_INFORMATION));
            while (addr < 0x7FFFFFFFFFFF) {
                if (VirtualQueryEx(h, (IntPtr)addr, out mbi, sz) == UIntPtr.Zero) break;
                long rsize = mbi.RegionSize.ToInt64();
                if (mbi.State == 0x1000 && mbi.Type == 0x20000) {
                    privCommit += rsize;
                    regions.Add(Tuple.Create(rsize, mbi.BaseAddress.ToInt64()));
                }
                ulong next = (ulong)mbi.BaseAddress.ToInt64() + (ulong)rsize;
                if (next <= addr) break;
                addr = next;
            }
            regions.Sort((a, b) => b.Item1.CompareTo(a.Item1));
            var sb = new StringBuilder();
            sb.AppendFormat("VM PrivateCommit={0:N0} ({1:F2} MiB), Regions={2}, GDI={3}, USER={4}\n",
                privCommit, privCommit / 1048576.0, regions.Count, GetGuiResources(h, 0), GetGuiResources(h, 1));
            for (int i = 0; i < Math.Min(topN, regions.Count); i++) {
                sb.AppendFormat("  #{0,2}: {1,10:N0} bytes ({2,5:F2} MiB)\n", i + 1, regions[i].Item1, regions[i].Item1 / 1048576.0);
            }
            return sb.ToString();
        } finally {
            CloseHandle(h);
        }
    }
}
'@
Add-Type -TypeDefinition $code -Language CSharp

function Get-Median($arr) {
    $s = $arr | Sort-Object
    $n = $s.Count
    if ($n % 2 -eq 1) { return $s[[int]($n / 2)] }
    return [long](($s[$n / 2 - 1] + $s[$n / 2]) / 2)
}

function Sample-View($pidNum, $label, $samples = 5, $settleSec = 3) {
    Start-Sleep -Seconds $settleSec
    $logical = [Environment]::ProcessorCount
    $ws = @()
    $pc = @()
    $p0 = Get-Process -Id $pidNum
    $cpu0 = $p0.TotalProcessorTime.TotalSeconds
    $sw = [Diagnostics.Stopwatch]::StartNew()
    for ($i = 0; $i -lt $samples; $i++) {
        $perf = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $pidNum"
        $ws += [long]$perf.WorkingSetPrivate
        $pc += [long]$perf.PrivateBytes
        if ($i -lt ($samples - 1)) { Start-Sleep -Seconds 1 }
    }
    $elapsed = $sw.Elapsed.TotalSeconds
    $p1 = Get-Process -Id $pidNum
    $cpu1 = $p1.TotalProcessorTime.TotalSeconds
    $cpuPct = (($cpu1 - $cpu0) / ($elapsed * $logical)) * 100.0
    $medWs = Get-Median $ws
    $medPc = Get-Median $pc
    Write-Output ("VIEW {0}: WSPriv={1:N0} ({2:F2} MiB), PrivCommit={3:N0} ({4:F2} MiB), CPU={5:F3}%, Threads={6}" -f $label, $medWs, ($medWs/1MB), $medPc, ($medPc/1MB), $cpuPct, $p1.Threads.Count)
}

function Close-ToTray($pidNum) {
    $hwnd = [MuscDuckProf]::FindVisibleMainWindow($pidNum)
    if ($hwnd -eq [IntPtr]::Zero) { throw "No visible window to close" }
    [MuscDuckProf]::PostMessage($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 5000) {
        if ([MuscDuckProf]::FindVisibleMainWindow($pidNum) -eq [IntPtr]::Zero) { return }
        Start-Sleep -Milliseconds 10
    }
    throw "Window did not close to tray within 5s"
}

function Reopen-FromTray($pidNum, $exePath) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p2 = Start-Process -FilePath $exePath -PassThru
    while ($sw.ElapsedMilliseconds -lt 5000) {
        if ([MuscDuckProf]::FindVisibleMainWindow($pidNum) -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 10
    }
    $ms = $sw.ElapsedMilliseconds
    $p2.WaitForExit(3000) | Out-Null
    if ([MuscDuckProf]::FindVisibleMainWindow($pidNum) -eq [IntPtr]::Zero) { throw "Window did not reopen within 5s" }
    return $ms
}

$exe = (Resolve-Path $ExePath).Path
$exeBytes = (Get-Item $exe).Length
Write-Output ("EXE: {0:N0} bytes ({1:F2} MiB)" -f $exeBytes, ($exeBytes/1MB))

$tmpAppData = Join-Path $env:TEMP ("muscduck_prof_" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmpAppData | Out-Null
$oldAppData = $env:APPDATA
$env:APPDATA = $tmpAppData

try {
    $swLaunch = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $exe -PassThru
    while ($swLaunch.ElapsedMilliseconds -lt 5000) {
        if ([MuscDuckProf]::FindVisibleMainWindow($p.Id) -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 10
    }
    $launchMs = $swLaunch.ElapsedMilliseconds
    Write-Output ("COLD_LAUNCH: {0} ms (PID={1})" -f $launchMs, $p.Id)

    Sample-View $p.Id "Controls" 5 3
    Write-Output ([MuscDuckProf]::DumpTopPrivateCommit($p.Id, 8))

    $hwnd = [MuscDuckProf]::FindVisibleMainWindow($p.Id)
    [MuscDuckProf]::SendCtrlTab($hwnd)
    Sample-View $p.Id "Sessions-5s" 5 3
    Sample-View $p.Id "Sessions-15s" 15 0

    $hwnd = [MuscDuckProf]::FindVisibleMainWindow($p.Id)
    [MuscDuckProf]::SendCtrlTab($hwnd); Start-Sleep -Milliseconds 100
    [MuscDuckProf]::SendCtrlTab($hwnd); Start-Sleep -Milliseconds 100
    [MuscDuckProf]::SendCtrlTab($hwnd); Start-Sleep -Milliseconds 200
    Close-ToTray $p.Id

    Sample-View $p.Id "Tray" 5 3
    Write-Output ([MuscDuckProf]::DumpTopPrivateCommit($p.Id, 8))

    $hProc = [MuscDuckProf]::OpenProcess(0x0400, $false, $p.Id)
    $reopenTimes = @()
    $pfDeltas = @()
    for ($i = 1; $i -le 5; $i++) {
        $pfBefore = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $($p.Id)").PageFaultsPersec
        $ms = Reopen-FromTray $p.Id $exe
        Start-Sleep -Milliseconds 150
        $pfAfter = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $($p.Id)").PageFaultsPersec
        $reopenTimes += $ms
        $pfDeltas += ($pfAfter - $pfBefore)
        $gdiOpen = [MuscDuckProf]::GetGuiResources($hProc, 0)
        Close-ToTray $p.Id
        Start-Sleep -Milliseconds 150
        $gdiTray = [MuscDuckProf]::GetGuiResources($hProc, 0)
        if ($i -eq 5) {
            Write-Output ("REOPENS_5: times=[{0}] ms, median={1} ms, pageFaultDeltas=[{2}], GDI open/tray={3}/{4}" -f ($reopenTimes -join ', '), (Get-Median $reopenTimes), ($pfDeltas -join ', '), $gdiOpen, $gdiTray)
        }
    }

    if ($Cycles -gt 0) {
        Write-Output "=== $Cycles CYCLES AFTER WARM-UP ==="
        $cycTimes = @()
        $checkpoints = @(1, [int]($Cycles / 4), [int]($Cycles / 2), [int](3 * $Cycles / 4), $Cycles)
        for ($c = 1; $c -le $Cycles; $c++) {
            $ms = Reopen-FromTray $p.Id $exe
            $cycTimes += $ms
            if ($c -in $checkpoints) {
                Start-Sleep -Milliseconds 100
                $perfOpen = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $($p.Id)"
                $gdiO = [MuscDuckProf]::GetGuiResources($hProc, 0)
                $usrO = [MuscDuckProf]::GetGuiResources($hProc, 1)
                $p.Refresh()
                Close-ToTray $p.Id
                Start-Sleep -Milliseconds 150
                $perfTray = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $($p.Id)"
                $gdiT = [MuscDuckProf]::GetGuiResources($hProc, 0)
                Write-Output ("CYCLE {0,3}: open WS={1:N0} Commit={2:N0} GDI={3} USER={4} Thr={5} | tray WS={6:N0} Commit={7:N0} GDI={8}" -f $c, $perfOpen.WorkingSetPrivate, $perfOpen.PrivateBytes, $gdiO, $usrO, $p.Threads.Count, $perfTray.WorkingSetPrivate, $perfTray.PrivateBytes, $gdiT)
            } else {
                Close-ToTray $p.Id
            }
        }
        Write-Output ("CYCLE_REOPEN_MEDIAN: {0} ms (min={1}, max={2})" -f (Get-Median $cycTimes), ($cycTimes | Measure-Object -Minimum).Minimum, ($cycTimes | Measure-Object -Maximum).Maximum)
    }
    [MuscDuckProf]::CloseHandle($hProc) | Out-Null
} finally {
    if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    $env:APPDATA = $oldAppData
    Remove-Item -Recurse -Force $tmpAppData -ErrorAction SilentlyContinue
}
