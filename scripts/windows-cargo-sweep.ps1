[CmdletBinding()]
param(
    [ValidateSet("run", "install", "uninstall", "status")]
    [string]$Operation = "run",
    [string]$RepoRoot = "",
    [ValidateRange(1, 1000)]
    [int]$MaxSizeGB = 80,
    [string]$CargoPath = "",
    [string]$CargoSweepPath = "",
    [string]$LogPath = "",
    [switch]$DryRun,
    [switch]$Wait,
    [ValidateSet("plain", "bold", "color")] [string]$Style = "plain",
    [string]$RepositoryAnchor = ""
)

# sweep-schedule-contract: 1
#
# Without -RepoRoot, run and -DryRun cover every live worktree of the
# repository that holds this script (or -RepositoryAnchor, which the remote
# dispatcher passes for the destination checkout). -RepoRoot limits cleanup to
# that one checkout, as the Windows build preflight requires. -Wait, which
# `just sweep` passes, waits for running builds instead of deferring; the
# scheduled task and the preflight (which runs inside a build) never wait.

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "windows-sweep-scope.ps1")
. (Join-Path $PSScriptRoot "windows-sweep-policy.ps1")
. (Join-Path $PSScriptRoot "windows-sweep-schedule.ps1")

$anchor = if ($RepositoryAnchor) { $RepositoryAnchor } else { Split-Path -Parent $PSScriptRoot }
if (-not $CargoSweepPath) {
    $CargoSweepPath = Join-Path $env:USERPROFILE ".cargo\bin\cargo-sweep.exe"
}
if (-not $LogPath) {
    $LogPath = Get-SweepDefaultLogPath
}

if ($Operation -eq "install" -and -not $CargoPath) {
    $CargoPath = (Get-Command cargo.exe -ErrorAction Stop).Source
}

if ($Operation -eq "install") {
    # -RepoRoot picks the repository; the task always anchors at its primary.
    $source = if ($RepoRoot) { $RepoRoot } else { $anchor }
    Install-SweepSchedule -Source $source -MaxSizeGB $MaxSizeGB -CargoPath $CargoPath `
        -CargoSweepPath $CargoSweepPath -LogPath $LogPath
    exit 0
}

if ($Operation -eq "uninstall") {
    Uninstall-SweepSchedule
    exit 0
}

if ($Operation -eq "status") {
    # Out-String renders now; `exit` discards anything still buffered for the
    # formatter at pipeline end.
    Write-SweepScheduleStatus -LogPath $LogPath | Out-String
    exit 0
}

if ($DryRun) {
    # A dry run previews the manual invocation only: it writes no log and
    # leaves the schedule out (windows-sweep-preview.ps1 adds it).
    Invoke-SweepPreview -Anchor $anchor -RepoRoot $RepoRoot -MaxSizeGB $MaxSizeGB -CargoPath $CargoPath `
        -CargoSweepPath $CargoSweepPath
    exit $script:SweepExitCode
}

# Every scheduled run that can append to the log ends in an outcome line
# there, a startup build deferral and a missing tool included, so status never
# reads an earlier run. Unavailable history never stops the cleanup: skipping
# it would let the disk fill, which the schedule exists to prevent. Task
# Scheduler keeps no output, so a nonzero exit is what keeps the lost history
# visible as the task's last result.
$script:SweepLogProblem = $null
$log = $null
try {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $LogPath) | Out-Null
    # Held for the whole run, so no other process can take an exclusive handle
    # between a check and the writes. UTF-16LE with a BOM on a new file, as Tee-Object
    # wrote this log in Windows PowerShell 5.1, so older entries stay readable.
    $log = New-Object System.IO.StreamWriter(
        [System.IO.File]::Open($LogPath, "Append", "Write", "ReadWrite"), [System.Text.Encoding]::Unicode)
    $log.AutoFlush = $true
} catch {
    $script:SweepLogProblem = Get-SweepErrorText $_
    Write-Output "sweep: history unavailable: could not append to ${LogPath}: $script:SweepLogProblem"
}
$opened = [bool]$log
$script:SweepExitCode = 1
$report = if ($Wait) { @{ Style = $Style; Plan = $null; Rendering = $false; Capturing = $false } }
& {
    Invoke-SweepScheduledRun -Anchor $anchor -RepoRoot $RepoRoot -MaxSizeGB $MaxSizeGB -CargoPath $CargoPath `
        -CargoSweepPath $CargoSweepPath -Wait:$Wait -Report $report
} *>&1 | Out-String -Stream | Copy-SweepRunOutput -Log $log -Report $report
if ($log) {
    try {
        $log.Dispose()
    } catch {
        if (-not $script:SweepLogProblem) {
            $script:SweepLogProblem = Get-SweepErrorText $_
        }
    }
}
if ($script:SweepLogProblem) {
    if ($opened) { Write-Output "sweep: history unavailable: could not write to ${LogPath}: $script:SweepLogProblem" }
    exit $(if ($script:SweepExitCode -eq 0) { 1 } else { $script:SweepExitCode })
}
exit $script:SweepExitCode
