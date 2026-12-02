# Cleanup policy for the native Windows sweep: preview and run over the
# checkouts and targets that windows-sweep-scope.ps1 resolves.
#
# Windows applies one pass per physical target, cargo-sweep's `--maxsize` cap,
# invoked without `--recursive` against that target's owning manifest so the
# cap can never reach a checkout outside the selection. Preview and run share
# the plan, the target order, and the cap. Preview writes nothing; run logs
# each target and the observed free-space change per volume, and exits
# nonzero after any cleanup error or unassessed part of the scope.
#
# Windows PowerShell 5.1 and .NET Framework only. Dot-source after
# windows-sweep-scope.ps1.
# Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Required behavior").
# sweep-schedule-contract: 1

$script:SweepBuildProcesses = @("cargo", "rustc", "clippy-driver", "link", "lld-link")
$script:SweepUnits = @{ B = 1.0; KiB = 1KB; MiB = 1MB; GiB = 1GB; TiB = 1TB; PiB = 1PB }
$script:SweepCulture = [Globalization.CultureInfo]::InvariantCulture

# Names of running build processes, or $null when none is active.
function Get-SweepActiveBuild {
    $busy = @(Get-Process -Name $script:SweepBuildProcesses -ErrorAction SilentlyContinue)
    if ($busy.Count -eq 0) {
        return $null
    }
    return (@($busy | ForEach-Object { $_.ProcessName } | Sort-Object -Unique) -join ", ")
}

function Get-SweepCapLabel([int]$MaxSizeGB) {
    return "Cargo size cap ($MaxSizeGB GB)"
}

# cargo-sweep prints paths in Rust's debug form, with `\` and `"` escaped.
function ConvertFrom-SweepDebugPath([string]$Text) {
    return $Text.Replace('\\', [string][char]1).Replace('\"', '"').Replace([string][char]1, '\')
}

function Test-SweepSamePath([string]$Left, [string]$Right) {
    return [string]::Equals($Left.TrimEnd('\', '/'), $Right.TrimEnd('\', '/'), [StringComparison]::OrdinalIgnoreCase)
}

# Run cargo-sweep's size cap on one planned target and judge the result.
#
# The path argument is the owning manifest's directory (cargo-sweep joins it
# with Cargo.toml), Cargo runs from the owner's checkout, and the approved
# target reaches the child alone through CARGO_TARGET_DIR. cargo-sweep 0.8.0
# can log `[ERROR]` or `[WARN] Failed to remove:` and still exit zero, so
# those diagnostics fail the pass too, as does a missing completion line for
# the target. Returns the outcome; `Estimate` is Cargo's logical byte count.
function Invoke-SweepCargo {
    param(
        [Parameter(Mandatory)] $Target,
        [Parameter(Mandatory)] [string]$CargoSweepPath,
        [Parameter(Mandatory)] [string]$CargoPath,
        [Parameter(Mandatory)] [int]$MaxSizeGB,
        [switch]$DryRun
    )
    $arguments = New-Object System.Collections.Generic.List[string]
    $arguments.Add("sweep")
    if ($DryRun) {
        $arguments.Add("--dry-run")
    }
    $arguments.AddRange([string[]]@("--maxsize", "${MaxSizeGB}GB", [System.IO.Path]::GetDirectoryName($Target.Manifest)))
    # CARGO points cargo-sweep's own metadata call at the same Cargo discovery
    # used, even when a scheduled task's PATH lacks it.
    $environment = @{ CARGO_TARGET_DIR = $Target.Path; CARGO = $CargoPath; RUSTUP_AUTO_INSTALL = "0" }
    if ($DryRun) {
        $environment["CARGO_NET_OFFLINE"] = "true"
    }
    $outcome = [pscustomobject]@{
        Target = $Target
        Arguments = $arguments.ToArray()
        ExitCode = $null
        Lines = @()
        Failed = $false
        Reason = ""
        Estimate = $null
        Summary = ""
    }
    try {
        $result = Invoke-SweepProcess -FilePath $CargoSweepPath -ArgumentList $arguments.ToArray() `
            -WorkingDirectory $Target.Owner.Cwd -Environment $environment -RemoveEnvironment $script:SweepGitOverrides
    } catch {
        $outcome.Failed = $true
        $outcome.Reason = "cannot run cargo-sweep: $(Get-SweepErrorText $_)"
        return $outcome
    }
    $outcome.ExitCode = $result.ExitCode
    $text = [System.Text.Encoding]::UTF8.GetString($result.Stdout)
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($line in @($text -split "`r?`n") + @($result.Stderr -split "`r?`n")) {
        if ($line) {
            $lines.Add($line)
        }
    }
    $outcome.Lines = $lines.ToArray()

    $problems = New-Object System.Collections.Generic.List[string]
    if ($result.ExitCode -ne 0) {
        $problems.Add("cargo-sweep exited $($result.ExitCode)")
    }
    $completed = $false
    $verb = if ($DryRun) { 'Would clean:' } else { 'Cleaned' }
    foreach ($line in $lines) {
        if ($line.StartsWith("[ERROR]") -or $line.StartsWith("[WARN] Failed to remove:")) {
            $problems.Add($line)
            continue
        }
        $match = [regex]::Match($line, '^\[INFO\] ' + [regex]::Escape($verb) + ' (nothing|([0-9.]+) (\w+)) from "(.*)"$')
        if (-not $match.Success) {
            continue
        }
        $reported = ConvertFrom-SweepDebugPath $match.Groups[4].Value
        if (-not (Test-SweepSamePath $reported $Target.Path)) {
            $problems.Add("cargo-sweep reported a target outside the plan: $reported")
            continue
        }
        if ($match.Groups[1].Value -eq "nothing") {
            $outcome.Estimate = 0.0
        } elseif ($script:SweepUnits.ContainsKey($match.Groups[3].Value)) {
            $outcome.Estimate = [double]::Parse($match.Groups[2].Value, $script:SweepCulture) * $script:SweepUnits[$match.Groups[3].Value]
        } else {
            $problems.Add("unrecognized size in: $line")
            continue
        }
        $outcome.Summary = $line.Substring("[INFO] ".Length)
        $completed = $true
    }
    if (-not $completed -and $problems.Count -eq 0) {
        $problems.Add("cargo-sweep reported no result for the target")
    }
    if ($problems.Count -gt 0) {
        $outcome.Failed = $true
        $outcome.Reason = $problems -join "; "
    }
    return $outcome
}

# Resolve the selection and its targets. A ScopeException propagates: nothing
# may run when the checkouts in scope are unknown.
function Get-SweepPlan {
    param(
        [Parameter(Mandatory)] [string]$Anchor,
        [string]$RepoRoot = "",
        [Parameter(Mandatory)] [string]$CargoPath
    )
    # An `if` that yields @() assigns $null, so pass -Roots only when given.
    if ($RepoRoot) {
        $selection = Get-SweepSelection -Anchor $Anchor -Roots @($RepoRoot)
    } else {
        $selection = Get-SweepSelection -Anchor $Anchor
    }
    $scope = Get-SweepTargets -Selection $selection -CargoPath $CargoPath
    return [pscustomobject]@{ Selection = $selection; Scope = $scope }
}

function Get-SweepUserText($Target) {
    return (@($Target.Users | ForEach-Object { $_.Resolved }) -join ", ")
}

function Format-SweepScopeError($Exception) {
    return "$($Exception.Location): $($Exception.Detail) ($($Exception.Code))"
}

function Format-SweepStyle([string]$Text, [string]$Code, [string]$Style) {
    if ($Style -eq "plain") { return $Text }
    if ($Style -eq "bold") {
        if ($Code -notmatch '^1(;|$)') { return $Text }
        $Code = "1"
    }
    return "$([char]27)[$($Code)m$Text$([char]27)[0m"
}

function Format-SweepSize([double]$Bytes, [int]$Width = 12, [switch]$Estimated) {
    $unit = "B"
    foreach ($candidate in "GiB", "MiB", "KiB") {
        if ($Bytes -ge $script:SweepUnits[$candidate]) {
            $unit = $candidate
            break
        }
    }
    $amount = ($Bytes / $script:SweepUnits[$unit]).ToString("N1", $script:SweepCulture)
    if ($Estimated) { $amount = "~" + $amount }
    return $amount.PadLeft($Width - 4) + " " + $unit.PadRight(3)
}

# Print the read-only preview and set $script:SweepExitCode: 0 when every
# selected target was assessed, 1 when the estimate is incomplete or discovery
# failed. Output is text only, so callers can stream or capture it.
# Runs only cargo-sweep's dry run; never cleans, installs, or writes a log.
function Invoke-SweepPreview {
    param(
        [Parameter(Mandatory)] [string]$Anchor,
        [string]$RepoRoot = "",
        [int]$MaxSizeGB = 80,
        [string]$CargoPath = "",
        [string]$CargoSweepPath = "",
        [ValidateSet("plain", "bold", "color")] [string]$Style = "plain",
        [switch]$IncludeSchedule
    )
    function Style([string]$Text, [string]$Code) { return Format-SweepStyle $Text $Code $Style }
    function Heading([string]$Text) { return Style "$($Text):" "1;36" }

    $label = Get-SweepCapLabel $MaxSizeGB
    Write-Output ("{0} {1}" -f (Heading "Sweep preview"), (Style $env:COMPUTERNAME "1"))
    if (-not $CargoPath) {
        $command = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $command) {
            Write-Output "Sweep preview failed: cargo.exe is not on PATH; pass -CargoPath."
            $script:SweepExitCode = 1
            return
        }
        $CargoPath = $command.Source
    }
    try {
        $plan = Get-SweepPlan -Anchor $Anchor -RepoRoot $RepoRoot -CargoPath $CargoPath
    } catch [RustyBiscuit.Sweep.ScopeException] {
        Write-Output "Sweep preview failed before assessing any target: $(Format-SweepScopeError $_.Exception)"
        $script:SweepExitCode = 1
        return
    }
    $selection = $plan.Selection
    $scope = $plan.Scope
    $incomplete = New-Object System.Collections.Generic.List[string]
    foreach ($issue in $scope.Issues) {
        $incomplete.Add("$($issue.Location) ($($issue.Detail))")
    }
    $sweeperPresent = $CargoSweepPath -and (Test-Path -LiteralPath $CargoSweepPath)

    $volumes = New-Object System.Collections.Specialized.OrderedDictionary
    $rows = New-Object System.Collections.Generic.List[object]
    $volumeUnknown = $false
    foreach ($target in $scope.Targets) {
        $row = [pscustomobject]@{ Target = $target; Estimate = $null; Volume = $null; State = "" }
        $rows.Add($row)
        if (-not $target.Present) {
            $row.State = "absent"
            continue
        }
        try {
            $space = Get-SweepVolumeSpace $target.Path
            $row.Volume = [string]$space.Volume
            if (-not $volumes.Contains($row.Volume)) {
                $volumes[$row.Volume] = [pscustomobject]@{ Space = $space; Reclaim = 0.0; Incomplete = $false }
            }
        } catch {
            $volumeUnknown = $true
            $incomplete.Add("$($target.Path) (volume: $($_.Exception.Message))")
        }
        if (-not $sweeperPresent) {
            $row.State = "unassessed"
            $incomplete.Add("$($target.Path) ($($label): cargo-sweep is not installed at $CargoSweepPath)")
        } else {
            $outcome = Invoke-SweepCargo -Target $target -CargoSweepPath $CargoSweepPath -CargoPath $CargoPath `
                -MaxSizeGB $MaxSizeGB -DryRun
            if ($outcome.Failed) {
                $row.State = "unassessed"
                $incomplete.Add("$($target.Path) ($($label): $($outcome.Reason))")
            } else {
                $row.Estimate = $outcome.Estimate
            }
        }
        if ($null -ne $row.Volume) {
            $entry = $volumes[$row.Volume]
            if ($null -eq $row.Estimate) {
                $entry.Incomplete = $true
            } else {
                $entry.Reclaim += $row.Estimate
            }
        }
    }

    Write-Output ""
    Write-Output (Heading "Checkouts")
    foreach ($root in $selection.Roots) {
        $notes = @($root.Origin)
        if ($root.Locked) { $notes += "locked" }
        if ($root.Detached) { $notes += "detached" }
        Write-Output "  $($root.Resolved) ($($notes -join ', '))"
    }
    $skips = @()
    foreach ($skip in $selection.Skipped) {
        $skips += "  $($skip.Path): $($skip.Reason)$(if ($skip.Detail) { ", $($skip.Detail)" })"
    }
    foreach ($skip in $scope.Skipped) {
        $skips += "  $($skip.Path): $($skip.Reason), $($skip.Detail) (used by $(@($skip.Users) -join ', '))"
    }
    if ($skips.Count -gt 0) {
        Write-Output ""
        Write-Output (Heading "Left in place")
        $skips | ForEach-Object { Write-Output $_ }
    }

    Write-Output ""
    Write-Output (Heading "Disk space")
    $format = "  {0,-20} {1,12} {2,12} {3,12} {4,14}"
    Write-Output (Style ($format -f "Volume", "Total", "Used", "Free now", "Free after") "1")
    $total = 0.0
    foreach ($entry in $volumes.Values) {
        $space = $entry.Space
        $used = [double]$space.Total - [double]$space.Free
        $reclaim = [Math]::Min($entry.Reclaim, $used)
        $total += $reclaim
        $after = if ($entry.Incomplete -or $volumeUnknown -or $scope.Issues.Count -gt 0) {
            Style ("Incomplete".PadLeft(14)) "33"
        } else {
            Style ((Format-SweepSize ($space.Free + $reclaim) 14 -Estimated).TrimEnd()) "1;32"
        }
        Write-Output ("  {0,-20} {1} {2} {3} {4}" -f $space.Root, (Format-SweepSize $space.Total), (Format-SweepSize $used),
            (Format-SweepSize $space.Free), $after)
    }
    if ($volumes.Count -eq 0) {
        Write-Output "  None"
    }

    Write-Output ""
    Write-Output (Heading "Expected to reclaim")
    $positive = @($rows | Where-Object { $null -ne $_.Estimate -and $_.Estimate -gt 0 })
    if ($positive.Count -gt 0) {
        Write-Output "  $label"
        foreach ($item in $positive) {
            Write-Output ("    {0,-34} {1}" -f $item.Target.Path, (Format-SweepSize $item.Estimate -Estimated).TrimEnd())
            Write-Output "      used by $(Get-SweepUserText $item.Target)"
        }
        $amount = (Format-SweepSize $total -Estimated).TrimEnd()
        Write-Output ("  {0} {1}" -f (Style ("Estimated reclaim".PadRight(36)) "1"), (Style $amount "1;32"))
    } else {
        Write-Output "  None"
    }

    Write-Output ""
    Write-Output (Heading "No savings expected")
    $zero = @($rows | Where-Object { ($null -ne $_.Estimate -and $_.Estimate -eq 0) -or $_.State -eq "absent" })
    if ($zero.Count -gt 0) {
        foreach ($item in $zero) {
            $note = if ($item.State -eq "absent") { " (not built yet)" } else { "" }
            Write-Output "  $($item.Target.Path)$note, used by $(Get-SweepUserText $item.Target)"
        }
    } else {
        Write-Output "  None"
    }
    foreach ($item in $incomplete) {
        Write-Output (Style "Estimate incomplete for $item." "1;33")
    }

    if ($IncludeSchedule) {
        # Dot-source windows-sweep-schedule.ps1 to include the schedule.
        $schedule = Get-SweepScheduleSummary -MaxSizeGB $MaxSizeGB
        $parts = $schedule -split ' \| '
        $statusColor = if ($schedule -match '^Not |missing|unknown|Legacy root|Last result') { "33" } else { "32" }
        $details = ($parts | Select-Object -Skip 1 | ForEach-Object { " " + (Style "|" "2") + " " + $_ }) -join ""
        Write-Output ""
        Write-Output ("{0} {1}{2}" -f (Heading "Schedule"), (Style $parts[0] $statusColor), $details)
    }
    Write-Output (Style "Estimated from Cargo artifact sizes. Compression and shared blocks can reduce actual savings." "2")
    $script:SweepExitCode = if ($incomplete.Count -gt 0) { 1 } else { 0 }
}

function Format-SweepGiB([double]$Bytes) {
    return [Math]::Round($Bytes / 1GB, 1).ToString($script:SweepCulture)
}

# Apply the size cap to every selected target in order and log each step.
# Sets $script:SweepExitCode: 0 after a complete run or a build deferral, 1 after a
# cleanup error (which stops further cleanup), a discovery failure, or any
# target, owner, or volume that could not be assessed.
function Invoke-SweepRun {
    param(
        [Parameter(Mandatory)] [string]$Anchor,
        [string]$RepoRoot = "",
        [int]$MaxSizeGB = 80,
        [Parameter(Mandatory)] [string]$CargoPath,
        [Parameter(Mandatory)] [string]$CargoSweepPath
    )
    function Stamp { return "[$(Get-Date -Format o)]" }
    $label = Get-SweepCapLabel $MaxSizeGB
    try {
        $plan = Get-SweepPlan -Anchor $Anchor -RepoRoot $RepoRoot -CargoPath $CargoPath
    } catch [RustyBiscuit.Sweep.ScopeException] {
        Write-Output "$(Stamp) sweep failed before cleanup: $(Format-SweepScopeError $_.Exception). Nothing was cleaned."
        $script:SweepExitCode = 1
        return
    }
    $selection = $plan.Selection
    $scope = $plan.Scope
    $roots = @($selection.Roots | ForEach-Object { $_.Resolved }) -join "; "
    Write-Output "$(Stamp) sweep start roots=$roots max=${MaxSizeGB}GB"
    foreach ($skip in $selection.Skipped) {
        Write-Output "  skipped worktree $($skip.Path): $($skip.Reason)$(if ($skip.Detail) { ", $($skip.Detail)" })"
    }
    foreach ($skip in $scope.Skipped) {
        Write-Output "  skipped target $($skip.Path): $($skip.Reason), $($skip.Detail)"
    }
    $incomplete = New-Object System.Collections.Generic.List[string]
    foreach ($issue in $scope.Issues) {
        $incomplete.Add("$($issue.Location): $($issue.Detail)")
        Write-Output "  unassessed $($issue.Location): $($issue.Detail)"
    }

    $completed = New-Object System.Collections.Generic.List[string]
    $baselines = New-Object System.Collections.Specialized.OrderedDictionary
    $failure = $null
    foreach ($target in $scope.Targets) {
        $users = Get-SweepUserText $target
        if (-not $target.Present) {
            Write-Output "  target absent $($target.Path) (used by $users); nothing to clean"
            continue
        }
        $busy = Get-SweepActiveBuild
        if ($busy) {
            $done = if ($completed.Count) { $completed -join "; " } else { "none" }
            Write-Output "$(Stamp) Sweep deferred because build processes are active: $busy. Completed passes: $done"
            $script:SweepExitCode = 0
            return
        }
        $moved = Test-SweepTarget $target
        if ($moved) {
            $incomplete.Add("$($moved.Location): $($moved.Detail)")
            Write-Output "  left in place $($target.Path): $($moved.Location): $($moved.Detail)"
            continue
        }
        $volume = $null
        try {
            $space = Get-SweepVolumeSpace $target.Path
            $volume = [string]$space.Volume
            if (-not $baselines.Contains($volume)) {
                $baselines[$volume] = $space
            }
            $free = "$(Format-SweepGiB $space.Free)"
        } catch {
            $incomplete.Add("$($target.Path): cannot read its volume: $($_.Exception.Message)")
            $free = "unknown"
        }
        Write-Output "$(Stamp) sweep start root=$($target.Owner.Resolved) users=$users target=$($target.Path) free_gib=$free max=${MaxSizeGB}GB"
        $outcome = Invoke-SweepCargo -Target $target -CargoSweepPath $CargoSweepPath -CargoPath $CargoPath -MaxSizeGB $MaxSizeGB
        foreach ($line in $outcome.Lines) {
            Write-Output "    $line"
        }
        if ($outcome.Failed) {
            $failure = "$label on $($target.Path) failed and may have removed part of its artifacts: $($outcome.Reason)"
            break
        }
        $completed.Add("$label on $($target.Path)")
        Write-Output "$(Stamp) sweep complete root=$($target.Owner.Resolved) target=$($target.Path) result=$($outcome.Summary)"
    }

    foreach ($space in $baselines.Values) {
        try {
            $after = Get-SweepVolumeSpace $space.Root
            $freed = [double]$after.Free - [double]$space.Free
            Write-Output "$(Stamp) volume $($space.Root) free_gib=$(Format-SweepGiB $after.Free) freed_gib=$(Format-SweepGiB $freed)"
        } catch {
            $incomplete.Add("$($space.Root): cannot read free space after cleanup: $($_.Exception.Message)")
        }
    }
    $done = if ($completed.Count) { $completed -join "; " } else { "none" }
    if ($failure) {
        Write-Output "$(Stamp) sweep failed: $failure. Completed passes: $done"
        $script:SweepExitCode = 1
        return
    }
    if ($incomplete.Count -gt 0) {
        Write-Output "$(Stamp) sweep incomplete: $($incomplete -join '; '). Completed passes: $done"
        $script:SweepExitCode = 1
        return
    }
    Write-Output "$(Stamp) sweep finished. Completed passes: $done"
    $script:SweepExitCode = 0
}
