# Task Scheduler registration and inspection for the native Windows sweep.
#
# A task always runs the primary checkout's windows-cargo-sweep.ps1 from the
# primary checkout with -RepositoryAnchor and no -RepoRoot, so it survives the
# removal of the worktree that installed it and covers worktrees added later.
# Inspection reads the registered action back (Execute, its arguments as
# CommandLineToArgvW splits them, and the working directory) instead of
# assuming what install wrote, so an older task that still names a removed
# checkout or a -RepoRoot is reported as it is.
#
# Windows PowerShell 5.1 and .NET Framework only. Dot-source after
# windows-sweep-scope.ps1.
# Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Bind the schedule to a durable checkout").
# sweep-schedule-contract: 1

$script:SweepTaskName = "RustyBiscuit-CargoSweep"
$script:SweepTaskDescription = "Keep rusty-biscuit Cargo artifacts within the Windows storage budget."

function Split-SweepCommandLine([string]$Text) {
    if (-not ("RustyBiscuit.Sweep.CommandLine" -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

namespace RustyBiscuit.Sweep {
    public static class CommandLine {
        [DllImport("shell32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        static extern IntPtr CommandLineToArgvW(string line, out int count);
        [DllImport("kernel32.dll")]
        static extern IntPtr LocalFree(IntPtr memory);

        public static string[] Split(string line) {
            int count;
            IntPtr argv = CommandLineToArgvW(line, out count);
            if (argv == IntPtr.Zero) {
                throw new Win32Exception();
            }
            try {
                string[] result = new string[count];
                for (int i = 0; i < count; i++) {
                    result[i] = Marshal.PtrToStringUni(Marshal.ReadIntPtr(argv, i * IntPtr.Size));
                }
                return result;
            } finally {
                LocalFree(argv);
            }
        }
    }
}
'@
    }
    # The first token follows program-name rules, so split behind a stand-in.
    return @([RustyBiscuit.Sweep.CommandLine]::Split("x " + $Text) | Select-Object -Skip 1)
}

function Get-SweepDefaultLogPath {
    return Join-Path $env:LOCALAPPDATA "rusty-biscuit\logs\cargo-sweep.log"
}

# The registered task, or $null only when Task Scheduler reports it absent;
# any other query failure throws rather than reading as "not installed".
function Find-SweepTask([string]$TaskName) {
    try {
        return Get-ScheduledTask -TaskName $TaskName -ErrorAction Stop
    } catch {
        if ($_.CategoryInfo.Category -eq [System.Management.Automation.ErrorCategory]::ObjectNotFound) {
            return $null
        }
        throw
    }
}

# The registered task as it is, or $null when none is registered. `Blockers`
# names each path that keeps the action from starting.
function Get-SweepScheduleState([string]$TaskName = $script:SweepTaskName) {
    $task = Find-SweepTask $TaskName
    if (-not $task) {
        return $null
    }
    # A task with no action is still registered; it has nothing to start.
    $actions = @($task.Actions | Where-Object { $null -ne $_ })
    $action = if ($actions.Count -gt 0) { $actions[0] } else { $null }
    $execute = if ($action) { [string]$action.Execute } else { "" }
    $argumentText = if ($action) { [string]$action.Arguments } else { "" }
    $arguments = @(Split-SweepCommandLine $argumentText)
    $named = @{}
    for ($i = 0; $i -lt $arguments.Count - 1; $i++) {
        if ($arguments[$i] -match '^-(File|RepoRoot|RepositoryAnchor|MaxSizeGB|CargoPath|CargoSweepPath|LogPath)$') {
            $named[$Matches[1]] = $arguments[$i + 1]
        }
    }
    $directory = if ($action) { [string]$action.WorkingDirectory } else { "" }
    $runner = $named["File"]
    if ($runner -and -not [System.IO.Path]::IsPathRooted($runner) -and $directory) {
        $runner = Join-Path $directory $runner
    }
    $blockers = New-Object System.Collections.Generic.List[string]
    if (-not $action) {
        $blockers.Add("No action is registered")
    } elseif (-not $runner) {
        $blockers.Add("Runner unknown: $execute $argumentText")
    } elseif (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
        $blockers.Add("Runner missing: $runner")
    }
    if ($directory -and -not (Test-Path -LiteralPath $directory -PathType Container)) {
        $blockers.Add("Directory missing: $directory")
    }
    $info = Get-ScheduledTaskInfo -TaskName $TaskName -ErrorAction SilentlyContinue
    $logPath = if ($named["LogPath"]) { $named["LogPath"] } else { Get-SweepDefaultLogPath }
    return [pscustomobject]@{
        TaskName = $TaskName
        State = "$($task.State)"
        Execute = $execute
        Arguments = $arguments
        WorkingDirectory = $directory
        Runner = $runner
        RepositoryAnchor = $named["RepositoryAnchor"]
        RepoRoot = $named["RepoRoot"]
        MaxSizeGB = $named["MaxSizeGB"]
        CargoPath = $named["CargoPath"]
        CargoSweepPath = $named["CargoSweepPath"]
        LogPath = $logPath
        NextRun = if ($info -and $info.NextRunTime -gt [datetime]::MinValue) { $info.NextRunTime } else { $null }
        LastRun = if ($info -and $info.LastRunTime -gt [datetime]'2000-01-01') { $info.LastRunTime } else { $null }
        LastResult = if ($info) { [int64]$info.LastTaskResult } else { $null }
        Blockers = $blockers.ToArray()
    }
}

# The last outcome line the scheduled runs wrote to their log, or $null.
function Get-SweepLastLoggedResult([string]$LogPath) {
    if (-not (Test-Path -LiteralPath $LogPath -PathType Leaf)) {
        return $null
    }
    $pattern = '^\[(?<at>[^\]]+)\] (?<what>sweep finished|sweep failed|sweep incomplete|Sweep deferred)'
    $last = Get-Content -LiteralPath $LogPath -Tail 200 | Where-Object { $_ -match $pattern } | Select-Object -Last 1
    if ($last -and $last -match $pattern) {
        return "$($Matches['what'] -replace '^[Ss]weep ', '') $($Matches['at'])"
    }
    return $null
}

function Format-SweepTaskResult($Code) {
    if ($null -eq $Code) {
        return $null
    }
    switch ($Code) {
        0 { return "success" }
        0x41301 { return "running" }
        0x41303 { return $null } # The task has not run yet.
        default { return "0x{0:X8}" -f $Code }
    }
}

# The one-line schedule summary the status preview shows, fields joined by
# " | ". Registered settings that differ from the manual invocation are named
# so a reader can tell which limits the scheduled job uses.
function Get-SweepScheduleSummary([string]$TaskName = $script:SweepTaskName, [int]$MaxSizeGB = 80) {
    try {
        $state = Get-SweepScheduleState $TaskName
    } catch {
        return "Unknown | Registration unreadable: $(Get-SweepErrorText $_)"
    }
    if (-not $state) {
        return "Not installed"
    }
    $parts = New-Object System.Collections.Generic.List[string]
    $parts.Add($state.State)
    if ($state.NextRun) { $parts.Add("Next $($state.NextRun)") }
    foreach ($blocker in $state.Blockers) { $parts.Add($blocker) }
    if ($state.RepoRoot) { $parts.Add("Legacy root $($state.RepoRoot)") }
    if (-not $state.MaxSizeGB) {
        $parts.Add("Cap unknown")
    } elseif ($state.MaxSizeGB -ne "$MaxSizeGB") {
        $parts.Add("Cap $($state.MaxSizeGB) GB (manual $MaxSizeGB GB)")
    }
    $result = Format-SweepTaskResult $state.LastResult
    if ($result -and $result -ne "success") { $parts.Add("Last result $result") }
    $logged = Get-SweepLastLoggedResult $state.LogPath
    if ($logged) { $parts.Add("Last logged $logged") }
    return $parts -join " | "
}

# Schedule-only status: the registration as read back, then the log tail.
function Write-SweepScheduleStatus([string]$TaskName = $script:SweepTaskName, [string]$LogPath = "") {
    $state = Get-SweepScheduleState $TaskName
    if (-not $state) {
        Write-Output "Sweep schedule is not installed. Run 'just install-sweep' to install it."
    } else {
        $rows = [ordered]@{
            "Task" = "$($state.TaskName) ($($state.State))"
            "Runner" = if ($state.Runner) { $state.Runner } else { "unknown" }
            "Working directory" = if ($state.WorkingDirectory) { $state.WorkingDirectory } else { "none" }
            "Repository anchor" = $state.RepositoryAnchor
            "Legacy root" = $state.RepoRoot
            "Cap" = if ($state.MaxSizeGB) { "$($state.MaxSizeGB) GB" } else { "unknown" }
            "Log" = $state.LogPath
            "Next run" = $state.NextRun
            "Last run" = $state.LastRun
            "Last result" = Format-SweepTaskResult $state.LastResult
        }
        foreach ($key in $rows.Keys) {
            if ($rows[$key]) { Write-Output ("{0,-18} {1}" -f "$($key):", $rows[$key]) }
        }
        foreach ($blocker in $state.Blockers) {
            Write-Output "Startup blocked: $blocker"
        }
        $LogPath = $state.LogPath
    }
    if (-not $LogPath) { $LogPath = Get-SweepDefaultLogPath }
    if (Test-Path -LiteralPath $LogPath -PathType Leaf) {
        Write-Output "--- last run ---"
        Get-Content -LiteralPath $LogPath -Tail 5
    }
}

function Get-SweepActionKey($State) {
    if (-not $State) { return "" }
    return "$($State.Execute)`n$($State.Arguments -join "`n")`n$($State.WorkingDirectory)"
}

function Get-SweepStateText($State) {
    if (-not $State) { return "no task is registered" }
    return "'$($State.TaskName)' runs $($State.Runner) from $($State.WorkingDirectory)"
}

# Register the task against the primary checkout of the repository holding
# $Source. The primary is validated before any scheduler command. A failed
# replacement restores the previous definition when its action no longer
# survives, and throws naming the registration that is left.
function Install-SweepSchedule {
    param(
        [Parameter(Mandatory)] [string]$Source,
        [Parameter(Mandatory)] [int]$MaxSizeGB,
        [Parameter(Mandatory)] [string]$CargoPath,
        [Parameter(Mandatory)] [string]$CargoSweepPath,
        [Parameter(Mandatory)] [string]$LogPath,
        [string]$TaskName = $script:SweepTaskName
    )
    $primary = (Assert-SweepPrimaryAnchor $Source).Resolved
    $runner = Join-Path $primary "scripts\windows-cargo-sweep.ps1"
    $powerShell = (Get-Command powershell.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $arguments = @(
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $runner, "-Operation", "run",
        "-RepositoryAnchor", $primary, "-MaxSizeGB", "$MaxSizeGB", "-CargoPath", $CargoPath,
        "-CargoSweepPath", $CargoSweepPath, "-LogPath", $LogPath
    )
    $argumentText = @($arguments | ForEach-Object { ConvertTo-SweepArgument $_ }) -join " "

    $previous = Get-SweepScheduleState $TaskName
    $previousXml = if ($previous) { [string](Export-ScheduledTask -TaskName $TaskName) } else { $null }
    try {
        $action = New-ScheduledTaskAction -Execute $powerShell -Argument $argumentText -WorkingDirectory $primary
        $trigger = New-ScheduledTaskTrigger -Daily -DaysInterval 1 -At 4am
        $settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -MultipleInstances IgnoreNew -ExecutionTimeLimit (New-TimeSpan -Hours 2)
        $userId = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
        $principal = New-ScheduledTaskPrincipal -UserId $userId -LogonType S4U -RunLevel Limited
        Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings `
            -Principal $principal -Description $script:SweepTaskDescription -Force | Out-Null
    } catch {
        $failure = Get-SweepErrorText $_
        $survivor = Get-SweepScheduleState $TaskName
        $restored = ""
        if ($previousXml -and (Get-SweepActionKey $survivor) -ne (Get-SweepActionKey $previous)) {
            try {
                Register-ScheduledTask -TaskName $TaskName -Xml $previousXml -Force | Out-Null
                $restored = " The previous definition was restored."
            } catch {
                $restored = " Restoring the previous definition failed: $(Get-SweepErrorText $_)."
            }
            $survivor = Get-SweepScheduleState $TaskName
        }
        throw "Installing the sweep schedule failed: $failure.$restored Now registered: $(Get-SweepStateText $survivor)."
    }
    $installed = Get-SweepScheduleState $TaskName
    if (-not $installed -or $installed.Runner -ne $runner -or $installed.WorkingDirectory -ne $primary) {
        throw "The sweep schedule did not read back as written. Now registered: $(Get-SweepStateText $installed)."
    }
    Write-Output "Installed scheduled task '$TaskName' (daily at 04:00)."
    Write-Output "Runner: $runner"
    Write-Output "Working directory: $primary"
    Write-Output "Log: $LogPath"
}

function Uninstall-SweepSchedule([string]$TaskName = $script:SweepTaskName) {
    if (-not (Find-SweepTask $TaskName)) {
        Write-Output "Sweep schedule '$TaskName' is not installed; nothing to remove."
        return
    }
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction Stop
    Write-Output "Removed scheduled task '$TaskName'."
}
