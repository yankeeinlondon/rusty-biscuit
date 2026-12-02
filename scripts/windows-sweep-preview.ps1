# Read-only sweep preview for `just sweep-status` on native Windows: the
# manual invocation's estimate (the dry run of windows-cargo-sweep.ps1) plus
# the schedule line. Without -RepoRoot it covers every live worktree of the
# repository that holds this script, or of -RepositoryAnchor when given.
# Exits nonzero when any selected target could not be assessed.
param(
    [string]$RepoRoot = "",
    [ValidateSet('plain', 'bold', 'color')][string]$Style = 'plain',
    [string]$RepositoryAnchor = "",
    [ValidateRange(1, 1000)][int]$MaxSizeGB = 80,
    [string]$CargoPath = "",
    [string]$CargoSweepPath = ""
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
. (Join-Path $PSScriptRoot "windows-sweep-scope.ps1")
. (Join-Path $PSScriptRoot "windows-sweep-policy.ps1")
. (Join-Path $PSScriptRoot "windows-sweep-schedule.ps1")

$anchor = if ($RepositoryAnchor) { $RepositoryAnchor } else { Split-Path -Parent $PSScriptRoot }
if (-not $CargoSweepPath) {
    $CargoSweepPath = Join-Path $env:USERPROFILE '.cargo\bin\cargo-sweep.exe'
}
Invoke-SweepPreview -Anchor $anchor -RepoRoot $RepoRoot -MaxSizeGB $MaxSizeGB -CargoPath $CargoPath `
    -CargoSweepPath $CargoSweepPath -Style $Style -IncludeSchedule
exit $script:SweepExitCode
