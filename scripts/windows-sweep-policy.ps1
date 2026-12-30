# Cleanup policy for the native Windows sweep: preview and run over the
# checkouts and targets that windows-sweep-scope.ps1 resolves.
#
# Windows applies one pass per physical target, cargo-sweep's `--maxsize` cap,
# invoked without `--recursive` against that target's owning manifest so the
# cap can never reach a checkout outside the selection. Preview and run share
# the plan, the target order, and the cap. Preview credits each artifact once
# when one target lies inside another; it writes nothing. Run logs
# each target and the observed free-space change per volume, and exits
# nonzero after any cleanup error or unassessed part of the scope.
#
# Windows PowerShell 5.1 and .NET Framework only. Dot-source after
# windows-sweep-scope.ps1.
# Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Required behavior").
# sweep-schedule-contract: 1

$script:SweepBuildProcesses = @("cargo", "rustc", "clippy-driver", "link", "lld-link")
$script:SweepWaitPollSeconds = 2
$script:SweepWaitReportSeconds = 60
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

# Blocks until no build is running, saying what is being waited for.
function Wait-SweepBuild {
    $busy = Get-SweepActiveBuild
    if (-not $busy) {
        return
    }
    Write-Output "$(Get-SweepStamp) Waiting for build processes to finish: $busy. Press Ctrl-C to cancel."
    $started = [Diagnostics.Stopwatch]::StartNew()
    $reported = 0
    while ($busy) {
        Start-Sleep -Seconds $script:SweepWaitPollSeconds
        $busy = Get-SweepActiveBuild
        if ($busy -and $started.Elapsed.TotalSeconds - $reported -ge $script:SweepWaitReportSeconds) {
            $reported = $started.Elapsed.TotalSeconds
            Write-Output "$(Get-SweepStamp) Still waiting after $([int][Math]::Floor($started.Elapsed.TotalMinutes)) min: $busy."
        }
    }
    Write-Output "$(Get-SweepStamp) Build processes finished; sweeping now."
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

# Whether $Path is $Ancestor or lies below it.
function Test-SweepWithin([string]$Path, [string]$Ancestor) {
    $Path = $Path.Replace('/', '\').TrimEnd('\')
    $Ancestor = $Ancestor.Replace('/', '\').TrimEnd('\')
    return $Path.Equals($Ancestor, [StringComparison]::OrdinalIgnoreCase) -or
        $Path.StartsWith($Ancestor + '\', [StringComparison]::OrdinalIgnoreCase)
}

# Run cargo-sweep's size cap on one planned target and judge the result.
#
# The path argument is the owning manifest's directory (cargo-sweep joins it
# with Cargo.toml), Cargo runs from the owner's checkout, and the approved
# target reaches the child alone through CARGO_TARGET_DIR. cargo-sweep 0.8.0
# can log `[ERROR]` or `[WARN] Failed to remove:` and still exit zero, so
# those diagnostics fail the pass too, as does a missing completion line for
# the target. Returns the outcome; `Estimate` is Cargo's logical byte count.
# With -Candidates (a dry run with --verbose), `Candidates` lists the paths
# Cargo would remove and `Excess` is its size_to_remove, or $null when the
# target is under the cap.
function Invoke-SweepCargo {
    param(
        [Parameter(Mandatory)] $Target,
        [Parameter(Mandatory)] [string]$CargoSweepPath,
        [Parameter(Mandatory)] [string]$CargoPath,
        [Parameter(Mandatory)] [int]$MaxSizeGB,
        [switch]$DryRun,
        [switch]$Candidates
    )
    $arguments = New-Object System.Collections.Generic.List[string]
    $arguments.Add("sweep")
    if ($DryRun) {
        $arguments.Add("--dry-run")
    }
    if ($Candidates) {
        $arguments.Add("--verbose")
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
        Candidates = New-Object System.Collections.Generic.List[string]
        Excess = $null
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
        if ($Candidates) {
            $listed = [regex]::Match($line, '^\[DEBUG\] Would remove: "(.*)"$')
            if ($listed.Success) {
                $path = ConvertFrom-SweepDebugPath $listed.Groups[1].Value
                if (Test-SweepWithin $path $Target.Path) {
                    $outcome.Candidates.Add($path)
                } else {
                    $problems.Add("cargo-sweep listed $path outside the planned target")
                }
                continue
            }
            $excess = [regex]::Match($line, '^\[DEBUG\] size_to_remove: ([0-9]+)$')
            if ($excess.Success) {
                $outcome.Excess = [double]::Parse($excess.Groups[1].Value, $script:SweepCulture)
                continue
            }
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
    if ($Candidates -and $completed -and $outcome.Estimate -gt 0 -and $outcome.Candidates.Count -eq 0) {
        $problems.Add("cargo-sweep reported savings without listing them")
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

# $Lost maps a checkout key to the issue that reported it lost; such a user is
# marked with the issue's kind, for example "(missing)".
function Get-SweepUserText($Target, [hashtable]$Lost = @{}) {
    return (@($Target.Users | ForEach-Object {
        if ($Lost.ContainsKey($_.Key)) {
            $code = $Lost[$_.Key].Code
            "$($_.Resolved) ($($code.Substring($code.LastIndexOf('-') + 1)))"
        } else {
            $_.Resolved
        }
    }) -join ", ")
}

# Report each selected checkout that is no longer what discovery recorded, once:
# record it in $Lost by key and return its issues. Every root is checked,
# whether or not it owns a present target.
function Confirm-SweepCheckouts($Checkouts, [hashtable]$Lost) {
    foreach ($checkout in $Checkouts) {
        if ($Lost.ContainsKey($checkout.Key)) {
            continue
        }
        $problem = Test-SweepCheckout $checkout
        if ($problem) {
            $Lost[$checkout.Key] = $problem
            $problem
        }
    }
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

# Logical bytes of one cargo-sweep candidate: a file, or every file below a
# directory. A candidate already gone frees nothing.
function Get-SweepLogicalSize([string]$Path) {
    if ([System.IO.File]::Exists($Path)) {
        return [double][System.IO.FileInfo]::new($Path).Length
    }
    $bytes = 0.0
    if ([System.IO.Directory]::Exists($Path)) {
        $directory = New-Object System.IO.DirectoryInfo -ArgumentList $Path
        foreach ($file in $directory.EnumerateFiles("*", [System.IO.SearchOption]::AllDirectories)) {
            $bytes += $file.Length
        }
    }
    return $bytes
}

# $Path and each directory above it, normalized as Test-SweepWithin compares
# them, nearest first.
function Get-SweepPathChain([string]$Path) {
    $chain = [System.Collections.Generic.List[string]]::new()
    $current = $Path.Replace('/', '\').TrimEnd('\')
    while ($current) {
        $chain.Add($current)
        $cut = $current.LastIndexOf('\')
        if ($cut -le 0) {
            break
        }
        $current = $current.Substring(0, $cut).TrimEnd('\')
    }
    return ,$chain
}

# Record the path that $Chain (from Get-SweepPathChain) leads with as
# credited with $Bytes, adding them to its own and each ancestor's total in
# $Below.
function Add-SweepCredit([hashtable]$Credited, [hashtable]$Below, $Chain, [double]$Bytes) {
    if ($Chain.Count -eq 0) {
        return
    }
    $Credited[$Chain[0]] = $true
    foreach ($ancestor in $Chain) {
        if ($Below.ContainsKey($ancestor)) {
            $Below[$ancestor] += $Bytes
        } else {
            $Below[$ancestor] = $Bytes
        }
    }
}

# Credit one size-cap dry run of a target that contains, or lies inside,
# another target in the preview. cargo-sweep sized each target against the
# unchanged tree, so the same artifacts can be listed under both. $Ledger
# holds the candidates earlier overlapping targets already credited
# (`Removed`: path to bytes) or credited only a share of (`Shared`). A
# candidate is credited once: one inside an earlier candidate is skipped, and
# one enclosing earlier candidates is credited without their bytes. Bytes earlier
# targets remove under this target count against its overage, so only the
# rest of the overage is credited, as an estimated share. Returns `Bytes`,
# `Share`, and `Problem`, which names an overlap the candidates cannot
# resolve: an earlier candidate that holds this whole target.
function Measure-SweepOverlapCredit($Target, $Outcome, $Ledger) {
    $result = [pscustomobject]@{ Bytes = 0.0; Share = $false; Problem = "" }
    $books = @($Ledger.Removed, $Ledger.Shared)
    $earlier = 0.0
    foreach ($book in $books) {
        foreach ($path in @($book.Keys)) {
            if (Test-SweepWithin $Target.Path $path) {
                $result.Problem = "an earlier target's estimate already removes $path, which holds this target"
                return $result
            }
        }
    }
    foreach ($path in @($Ledger.Removed.Keys)) {
        if (Test-SweepWithin $path $Target.Path) {
            $earlier += $Ledger.Removed[$path]
        }
    }
    # Credited paths and the bytes credited at or below each directory, keyed
    # as Test-SweepWithin compares paths, so each candidate checks only its
    # own ancestors instead of every earlier candidate.
    $credited = New-Object System.Collections.Hashtable ([StringComparer]::OrdinalIgnoreCase)
    $below = New-Object System.Collections.Hashtable ([StringComparer]::OrdinalIgnoreCase)
    foreach ($book in $books) {
        foreach ($path in @($book.Keys)) {
            Add-SweepCredit $credited $below (Get-SweepPathChain $path) $book[$path]
        }
    }
    $fresh = New-Object System.Collections.Specialized.OrderedDictionary ([StringComparer]::OrdinalIgnoreCase)
    $new = 0.0
    foreach ($candidate in $Outcome.Candidates) {
        $chain = Get-SweepPathChain $candidate
        $counted = $false
        foreach ($path in $chain) {
            if ($credited.ContainsKey($path)) {
                $counted = $true
                break
            }
        }
        if ($counted) {
            continue
        }
        $bytes = Get-SweepLogicalSize $candidate
        if ($below.ContainsKey($chain[0])) {
            $bytes -= $below[$chain[0]]
        }
        $fresh[$candidate] = [Math]::Max(0.0, $bytes)
        $new += $fresh[$candidate]
        Add-SweepCredit $credited $below $chain $fresh[$candidate]
    }
    # With nothing removed under it yet, Cargo's own selection stands in full.
    $remaining = if ($earlier -gt 0) { [Math]::Max(0.0, [double]$Outcome.Excess - $earlier) } else { $new }
    $book = $Ledger.Removed
    $result.Bytes = $new
    if ($remaining -lt $new) {
        $result.Share = $true
        $result.Bytes = $remaining
        $book = $Ledger.Shared
    }
    foreach ($candidate in @($fresh.Keys)) {
        $book[$candidate] = $fresh[$candidate]
    }
    return $result
}

function Write-SweepCheckouts($Selection, $Scope, $Lost) {
    Write-Output ""
    Write-Output (Heading "Checkouts")
    foreach ($root in $selection.Roots) {
        $notes = @($root.Origin)
        if ($root.Locked) { $notes += "locked" }
        if ($root.Detached) { $notes += "detached" }
        $state = if ($lost.ContainsKey($root.Key)) { Style ": $($lost[$root.Key].Detail)" "33" } else { "" }
        Write-Output "  $($root.Resolved) ($($notes -join ', '))$state"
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
}

function Write-SweepResults($Report, [string]$Style) {
    function Style([string]$Text, [string]$Code) { return Format-SweepStyle $Text $Code $Style }
    function Heading([string]$Text) { return Style "$($Text):" "1;36" }

    function Change([double]$Delta) {
        $sign = if ($delta -gt 0) { "+" } elseif ($delta -lt 0) { "-" } else { "" }
        $change = ($sign + (Format-SweepSize ([Math]::Abs($delta))).Trim()).PadLeft(14)
        $code = if ($delta -lt 0) { "33" } else { "1;32" }
        return Style $change $code
    }

    Write-Output ("{0} {1}" -f (Heading "Sweep results"), (Style $env:COMPUTERNAME "1"))
    Write-SweepCheckouts $Report.Plan.Selection $Report.Plan.Scope $Report.Lost
    Write-Output ""
    Write-Output (Heading "Targets")
    $total = 0.0
    $completed = 0
    foreach ($target in $Report.Plan.Scope.Targets) {
        $amount = if (-not $target.Present) { "absent" }
        elseif (-not $Report.Sizes.ContainsKey($target.Path)) { Style "not run" "33" }
        elseif ($null -eq $Report.Sizes[$target.Path]) { Style "failed" "1;33" }
        else {
            $completed++
            $total += $Report.Sizes[$target.Path]
            (Format-SweepSize $Report.Sizes[$target.Path]).Trim()
        }
        Write-Output "  $($target.Path)  $amount"
        Write-Output (Style "    used by $(Get-SweepUserText $target $Report.Lost)" "2")
    }
    if (-not $Report.Plan.Scope.Targets.Count) { Write-Output "  None" }
    Write-Output ""
    Write-Output (Heading "Disk space")
    Write-Output (Style ("  {0,-20} {1,12} {2,12} {3,12} {4,14}" -f "Volume", "Total", "Free before", "Free after", "Change") "1")
    $net = 0.0
    foreach ($row in $Report.Volumes) {
        $delta = [double]$row.After - [double]$row.Before.Free
        $net += $delta
        Write-Output ("  {0,-20} {1} {2} {3} {4}" -f $row.Before.Root, (Format-SweepSize $row.Before.Total),
            (Format-SweepSize $row.Before.Free), (Format-SweepSize $row.After), (Change $delta))
    }
    if (-not $Report.Volumes.Count) { Write-Output "  None" }
    elseif (-not $Report.Incomplete.Count) {
        Write-Output ("  {0} {1}" -f (Style ("Net space change".PadRight(59)) "1"), (Change $net))
    }
    Write-Output ""
    Write-Output (Heading "Artifacts removed")
    if ($total -gt 0) {
        Write-Output ("  {0,-36} {1}" -f $Report.Label, (Format-SweepSize $total).TrimEnd())
    } else { Write-Output "  None recorded" }
    Write-Output ""
    Write-Output (Heading "No artifacts removed")
    if ($completed -and $total -eq 0) { Write-Output "  $($Report.Label)" } else { Write-Output "  None" }
    if ($Report.Incomplete.Count) {
        Write-Output (Heading "Not assessed")
        foreach ($issue in $Report.Incomplete) { Write-Output "  $issue" }
    }
    Write-Output ""
    Write-Output (Style "Disk changes include other activity and can differ from reported artifact sizes." "2")
    if ($Report.Failure) { Write-Output (Style "Sweep failed: $($Report.Failure)" "1;33") }
    elseif ($Report.Paused) { Write-Output (Style "Sweep paused because a build started." "1;33") }
    elseif ($Report.Incomplete.Count) { Write-Output (Style "Sweep incomplete." "1;33") }
    else { Write-Output (Style "Sweep complete." "1;32") }
}

# Print the read-only preview and set $script:SweepExitCode: 0 when every
# selected checkout and target was assessed, 1 when the estimate is incomplete
# or discovery failed. Output is text only, so callers can stream or capture it.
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
    # A checkout lost after discovery is named; a target it shares with a
    # surviving owner is still estimated.
    $lost = @{}
    foreach ($issue in @(Confirm-SweepCheckouts $selection.Roots $lost)) {
        $incomplete.Add("$($issue.Location) ($($issue.Detail))")
    }
    $sweeperPresent = $CargoSweepPath -and (Test-Path -LiteralPath $CargoSweepPath)

    $volumes = New-Object System.Collections.Specialized.OrderedDictionary
    $rows = New-Object System.Collections.Generic.List[object]
    $volumeUnknown = $false
    # Targets nested in one another are credited from Cargo's candidate paths,
    # so an artifact both dry runs list counts once; other targets keep
    # Cargo's logical estimate.
    $present = @($scope.Targets | Where-Object { $_.Present })
    $overlapping = @{}
    foreach ($target in $present) {
        foreach ($other in $present) {
            if (-not (Test-SweepSamePath $other.Path $target.Path) -and ((Test-SweepWithin $target.Path $other.Path) -or (Test-SweepWithin $other.Path $target.Path))) {
                $overlapping[$target.Path] = $true
            }
        }
    }
    $ledger = [pscustomobject]@{
        Removed = New-Object System.Collections.Specialized.OrderedDictionary ([StringComparer]::OrdinalIgnoreCase)
        Shared = New-Object System.Collections.Specialized.OrderedDictionary ([StringComparer]::OrdinalIgnoreCase)
    }
    foreach ($target in $scope.Targets) {
        $row = [pscustomobject]@{ Target = $target; Estimate = $null; Volume = $null; State = ""; Share = $false }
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
            $nested = $overlapping.ContainsKey($target.Path)
            $outcome = Invoke-SweepCargo -Target $target -CargoSweepPath $CargoSweepPath -CargoPath $CargoPath `
                -MaxSizeGB $MaxSizeGB -DryRun -Candidates:$nested
            if (-not $outcome.Failed -and $nested) {
                try {
                    $credit = Measure-SweepOverlapCredit $target $outcome $ledger
                    if ($credit.Problem) {
                        $outcome.Failed = $true
                        $outcome.Reason = $credit.Problem
                    } else {
                        $outcome.Estimate = $credit.Bytes
                        $row.Share = $credit.Share
                    }
                } catch {
                    $outcome.Failed = $true
                    $outcome.Reason = "cannot size the candidates: $(Get-SweepErrorText $_)"
                }
            }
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
    foreach ($issue in @(Confirm-SweepCheckouts $selection.Roots $lost)) {
        $incomplete.Add("$($issue.Location) ($($issue.Detail))")
    }

    Write-SweepCheckouts $selection $scope $lost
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
        $after = if ($entry.Incomplete -or $volumeUnknown -or $scope.Issues.Count -gt 0 -or $lost.Count -gt 0) {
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
            $note = if ($item.Share) { " (estimated share)" } else { "" }
            Write-Output ("    {0,-34} {1}{2}" -f $item.Target.Path, (Format-SweepSize $item.Estimate -Estimated).TrimEnd(), $note)
            Write-Output "      used by $(Get-SweepUserText $item.Target $lost)"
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
            Write-Output "  $($item.Target.Path)$note, used by $(Get-SweepUserText $item.Target $lost)"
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
        $statusColor = if ($schedule -match '^Not |missing|unknown|Legacy root|Last result (?!success\b)') { "33" } else { "32" }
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

function Get-SweepStamp { return "[$(Get-Date -Format o)]" }

# Write a build deferral as the run's logged outcome and set
# $script:SweepExitCode: 0, or 1 when part of the scope was already found
# unassessed, in which case the last outcome line is `sweep incomplete`.
function Write-SweepDeferral([string]$Busy, [string[]]$Completed = @(), [string[]]$Incomplete = @()) {
    $done = if ($Completed.Count) { $Completed -join "; " } else { "none" }
    Write-Output "$(Get-SweepStamp) Sweep deferred because build processes are active: $Busy. Completed passes: $done"
    if ($Incomplete.Count -gt 0) {
        Write-Output "$(Get-SweepStamp) sweep incomplete: $($Incomplete -join '; ')"
    }
    $script:SweepExitCode = if ($Incomplete.Count -gt 0) { 1 } else { 0 }
    $script:SweepDeferred = $true
}

# The scheduled and manual run behind windows-cargo-sweep.ps1, whose output the
# caller appends to the log through Copy-SweepRunOutput. Every way it ends,
# including a startup deferral, a missing tool, and an unexpected error, writes
# an outcome line that Get-SweepLastLoggedResult reads, so the log never keeps
# describing an earlier run. Sets $script:SweepExitCode as Invoke-SweepRun does.
# With -Wait, a build is waited out instead, and the run then starts over from
# discovery, because the build may have changed which targets are safe to clean.
function Invoke-SweepScheduledRun {
    param(
        [Parameter(Mandatory)] [string]$Anchor,
        [string]$RepoRoot = "",
        [int]$MaxSizeGB = 80,
        [string]$CargoPath = "",
        [Parameter(Mandatory)] [string]$CargoSweepPath,
        [switch]$Wait,
        [hashtable]$Report
    )
    $script:SweepExitCode = 1
    try {
        if ($Wait) {
            Wait-SweepBuild
        }
        $busy = if ($Wait) { $null } else { Get-SweepActiveBuild }
        if ($busy) {
            Write-SweepDeferral -Busy $busy
            return
        }
        if (-not $CargoPath) {
            $command = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
            if (-not $command) {
                Write-Output "$(Get-SweepStamp) sweep failed before cleanup: cargo.exe is not on PATH; pass -CargoPath. Nothing was cleaned."
                return
            }
            $CargoPath = $command.Source
        }
        if (-not (Test-Path -LiteralPath $CargoSweepPath)) {
            Write-Output ("$(Get-SweepStamp) sweep failed before cleanup: cargo-sweep is not installed at $CargoSweepPath; " +
                "run 'just _ensure-cargo-sweep'. Nothing was cleaned.")
            return
        }
        while ($true) {
            $script:SweepDeferred = $false
            Invoke-SweepRun -Anchor $Anchor -RepoRoot $RepoRoot -MaxSizeGB $MaxSizeGB -CargoPath $CargoPath `
                -CargoSweepPath $CargoSweepPath -Report $Report
            if ($Report -and $Report.Plan) {
                $Report.Capturing = $false
                $Report.Rendering = $true
                Write-SweepResults $Report $Report.Style
                $Report.Rendering = $false
                $Report.Plan = $null
            }
            if (-not ($Wait -and $script:SweepDeferred)) {
                break
            }
            Wait-SweepBuild
        }
    } catch {
        if ($Report) { $Report.Capturing = $false; $Report.Rendering = $false }
        # Passes that completed before the error are logged above as `sweep complete`.
        Write-Output "$(Get-SweepStamp) sweep failed: $(Get-SweepErrorText $_)."
        $script:SweepExitCode = 1
    }
}

# Passes each line of a scheduled run's output on and appends it to $Log, a
# StreamWriter, or to nothing when the log could not be opened. The first
# failed write (a full volume, a byte range another process locked) has its
# reason kept in $script:SweepLogProblem and ends the logging, never the run,
# so a log that stops accepting output cannot interrupt cleanup.
function Copy-SweepRunOutput {
    param([Parameter(ValueFromPipeline)] [string]$Line, $Log, [hashtable]$Report)
    process {
        # Keep the detailed history plain and the formatted report on the console.
        if (-not $Report -or -not $Report.Capturing) { $Line }
        if ($Log -and -not $script:SweepLogProblem -and (-not $Report -or -not $Report.Rendering)) {
            try {
                $Log.WriteLine($Line)
            } catch {
                $script:SweepLogProblem = Get-SweepErrorText $_
            }
        }
    }
}

# Apply the size cap to every selected target in order and log each step.
# Sets $script:SweepExitCode: 0 after a complete run or a build deferral, 1 after a
# cleanup error (which stops further cleanup), a discovery failure, or any
# checkout, target, owner, or volume that could not be assessed, including
# before a deferral.
function Invoke-SweepRun {
    param(
        [Parameter(Mandatory)] [string]$Anchor,
        [string]$RepoRoot = "",
        [int]$MaxSizeGB = 80,
        [Parameter(Mandatory)] [string]$CargoPath,
        [Parameter(Mandatory)] [string]$CargoSweepPath,
        [hashtable]$Report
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
    if ($Report) {
        $Report.Capturing = $true
        $Report.Plan = $plan
        $Report.Label = $label
        $Report.Sizes = @{}
        $Report.Volumes = @()
        $Report.Failure = $null
        $Report.Paused = $false
    }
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
    # A checkout lost after discovery is named once; a target it shares with a
    # surviving owner is still cleaned.
    $lost = @{}
    if ($Report) { $Report.Lost = $lost; $Report.Incomplete = $incomplete }
    function Confirm-Checkouts($Checkouts) {
        foreach ($issue in @(Confirm-SweepCheckouts $Checkouts $lost)) {
            $incomplete.Add("$($issue.Location): $($issue.Detail)")
            Write-Output "  checkout lost $($issue.Location): $($issue.Detail)"
        }
    }
    Confirm-Checkouts $selection.Roots

    $completed = New-Object System.Collections.Generic.List[string]
    $baselines = New-Object System.Collections.Specialized.OrderedDictionary
    $failure = $null
    $deferredBy = $null
    # Every way out of the target loop, a deferral, a failed pass, or an
    # unexpected error included, confirms the whole selection before any
    # outcome is written, so a checkout lost meanwhile is always named. The
    # check only reads; each target is still revalidated before its pass.
    try {
        foreach ($target in $scope.Targets) {
            $users = Get-SweepUserText $target
            if (-not $target.Present) {
                Write-Output "  target absent $($target.Path) (used by $users); nothing to clean"
                continue
            }
            $deferredBy = Get-SweepActiveBuild
            if ($deferredBy) {
                break
            }
            $moved = Test-SweepTarget $target
            if ($moved) {
                if ($moved.Code -like "owner-*") {
                    $lost[$target.Owner.Key] = $moved
                }
                $incomplete.Add("$($moved.Location): $($moved.Detail)")
                Write-Output "  left in place $($target.Path): $($moved.Location): $($moved.Detail)"
                continue
            }
            Confirm-Checkouts @($target.Users | Select-Object -Skip 1)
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
            if ($Report) { $Report.Sizes[$target.Path] = $outcome.Estimate }
            if ($outcome.Failed) {
                if ($Report) { $Report.Sizes[$target.Path] = $null }
                $failure = "$label on $($target.Path) failed and may have removed part of its artifacts: $($outcome.Reason)"
                break
            }
            $completed.Add("$label on $($target.Path)")
            Write-Output "$(Stamp) sweep complete root=$($target.Owner.Resolved) target=$($target.Path) result=$($outcome.Summary)"
        }
    } finally {
        Confirm-Checkouts $selection.Roots
    }
    foreach ($space in $baselines.Values) {
        try {
            $after = Get-SweepVolumeSpace $space.Root
            if ($Report) { $Report.Volumes += @{ Before = $space; After = $after.Free } }
            $freed = [double]$after.Free - [double]$space.Free
            Write-Output "$(Stamp) volume $($space.Root) free_gib=$(Format-SweepGiB $after.Free) freed_gib=$(Format-SweepGiB $freed)"
        } catch {
            $incomplete.Add("$($space.Root): cannot read free space after cleanup: $($_.Exception.Message)")
        }
    }
    if ($deferredBy) {
        if ($Report) { $Report.Paused = $true }
        Write-SweepDeferral -Busy $deferredBy -Completed $completed -Incomplete $incomplete
        return
    }
    $done = if ($completed.Count) { $completed -join "; " } else { "none" }
    if ($failure) {
        if ($Report) { $Report.Failure = $failure }
        $unassessed = if ($incomplete.Count -gt 0) { ". Left unassessed: $($incomplete -join '; ')" } else { "" }
        Write-Output "$(Stamp) sweep failed: $failure. Completed passes: $done$unassessed"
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
