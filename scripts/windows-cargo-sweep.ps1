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
    [string]$RepositoryAnchor = ""
)

# sweep-schedule-contract: 1
#
# Without -RepoRoot, run and -DryRun cover every live worktree of the
# repository that holds this script (or -RepositoryAnchor, which the remote
# dispatcher passes for the destination checkout). -RepoRoot limits cleanup to
# that one checkout, as the Windows build preflight requires.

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

if ($Operation -in @("install", "run") -and -not $CargoPath) {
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

$busy = Get-SweepActiveBuild
if ($busy) {
    Write-Output "Sweep skipped because build processes are active: $busy"
    exit 0
}

if (-not (Test-Path -LiteralPath $CargoSweepPath)) {
    throw "cargo-sweep is not installed at $CargoSweepPath; run 'just _ensure-cargo-sweep'."
}

$logDir = Split-Path -Parent $LogPath
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$script:SweepExitCode = 1
& {
    Invoke-SweepRun -Anchor $anchor -RepoRoot $RepoRoot -MaxSizeGB $MaxSizeGB -CargoPath $CargoPath `
        -CargoSweepPath $CargoSweepPath
} *>&1 | Tee-Object -FilePath $LogPath -Append
exit $script:SweepExitCode
