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

# The file a job started in $Directory opens for $Path, as { Path; Unknown }:
# Path is absolute, or $null with Unknown saying why it cannot be told. Task
# Scheduler starts the runner in its action's working directory, and the runner
# opens a relative -LogPath there, never where status runs. Only a drive path
# (C:\x) or a UNC path is absolute: \x is relative to the job's drive, and C:x to
# drive C:'s current directory, which is the job's directory only on its drive.
function Resolve-SweepJobPath([string]$Path, [string]$Directory) {
    $absolute = '^([A-Za-z]:[\\/]|[\\/]{2})'
    if ($Path -match $absolute) {
        return [pscustomobject]@{ Path = $Path; Unknown = $null }
    }
    $resolved, $unknown = $null, $null
    if (-not $Directory) {
        $unknown = "$Path is relative and the task has no working directory"
    } elseif ($Directory -notmatch $absolute) {
        $unknown = "$Path is relative and the task's working directory $Directory is not an absolute path"
    } elseif ($Path -match '^([A-Za-z]):(.*)$' -and $Matches[1] -ne $Directory.Substring(0, 1)) {
        $unknown = "$Path names the current directory of drive $($Matches[1]):, which the task does not set"
    } else {
        try {
            $resolved = if ($Path -match '^[\\/]') {
                [System.IO.Path]::GetPathRoot($Directory).TrimEnd('\', '/') + $Path
            } else {
                [System.IO.Path]::Combine($Directory, ($Path -replace '^[A-Za-z]:', ''))
            }
        } catch {
            $unknown = "$Path is not a valid path in $Directory"
        }
    }
    return [pscustomobject]@{ Path = $resolved; Unknown = $unknown }
}

# The task registered at the root folder, where install writes it. A keyed
# lookup costs tens of milliseconds; Get-ScheduledTask -TaskName enumerates
# every task on the host first, about a second on a host with a few hundred.
# ScheduledTasks is imported so the raw instance's State reads as a name
# ("Ready"), not a number.
function Get-SweepScheduledTask([string]$TaskName) {
    Import-Module ScheduledTasks -ErrorAction Stop
    $key = New-CimInstance -Namespace "Root/Microsoft/Windows/TaskScheduler" -ClassName MSFT_ScheduledTask `
        -Key TaskName, TaskPath -Property @{ TaskName = $TaskName; TaskPath = "\" } -ClientOnly
    return Get-CimInstance -CimInstance $key -ErrorAction Stop
}

# The registered task, or $null only when Task Scheduler reports it absent;
# any other query failure throws rather than reading as "not installed".
function Find-SweepTask([string]$TaskName) {
    try {
        return Get-SweepScheduledTask $TaskName
    } catch {
        if ($_.CategoryInfo.Category -eq [System.Management.Automation.ErrorCategory]::ObjectNotFound) {
            return $null
        }
        throw
    }
}

# Why the action's program (Execute) cannot start, or $null. Task Scheduler
# expands environment variables in it and accepts it quoted. A bare name such
# as powershell.exe is searched for when the task starts, with the task's own
# environment rather than this process's, so only a rooted path is checked.
function Get-SweepLauncherBlocker([string]$Execute) {
    $launcher = [Environment]::ExpandEnvironmentVariables($Execute.Trim()).Trim('"')
    if (-not $launcher) {
        return "Launcher unknown: the action's Execute field is empty"
    }
    try {
        $rooted = [System.IO.Path]::IsPathRooted($launcher)
    } catch {
        return "Launcher unknown: $Execute is not a valid path"
    }
    if ($rooted -and -not (Test-Path -LiteralPath $launcher -PathType Leaf)) {
        return "Launcher missing: $launcher"
    }
    return $null
}

# Why the task's action collection cannot be read, naming `Actions` and the
# element's index, or $null. Every element is checked before the first is
# used, so a malformed later action is reported rather than passed over.
# Absent and null are not an empty collection: Task Scheduler reports an array.
function Get-SweepActionProblem($Task) {
    $property = $Task.PSObject.Properties["Actions"]
    if (-not $property) {
        return "Action unknown: the task reports no Actions"
    }
    $actions = $property.Value
    if ($null -eq $actions) {
        return "Action unknown: Actions is null"
    }
    if ($actions -isnot [System.Collections.IList]) {
        return "Action unknown: Actions is not a collection ($($actions.GetType().Name))"
    }
    for ($i = 0; $i -lt $actions.Count; $i++) {
        $item = $actions[$i]
        if ($null -eq $item) {
            return "Action unknown: Actions[$i] is null"
        }
        if ($item -is [string] -or $item -is [ValueType] -or -not $item.PSObject.Properties["Execute"]) {
            return "Action unknown: Actions[$i] is not a program action"
        }
    }
    return $null
}

# The registered task as it is, or $null when none is registered. `Blockers`
# names each path that keeps the action from starting; `ActionProblem` is set
# when the action could not be read, so what the task starts is unknown. A task
# runs its actions in turn: the fields describe the first, which starts the
# job, and `MoreActions` holds each later one as text, in order. `LogPath` is
# the -LogPath as registered, which comparisons use; `HistoryLog` is the file
# the job writes, or $null with `HistoryUnknown` saying why it cannot be told.
function Get-SweepScheduleState([string]$TaskName = $script:SweepTaskName) {
    $task = Find-SweepTask $TaskName
    if (-not $task) {
        return $null
    }
    $actionProblem = Get-SweepActionProblem $task
    # A task with an empty action collection is still registered; it has nothing to start.
    $action = if (-not $actionProblem -and $task.Actions.Count -gt 0) { $task.Actions[0] } else { $null }
    $execute = if ($action) { [string]$action.Execute } else { "" }
    $argumentText = if ($action) { [string]$action.Arguments } else { "" }
    $arguments = @(Split-SweepCommandLine $argumentText)
    $named = @{}
    for ($i = 0; $i -lt $arguments.Count - 1; $i++) {
        if ($arguments[$i] -match '^-(File|RepoRoot|RepositoryAnchor|MaxSizeGB|CargoPath|CargoSweepPath|LogPath)$') {
            # PowerShell refuses a repeated parameter, so no single value is the one the task uses.
            if ($named.ContainsKey($Matches[1])) {
                $actionProblem = "Action unknown: Actions[0].Arguments repeats -$($Matches[1])"
            }
            $named[$Matches[1]] = $arguments[$i + 1]
        }
    }
    if ($actionProblem) {
        $action, $execute, $argumentText, $arguments, $named = $null, "", "", @(), @{}
    }
    $more = New-Object System.Collections.Generic.List[string]
    if ($action) {
        for ($i = 1; $i -lt $task.Actions.Count; $i++) {
            $item = $task.Actions[$i]
            $text = "$([string]$item.Execute) $([string]$item.Arguments)".TrimEnd()
            if ([string]$item.WorkingDirectory) { $text += " in $([string]$item.WorkingDirectory)" }
            $more.Add($text)
        }
    }
    $directory = if ($action) { [string]$action.WorkingDirectory } else { "" }
    $runner = $named["File"]
    if ($runner -and -not [System.IO.Path]::IsPathRooted($runner) -and $directory) {
        $runner = Join-Path $directory $runner
    }
    $blockers = New-Object System.Collections.Generic.List[string]
    if ($actionProblem) {
        $blockers.Add($actionProblem)
    } elseif (-not $action) {
        $blockers.Add("No action is registered")
    } else {
        $launcher = Get-SweepLauncherBlocker $execute
        if ($launcher) { $blockers.Add($launcher) }
        if (-not $runner) {
            $blockers.Add("Runner unknown: $execute $argumentText")
        } elseif (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
            $blockers.Add("Runner missing: $runner")
        }
    }
    if ($directory -and -not (Test-Path -LiteralPath $directory -PathType Container)) {
        $blockers.Add("Directory missing: $directory")
    }
    $info = Get-ScheduledTaskInfo -TaskName $TaskName -ErrorAction SilentlyContinue
    $logPath = if ($named["LogPath"]) { $named["LogPath"] } else { Get-SweepDefaultLogPath }
    $history = Resolve-SweepJobPath $logPath $directory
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
        HistoryLog = $history.Path
        HistoryUnknown = $history.Unknown
        NextRun = if ($info -and $info.NextRunTime -gt [datetime]::MinValue) { $info.NextRunTime } else { $null }
        LastRun = if ($info -and $info.LastRunTime -gt [datetime]'2000-01-01') { $info.LastRunTime } else { $null }
        LastResult = if ($info) { [int64]$info.LastTaskResult } else { $null }
        Blockers = $blockers.ToArray()
        ActionProblem = $actionProblem
        MoreActions = $more.ToArray()
    }
}

# Whether the log holds history: $false when nothing is at the path, which is
# no history yet. Throws when something there cannot be read as a log (a
# directory), as Get-Content does for a locked or denied file.
function Test-SweepLogPresent([string]$LogPath) {
    if (Test-Path -LiteralPath $LogPath -PathType Leaf) {
        return $true
    }
    if (Test-Path -LiteralPath $LogPath) {
        throw "the path is a directory, not a log file"
    }
    return $false
}

# The last outcome line written to the log, with its time, or $null. Manual
# runs write the same log, so this need not be the scheduled task's last run.
# Throws when something at the log path cannot be read; status callers report
# that with Format-SweepHistoryProblem instead of failing.
function Get-SweepLastLoggedResult([string]$LogPath) {
    if (-not (Test-SweepLogPresent $LogPath)) {
        return $null
    }
    $pattern = '^\[(?<at>[^\]]+)\] (?<what>sweep finished|sweep failed|sweep incomplete|Sweep deferred)'
    $last = Get-Content -LiteralPath $LogPath -Tail 200 -ErrorAction Stop | Where-Object { $_ -match $pattern } | Select-Object -Last 1
    if ($last -and $last -match $pattern) {
        return "$($Matches['what'] -replace '^[Ss]weep ', '') $($Matches['at'])"
    }
    return $null
}

# The log is optional history beside Task Scheduler's result, so a log that
# exists but cannot be read (locked, denied, a directory) is named with its
# reason.
function Format-SweepHistoryProblem([string]$LogPath, $ErrorRecord) {
    return "History unavailable: could not read ${LogPath}: $(Get-SweepErrorText $ErrorRecord)"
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
    foreach ($more in $state.MoreActions) { $parts.Add("Then runs $more") }
    if ($state.RepoRoot) { $parts.Add("Legacy root $($state.RepoRoot)") }
    if (-not $state.MaxSizeGB) {
        $parts.Add("Cap unknown")
    } elseif ($state.MaxSizeGB -ne "$MaxSizeGB") {
        $parts.Add("Cap $($state.MaxSizeGB) GB (manual $MaxSizeGB GB)")
    }
    # Task Scheduler's own result always shows, with the time the run started.
    # The log's newest outcome keeps its own label beside it: a manual run
    # writes the same log, so no log line is provably the task's last run.
    $result = Format-SweepTaskResult $state.LastResult
    if ($result) {
        $ran = if ($state.LastRun) {
            " " + $state.LastRun.ToString("yyyy-MM-dd'T'HH:mm:sszzz", [System.Globalization.CultureInfo]::InvariantCulture)
        } else { "" }
        $parts.Add("Last result $result$ran")
    }
    if ($state.HistoryUnknown) {
        $parts.Add("History unavailable: the log path is unknown: $($state.HistoryUnknown)")
    } else {
        try {
            $logged = Get-SweepLastLoggedResult $state.HistoryLog
            if ($logged) { $parts.Add("Last logged $logged") }
        } catch {
            $parts.Add((Format-SweepHistoryProblem $state.HistoryLog $_))
        }
    }
    return $parts -join " | "
}

# Schedule-only status: the registration as read back, then the log tail, or
# the located reason an existing log could not be read or why the registered
# log's location is unknown.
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
            "Log" = $state.HistoryLog
            "Next run" = $state.NextRun
            "Last run" = $state.LastRun
            "Last result" = Format-SweepTaskResult $state.LastResult
        }
        foreach ($key in $rows.Keys) {
            if ($rows[$key]) { Write-Output ("{0,-18} {1}" -f "$($key):", $rows[$key]) }
        }
        foreach ($more in $state.MoreActions) { Write-Output ("{0,-18} {1}" -f "Then runs:", $more) }
        foreach ($blocker in $state.Blockers) {
            Write-Output "Startup blocked: $blocker"
        }
        if ($state.HistoryUnknown) {
            Write-Output "History unavailable: the log path is unknown: $($state.HistoryUnknown)"
            return
        }
        $LogPath = $state.HistoryLog
    }
    if (-not $LogPath) { $LogPath = Get-SweepDefaultLogPath }
    try {
        if (-not (Test-SweepLogPresent $LogPath)) {
            return
        }
        $tail = @(Get-Content -LiteralPath $LogPath -Tail 5 -ErrorAction Stop)
    } catch {
        Write-Output (Format-SweepHistoryProblem $LogPath $_)
        return
    }
    Write-Output "--- last run ---"
    $tail
}

# Each action setting two schedule states (shaped as Get-SweepScheduleState
# returns them) disagree on, as "<setting> <Wanted> <a>, <Got> <b>"; empty when
# they agree. The named settings come first; any other argument difference is
# reported once as the whole argument list. Later actions are compared as
# one ordered list. Paths compare case-insensitively, as Windows resolves
# them. A $null Actual is a task that is not registered.
function Get-SweepActionDifference($Expected, $Actual, [string]$Wanted = "requested", [string]$Got = "registered") {
    if (-not $Actual) { return @("no task is registered") }
    $differences = New-Object System.Collections.Generic.List[string]
    $settings = [ordered]@{
        "launcher" = "Execute"; "runner" = "Runner"; "working directory" = "WorkingDirectory"
        "-RepositoryAnchor" = "RepositoryAnchor"; "-RepoRoot" = "RepoRoot"; "-MaxSizeGB" = "MaxSizeGB"
        "-CargoPath" = "CargoPath"; "-CargoSweepPath" = "CargoSweepPath"; "-LogPath" = "LogPath"
    }
    foreach ($label in $settings.Keys) {
        $a, $b = "$($Expected.($settings[$label]))", "$($Actual.($settings[$label]))"
        if ($a -ne $b) {
            $differences.Add("$label $Wanted $(if ($a) { $a } else { 'not set' }), $Got $(if ($b) { $b } else { 'not set' })")
        }
    }
    $a, $b = (@($Expected.Arguments) -join " "), (@($Actual.Arguments) -join " ")
    if ($differences.Count -eq 0 -and $a -ne $b) {
        $differences.Add("arguments $Wanted $a, $Got $b")
    }
    $a, $b = (@($Expected.MoreActions) -join "; "), (@($Actual.MoreActions) -join "; ")
    if ($a -ne $b) {
        $differences.Add("later actions $Wanted $(if ($a) { $a } else { 'none' }), $Got $(if ($b) { $b } else { 'none' })")
    }
    return $differences.ToArray()
}

function Get-SweepActionKey($State) {
    if (-not $State) { return "" }
    return "$($State.Execute)`n$($State.Arguments -join "`n")`n$($State.WorkingDirectory)`n$($State.MoreActions -join "`n")"
}

function Get-SweepStateText($State) {
    if (-not $State) { return "no task is registered" }
    if ($State.ActionProblem) { return "'$($State.TaskName)' is registered; $($State.ActionProblem)" }
    $then = if (@($State.MoreActions).Count -gt 0) { ", then $(@($State.MoreActions) -join '; ')" } else { "" }
    return "'$($State.TaskName)' runs $($State.Runner) from $($State.WorkingDirectory)$then"
}

# What is registered now, for a failure message; a task that cannot be read is named as unknown, never as absent.
function Get-SweepRegisteredText([string]$TaskName) {
    try {
        return Get-SweepStateText (Get-SweepScheduleState $TaskName)
    } catch {
        return "unknown, the task could not be read: $(Get-SweepErrorText $_)"
    }
}

# Register the task against the primary checkout of the repository holding
# $Source. The primary is validated before any scheduler command. A
# replacement that fails, or reads back other than as written, restores the
# previous definition when its actions no longer survive (or removes the new
# task when there was none), reads the restored actions back against the ones
# read before the change, and throws naming any difference and the
# registration that is left.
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
    # A relative log is registered under the primary, where the task runs, so every reader names one file.
    $log = Resolve-SweepJobPath $LogPath $primary
    if (-not $log.Path) {
        throw "Cannot register -LogPath: $($log.Unknown)."
    }
    $LogPath = $log.Path
    $powerShell = (Get-Command powershell.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $arguments = @(
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $runner, "-Operation", "run",
        "-RepositoryAnchor", $primary, "-MaxSizeGB", "$MaxSizeGB", "-CargoPath", $CargoPath,
        "-CargoSweepPath", $CargoSweepPath, "-LogPath", $LogPath
    )
    $argumentText = @($arguments | ForEach-Object { ConvertTo-SweepArgument $_ }) -join " "

    # The action as Get-SweepScheduleState reads one back, for the read-back comparison.
    $expected = [pscustomobject]@{
        Execute = $powerShell; Arguments = $arguments; WorkingDirectory = $primary; Runner = $runner
        RepositoryAnchor = $primary; RepoRoot = $null; MaxSizeGB = "$MaxSizeGB"; CargoPath = $CargoPath
        CargoSweepPath = $CargoSweepPath; LogPath = $LogPath; MoreActions = @()
    }

    $previous = Get-SweepScheduleState $TaskName
    $previousXml = if ($previous) { [string](Export-ScheduledTask -TaskName $TaskName) } else { $null }
    $failure = $null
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
    }
    # A registration that reads back differently, or not at all, is a failed
    # replacement too: the cap and tool and log paths as much as the runner.
    if (-not $failure) {
        try {
            $installed = Get-SweepScheduleState $TaskName
            $differences = @(if ($installed -and $installed.ActionProblem) { $installed.ActionProblem }
                else { Get-SweepActionDifference $expected $installed })
            if ($differences.Count -gt 0) {
                $failure = "the task did not read back as written: $($differences -join '; ')"
            }
        } catch {
            $failure = "the task could not be read back: $(Get-SweepErrorText $_)"
        }
    }
    if ($failure) {
        # A task that cannot be read back is not known to have survived, so the previous definition is restored.
        $survivorKey = $null
        try { $survivorKey = Get-SweepActionKey (Get-SweepScheduleState $TaskName) } catch { }
        $restored, $registered = "", $null
        if ($previousXml -and $survivorKey -ne (Get-SweepActionKey $previous)) {
            $written = $false
            try {
                Register-ScheduledTask -TaskName $TaskName -Xml $previousXml -Force | Out-Null
                $written = $true
            } catch {
                $restored = " Restoring the previous definition failed: $((Get-SweepErrorText $_).TrimEnd('.'))."
            }
            # A written definition is restored only once every action, the cap
            # and tool and log arguments included, reads back as it was before.
            if ($written) {
                try {
                    $now = Get-SweepScheduleState $TaskName
                    $registered = Get-SweepStateText $now
                    $mismatch = @(if ($now -and $now.ActionProblem -and $now.ActionProblem -ne $previous.ActionProblem) {
                            $now.ActionProblem
                        } else { Get-SweepActionDifference $previous $now "previously" "restored" })
                    $restored = if ($mismatch.Count -gt 0) {
                        " The previous definition was registered again but reads back differently: $($mismatch -join '; ')."
                    } else { " The previous definition was restored." }
                } catch {
                    $registered = "unknown, the task could not be read: $(Get-SweepErrorText $_)"
                    $restored = " The previous definition was registered again but could not be read back."
                }
            }
        } elseif (-not $previousXml -and $survivorKey -ne "") {
            # Nothing was registered before, so nothing is what a rollback leaves.
            try {
                $left = Find-SweepTask $TaskName
                if ($left) { Unregister-ScheduledTask -InputObject $left -Confirm:$false -ErrorAction Stop }
                $restored = " The new task was removed."
            } catch {
                $restored = " Removing the new task failed: $((Get-SweepErrorText $_).TrimEnd('.'))."
            }
        }
        if (-not $registered) { $registered = Get-SweepRegisteredText $TaskName }
        throw ("Installing the sweep schedule failed: $($failure.TrimEnd('.')).$restored " +
               "Now registered: $($registered.TrimEnd('.')).")
    }
    Write-Output "Installed scheduled task '$TaskName' (daily at 04:00)."
    Write-Output "Runner: $runner"
    Write-Output "Working directory: $primary"
    Write-Output "Log: $LogPath"
}

function Uninstall-SweepSchedule([string]$TaskName = $script:SweepTaskName) {
    $task = Find-SweepTask $TaskName
    if (-not $task) {
        Write-Output "Sweep schedule '$TaskName' is not installed; nothing to remove."
        return
    }
    # By the task already found: by name, the cmdlet would enumerate every task again.
    Unregister-ScheduledTask -InputObject $task -Confirm:$false -ErrorAction Stop
    Write-Output "Removed scheduled task '$TaskName'."
}
