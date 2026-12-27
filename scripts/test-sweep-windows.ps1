# Regression checks for the native Windows sweep scripts.
#
# Run with: powershell.exe -NoProfile -NonInteractive -File scripts/test-sweep-windows.ps1
# Exits nonzero when any case fails. Uses real Git and Cargo against
# temporary repositories; nothing outside the temporary directory changes.

$ErrorActionPreference = "Stop"
Set-StrictMode -Version 2.0
. (Join-Path $PSScriptRoot "windows-sweep-scope.ps1")
. (Join-Path $PSScriptRoot "windows-sweep-policy.ps1")
. (Join-Path $PSScriptRoot "windows-sweep-schedule.ps1")

# Builds on this host must not defer a case: the guard watches only the
# fixture's own stand-in build process, in process and in the copy of the
# scripts every child PowerShell runs. A case that needs an active build starts
# that stand-in or stubs Get-SweepActiveBuild.
$script:FixtureBuildProcesses = '$script:SweepBuildProcesses = @("sweep-fixture-build")'
Invoke-Expression $script:FixtureBuildProcesses
$script:Shipped = Join-Path ([System.IO.Path]::GetTempPath()) ("sweep-shipped-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
[void][System.IO.Directory]::CreateDirectory($script:Shipped)
foreach ($file in [System.IO.Directory]::GetFiles($PSScriptRoot)) {
    [System.IO.File]::Copy($file, (Join-Path $script:Shipped ([System.IO.Path]::GetFileName($file))))
}
$policyCopy = Join-Path $script:Shipped "windows-sweep-policy.ps1"
$policyText = [System.IO.File]::ReadAllText($policyCopy)
$guardLine = [regex]::Match($policyText, '(?m)^\$script:SweepBuildProcesses = .*$')
if (-not $guardLine.Success) {
    throw "windows-sweep-policy.ps1 no longer sets `$script:SweepBuildProcesses"
}
[System.IO.File]::WriteAllText($policyCopy, $policyText.Replace($guardLine.Value.TrimEnd("`r"), $script:FixtureBuildProcesses))

$script:Passed = 0
$script:Skips = New-Object System.Collections.Generic.List[string]
$script:Failures = New-Object System.Collections.Generic.List[string]
$script:FixtureGit = @("-c", "user.name=Sweep Fixture", "-c", "user.email=sweep-fixture@example.invalid",
                       "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false")

function Assert-Equal($Expected, $Actual, [string]$Message = "values differ") {
    $want = ConvertTo-Json -Compress -Depth 6 -InputObject @($Expected)
    $got = ConvertTo-Json -Compress -Depth 6 -InputObject @($Actual)
    if ($want -cne $got) {
        throw "$Message`n  expected: $want`n  actual:   $got"
    }
}

function Assert-ScopeError([scriptblock]$Block, [string]$Location, [string]$Code) {
    try {
        & $Block | Out-Null
    } catch [RustyBiscuit.Sweep.ScopeException] {
        Assert-Equal @($Location, $Code) @($_.Exception.Location, $_.Exception.Code) "scope error"
        return $_.Exception
    }
    throw "expected scope error $Code at $Location"
}

# A Level 1 case over this many seconds, setup and cleanup included, fails even
# when its assertions pass: a case near the limit here times out on a busier host.
$script:CaseLimitSeconds = 5

function Invoke-Case([string]$Name, [scriptblock]$Body) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $scratch = Join-Path ([System.IO.Path]::GetTempPath()) ("sweep-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    [void][System.IO.Directory]::CreateDirectory($scratch)
    $failure = $null
    try {
        & $Body ([RustyBiscuit.Sweep.Native]::Identify($scratch).Path)
    } catch {
        $failure = "$($_.Exception.Message)`n$($_.ScriptStackTrace)"
    } finally {
        Remove-Fixture $scratch
    }
    $seconds = $clock.Elapsed.TotalSeconds
    $time = $seconds.ToString("0.00", [System.Globalization.CultureInfo]::InvariantCulture) + "s"
    if (-not $failure -and $seconds -gt $script:CaseLimitSeconds) {
        $failure = "took $time, over the $($script:CaseLimitSeconds) s Level 1 limit"
    }
    if ($failure) {
        $script:Failures.Add("$Name ($time)`n  $failure")
        Write-Output ("FAIL {0,6} {1}" -f $time, $Name)
    } else {
        $script:Passed++
        Write-Output ("ok   {0,6} {1}" -f $time, $Name)
    }
}

# rmdir removes junctions without following them into their targets.
function Remove-Fixture([string]$Path) {
    [void](Invoke-SweepProcess -FilePath "$env:SystemRoot\System32\cmd.exe" -WorkingDirectory $env:TEMP `
        -ArgumentList @("/d", "/c", "rmdir", "/s", "/q", $Path))
}

function Invoke-FixtureGit([string]$Directory) {
    $result = Invoke-SweepProcess -FilePath (Get-SweepGitPath) -WorkingDirectory $Directory `
        -ArgumentList ($script:FixtureGit + $args) `
        -Environment @{ GIT_CONFIG_GLOBAL = "NUL"; GIT_CONFIG_NOSYSTEM = "1" }
    if ($result.ExitCode -ne 0) {
        throw "git $($args -join ' ') failed: $($result.Stderr)"
    }
}

function Write-Fixture([string]$Path, [string]$Text) {
    [void][System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($Path))
    [System.IO.File]::WriteAllText($Path, $Text)
}

function New-Crate([string]$Directory, [string]$Name, [switch]$Workspace) {
    $manifest = "[package]`nname = `"$Name`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
    if ($Workspace) {
        $manifest += "`n[workspace]`n"
    }
    Write-Fixture (Join-Path $Directory "Cargo.toml") $manifest
    Write-Fixture (Join-Path $Directory "src\lib.rs") ""
}

function Set-TargetDir([string]$Checkout, [string]$Target) {
    Write-Fixture (Join-Path $Checkout ".cargo\config.toml") "[build]`ntarget-dir = '$Target'`n"
}

# A primary checkout, two linked worktrees, a stale registration, and a nested
# independent clone, built once with real Git as a template.
function Build-ScopeFixtureShape([string]$Root) {
    return [pscustomobject]@{
        Root = $Root
        Primary = Join-Path $Root "repo"
        Linked = Join-Path $Root "linked one"
        Locked = Join-Path $Root "locked two"
        Clone = Join-Path $Root "repo\vendor\clone"
    }
}

function Build-ScopeFixture([string]$Root) {
    $fixture = Build-ScopeFixtureShape $Root
    [void][System.IO.Directory]::CreateDirectory($fixture.Primary)
    Invoke-FixtureGit $fixture.Primary init -q
    New-Crate $fixture.Primary "fixture"
    # Deliberately invalid and without output: discovery must never ask Cargo about it.
    Write-Fixture (Join-Path $fixture.Primary "tests\fixtures\bad\Cargo.toml") "[package`n"
    Invoke-FixtureGit $fixture.Primary add -A
    Invoke-FixtureGit $fixture.Primary commit -q -m fixture
    Invoke-FixtureGit $fixture.Primary worktree add -q -b one $fixture.Linked
    Invoke-FixtureGit $fixture.Primary worktree add -q --detach --lock --reason "held for a test" $fixture.Locked
    $stale = Join-Path $Root "stale"
    Invoke-FixtureGit $fixture.Primary worktree add -q -b stale $stale
    Remove-Fixture $stale
    [void][System.IO.Directory]::CreateDirectory($fixture.Clone)
    Invoke-FixtureGit $fixture.Clone init -q
    New-Crate $fixture.Clone "clone"
    [void][System.IO.Directory]::CreateDirectory((Join-Path $fixture.Clone "target"))
    return $fixture
}

$script:ScopeTemplate = Join-Path ([System.IO.Path]::GetTempPath()) ("sweep-template-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
[void][System.IO.Directory]::CreateDirectory($script:ScopeTemplate)
$script:ScopeTemplate = [RustyBiscuit.Sweep.Native]::Identify($script:ScopeTemplate).Path
[void](Build-ScopeFixture $script:ScopeTemplate)

function Copy-FixtureTree([string]$From, [string]$To) {
    [void][System.IO.Directory]::CreateDirectory($To)
    foreach ($file in [System.IO.Directory]::GetFiles($From)) {
        [System.IO.File]::Copy($file, (Join-Path $To ([System.IO.Path]::GetFileName($file))))
    }
    foreach ($directory in [System.IO.Directory]::GetDirectories($From)) {
        Copy-FixtureTree $directory (Join-Path $To ([System.IO.Path]::GetFileName($directory)))
    }
}

# A copy of the template under $Root. Building it costs about eleven Git
# processes, over a second on Windows, so each case copies it instead and
# rewrites the absolute paths Git recorded: each worktree's `.git` file and each
# registration's `gitdir`. The stale registration keeps pointing at the absent
# `$Root\stale`, as a removed worktree's does.
function New-ScopeFixture([string]$Root) {
    Copy-FixtureTree $script:ScopeTemplate $Root
    $f = Build-ScopeFixtureShape $Root
    $links = @((Join-Path $f.Linked ".git"), (Join-Path $f.Locked ".git"))
    $links += @([System.IO.Directory]::GetDirectories((Join-Path $f.Primary ".git\worktrees")) | ForEach-Object { Join-Path $_ "gitdir" })
    foreach ($link in $links) {
        $text = [System.IO.File]::ReadAllText($link)
        $text = $text.Replace(($script:ScopeTemplate -replace '\\', '/'), ($Root -replace '\\', '/')).Replace($script:ScopeTemplate, $Root)
        # Git for Windows hides a worktree's `.git` file, and a hidden file refuses WriteAllText.
        $attributes = [System.IO.File]::GetAttributes($link)
        [System.IO.File]::SetAttributes($link, [System.IO.FileAttributes]::Normal)
        [System.IO.File]::WriteAllText($link, $text)
        [System.IO.File]::SetAttributes($link, $attributes)
    }
    return $f
}

$script:Cargo = (Get-Command cargo.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source

# One real build of a crate with a build script, so a case can copy Cargo's
# own `build\<unit>-<hash>\out` layout instead of building per case.
$script:OutDirTemplate = Join-Path ([System.IO.Path]::GetTempPath()) ("sweep-outdir-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Crate $script:OutDirTemplate "scripted"
Write-Fixture (Join-Path $script:OutDirTemplate "build.rs") "fn main() {}"
$outDirBuild = Invoke-SweepProcess -FilePath $script:Cargo -WorkingDirectory $script:OutDirTemplate `
    -ArgumentList @("build", "--offline", "--quiet") `
    -RemoveEnvironment @("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER")
if ($outDirBuild.ExitCode -ne 0) {
    throw "cargo build of the OUT_DIR template failed: $($outDirBuild.Stderr)"
}

Invoke-Case "worktree list records keep verbatim values" {
    $data = [System.Text.Encoding]::UTF8.GetBytes(
        "worktree C:/a b`nc`0HEAD 1`0branch refs/heads/x`0`0worktree C:/d`0detached`0locked held for`n a test`0future-flag`0`0")
    $records = ConvertFrom-SweepWorktreeList $data "anchor"
    Assert-Equal @("C:/a b`nc", "C:/d") @($records | ForEach-Object { $_["worktree"] })
    Assert-Equal "held for`n a test" $records[1]["locked"]
    Assert-Equal @($true, $true) @($records[1].Contains("detached"), $records[1].Contains("future-flag"))
}

Invoke-Case "invalid worktree lists are located errors" {
    foreach ($text in @("", "worktree C:/a`0", "worktree C:/a`0`0worktree C:/b`0", "HEAD 1`0`0", "worktree `0`0",
                        "worktree`0`0", "worktree C:/a`0worktree C:/b`0`0", "worktree C:/a`0`0`0worktree C:/b`0`0")) {
        Assert-ScopeError { ConvertFrom-SweepWorktreeList ([System.Text.Encoding]::UTF8.GetBytes($text)) "anchor" } `
            "anchor" "worktree-list-invalid" | Out-Null
    }
}

Invoke-Case "arguments survive Windows command-line parsing" {
    $values = @("plain", "two words", "", 'quote"inside', 'C:\trailing\', 'C:\spaced dir\', '\\"\')
    $result = Invoke-SweepProcess -FilePath (Get-SweepGitPath) -WorkingDirectory $env:TEMP `
        -ArgumentList (@("rev-parse", "--sq-quote") + $values)
    $expected = ($values | ForEach-Object { " '" + $_.Replace("'", "'\''") + "'" }) -join ""
    Assert-Equal $expected ([System.Text.Encoding]::UTF8.GetString($result.Stdout).TrimEnd("`n"))
}

Invoke-Case "every live worktree selects the same roots and targets" {
    param($Root)
    $f = New-ScopeFixture $Root
    $results = @()
    foreach ($launch in @($f.Primary, $f.Linked, (Join-Path $f.Locked "src"))) {
        $selection = Get-SweepSelection -Anchor $launch
        $scope = Get-SweepTargets -Selection $selection -CargoPath $script:Cargo
        if ($launch -eq $f.Linked) { $linkedSelection, $linkedScope = $selection, $scope }
        Assert-Equal @() @($scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" }) "issues from $launch"
        $results += ConvertTo-Json -Compress -Depth 4 -InputObject @(
            @($selection.Roots | ForEach-Object { $_.Resolved }),
            @($scope.Targets | ForEach-Object { $_.Path + "|" + (@($_.Users | ForEach-Object { $_.Path }) -join ",") }),
            @($selection.Skipped | ForEach-Object { $_.Reason }))
    }
    Assert-Equal $results[0] $results[1] "launch from linked"
    Assert-Equal $results[0] $results[2] "launch from locked"
    Assert-Equal @($f.Primary, $f.Linked, $f.Locked) @($linkedSelection.Roots | ForEach-Object { $_.Resolved })
    Assert-Equal @("primary|False|False", "linked|False|False", "linked|True|True") `
        @($linkedSelection.Roots | ForEach-Object { "$($_.Origin)|$($_.Locked)|$($_.Detached)" })
    Assert-Equal @("prunable") @($linkedSelection.Skipped | ForEach-Object { $_.Reason })
    Assert-Equal @((Join-Path $f.Primary "target"), (Join-Path $f.Linked "target"), (Join-Path $f.Locked "target")) `
        @($linkedScope.Targets | ForEach-Object { $_.Path })
    Assert-Equal @($false, $false, $false) @($linkedScope.Targets | ForEach-Object { $_.Present })
}

Invoke-Case "a shared configured target is one target with every user" {
    param($Root)
    $f = New-ScopeFixture $Root
    $shared = Join-Path $Root "shared out"
    [void][System.IO.Directory]::CreateDirectory($shared)
    foreach ($checkout in @($f.Primary, $f.Linked, $f.Locked)) {
        Set-TargetDir $checkout $shared
    }
    $aliased = Join-Path $Root "aliased out"
    [void][System.IO.Directory]::CreateDirectory($aliased)
    $helper = Join-Path $f.Primary "tools\helper"
    New-Crate $helper "helper" -Workspace
    New-Item -ItemType Junction -Path (Join-Path $helper "target") -Value $aliased | Out-Null

    $scope = Get-SweepTargets -Selection (Get-SweepSelection -Anchor $f.Locked) -CargoPath $script:Cargo
    Assert-Equal @() @($scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" })
    Assert-Equal @($shared) @($scope.Targets | ForEach-Object { $_.Path })
    Assert-Equal @($f.Primary, $f.Linked, $f.Locked) @($scope.Targets[0].Users | ForEach-Object { $_.Resolved })
    Assert-Equal @((Join-Path $f.Primary "Cargo.toml"), $f.Primary) @($scope.Targets[0].Manifest, $scope.Targets[0].Owner.Cwd)

    foreach ($checkout in @($f.Primary, $f.Linked, $f.Locked)) {
        Remove-Item -LiteralPath (Join-Path $checkout ".cargo\config.toml")
    }
    $scope = Get-SweepTargets -Selection (Get-SweepSelection -Anchor $f.Locked) -CargoPath $script:Cargo
    Assert-Equal @() @($scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" })
    Assert-Equal @((Join-Path $f.Primary "target"), $aliased) @($scope.Targets[0..1] | ForEach-Object { $_.Path })
    Assert-Equal (Join-Path $helper "Cargo.toml") $scope.Targets[1].Manifest
}

Invoke-Case "explicit roots change only the selected artifact scope" {
    param($Root)
    $f = New-ScopeFixture $Root
    New-Item -ItemType Junction -Path (Join-Path $Root "alias") -Value $f.Linked | Out-Null
    $outside = Join-Path $Root "plain"
    New-Crate $outside "plain"
    $selection = Get-SweepSelection -Anchor $Root -Roots @("linked one", "alias", (Join-Path $f.Primary "src"), "plain")
    Assert-Equal @("$($f.Linked)|$($f.Linked)", "$($f.Primary)\src|$($f.Primary)", "$outside|$outside") `
        @($selection.Roots | ForEach-Object { "$($_.Scope)|$($_.Cwd)" })
    Assert-Equal @($f.Primary, $f.Linked, $f.Locked) @($selection.Protected | ForEach-Object { $_.Resolved })
    Assert-Equal $null $selection.Roots[2].Checkout
    $scope = Get-SweepTargets -Selection $selection -CargoPath $script:Cargo
    Assert-Equal @((Join-Path $f.Linked "target"), (Join-Path $outside "target")) @($scope.Targets | ForEach-Object { $_.Path })

    Assert-ScopeError { Get-SweepSelection -Anchor $Root -Roots @("missing") } "missing" "root-missing" | Out-Null
    Assert-ScopeError { Get-SweepSelection -Anchor $Root -Roots @("plain\Cargo.toml") } "plain\Cargo.toml" "root-not-directory" | Out-Null
    Assert-ScopeError { Get-SweepSelection -Anchor $outside } $outside "outside-git" | Out-Null
}

Invoke-Case "targets outside the selected checkouts are skipped and named" {
    param($Root)
    $f = New-ScopeFixture $Root
    $selection = Get-SweepSelection -Anchor $Root -Roots @($f.Linked)
    foreach ($case in @(@((Join-Path $f.Primary "out"), "unselected-checkout"), @($f.Locked, "checkout-root"),
                        @($Root, "contains-checkout"), @((Join-Path $f.Clone "target"), "unselected-checkout"))) {
        Set-TargetDir $f.Linked $case[0]
        $scope = Get-SweepTargets -Selection $selection -CargoPath $script:Cargo
        Assert-Equal @() @($scope.Targets) "targets for $($case[0])"
        Assert-Equal @("$($case[0])|$($case[1])|$($f.Linked)") `
            @($scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)|$($_.Users -join ',')" })
    }
    $external = Join-Path $Root "external\not yet built"
    Set-TargetDir $f.Linked $external
    $scope = Get-SweepTargets -Selection $selection -CargoPath $script:Cargo
    Assert-Equal @("$external|False") @($scope.Targets | ForEach-Object { "$($_.Path)|$($_.Present)" })
}

Invoke-Case "a target containing an independent checkout is skipped in the shared plan" {
    param($Root)
    $f = New-ScopeFixture $Root
    $target = Join-Path $f.Primary "target"
    $clone = Join-Path $target "clone"
    [void][System.IO.Directory]::CreateDirectory($clone)
    Invoke-FixtureGit $clone init -q
    Write-Fixture (Join-Path $clone "target\debug\incremental\crate-1\query-cache.bin") "cache"
    # A source-only clone directly under a target, outside anything a pass
    # removes whole, leaves that target in the plan.
    $linkedTarget = Join-Path $f.Linked "target"
    Write-Fixture (Join-Path $linkedTarget "debug\.fingerprint\x-1\lib-x") ""
    $out = Join-Path $linkedTarget "vendored"
    [void][System.IO.Directory]::CreateDirectory($out)
    Invoke-FixtureGit $out init -q
    $expected = "$target|contains-checkout|contains the Git checkout at $clone, which holds Cargo build output"
    foreach ($repoRoot in @("", $f.Primary)) {
        $plan = Get-SweepPlan -Anchor $f.Linked -RepoRoot $repoRoot -CargoPath $script:Cargo
        Assert-Equal @() @($plan.Scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" }) "issues for '$repoRoot'"
        Assert-Equal @($expected) @($plan.Scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)|$($_.Detail)" })
        $paths = @($plan.Scope.Targets | ForEach-Object { $_.Path })
        if ($paths -contains $target) {
            throw "the containing target was planned for '$repoRoot'"
        }
    }
    $plan = Get-SweepPlan -Anchor $f.Linked -CargoPath $script:Cargo
    Assert-Equal @($linkedTarget, (Join-Path $f.Locked "target")) @($plan.Scope.Targets | ForEach-Object { $_.Path })
}

Invoke-Case "a nested checkout keeps the target out only when it holds build output" {
    param($Root)
    $f = New-ScopeFixture $Root
    $target = Join-Path $f.Primary "target"
    Write-Fixture (Join-Path $target "debug\.fingerprint\x-1\lib-x") ""
    # The shape `scripts/ci-build-tests.rs` leaves behind: sources, no Cargo output.
    $workspace = Join-Path $target "debug\.ci-build-wrappers\fixture\abc\workspace"
    [void][System.IO.Directory]::CreateDirectory($workspace)
    Invoke-FixtureGit $workspace init -q
    Write-Fixture (Join-Path $workspace "Cargo.toml") "[workspace]"
    Write-Fixture (Join-Path $workspace "crate\src\lib.rs") ""
    $plan = Get-SweepPlan -Anchor $f.Linked -CargoPath $script:Cargo
    Assert-Equal @() @($plan.Scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" })
    Assert-Equal @() @($plan.Scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)" })
    if (@($plan.Scope.Targets | ForEach-Object { $_.Path }) -notcontains $target) {
        throw "the target holding a source-only checkout was not planned"
    }

    $clone = Join-Path $target "clone"
    [void][System.IO.Directory]::CreateDirectory($clone)
    Invoke-FixtureGit $clone init -q
    Write-Fixture (Join-Path $clone "target\release\.fingerprint\x-1\lib-x") ""
    $plan = Get-SweepPlan -Anchor $f.Linked -CargoPath $script:Cargo
    Assert-Equal @("$target|contains-checkout|contains the Git checkout at $clone, which holds Cargo build output") @($plan.Scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)|$($_.Detail)" })
    if (@($plan.Scope.Targets | ForEach-Object { $_.Path }) -contains $target) {
        throw "the target holding a checkout with fingerprints was planned"
    }
}

# The checkout search enters Cargo's profile subtrees, so a checkout with
# output inside one is found there too; inside an entry cargo-sweep removes
# whole it is reported as removable. OUT_DIR is checked through the explicit
# plan (the default plan shares its admission check).
Invoke-Case "a checkout with build output inside a profile subtree keeps the target out" {
    param($Root)
    $f = New-ScopeFixture $Root
    $target = Join-Path $f.Primary "target"
    Write-Fixture (Join-Path $target "debug\.fingerprint\x-1\lib-x") ""
    $out = Join-Path $target "debug\build\x-1\out"
    [void][System.IO.Directory]::CreateDirectory($out)
    Invoke-FixtureGit $out init -q
    Write-Fixture (Join-Path $out "target\debug\incremental\crate-1\query-cache.bin") "cache"
    $plan = Get-SweepPlan -Anchor $f.Linked -RepoRoot $f.Primary -CargoPath $script:Cargo
    Assert-Equal @("$target|contains-checkout|contains the Git checkout at $out, which a cleanup pass could delete") @($plan.Scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)|$($_.Detail)" })
    if (@($plan.Scope.Targets | ForEach-Object { $_.Path }) -contains $target) {
        throw "the target holding a checkout in OUT_DIR was planned"
    }
    Remove-Fixture $out
    # cargo-sweep never removes `examples` or `incremental`; Windows runs no
    # incremental pass, so only the output those checkouts hold counts there.
    foreach ($case in @(@("deps", $true), @("examples", $false), @("incremental", $false), @(".fingerprint", $true))) {
        $nested = Join-Path $target "debug\$($case[0])\clone"
        [void][System.IO.Directory]::CreateDirectory($nested)
        Invoke-FixtureGit $nested init -q
        Write-Fixture (Join-Path $nested "target\release\.fingerprint\x-1\lib-x") ""
        $found = [RustyBiscuit.Sweep.Native]::NestedCheckout($target)
        Assert-Equal "$nested|$($case[1])" "$($found.Path)|$($found.Removable)" "checkout under $($case[0])"
        Remove-Fixture $nested
    }
}

# A real build script's OUT_DIR, built once: an independent clone there with
# edited source and no output of its own goes with its build unit under the
# size pass, so the target leaves the shared plan (explicit, default, and the
# storage preflight's explicit plan); directly under the target it stays.
Invoke-Case "a source-only clone in a real build script OUT_DIR keeps the target out of every plan" {
    param($Root)
    $f = New-ScopeFixture $Root
    $target = Join-Path $f.Primary "target"
    Copy-FixtureTree (Join-Path $script:OutDirTemplate "target") $target
    $outDirs = @([System.IO.Directory]::GetDirectories((Join-Path $target "debug\build"), "scripted-*") |
        ForEach-Object { Join-Path $_ "out" } | Where-Object { Test-Path -LiteralPath $_ })
    Assert-Equal 1 $outDirs.Count "build script OUT_DIRs"
    $clone = Join-Path $outDirs[0] "clone"
    [void][System.IO.Directory]::CreateDirectory($clone)
    Invoke-FixtureGit $clone init -q
    New-Crate $clone "vendored"
    Write-Fixture (Join-Path $clone "src\lib.rs") "pub fn edited() {}"
    $found = [RustyBiscuit.Sweep.Native]::NestedCheckout($target)
    Assert-Equal "$clone|True" "$($found.Path)|$($found.Removable)" "nested checkout"
    $expected = "$target|contains-checkout|contains the Git checkout at $clone, which a cleanup pass could delete"
    foreach ($repoRoot in @($f.Primary, "")) {
        $plan = Get-SweepPlan -Anchor $f.Linked -RepoRoot $repoRoot -CargoPath $script:Cargo
        Assert-Equal @() @($plan.Scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" }) "issues for '$repoRoot'"
        Assert-Equal @($expected) @($plan.Scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)|$($_.Detail)" }) "skips for '$repoRoot'"
        if (@($plan.Scope.Targets | ForEach-Object { $_.Path }) -contains $target) {
            throw "the target holding a clone in OUT_DIR was planned for '$repoRoot'"
        }
    }
    $direct = Join-Path $target "clone"
    [System.IO.Directory]::Move($clone, $direct)
    if ($null -ne [RustyBiscuit.Sweep.Native]::NestedCheckout($target)) {
        throw "a source-only clone directly under the target was reported"
    }
    foreach ($repoRoot in @($f.Primary, "")) {
        $plan = Get-SweepPlan -Anchor $f.Linked -RepoRoot $repoRoot -CargoPath $script:Cargo
        Assert-Equal @() @($plan.Scope.Skipped | ForEach-Object { "$($_.Path)|$($_.Reason)" }) "control skips for '$repoRoot'"
        if (@($plan.Scope.Targets | ForEach-Object { $_.Path }) -notcontains $target) {
            throw "the target holding a direct source-only clone was not planned for '$repoRoot'"
        }
    }
}

Invoke-Case "reused, deleted, and denied paths have located outcomes" {
    param($Root)
    $f = New-ScopeFixture $Root
    $reused = Join-Path $Root "reused"
    Invoke-FixtureGit $f.Primary worktree add -q -b reused $reused
    Remove-Fixture $reused
    Invoke-FixtureGit $Root init -q $reused
    $selection = Get-SweepSelection -Anchor $f.Primary
    Assert-Equal @($f.Primary, $f.Linked, $f.Locked) @($selection.Roots | ForEach-Object { $_.Resolved })
    # Git lists linked worktrees in its administrative directory order, which varies by filesystem.
    Assert-Equal @("$reused|foreign", "$Root\stale|prunable") `
        @($selection.Skipped | ForEach-Object { "$($_.Path -replace '/', '\')|$($_.Reason)" } | Sort-Object)

    $denied = Join-Path $f.Primary "crates\private"
    [void][System.IO.Directory]::CreateDirectory($denied)
    $user = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
    & icacls.exe $denied /deny "${user}:(RX)" | Out-Null
    try {
        # An elevated session with backup privilege lists the directory anyway.
        $enforced = $false
        try { [void]([System.IO.DirectoryInfo]$denied).GetFileSystemInfos() } catch { $enforced = $true }
        $scope = Get-SweepTargets -Selection $selection -CargoPath $script:Cargo
    } finally {
        & icacls.exe $denied /remove:d $user | Out-Null
    }
    if ($enforced) {
        Assert-Equal @("$denied|directory-unreadable") @($scope.Issues | ForEach-Object { "$($_.Location)|$($_.Code)" })
    } else {
        $script:Skips.Add("unreadable directory: this session bypasses the deny ACE")
    }
    Assert-Equal 3 @($scope.Targets).Count

    $linkedTarget = $scope.Targets | Where-Object { $_.Owner.Resolved -eq $f.Linked }
    Assert-Equal $null (Test-SweepTarget $linkedTarget)
    Remove-Fixture $f.Linked
    Assert-Equal "owner-missing" (Test-SweepTarget $linkedTarget).Code
}

Invoke-Case "schedules anchor only to a current primary checkout" {
    param($Root)
    $f = New-ScopeFixture $Root
    $outdated = Assert-ScopeError { Assert-SweepPrimaryAnchor $f.Linked } ($f.Primary -replace '\\', '/') "primary-outdated"
    if ($outdated.Detail -notmatch "scripts/windows-sweep-policy.ps1" -or $outdated.Detail -notmatch "just install-sweep") {
        throw "unexpected detail: $($outdated.Detail)"
    }
    foreach ($name in $script:SweepContractFiles) {
        Write-Fixture (Join-Path $f.Primary "scripts\$name") "# runtime`r`n$script:SweepContractMarker`r`n"
    }
    Assert-Equal $f.Primary (Assert-SweepPrimaryAnchor $f.Linked).Resolved

    $bare = Join-Path $Root "bare.git"
    $fromBare = Join-Path $Root "from bare"
    Invoke-FixtureGit $Root clone -q --bare $f.Primary $bare
    Invoke-FixtureGit $bare worktree add -q -b from-bare $fromBare
    Assert-Equal @($fromBare) @((Get-SweepSelection -Anchor $fromBare).Roots | ForEach-Object { $_.Resolved })
    Assert-ScopeError { Assert-SweepPrimaryAnchor $fromBare } ($bare -replace '\\', '/') "primary-unusable" | Out-Null
}

Invoke-Case "cargo metadata shapes are validated before a target is added" {
    param($Root)
    $f = New-ScopeFixture $Root
    $selection = Get-SweepSelection -Anchor $Root -Roots @($f.Primary)
    $manifest = Join-Path $f.Primary "Cargo.toml"
    $control = [System.Text.Encoding]::UTF8.GetString((Invoke-SweepProcess -FilePath $script:Cargo `
        -WorkingDirectory $f.Primary -ArgumentList @("metadata", "--offline", "--no-deps", "--format-version", "1",
                                                     "--manifest-path", $manifest)).Stdout)
    $script:FixtureMetadata = $control
    $realProcess = ${function:Invoke-SweepProcess}
    # Cargo's reply is injected in-process; the validator is the subject.
    function Invoke-SweepProcess {
        param($FilePath, $ArgumentList, $WorkingDirectory, $Environment, $RemoveEnvironment)
        if ($FilePath -ne "fixture-cargo") {
            return & $realProcess -FilePath $FilePath -ArgumentList $ArgumentList -WorkingDirectory $WorkingDirectory `
                -Environment $Environment -RemoveEnvironment $RemoveEnvironment
        }
        return [pscustomobject]@{ ExitCode = 0; Stdout = [System.Text.Encoding]::UTF8.GetBytes($script:FixtureMetadata); Stderr = "" }
    }
    function Get-Outcome([string]$Text) {
        $script:FixtureMetadata = $Text
        $scope = Get-SweepTargets -Selection $selection -CargoPath "fixture-cargo"
        return @(@($scope.Targets | ForEach-Object { $_.Path }) + @($scope.Issues | ForEach-Object { "$($_.Location)|$($_.Code)" }))
    }

    $package = '{"name":"fixture","manifest_path":' + (ConvertTo-Json $manifest) + '}'
    $target = '"target_directory":' + (ConvertTo-Json (Join-Path $f.Primary "target"))
    Assert-Equal @((Join-Path $f.Primary "target")) (Get-Outcome $control) "genuine metadata"
    Assert-Equal @((Join-Path $f.Primary "target")) (Get-Outcome "{$target,`"packages`":[]}") "empty packages"
    $cases = @(
        @("target_directory", "{`"packages`":[$package]}"),
        @("target_directory", "{`"target_directory`":null,`"packages`":[$package]}"),
        @("target_directory", "{`"target_directory`":123,`"packages`":[$package]}"),
        @("target_directory", "{`"target_directory`":`"`",`"packages`":[$package]}"),
        @("target_directory", "{`"target_directory`":`"relative/target`",`"packages`":[$package]}"),
        @("target_directory", "{`"target_directory`":`"\\no-drive`",`"packages`":[$package]}"),
        @("packages", "{$target}"),
        @("packages", "{$target,`"packages`":null}"),
        @("packages", "{$target,`"packages`":{`"0`":$package}}"),
        @("packages[1].manifest_path", "{$target,`"packages`":[$package,{`"manifest_path`":7}]}"),
        @("packages[0].manifest_path", "{$target,`"packages`":[{`"manifest_path`":null}]}"),
        @("packages[0].manifest_path", "{$target,`"packages`":[{`"manifest_path`":`"`"}]}"),
        @("packages[0].manifest_path", "{$target,`"packages`":[5]}")
    )
    foreach ($case in $cases) {
        Assert-Equal @("$manifest (cargo metadata: $($case[0]))|cargo-metadata-invalid") (Get-Outcome $case[1]) $case[1]
    }
    foreach ($text in @("{`"target_directory`":`"C:/elsewhere`",$target,`"packages`":[]}", "$control{}",
                        $control.Substring(0, $control.Length - 5), "[]")) {
        Assert-Equal @("$manifest (cargo metadata)|cargo-metadata-invalid") (Get-Outcome $text) $text.Substring([Math]::Max(0, $text.Length - 40))
    }
}

# A stand-in for cargo-sweep that records each invocation and answers from
# marker files in the target it is given: `fake-error` logs an error but exits
# zero, as cargo-sweep 0.8.0 can; `stale.bin` is removed by a real run.
# `fake-plan.txt` holds size_to_remove, the size summary, and the candidate
# paths: a verbose dry run lists them, a real run removes those still present.
$script:FakeHome = Join-Path ([System.IO.Path]::GetTempPath()) ("sweep-fake-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
[void][System.IO.Directory]::CreateDirectory($script:FakeHome)
$script:FakeSweep = Join-Path $script:FakeHome "cargo-sweep.exe"
Add-Type -OutputType ConsoleApplication -OutputAssembly $script:FakeSweep -TypeDefinition @'
using System;
using System.IO;
public static class FakeSweep {
    public static int Main(string[] args) {
        string target = Environment.GetEnvironmentVariable("CARGO_TARGET_DIR") ?? "";
        File.AppendAllText(Environment.GetEnvironmentVariable("SWEEP_FAKE_LOG"),
            string.Join("|", args) + "\t" + Environment.CurrentDirectory + "\t" + target + "\t"
            + Environment.GetEnvironmentVariable("CARGO") + Environment.NewLine);
        bool dry = Array.IndexOf(args, "--dry-run") >= 0;
        string quoted = "\"" + target.Replace("\\", "\\\\") + "\"";
        if (File.Exists(Path.Combine(target, "fake-error"))) {
            Console.WriteLine("[ERROR] Failed to clean " + quoted + ": access denied");
            return 0;
        }
        string plan = Path.Combine(target, "fake-plan.txt");
        if (File.Exists(plan)) {
            string[] lines = File.ReadAllLines(plan);
            bool removed = false;
            if (dry && Array.IndexOf(args, "--verbose") >= 0) {
                Console.WriteLine("[DEBUG] cleaning: " + quoted + " with remove_older_until_fits");
                Console.WriteLine("[DEBUG] size_to_remove: " + lines[0]);
            }
            for (int i = 2; i < lines.Length; i++) {
                if (dry && Array.IndexOf(args, "--verbose") >= 0) {
                    Console.WriteLine("[DEBUG] Would remove: \"" + lines[i].Replace("\\", "\\\\") + "\"");
                } else if (!dry && (File.Exists(lines[i]) || Directory.Exists(lines[i]))) {
                    if (Directory.Exists(lines[i])) { Directory.Delete(lines[i], true); } else { File.Delete(lines[i]); }
                    removed = true;
                }
            }
            Console.WriteLine(dry ? "[INFO] Would clean: " + lines[1] + " from " + quoted
                                  : "[INFO] Cleaned " + (removed ? lines[1] : "nothing") + " from " + quoted);
            return 0;
        }
        string stale = Path.Combine(target, "stale.bin");
        bool found = File.Exists(stale);
        if (!dry && found) {
            File.Delete(stale);
        }
        string amount = found ? "1.50 GiB" : "nothing";
        Console.WriteLine(dry ? "[INFO] Would clean: " + amount + " from " + quoted
                              : "[INFO] Cleaned " + amount + " from " + quoted);
        return 0;
    }
}
'@

# A stand-in for an active build: a process named rustc that sleeps for the
# milliseconds it is given, so a separate PowerShell's build check sees it.
$script:FakeBuild = Join-Path $script:FakeHome "build\sweep-fixture-build.exe"
[void][System.IO.Directory]::CreateDirectory((Split-Path $script:FakeBuild))
Add-Type -OutputType ConsoleApplication -OutputAssembly $script:FakeBuild -TypeDefinition @'
public static class FakeBuild {
    public static void Main(string[] args) {
        System.Threading.Thread.Sleep(int.Parse(args[0]));
    }
}
'@

function New-PolicyFixture([string]$Root) {
    $f = New-ScopeFixture $Root
    foreach ($checkout in @($f.Primary, $f.Linked)) {
        Write-Fixture (Join-Path $checkout "target\stale.bin") "artifact"
    }
    $env:SWEEP_FAKE_LOG = Join-Path $Root "invocations.log"
    Write-Fixture $env:SWEEP_FAKE_LOG ""
    return $f
}

# Each recorded cargo-sweep call as "arguments|working directory|CARGO_TARGET_DIR".
function Get-FakeCalls {
    return @([System.IO.File]::ReadAllLines($env:SWEEP_FAKE_LOG) | Where-Object { $_ } | ForEach-Object {
        $fields = $_ -split "`t"
        "$($fields[0])>$($fields[1])>$($fields[2])"
    })
}

function Clear-FakeCalls {
    [System.IO.File]::WriteAllText($env:SWEEP_FAKE_LOG, "")
}

function Assert-Contains([string]$Text, [string]$Needle) {
    if (-not $Text.Contains($Needle)) {
        throw "expected output to contain: $Needle`n--- output ---`n$Text"
    }
}

# Every entry under $Root but the fake's own call log: files with their size and
# write time, directories by presence. NTFS reports a directory's write time
# lazily, so a fresh fixture's directories can show a later setup time on a
# second read without anything having been written.
function Get-TreeState([string]$Root) {
    return @(Get-ChildItem -LiteralPath $Root -Recurse -Force | Where-Object { $_.Name -ne "invocations.log" } |
        ForEach-Object { if ($_.PSIsContainer) { "$($_.FullName)|dir" } else { "$($_.FullName)|$($_.LastWriteTimeUtc.Ticks)|$($_.Length)" } } |
        Sort-Object)
}

Invoke-Case "preview and run share scope, order, and nonrecursive cargo-sweep calls" {
    param($Root)
    $f = New-PolicyFixture $Root
    $primaryTarget = Join-Path $f.Primary "target"
    $linkedTarget = Join-Path $f.Linked "target"
    $before = Get-TreeState $Root
    $preview = (Invoke-SweepPreview -Anchor $f.Linked -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 0 $script:SweepExitCode "preview exit"
    Assert-Equal $before (Get-TreeState $Root) "the preview changed the fixture"
    Assert-Equal @("sweep|--dry-run|--maxsize|80GB|$($f.Primary)>$($f.Primary)>$primaryTarget",
                   "sweep|--dry-run|--maxsize|80GB|$($f.Linked)>$($f.Linked)>$linkedTarget") (Get-FakeCalls) "preview calls"
    Assert-Equal 1 @($preview -split "`n" | Where-Object { $_ -match '^  [A-Z]:\\\s' }).Count "one volume row"
    Assert-Contains $preview "  $($f.Primary) (primary)"
    Assert-Contains $preview "  $($f.Locked) (linked, locked, detached)"
    Assert-Contains $preview "      used by $($f.Linked)"
    Assert-Contains $preview "$(Join-Path $f.Locked 'target') (not built yet), used by $($f.Locked)"
    Assert-Contains $preview "~3.0 GiB"
    Assert-Contains $preview "stale: prunable"
    if ($preview.Contains("Schedule:")) { throw "the manual preview must not include the schedule" }
    Assert-Equal @($true, $true) @((Test-Path (Join-Path $primaryTarget "stale.bin")), (Test-Path (Join-Path $linkedTarget "stale.bin")))

    Clear-FakeCalls
    $run = (Invoke-SweepRun -Anchor $f.Linked -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 0 $script:SweepExitCode "run exit"
    Assert-Equal @("sweep|--maxsize|80GB|$($f.Primary)>$($f.Primary)>$primaryTarget",
                   "sweep|--maxsize|80GB|$($f.Linked)>$($f.Linked)>$linkedTarget") (Get-FakeCalls) "run calls"
    Assert-Equal @($false, $false) @((Test-Path (Join-Path $primaryTarget "stale.bin")), (Test-Path (Join-Path $linkedTarget "stale.bin")))
    Assert-Equal 1 @($run -split "`n" | Where-Object { $_ -match '\] volume [A-Z]:\\ free_gib=[0-9.]+ freed_gib=-?[0-9.]+$' }).Count "one volume delta"
    Assert-Contains $run "target absent $(Join-Path $f.Locked 'target')"
    Assert-Contains $run "sweep finished. Completed passes: Cargo size cap (80 GB) on $primaryTarget; Cargo size cap (80 GB) on $linkedTarget"
}

# Each case below replaces Get-SweepPlan for its own scope only, so that the
# lost checkout's .git entry is deleted once discovery has resolved the targets.
Invoke-Case "a shared target user lost after discovery is named and leaves preview and run incomplete" {
    param($Root)
    $f = New-PolicyFixture $Root
    $shared = Join-Path $Root "shared out"
    Write-Fixture (Join-Path $shared "stale.bin") "artifact"
    foreach ($checkout in @($f.Primary, $f.Linked)) {
        Set-TargetDir $checkout $shared
    }
    $entry = Join-Path $f.Linked ".git"
    $text = [System.IO.File]::ReadAllText($entry)
    $realPlan = ${function:Get-SweepPlan}
    function Get-SweepPlan([string]$Anchor, [string]$RepoRoot = "", [string]$CargoPath) {
        $plan = & $realPlan -Anchor $Anchor -RepoRoot $RepoRoot -CargoPath $CargoPath
        [System.IO.File]::Delete($entry)
        return $plan
    }
    $lost = "$($f.Linked): the selected checkout no longer exists"
    $preview = (Invoke-SweepPreview -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "preview exit"
    Assert-Contains $preview "  $($f.Linked) (linked): the selected checkout no longer exists"
    Assert-Contains $preview "used by $($f.Primary), $($f.Linked) (missing)"
    Assert-Contains $preview "Estimate incomplete for $($f.Linked) (the selected checkout no longer exists)."
    Assert-Contains $preview "Incomplete"

    [System.IO.File]::WriteAllText($entry, $text)
    Clear-FakeCalls
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "run exit"
    # The surviving owner still uses the shared target.
    Assert-Equal @("sweep|--maxsize|80GB|$($f.Primary)>$($f.Primary)>$shared") (Get-FakeCalls) "run calls"
    Assert-Contains $run "  checkout lost $lost"
    Assert-Contains $run "sweep incomplete: $lost. Completed passes: Cargo size cap (80 GB) on $shared"
}

Invoke-Case "a checkout whose target is absent and that is lost after discovery leaves preview and run incomplete" {
    param($Root)
    $f = New-PolicyFixture $Root
    # The locked worktree has no target yet, so no per-target check ever reaches it.
    $entry = Join-Path $f.Locked ".git"
    $text = [System.IO.File]::ReadAllText($entry)
    $realPlan = ${function:Get-SweepPlan}
    function Get-SweepPlan([string]$Anchor, [string]$RepoRoot = "", [string]$CargoPath) {
        $plan = & $realPlan -Anchor $Anchor -RepoRoot $RepoRoot -CargoPath $CargoPath
        [System.IO.File]::Delete($entry)
        return $plan
    }
    $preview = (Invoke-SweepPreview -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "preview exit"
    Assert-Contains $preview "Estimate incomplete for $($f.Locked) (the selected checkout no longer exists)."

    [System.IO.File]::WriteAllText($entry, $text)
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "run exit"
    Assert-Contains $run "sweep incomplete: $($f.Locked): the selected checkout no longer exists."

    # A build deferral keeps the loss reported before it.
    [System.IO.File]::WriteAllText($entry, $text)
    function Get-SweepActiveBuild { return "rustc" }
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "deferral exit"
    Assert-Contains $run "Sweep deferred because build processes are active: rustc. Completed passes: none"
    Assert-Contains $run "sweep incomplete: $($f.Locked): the selected checkout no longer exists"
    $log = Join-Path $Root "deferral.log"
    [System.IO.File]::WriteAllText($log, $run)
    Assert-Contains (Get-SweepLastLoggedResult $log) "incomplete "
}

Invoke-Case "a shared configured target is swept once for all its users" {
    param($Root)
    $f = New-PolicyFixture $Root
    $shared = Join-Path $Root "shared out"
    Write-Fixture (Join-Path $shared "stale.bin") "artifact"
    foreach ($checkout in @($f.Linked, $f.Locked)) {
        Set-TargetDir $checkout $shared
    }
    $run = (Invoke-SweepRun -Anchor $f.Primary -MaxSizeGB 5 -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 0 $script:SweepExitCode "run exit"
    Assert-Equal @("sweep|--maxsize|5GB|$($f.Primary)>$($f.Primary)>$(Join-Path $f.Primary 'target')",
                   "sweep|--maxsize|5GB|$($f.Linked)>$($f.Linked)>$shared") (Get-FakeCalls)
    Assert-Contains $run "users=$($f.Linked), $($f.Locked) target=$shared"
    Assert-Equal $false (Test-Path (Join-Path $shared "stale.bin"))
}

# Two configured targets, one inside the other, as a shared cache and a
# directory beneath it. Each cargo-sweep dry run sizes the unchanged tree, so
# both can list the same artifacts.
function New-NestedFixture([string]$Root, [string]$First, [string]$Second) {
    $f = New-PolicyFixture $Root
    [System.IO.File]::Delete((Join-Path $f.Primary "target\stale.bin"))
    $outer = Join-Path $Root "shared cache"
    $inner = Join-Path $outer "inner"
    $paths = @{ outer = $outer; inner = $inner }
    Set-TargetDir $f.Linked $paths[$First]
    Set-TargetDir $f.Locked $paths[$Second]
    $credited = Join-Path $inner "credited.bin"
    $other = Join-Path $inner "other.bin"
    Write-Fixture $credited ("x" * 16384)
    Write-Fixture $other ("y" * 8192)
    return [pscustomobject]@{ Fixture = $f; Outer = $outer; Inner = $inner; Credited = $credited; Other = $other }
}

# A target row of the preview's reclaim list.
function Format-ReclaimRow([string]$Path, [double]$Bytes, [string]$Note = "") {
    return ("    {0,-34} {1}{2}`n" -f $Path, (Format-SweepSize $Bytes -Estimated).TrimEnd(), $Note)
}

function Format-ReclaimTotal([double]$Bytes) {
    return "{0} {1}" -f "Estimated reclaim".PadRight(36), (Format-SweepSize $Bytes -Estimated).TrimEnd()
}

function Write-FakePlan([string]$Target, [string]$Excess, [string]$Amount, [string[]]$Candidates) {
    Write-Fixture (Join-Path $Target "fake-plan.txt") ((@($Excess, $Amount) + $Candidates) -join "`r`n")
}

Invoke-Case "nested targets credit an artifact both dry runs list once, and the run removes it once" {
    param($Root)
    $n = New-NestedFixture $Root "outer" "inner"
    $f = $n.Fixture
    foreach ($target in @($n.Outer, $n.Inner)) {
        Write-FakePlan $target "24576" "24.00 KiB" @($n.Credited, $n.Other)
    }
    $preview = (Invoke-SweepPreview -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 0 $script:SweepExitCode "preview exit"
    Assert-Contains $preview (Format-ReclaimRow $n.Outer 24576)
    Assert-Contains $preview "  $($n.Inner), used by $($f.Locked)"
    Assert-Contains $preview (Format-ReclaimTotal 24576)
    # Only the nested targets list their candidates; a disjoint target keeps Cargo's own estimate.
    Assert-Equal @("sweep|--dry-run|--maxsize|80GB|$($f.Primary)",
                   "sweep|--dry-run|--verbose|--maxsize|80GB|$($f.Linked)",
                   "sweep|--dry-run|--verbose|--maxsize|80GB|$($f.Locked)") @(Get-FakeCalls | ForEach-Object { ($_ -split '>')[0] }) "preview calls"

    Clear-FakeCalls
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 0 $script:SweepExitCode "run exit"
    Assert-Equal @("sweep|--maxsize|80GB|$($f.Primary)", "sweep|--maxsize|80GB|$($f.Linked)", "sweep|--maxsize|80GB|$($f.Locked)") `
        @(Get-FakeCalls | ForEach-Object { ($_ -split '>')[0] }) "run calls"
    Assert-Contains $run "result=Cleaned 24.00 KiB from"
    Assert-Contains $run "target=$($n.Inner) result=Cleaned nothing from"
    Assert-Equal 1 @($run -split "`n" | Where-Object { $_ -match '\] volume [A-Z]:\\ free_gib=[0-9.]+ freed_gib=-?[0-9.]+$' }).Count "one volume delta"
    Assert-Equal @($false, $false) @((Test-Path $n.Credited), (Test-Path $n.Other))
}

Invoke-Case "a nested target's cap subtracts what the other target's cap removes under it, in either order" {
    param($Root)
    foreach ($order in @(@("outer", "inner"), @("inner", "outer"))) {
        $case = Join-Path $Root $order[0]
        [void][System.IO.Directory]::CreateDirectory($case)
        $n = New-NestedFixture $case $order[0] $order[1]
        Write-FakePlan $n.Outer "16384" "16.00 KiB" @($n.Credited)
        Write-FakePlan $n.Inner "12288" "8.00 KiB" @($n.Other)
        $preview = (Invoke-SweepPreview -Anchor $n.Fixture.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
        Assert-Equal 0 $script:SweepExitCode "preview exit, $($order[0]) first"
        if ($order[0] -eq "outer") {
            # The outer cap removes 16 KiB under the inner target, more than its 12 KiB overage.
            Assert-Contains $preview (Format-ReclaimRow $n.Outer 16384)
            Assert-Contains $preview "  $($n.Inner), used by $($n.Fixture.Locked)"
        } else {
            # The inner cap removes 8 KiB, leaving 8 KiB of the outer 16 KiB overage.
            Assert-Contains $preview (Format-ReclaimRow $n.Inner 8192)
            Assert-Contains $preview (Format-ReclaimRow $n.Outer 8192 " (estimated share)")
        }
        Assert-Contains $preview (Format-ReclaimTotal 16384)
    }
}

Invoke-Case "an earlier candidate holding a whole nested target leaves that target's estimate incomplete" {
    param($Root)
    $n = New-NestedFixture $Root "outer" "inner"
    Write-FakePlan $n.Outer "24576" "24.00 KiB" @($n.Inner)
    Write-FakePlan $n.Inner "24576" "24.00 KiB" @($n.Credited, $n.Other)
    $preview = (Invoke-SweepPreview -Anchor $n.Fixture.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "preview exit"
    Assert-Contains $preview ("Estimate incomplete for $($n.Inner) (Cargo size cap (80 GB): an earlier target's estimate " +
        "already removes $($n.Inner), which holds this target).")
    Assert-Contains $preview "Incomplete"
}

Invoke-Case "nested-target accounting looks up earlier candidates instead of comparing every pair" {
    param($Root)
    $count = 512
    $deps = Join-Path $Root "outer\inner\deps"
    [void][System.IO.Directory]::CreateDirectory($deps)
    $candidates = New-Object System.Collections.Generic.List[string]
    for ($index = 0; $index -lt $count; $index++) {
        $file = Join-Path $deps ("lib{0:D4}.rlib" -f $index)
        [System.IO.File]::WriteAllBytes($file, [byte[]](1, 2, 3, 4))
        $candidates.Add($file)
    }
    Write-Fixture (Join-Path $deps "extra.bin") ("x" * 100)
    # The same artifact in another spelling is still one candidate.
    $candidates.Add($candidates[0].ToUpperInvariant().Replace('\', '/'))
    $calls = @{ Count = 0 }
    $realWithin = ${function:Test-SweepWithin}
    function Test-SweepWithin([string]$Path, [string]$Ancestor) {
        $calls.Count++
        return & $realWithin $Path $Ancestor
    }
    $ledger = [pscustomobject]@{
        Removed = New-Object System.Collections.Specialized.OrderedDictionary ([StringComparer]::OrdinalIgnoreCase)
        Shared = New-Object System.Collections.Specialized.OrderedDictionary ([StringComparer]::OrdinalIgnoreCase)
    }
    $outer = Measure-SweepOverlapCredit ([pscustomobject]@{ Path = (Join-Path $Root "outer") }) `
        ([pscustomobject]@{ Candidates = $candidates; Excess = $null }) $ledger
    Assert-Equal @((4 * $count), $false, "") @($outer.Bytes, $outer.Share, $outer.Problem) "outer credit"
    # The inner target's directory candidate encloses everything the outer one credited.
    $inner = Measure-SweepOverlapCredit ([pscustomobject]@{ Path = (Join-Path $Root "outer\inner") }) `
        ([pscustomobject]@{ Candidates = @($deps); Excess = (4 * $count + 100) }) $ledger
    Assert-Equal @(100, $false, "") @($inner.Bytes, $inner.Share, $inner.Problem) "inner credit"
    # Comparing every pair made about count * count comparisons.
    if ($calls.Count -gt 4 * $count) {
        throw "$($calls.Count) path comparisons for $count candidates"
    }
}

Invoke-Case "a cargo-sweep error after a completed target fails the run as partial" {
    param($Root)
    $f = New-PolicyFixture $Root
    $primaryTarget = Join-Path $f.Primary "target"
    $linkedTarget = Join-Path $f.Linked "target"
    Write-Fixture (Join-Path $linkedTarget "fake-error") ""
    $preview = (Invoke-SweepPreview -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "preview exit"
    Assert-Contains $preview "Incomplete"
    Assert-Contains $preview "Estimate incomplete for $linkedTarget (Cargo size cap (80 GB): [ERROR] Failed to clean"
    Assert-Contains $preview "~1.5 GiB"

    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "run exit"
    Assert-Contains $run "sweep failed: Cargo size cap (80 GB) on $linkedTarget failed and may have removed part of its artifacts"
    Assert-Contains $run "Completed passes: Cargo size cap (80 GB) on $primaryTarget"
    Assert-Equal 1 @($run -split "`n" | Where-Object { $_ -match '\] volume [A-Z]:\\ free_gib=' }).Count "volume delta after failure"
}

Invoke-Case "a build starting between targets defers the run with its completed passes" {
    param($Root)
    $f = New-PolicyFixture $Root
    $script:BuildChecks = 0
    function Get-SweepActiveBuild {
        $script:BuildChecks++
        if ($script:BuildChecks -gt 1) { return "rustc" }
        return $null
    }
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 0 $script:SweepExitCode "deferral exit"
    Assert-Contains $run "Sweep deferred because build processes are active: rustc. Completed passes: Cargo size cap (80 GB) on $(Join-Path $f.Primary 'target')"
    Assert-Equal 1 @(Get-FakeCalls).Count
    Assert-Equal $true (Test-Path (Join-Path $f.Linked "target\stale.bin"))
    $log = Join-Path $Root "deferral.log"
    [System.IO.File]::WriteAllText($log, $run)
    Assert-Contains (Get-SweepLastLoggedResult $log) "deferred "
}

Invoke-Case "a requested run waits out builds before and between targets, then finishes" {
    param($Root)
    $f = New-PolicyFixture $Root
    # Busy at startup, quiet for the first target, busy before the second, then quiet.
    $script:BuildAnswers = New-Object System.Collections.Queue
    foreach ($answer in "cargo", $null, $null, "rustc", "rustc", $null) { $script:BuildAnswers.Enqueue($answer) }
    function Get-SweepActiveBuild { if ($script:BuildAnswers.Count) { return $script:BuildAnswers.Dequeue() } }
    function Start-Sleep { }
    $run = (Invoke-SweepScheduledRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep -Wait) -join "`n"
    Assert-Equal 0 $script:SweepExitCode $run
    Assert-Contains $run "Waiting for build processes to finish: cargo. Press Ctrl-C to cancel."
    Assert-Contains $run "Waiting for build processes to finish: rustc. Press Ctrl-C to cancel."
    Assert-Equal 2 @($run -split "`n" | Where-Object { $_ -match "Build processes finished; sweeping now" }).Count "waits"
    Assert-Contains (@($run -split "`n")[-1]) "sweep finished. Completed passes: "
    Assert-Equal 3 @(Get-FakeCalls).Count "one pass before the second wait, both after it"
}

# The later checkout's .git goes at the build check named by $script:LoseAt,
# after the first confirmation and before the run reaches that checkout's target.
Invoke-Case "a checkout lost before a deferral or failure between targets is named and the run is incomplete" {
    param($Root)
    $f = New-PolicyFixture $Root
    $primaryTarget = Join-Path $f.Primary "target"
    $script:LostEntry = Join-Path $f.Linked ".git"
    $text = [System.IO.File]::ReadAllText($script:LostEntry)
    $lost = "$($f.Linked): the selected checkout no longer exists"
    function Get-SweepActiveBuild {
        $script:BuildChecks++
        if ($script:BuildChecks -eq $script:LoseAt -and [System.IO.File]::Exists($script:LostEntry)) {
            [System.IO.File]::Delete($script:LostEntry)
        }
        if ($script:BuildChecks -ge $script:BusyAt) { return "rustc" }
        return $null
    }

    $script:BuildChecks = 0; $script:LoseAt = 2; $script:BusyAt = 2
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "deferral exit"
    Assert-Equal 1 @(Get-FakeCalls).Count
    Assert-Contains $run "Sweep deferred because build processes are active: rustc. Completed passes: Cargo size cap (80 GB) on $primaryTarget"
    Assert-Contains $run "  checkout lost $lost"
    Assert-Contains $run "sweep incomplete: $lost"
    $log = Join-Path $Root "deferral.log"
    [System.IO.File]::WriteAllText($log, $run)
    Assert-Contains (Get-SweepLastLoggedResult $log) "incomplete "

    [System.IO.File]::WriteAllText($script:LostEntry, $text)
    Clear-FakeCalls
    Write-Fixture (Join-Path $primaryTarget "fake-error") ""
    $script:BuildChecks = 0; $script:LoseAt = 1; $script:BusyAt = 99
    $run = (Invoke-SweepRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep) -join "`n"
    Assert-Equal 1 $script:SweepExitCode "failure exit"
    Assert-Equal 1 @(Get-FakeCalls).Count
    Assert-Contains $run "  checkout lost $lost"
    Assert-Contains $run ("sweep failed: Cargo size cap (80 GB) on $primaryTarget failed and may have removed part of " +
        "its artifacts: [ERROR] Failed to clean")
    Assert-Contains $run "Completed passes: none. Left unassessed: $lost"
    [System.IO.File]::WriteAllText($log, $run)
    Assert-Contains (Get-SweepLastLoggedResult $log) "failed "
}

# The public entry script as a separate PowerShell, limited to the linked worktree.
function Invoke-PublicSweep($Fixture, [string]$Root, [string[]]$Extra) {
    $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    return Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList (@(
        "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", (Join-Path $script:Shipped "windows-cargo-sweep.ps1"),
        "-RepoRoot", $Fixture.Linked, "-CargoPath", $script:Cargo, "-CargoSweepPath", $script:FakeSweep,
        "-LogPath", (Join-Path $Root "logs\sweep.log")) + $Extra)
}

Invoke-Case "the public script limits a -RepoRoot dry run and writes no log" {
    param($Root)
    $f = New-PolicyFixture $Root
    $dry = Invoke-PublicSweep $f $Root @("-DryRun")
    Assert-Equal 0 $dry.ExitCode ([System.Text.Encoding]::UTF8.GetString($dry.Stdout) + $dry.Stderr)
    Assert-Equal $false (Test-Path (Join-Path $Root "logs")) "dry run log directory"
    Assert-Equal @("sweep|--dry-run|--maxsize|80GB|$($f.Linked)>$($f.Linked)>$(Join-Path $f.Linked 'target')") (Get-FakeCalls)
}

Invoke-Case "the public script limits a -RepoRoot run and logs its partial failure" {
    param($Root)
    $f = New-PolicyFixture $Root
    Write-Fixture (Join-Path $f.Linked "target\fake-error") ""
    $run = Invoke-PublicSweep $f $Root @("-MaxSizeGB", "7")
    Assert-Equal 1 $run.ExitCode "partial failure exit"
    Assert-Equal @("sweep|--maxsize|7GB|$($f.Linked)>$($f.Linked)>$(Join-Path $f.Linked 'target')") (Get-FakeCalls)
    $logged = [System.IO.File]::ReadAllText((Join-Path $Root "logs\sweep.log"))
    # A new log is UTF-16LE with a byte order mark, as Tee-Object wrote it in Windows PowerShell 5.1.
    $bytes = [System.IO.File]::ReadAllBytes((Join-Path $Root "logs\sweep.log"))
    Assert-Equal "255,254" "$($bytes[0]),$($bytes[1])" "UTF-16LE byte order mark"
    Assert-Contains $logged "sweep start roots=$($f.Linked) max=7GB"
    Assert-Contains $logged "sweep failed: Cargo size cap (7 GB) on $(Join-Path $f.Linked 'target')"
    Assert-Equal $true (Test-Path (Join-Path $f.Primary "target\stale.bin")) "primary untouched"
}

Invoke-Case "the public script logs a startup build deferral and status reads it as the last outcome" {
    param($Root)
    $f = New-PolicyFixture $Root
    $log = Join-Path $Root "logs\sweep.log"
    # An earlier run's outcome, in the UTF-16 that Tee-Object writes the log in.
    [void][System.IO.Directory]::CreateDirectory((Split-Path $log))
    [System.IO.File]::WriteAllText($log, "[2026-01-01T04:00:00.0000000+00:00] sweep finished. Completed passes: none`r`n",
        [System.Text.Encoding]::Unicode)
    $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $build = [System.Diagnostics.Process]::Start((New-Object System.Diagnostics.ProcessStartInfo -Property @{
        FileName = $script:FakeBuild; Arguments = "30000"; UseShellExecute = $false; CreateNoWindow = $true }))
    try {
        $run = Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList @(
            "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", (Join-Path $script:Shipped "windows-cargo-sweep.ps1"),
            "-RepoRoot", $f.Linked, "-CargoPath", $script:Cargo, "-CargoSweepPath", $script:FakeSweep, "-LogPath", $log)
    } finally {
        $build.Kill()
        $build.WaitForExit()
        $build.Dispose()
    }
    Assert-Equal 0 $run.ExitCode ([System.Text.Encoding]::UTF8.GetString($run.Stdout) + $run.Stderr)
    Assert-Equal @() @(Get-FakeCalls) "cargo-sweep calls"
    Assert-Equal $true (Test-Path (Join-Path $f.Linked "target\stale.bin"))
    Assert-Contains ([System.IO.File]::ReadAllText($log)) "Sweep deferred because build processes are active: sweep-fixture-build. Completed passes: none"
    Assert-Contains (Get-SweepLastLoggedResult $log) "deferred "

    function Get-SweepScheduledTask { return [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = $Root
        Arguments = "-File `"$(Join-Path $script:Shipped 'windows-cargo-sweep.ps1')`" -MaxSizeGB 80 -LogPath `"$log`"" }) } }
    function Get-ScheduledTaskInfo { return $null }
    Assert-Contains (Get-SweepScheduleSummary -TaskName "stub") "Last logged deferred "
}

Invoke-Case "scheduled runs that stop before cleanup log a failure as their outcome" {
    param($Root)
    $f = New-PolicyFixture $Root
    $missing = Join-Path $Root "no sweep\cargo-sweep.exe"
    function Assert-Outcome([string[]]$Lines, [string]$Needle) {
        Assert-Equal 1 $script:SweepExitCode "exit for $Needle"
        $log = Join-Path $Root "outcome.log"
        [System.IO.File]::WriteAllLines($log, $Lines)
        Assert-Contains ($Lines -join "`n") $Needle
        Assert-Contains (Get-SweepLastLoggedResult $log) "failed "
    }
    $lines = @(Invoke-SweepScheduledRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $missing)
    Assert-Outcome $lines "sweep failed before cleanup: cargo-sweep is not installed at $missing; run 'just _ensure-cargo-sweep'. Nothing was cleaned."

    function Get-Command { return $null }
    $lines = @(Invoke-SweepScheduledRun -Anchor $f.Primary -CargoSweepPath $script:FakeSweep)
    Assert-Outcome $lines "sweep failed before cleanup: cargo.exe is not on PATH; pass -CargoPath. Nothing was cleaned."
    Remove-Item Function:\Get-Command

    function Get-SweepPlan { throw "plan exploded" }
    $lines = @(Invoke-SweepScheduledRun -Anchor $f.Primary -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep)
    Assert-Outcome $lines "sweep failed: plan exploded."
    Assert-Equal @() @(Get-FakeCalls) "cargo-sweep calls"
}

Invoke-Case "the status preview covers every worktree of its anchor and adds the schedule" {
    param($Root)
    $f = New-PolicyFixture $Root
    $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $result = Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList @(
        "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", (Join-Path $script:Shipped "windows-sweep-preview.ps1"),
        "-RepositoryAnchor", $f.Linked, "-CargoPath", $script:Cargo, "-CargoSweepPath", $script:FakeSweep, "-Style", "plain")
    $text = [System.Text.Encoding]::UTF8.GetString($result.Stdout)
    if ($env:SWEEP_SHOW_PREVIEW) { Write-Host $text }
    Assert-Equal 0 $result.ExitCode ($text + $result.Stderr)
    Assert-Equal 2 @(Get-FakeCalls).Count
    Assert-Contains $text "Schedule:"
    Assert-Contains $text "    $(Join-Path $f.Linked 'target')"
    Assert-Equal $true (Test-Path (Join-Path $f.Linked "target\stale.bin"))
}

$script:ShippedScripts = @("windows-cargo-sweep.ps1", "windows-sweep-preview.ps1", "windows-sweep-scope.ps1",
                           "windows-sweep-policy.ps1", "windows-sweep-schedule.ps1")

function Copy-SweepScripts([string]$Checkout) {
    [void][System.IO.Directory]::CreateDirectory((Join-Path $Checkout "scripts"))
    foreach ($name in $script:ShippedScripts) {
        Copy-Item -LiteralPath (Join-Path $script:Shipped $name) -Destination (Join-Path $Checkout "scripts\$name")
    }
}

# A primary checkout carrying this version's scripts and one linked worktree,
# under a directory whose name has a space: all an install needs.
function New-InstallFixture([string]$Root) {
    $f = [pscustomobject]@{ Base = Join-Path $Root "sched root"; Primary = $null; Linked = $null }
    $f.Primary = Join-Path $f.Base "repo"
    $f.Linked = Join-Path $f.Base "linked one"
    [void][System.IO.Directory]::CreateDirectory($f.Primary)
    Invoke-FixtureGit $f.Primary init -q
    New-Crate $f.Primary "fixture"
    Invoke-FixtureGit $f.Primary add -A
    Invoke-FixtureGit $f.Primary commit -q -m fixture
    Invoke-FixtureGit $f.Primary worktree add -q -b one $f.Linked
    Copy-SweepScripts $f.Primary
    return $f
}

# The one case that talks to the real Task Scheduler: register, read back, unregister.
Invoke-Case "install from a linked worktree anchors a durable task at the primary" {
    param($Root)
    $f = New-InstallFixture $Root
    $task = "RustyBiscuit-CargoSweep-Test-" + [guid]::NewGuid().ToString("N").Substring(0, 8)
    $log = Join-Path $Root "task logs\cargo-sweep.log"
    try {
        $installed = (Install-SweepSchedule -Source $f.Linked -MaxSizeGB 7 -CargoPath $script:Cargo `
            -CargoSweepPath $script:FakeSweep -LogPath $log -TaskName $task) -join "`n"
        $runner = Join-Path $f.Primary "scripts\windows-cargo-sweep.ps1"
        Assert-Contains $installed "Runner: $runner"
        $state = Get-SweepScheduleState $task
        Assert-Equal @("Ready", $runner, $f.Primary, $f.Primary, $null, "7", $script:Cargo, $script:FakeSweep, $log, 0) @(
            $state.State, $state.Runner, $state.WorkingDirectory, $state.RepositoryAnchor, $state.RepoRoot, $state.MaxSizeGB,
            $state.CargoPath, $state.CargoSweepPath, $state.LogPath, $state.Blockers.Count) "registered action"
        Assert-Contains (Get-SweepScheduleSummary $task -MaxSizeGB 80) "Cap 7 GB (manual 80 GB)"

        Assert-Equal "Removed scheduled task '$task'." ((Uninstall-SweepSchedule $task) -join "`n")
        Assert-Equal $null (Get-SweepScheduleState $task)
    } finally {
        $left = Find-SweepTask $task
        if ($left) { Unregister-ScheduledTask -InputObject $left -Confirm:$false }
    }
}

# The action install registers, run as Task Scheduler would start it, after the
# installing worktree is gone and another has been added. The scheduler is
# stubbed: the case above proves the native round trip.
Invoke-Case "the registered action survives its installing worktree and covers one added later" {
    param($Root)
    $f = New-InstallFixture $Root
    Write-Fixture (Join-Path $f.Primary "target\stale.bin") "artifact"
    $env:SWEEP_FAKE_LOG = Join-Path $Root "invocations.log"
    Write-Fixture $env:SWEEP_FAKE_LOG ""
    $log = Join-Path $Root "task logs\cargo-sweep.log"
    $script:StubTask = $null
    function Get-SweepScheduledTask { return $script:StubTask }
    function Get-ScheduledTaskInfo { return $null }
    function Register-ScheduledTask {
        param($TaskName, $Action, $Trigger, $Settings, $Principal, $Description, [switch]$Force)
        $script:StubTask = [pscustomobject]@{ State = "Ready"; Actions = @($Action) }
    }
    function Unregister-ScheduledTask { $script:StubTask = $null }
    Install-SweepSchedule -Source $f.Linked -MaxSizeGB 7 -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep `
        -LogPath $log -TaskName "stub" | Out-Null
    $state = Get-SweepScheduleState "stub"
    Assert-Equal @($f.Primary, "7") @($state.WorkingDirectory, $state.MaxSizeGB) "registered directory and cap"

    Invoke-FixtureGit $f.Primary worktree remove --force $f.Linked
    $added = Join-Path $f.Base "added three"
    Invoke-FixtureGit $f.Primary worktree add -q -b three $added
    Write-Fixture (Join-Path $added "target\stale.bin") "artifact"
    $run = Invoke-SweepProcess -FilePath $state.Execute -ArgumentList $state.Arguments -WorkingDirectory $state.WorkingDirectory
    Assert-Equal 0 $run.ExitCode ([System.Text.Encoding]::UTF8.GetString($run.Stdout) + $run.Stderr)
    Assert-Equal @("sweep|--maxsize|7GB|$($f.Primary)>$($f.Primary)>$(Join-Path $f.Primary 'target')",
                   "sweep|--maxsize|7GB|$added>$added>$(Join-Path $added 'target')") (Get-FakeCalls) "scheduled run"
    Assert-Equal $false (Test-Path (Join-Path $added "target\stale.bin"))
    Assert-Contains (Get-SweepScheduleSummary "stub" -MaxSizeGB 7) "Last logged finished"

    Assert-Equal "Removed scheduled task 'stub'." ((Uninstall-SweepSchedule "stub") -join "`n")
    Assert-Contains ((Uninstall-SweepSchedule "stub") -join "`n") "is not installed; nothing to remove"
}

Invoke-Case "install refuses an outdated primary before any scheduler command" {
    param($Root)
    $f = New-ScopeFixture $Root
    Write-Fixture (Join-Path $f.Primary "scripts\windows-cargo-sweep.ps1") "# an older runner`n"
    $script:SchedulerCalls = New-Object System.Collections.Generic.List[string]
    function Get-SweepScheduledTask { $script:SchedulerCalls.Add("Get-SweepScheduledTask") }
    function Export-ScheduledTask { $script:SchedulerCalls.Add("Export-ScheduledTask") }
    function Register-ScheduledTask { $script:SchedulerCalls.Add("Register-ScheduledTask") }
    $refused = Assert-ScopeError {
        Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
            -LogPath "C:\l.log" -TaskName "unused"
    } ($f.Primary -replace '\\', '/') "primary-outdated"
    Assert-Contains $refused.Detail "scripts/windows-cargo-sweep.ps1"
    Assert-Contains $refused.Detail "just install-sweep"
    Assert-Equal 0 $script:SchedulerCalls.Count "scheduler calls"
}

# A stub Task Scheduler for the replacement cases: `$old` is the task before install, and the
# `$script:` switches choose whether the query, registration and restore succeed.
$script:ReplacementScheduler = {
    $old = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout"' }) }
    function Get-SweepScheduledTask {
        $script:Calls.Add("get")
        if ($script:DenyQuery -eq "always" -or ($script:DenyQuery -eq "after" -and $script:Calls.Contains("register"))) {
            Write-Error -Message "The task query was denied." -Category PermissionDenied -ErrorAction Stop
        }
        return $script:Registered
    }
    function Get-ScheduledTaskInfo { return $null }
    function Export-ScheduledTask { $script:Calls.Add("export"); return "<Task>old</Task>" }
    function Register-ScheduledTask {
        param($TaskName, $Action, $Trigger, $Settings, $Principal, $Description, $Xml, [switch]$Force)
        if ($Xml) {
            $script:Calls.Add("restore $Xml")
            $script:Registered = if ($script:RestoreAs) { $script:RestoreAs } else { $old }
            return
        }
        $script:Calls.Add("register")
        if ($script:RegisterAs) {
            $script:Registered = $script:RegisterAs
            return
        }
        if ($script:DropOnFailure) { $script:Registered = $null }
        if ($script:LeaveOnFailure) { $script:Registered = $script:LeaveOnFailure }
        throw "Access is denied."
    }
    function Unregister-ScheduledTask { $script:Calls.Add("unregister"); $script:Registered = $null }
    # The task a failed registration leaves behind, when it is neither the previous one nor removed.
    $script:LeaveOnFailure = $null
}

Invoke-Case "a failed replacement restores the previous task and names what is registered" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    . $script:ReplacementScheduler
    $script:DenyQuery, $script:RegisterAs, $script:RestoreAs = "", $null, $null
    foreach ($drop in @($true, $false)) {
        $script:DropOnFailure = $drop
        $script:Registered = $old
        $script:Calls = New-Object System.Collections.Generic.List[string]
        $message = $null
        try {
            Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
                -LogPath "C:\l.log" -TaskName "stub" | Out-Null
        } catch {
            $message = $_.Exception.Message
        }
        if (-not $message) { throw "the failed replacement reported success" }
        Assert-Contains $message "Access is denied."
        Assert-Contains $message "Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout."
        if ($drop) {
            Assert-Contains $message "The previous definition was restored."
            Assert-Equal @("get", "export", "register", "get", "restore <Task>old</Task>", "get") $script:Calls
        } else {
            Assert-Equal @("get", "export", "register", "get", "get") $script:Calls
        }
    }

    # A task that cannot be read back after the failure is not taken as the survivor: the previous
    # definition is restored and the registration is named as unknown.
    $script:DropOnFailure, $script:DenyQuery, $script:Registered = $false, "after", $old
    $script:Calls = New-Object System.Collections.Generic.List[string]
    $message = $null
    try {
        Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
            -LogPath "C:\l.log" -TaskName "stub" | Out-Null
    } catch {
        $message = $_.Exception.Message
    }
    if (-not $message) { throw "the failed replacement reported success" }
    Assert-Contains $message "Access is denied. The previous definition was registered again but could not be read back."
    Assert-Contains $message "Now registered: unknown, the task could not be read: The task query was denied."
    Assert-Equal @("get", "export", "register", "get", "restore <Task>old</Task>", "get") $script:Calls

    # The restored definition is read back against the action read before the change, cap
    # arguments included: one with the same launcher, runner and directory but another cap is
    # named, not reported as restored, and the scheduler's own error is kept.
    $capped = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout" -MaxSizeGB 80' }) }
    $script:DropOnFailure, $script:DenyQuery, $script:Registered = $true, "", $capped
    $script:RestoreAs = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout" -MaxSizeGB 8' }) }
    $script:Calls = New-Object System.Collections.Generic.List[string]
    $message = $null
    try {
        Install-SweepSchedule -Source $f.Linked -MaxSizeGB 50 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
            -LogPath "C:\l.log" -TaskName "stub" | Out-Null
    } catch {
        $message = $_.Exception.Message
    }
    $script:RestoreAs = $null
    if (-not $message) { throw "the failed replacement reported success" }
    Assert-Contains $message ("Access is denied. The previous definition was registered again but reads back " +
                              "differently: -MaxSizeGB previously 80, restored 8. Now registered: 'stub' runs " +
                              "C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout.")
    if ($message.Contains("was restored")) { throw "a restore with another cap was reported restored: $message" }
    Assert-Equal @("get", "export", "register", "get", "restore <Task>old</Task>", "get") $script:Calls
}

Invoke-Case "a replacement that reads back wrong, or a task unreadable before any change, is not replaced" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    . $script:ReplacementScheduler
    $script:DropOnFailure, $script:DenyQuery, $script:RegisterAs, $script:RestoreAs = $false, "", $null, $null

    # A registration that succeeds but reads back as another task, or cannot be read back, is a
    # failed replacement: the previous definition is restored, or the new task removed when there was none.
    $wrong = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\wrong"; Arguments = '-File "C:\wrong\windows-cargo-sweep.ps1"' }) }
    $runner = Join-Path $f.Primary "scripts\windows-cargo-sweep.ps1"
    $wrongRunner = "runner requested $runner, registered C:\wrong\windows-cargo-sweep.ps1; working directory requested $($f.Primary), registered C:\wrong;"
    $cells = @(
        @{ Before = $old; Deny = ""; Expect = @("get", "export", "register", "get", "get", "restore <Task>old</Task>", "get")
           Parts = @("failed: the task did not read back as written: launcher requested ", $wrongRunner,
                     "-MaxSizeGB requested 80, registered not set; ", ". The previous definition was restored.",
                     "Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout.") },
        @{ Before = $old; Deny = "after"; Expect = @("get", "export", "register", "get", "get", "restore <Task>old</Task>", "get")
           Parts = @("failed: the task could not be read back: The task query was denied. The previous definition was registered again but could not be read back.",
                     "Now registered: unknown, the task could not be read: The task query was denied.") },
        @{ Before = $null; Deny = ""; Expect = @("get", "register", "get", "get", "get", "unregister", "get")
           Parts = @("failed: the task did not read back as written: launcher requested ", $wrongRunner,
                     ". The new task was removed. Now registered: no task is registered.") }
    )
    foreach ($cell in $cells) {
        $script:DropOnFailure, $script:DenyQuery, $script:Registered, $script:RegisterAs = $false, $cell.Deny, $cell.Before, $wrong
        $script:Calls = New-Object System.Collections.Generic.List[string]
        $message = $null
        try {
            Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
                -LogPath "C:\l.log" -TaskName "stub" | Out-Null
        } catch {
            $message = $_.Exception.Message
        }
        if (-not $message) { throw "a replacement that read back wrong reported success" }
        foreach ($part in $cell.Parts) { Assert-Contains $message $part }
        Assert-Equal $cell.Expect $script:Calls "read-back calls ($($cell.Parts[0]))"
    }
    $script:RegisterAs = $null

    # A task that cannot be read before any change is neither replaced nor removed.
    $script:DenyQuery = "always"
    foreach ($operation in @("install", "uninstall")) {
        $script:Calls = New-Object System.Collections.Generic.List[string]
        $message = $null
        try {
            if ($operation -eq "install") {
                Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
                    -LogPath "C:\l.log" -TaskName "stub" | Out-Null
            } else {
                Uninstall-SweepSchedule "stub" | Out-Null
            }
        } catch {
            $message = $_.Exception.Message
        }
        Assert-Equal "The task query was denied." $message "$operation with an unreadable task"
        Assert-Equal @("get") $script:Calls "$operation scheduler calls"
    }
}

Invoke-Case "an install whose action reads back followed by a malformed one fails and rolls back" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    $old = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout"' }) }
    function Get-SweepScheduledTask { $script:Calls.Add("get"); return $script:Registered }
    function Get-ScheduledTaskInfo { return $null }
    function Export-ScheduledTask { $script:Calls.Add("export"); return "<Task>old</Task>" }
    function Register-ScheduledTask {
        param($TaskName, $Action, $Trigger, $Settings, $Principal, $Description, $Xml, [switch]$Force)
        if ($Xml) {
            $script:Calls.Add("restore $Xml")
            $script:Registered = $old
            return
        }
        $script:Calls.Add("register")
        # The action as written, then a malformed one: the read-back holds both.
        $script:Registered = [pscustomobject]@{ State = "Ready"; Actions = @($Action, $null) }
    }
    function Unregister-ScheduledTask { $script:Calls.Add("unregister"); $script:Registered = $null }
    foreach ($cell in @(
        @{ Before = $old; Expect = @("get", "export", "register", "get", "get", "restore <Task>old</Task>", "get")
           Part = "The previous definition was restored. Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout." },
        @{ Before = $null; Expect = @("get", "register", "get", "get", "get", "unregister", "get")
           Part = "The new task was removed. Now registered: no task is registered." })) {
        $script:Registered = $cell.Before
        $script:Calls = New-Object System.Collections.Generic.List[string]
        $message = $null
        try {
            Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
                -LogPath "C:\l.log" -TaskName "stub" | Out-Null
        } catch {
            $message = $_.Exception.Message
        }
        if (-not $message) { throw "a read-back with a malformed later action reported success" }
        Assert-Contains $message "failed: the task did not read back as written: Action unknown: Actions[1] is null."
        Assert-Contains $message $cell.Part
        Assert-Equal $cell.Expect $script:Calls "read-back calls with a malformed later action"
    }
}

# The cap, a tool or log path, or any other argument read back other than as
# written fails the install through the same rollback as a wrong runner.
Invoke-Case "an install whose policy arguments read back changed fails and rolls back" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    $old = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout" -MaxSizeGB 50' }) }
    function Get-SweepScheduledTask { $script:Calls.Add("get"); return $script:Registered }
    function Get-ScheduledTaskInfo { return $null }
    function Export-ScheduledTask { $script:Calls.Add("export"); return "<Task>old</Task>" }
    function Register-ScheduledTask {
        param($TaskName, $Action, $Trigger, $Settings, $Principal, $Description, $Xml, [switch]$Force)
        if ($Xml) {
            $script:Calls.Add("restore $Xml")
            $script:Registered = $old
            return
        }
        $script:Calls.Add("register")
        # Same launcher, runner and directory; only the argument text the scheduler reports changes.
        $script:Registered = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
            Execute = $Action.Execute; WorkingDirectory = $Action.WorkingDirectory
            Arguments = if ($script:Written) { $Action.Arguments.Replace($script:Written, $script:Reported) } else { $Action.Arguments } }) }
    }
    function Unregister-ScheduledTask { $script:Calls.Add("unregister"); $script:Registered = $null }
    $changes = @(
        @{ Written = " -MaxSizeGB 80 "; Reported = " -MaxSizeGB 8 "; Named = "-MaxSizeGB requested 80, registered 8." },
        @{ Written = ' -LogPath "C:\l dir\l.log"'; Reported = ' -LogPath "C:\other\l.log"'
           Named = "-LogPath requested C:\l dir\l.log, registered C:\other\l.log." },
        @{ Written = " -Operation run "; Reported = " -Operation dry-run "
           Named = "arguments requested -NoProfile -ExecutionPolicy Bypass -File" }
    )
    foreach ($change in $changes) {
        foreach ($cell in @(
            @{ Before = $old; Expect = @("get", "export", "register", "get", "get", "restore <Task>old</Task>", "get")
               Part = "The previous definition was restored. Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout." },
            @{ Before = $null; Expect = @("get", "register", "get", "get", "get", "unregister", "get")
               Part = "The new task was removed. Now registered: no task is registered." })) {
            $script:Written, $script:Reported = $change.Written, $change.Reported
            $script:Registered = $cell.Before
            $script:Calls = New-Object System.Collections.Generic.List[string]
            $message = $null
            try {
                Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
                    -LogPath "C:\l dir\l.log" -TaskName "stub" | Out-Null
            } catch {
                $message = $_.Exception.Message
            }
            if (-not $message) { throw "a read-back with $($change.Reported.Trim()) reported success" }
            Assert-Contains $message "failed: the task did not read back as written: $($change.Named)"
            Assert-Contains $message $cell.Part
            Assert-Equal $cell.Expect $script:Calls "read-back calls with $($change.Reported.Trim())"
        }
    }
    # Control: the action read back as written installs, and status reads its cap.
    $script:Written, $script:Reported, $script:Registered = "", "", $old
    $script:Calls = New-Object System.Collections.Generic.List[string]
    $installed = (Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
        -LogPath "C:\l dir\l.log" -TaskName "stub") -join "`n"
    Assert-Contains $installed "Installed scheduled task 'stub'"
    Assert-Equal @("get", "export", "register", "get") $script:Calls "calls for a matching read-back"
    Assert-Contains (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 7) "Cap 80 GB (manual 7 GB)"
}

# A task runs its actions in turn, so a valid action after the written one is a
# different registration: install fails through the usual rollback, and a
# survivor or restored task is compared on every action.
Invoke-Case "an install whose read-back adds a valid later action fails and rolls back" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    $old = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout"' }) }
    function Get-SweepScheduledTask { $script:Calls.Add("get"); return $script:Registered }
    function Get-ScheduledTaskInfo { return $null }
    function Export-ScheduledTask { $script:Calls.Add("export"); return "<Task>old</Task>" }
    function Register-ScheduledTask {
        param($TaskName, $Action, $Trigger, $Settings, $Principal, $Description, $Xml, [switch]$Force)
        if ($Xml) {
            $script:Calls.Add("restore $Xml")
            $script:Registered = $old
            return
        }
        $script:Calls.Add("register")
        # The action as written, then a valid one asking for an 8 GB cap.
        $extra = [pscustomobject]@{ Execute = $Action.Execute; WorkingDirectory = $Action.WorkingDirectory
                                    Arguments = $Action.Arguments.Replace(" -MaxSizeGB 80 ", " -MaxSizeGB 8 ") }
        $script:Registered = [pscustomobject]@{ State = "Ready"; Actions = @($Action, $extra) }
    }
    function Unregister-ScheduledTask { $script:Calls.Add("unregister"); $script:Registered = $null }
    foreach ($cell in @(
        @{ Before = $old; Expect = @("get", "export", "register", "get", "get", "restore <Task>old</Task>", "get")
           Part = "The previous definition was restored. Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout." },
        @{ Before = $null; Expect = @("get", "register", "get", "get", "get", "unregister", "get")
           Part = "The new task was removed. Now registered: no task is registered." })) {
        $script:Registered = $cell.Before
        $script:Calls = New-Object System.Collections.Generic.List[string]
        $message = $null
        try {
            Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
                -LogPath "C:\l.log" -TaskName "stub" | Out-Null
        } catch {
            $message = $_.Exception.Message
        }
        if (-not $message) { throw "a read-back with a valid later action reported success" }
        Assert-Contains $message "failed: the task did not read back as written: later actions requested none, registered "
        Assert-Contains $message " -MaxSizeGB 8 -CargoPath "
        Assert-Contains $message $cell.Part
        Assert-Equal $cell.Expect $script:Calls "read-back calls with a valid later action"
    }

    # Status still describes such a task by its first action and names each later one.
    $script:Registered = $null
    $script:Calls = New-Object System.Collections.Generic.List[string]
    Register-ScheduledTask -Action ([pscustomobject]@{ Execute = "powershell.exe"; WorkingDirectory = "C:\w"
        Arguments = '-File "C:\w\scripts\windows-cargo-sweep.ps1" -MaxSizeGB 80 -LogPath "C:\l.log"' })
    $status = (Write-SweepScheduleStatus "stub") -join "`n"
    Assert-Contains $status "Runner:            C:\w\scripts\windows-cargo-sweep.ps1`nWorking directory: C:\w"
    Assert-Contains $status "Then runs:         powershell.exe -File ""C:\w\scripts\windows-cargo-sweep.ps1"" -MaxSizeGB 8 -LogPath ""C:\l.log"" in C:\w"
    Assert-Contains (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) " | Then runs powershell.exe -File "
}

Invoke-Case "a failed replacement compares every action when deciding and reporting a restore" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    . $script:ReplacementScheduler
    $script:DenyQuery, $script:RegisterAs = "", $null
    $first = $old.Actions[0]
    $extra = [pscustomobject]@{ Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout" -MaxSizeGB 8' }
    $twice = [pscustomobject]@{ State = "Ready"; Actions = @($first, $extra) }
    $then = ', then powershell.exe -File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout" -MaxSizeGB 8 in C:\old checkout'

    # The failed registration keeps the first action and appends another: not the previous task, so it is restored.
    $script:DropOnFailure, $script:LeaveOnFailure, $script:RestoreAs, $script:Registered = $false, $twice, $null, $old
    $script:Calls = New-Object System.Collections.Generic.List[string]
    $message = $null
    try {
        Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
            -LogPath "C:\l.log" -TaskName "stub" | Out-Null
    } catch {
        $message = $_.Exception.Message
    }
    if (-not $message) { throw "the failed replacement reported success" }
    Assert-Contains $message ("Installing the sweep schedule failed: Access is denied. The previous definition was restored. " +
                              "Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout.")
    Assert-Equal @("get", "export", "register", "get", "restore <Task>old</Task>", "get") $script:Calls

    # The previous task is removed, and the restore brings it back with another action: named, not restored.
    $script:DropOnFailure, $script:LeaveOnFailure, $script:RestoreAs, $script:Registered = $true, $null, $twice, $old
    $script:Calls = New-Object System.Collections.Generic.List[string]
    $message = $null
    try {
        Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
            -LogPath "C:\l.log" -TaskName "stub" | Out-Null
    } catch {
        $message = $_.Exception.Message
    }
    $script:RestoreAs = $null
    if (-not $message) { throw "the failed replacement reported success" }
    Assert-Contains $message ("Access is denied. The previous definition was registered again but reads back differently: " +
                              "later actions previously none, restored powershell.exe -File ")
    Assert-Contains $message ("Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout" +
                              "$then.")
    if ($message.Contains("was restored")) { throw "a restore with another action was reported restored: $message" }
    Assert-Equal @("get", "export", "register", "get", "restore <Task>old</Task>", "get") $script:Calls

    # Control: a survivor holding exactly the previous actions is left alone.
    $script:DropOnFailure, $script:LeaveOnFailure, $script:Registered = $false, $null, $twice
    $script:Calls = New-Object System.Collections.Generic.List[string]
    $message = $null
    try {
        Install-SweepSchedule -Source $f.Linked -MaxSizeGB 80 -CargoPath "C:\c.exe" -CargoSweepPath "C:\s.exe" `
            -LogPath "C:\l.log" -TaskName "stub" | Out-Null
    } catch {
        $message = $_.Exception.Message
    }
    Assert-Contains $message "Access is denied. Now registered: 'stub' runs C:\old checkout\scripts\windows-cargo-sweep.ps1 from C:\old checkout$then."
    Assert-Equal @("get", "export", "register", "get", "get") $script:Calls
}

Invoke-Case "status reads a legacy -RepoRoot task and names its missing runner" {
    param($Root)
    $directory = Join-Path $Root "old checkout"
    [void][System.IO.Directory]::CreateDirectory($directory)
    $runner = Join-Path $directory "scripts\windows-cargo-sweep.ps1"
    $log = Join-Path $Root "sweep log.txt"
    Write-Fixture $log "[2026-11-30T04:00:00] sweep start roots=x max=50GB`n[2026-11-30T04:00:01] sweep failed: x. Completed passes: none`n"
    $legacy = "-NoProfile -ExecutionPolicy Bypass -File `"$runner`" -Operation run -RepoRoot `"$directory`" -MaxSizeGB 50 " +
              "-CargoPath `"C:\c.exe`" -CargoSweepPath `"C:\s.exe`" -LogPath `"$log`""
    function Get-SweepScheduledTask {
        return [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
            Execute = "powershell.exe"; Arguments = $legacy; WorkingDirectory = $directory }) }
    }
    function Get-ScheduledTaskInfo {
        return [pscustomobject]@{ NextRunTime = [datetime]"2026-12-02T04:00:00"; LastRunTime = [datetime]"2026-12-01T04:00:00"
                                  LastTaskResult = 2147942402 }
    }
    $summary = Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80
    foreach ($part in @("Runner missing: $runner", "Legacy root $directory", "Cap 50 GB (manual 80 GB)",
                        "Last result 0x80070002", "Last logged failed 2026-11-30T04:00:01")) {
        Assert-Contains $summary $part
    }
    if ($summary.Contains("Directory missing")) { throw "the working directory exists: $summary" }
    $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
    Assert-Contains $status "Startup blocked: Runner missing: $runner"
    Assert-Contains $status "Legacy root:       $directory"
    Assert-Contains $status "--- last run ---"
}

Invoke-Case "status preview shows the task's last result and keeps the log as separately labeled history" {
    param($Root)
    $runner = Join-Path $Root "scripts\windows-cargo-sweep.ps1"
    Write-Fixture $runner ""
    $log = Join-Path $Root "logs\cargo-sweep.log"
    function Get-SweepScheduledTask {
        return [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{ Execute = "powershell.exe"; WorkingDirectory = $Root
            Arguments = "-NoProfile -File `"$runner`" -Operation run -RepositoryAnchor `"$Root`" -MaxSizeGB 80 -LogPath `"$log`"" }) }
    }
    $script:TaskResult = 0
    function Get-ScheduledTaskInfo {
        return [pscustomobject]@{ NextRunTime = [datetime]"2026-12-03T04:00:00"; LastRunTime = [datetime]"2026-12-02T04:00:00"
                                  LastTaskResult = $script:TaskResult }
    }
    $ran = ([datetime]"2026-12-02T04:00:00").ToString("yyyy-MM-dd'T'HH:mm:sszzz", [System.Globalization.CultureInfo]::InvariantCulture)
    $head = "Ready | Next $([datetime]'2026-12-03T04:00:00') | Last result success $ran"

    # No log: the task's success is the only record and is shown.
    Assert-Equal $head (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) "summary without a log"

    # An older deferral, in the UTF-16 Tee-Object writes, never stands in for the newer run.
    $older = "[2026-12-01T04:00:02.0000000+00:00] Sweep deferred because build processes are active: cargo. Completed passes: none`r`n"
    [void][System.IO.Directory]::CreateDirectory((Split-Path $log))
    [System.IO.File]::WriteAllText($log, $older, [System.Text.Encoding]::Unicode)
    Assert-Equal "$head | Last logged deferred 2026-12-01T04:00:02.0000000+00:00" `
        (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) "summary with an older deferral"

    # A line written during that run is shown too, under its own label and time.
    $during = "[2026-12-02T04:00:41.0000000$($ran.Substring(19))] sweep finished. Completed passes: 80 GB cap`r`n"
    [System.IO.File]::WriteAllText($log, $older + $during, [System.Text.Encoding]::Unicode)
    Assert-Equal "$head | Last logged finished 2026-12-02T04:00:41.0000000$($ran.Substring(19))" `
        (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) "summary with the run's own line"

    $script:TaskResult = 1
    Assert-Contains (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) "| Last result 0x00000001 $ran |"

    # Schedule-only status keeps its own rows and labels the log tail separately.
    $script:TaskResult = 0
    $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
    Assert-Contains $status "Last result:       success"
    Assert-Contains $status ("Last run:          {0}" -f [datetime]"2026-12-02T04:00:00")
    Assert-Contains $status "--- last run ---`n$($older.TrimEnd())`n$($during.TrimEnd())"
}

Invoke-Case "a relative -LogPath is read in the task's working directory, never where status runs" {
    param($Root)
    $primary = Join-Path $Root "primary"
    $inspecting = Join-Path $Root "inspecting"
    $job = Join-Path $primary "logs\sweep.log"
    $finished = "[2026-12-02T04:00:41.0000000+00:00] sweep finished. Completed passes: 80 GB cap"
    foreach ($log in @(@($job, $finished), @((Join-Path $inspecting "logs\sweep.log"),
            "[2026-12-02T04:00:42.0000000+00:00] Sweep deferred because build processes are active: cargo. Completed passes: none"))) {
        [void][System.IO.Directory]::CreateDirectory((Split-Path $log[0]))
        [System.IO.File]::WriteAllText($log[0], "$($log[1])`r`n", [System.Text.Encoding]::Unicode)
    }
    $runner = Join-Path $primary "scripts\windows-cargo-sweep.ps1"
    Write-Fixture $runner ""
    $script:RelativeTask = @{ Directory = $primary; LogPath = "logs\sweep.log"; Runner = $runner }
    function Get-SweepScheduledTask {
        return [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{ Execute = "powershell.exe"
            WorkingDirectory = $script:RelativeTask.Directory
            Arguments = "-NoProfile -File `"$($script:RelativeTask.Runner)`" -Operation run -MaxSizeGB 80 " +
                        "-LogPath `"$($script:RelativeTask.LogPath)`"" }) }
    }
    function Get-ScheduledTaskInfo {
        return [pscustomobject]@{ NextRunTime = [datetime]::MinValue; LastRunTime = [datetime]::MinValue; LastTaskResult = 0 }
    }
    # Status runs from another checkout, which holds a deferral at the same relative path.
    $location, $process = (Get-Location).Path, [Environment]::CurrentDirectory
    Set-Location -LiteralPath $inspecting
    [Environment]::CurrentDirectory = $inspecting
    try {
        foreach ($logPath in @("logs\sweep.log", $job)) {
            $script:RelativeTask.LogPath = $logPath
            Assert-Equal @($logPath, $job, $null) @((Get-SweepScheduleState "stub").LogPath,
                (Get-SweepScheduleState "stub").HistoryLog, (Get-SweepScheduleState "stub").HistoryUnknown) "log $logPath"
            Assert-Equal "Ready | Last result success | Last logged finished 2026-12-02T04:00:41.0000000+00:00" `
                (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) "summary for $logPath"
            $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
            Assert-Contains $status "Log:               $job"
            if (-not $status.EndsWith("--- last run ---`n$finished")) { throw "status tail for ${logPath}: $status" }
        }

        # Without a working directory the file is unknown: nothing is read, and Task Scheduler's result stays.
        $script:RelativeTask.Directory, $script:RelativeTask.LogPath = "", "logs\sweep.log"
        $unknown = "History unavailable: the log path is unknown: logs\sweep.log is relative and the task has no working directory"
        Assert-Equal "Ready | Last result success | $unknown" (Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80) "unknown summary"
        $status = (Write-SweepScheduleStatus -TaskName "stub" -LogPath (Join-Path $inspecting "logs\sweep.log")) -join "`n"
        Assert-Contains $status "Last result:       success"
        if (-not $status.EndsWith($unknown)) { throw "unknown status: $status" }
        foreach ($absent in @("Log:", "--- last run", "deferred", "finished")) {
            if ($status.Contains($absent)) { throw "unknown status shows ${absent}: $status" }
        }
    } finally {
        Set-Location -LiteralPath $location
        [Environment]::CurrentDirectory = $process
    }

    # A path rooted on the job's drive or naming another drive's current directory, and a UNC control.
    foreach ($cell in @(@("\logs\x.log", "C:\w", "C:\logs\x.log", $null), @("c:logs\x.log", "C:\w", "C:\w\logs\x.log", $null),
            @("D:logs\x.log", "C:\w", $null, "D:logs\x.log names the current directory of drive D:, which the task does not set"),
            @("\\srv\share\x.log", "", "\\srv\share\x.log", $null))) {
        $resolved = Resolve-SweepJobPath $cell[0] $cell[1]
        Assert-Equal @($cell[2], $cell[3]) @($resolved.Path, $resolved.Unknown) "resolve $($cell[0]) in $($cell[1])"
    }
}

Invoke-Case "install registers a relative -LogPath under the primary checkout" {
    param($Root)
    $f = New-InstallFixture $Root
    $script:StubTask = $null
    function Get-SweepScheduledTask { return $script:StubTask }
    function Get-ScheduledTaskInfo { return $null }
    function Register-ScheduledTask {
        param($TaskName, $Action, $Trigger, $Settings, $Principal, $Description, [switch]$Force)
        $script:StubTask = [pscustomobject]@{ State = "Ready"; Actions = @($Action) }
    }
    $location = (Get-Location).Path
    Set-Location -LiteralPath $f.Linked
    try {
        $installed = (Install-SweepSchedule -Source $f.Linked -MaxSizeGB 7 -CargoPath $script:Cargo `
            -CargoSweepPath $script:FakeSweep -LogPath "logs\sweep.log" -TaskName "stub") -join "`n"
    } finally {
        Set-Location -LiteralPath $location
    }
    $log = Join-Path $f.Primary "logs\sweep.log"
    Assert-Contains $installed "Log: $log"
    $state = Get-SweepScheduleState "stub"
    Assert-Equal @($log, $log, $null) @($state.LogPath, $state.HistoryLog, $state.HistoryUnknown) "registered log"
}

Invoke-Case "a locked history log leaves the preview, both status forms, and the public status complete" {
    param($Root)
    $f = New-PolicyFixture $Root
    $runner = Join-Path $script:Shipped "windows-cargo-sweep.ps1"
    $log = Join-Path $Root "logs\cargo-sweep.log"
    $arguments = "-NoProfile -File `"$runner`" -Operation run -RepositoryAnchor `"$Root`" -MaxSizeGB 80 -LogPath `"$log`""
    # Invoke-SweepPreview has its own $Root, so the stub keeps its values in script scope.
    $script:LockedLogTask = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{ Execute = "powershell.exe"
        WorkingDirectory = $Root; Arguments = $arguments }) }
    function Get-SweepScheduledTask { return $script:LockedLogTask }
    function Get-ScheduledTaskInfo {
        return [pscustomobject]@{ NextRunTime = [datetime]"2026-12-03T04:00:00"; LastRunTime = [datetime]"2026-12-02T04:00:00"
                                  LastTaskResult = 1 }
    }
    $ran = ([datetime]"2026-12-02T04:00:00").ToString("yyyy-MM-dd'T'HH:mm:sszzz", [System.Globalization.CultureInfo]::InvariantCulture)
    $head = "Ready | Next $([datetime]'2026-12-03T04:00:00') | Last result 0x00000001 $ran"
    [void][System.IO.Directory]::CreateDirectory((Split-Path $log))
    [System.IO.File]::WriteAllText($log, "[2026-12-01T04:00:02.0000000+00:00] sweep finished. Completed passes: none`r`n",
        [System.Text.Encoding]::Unicode)

    # Controls with a readable log.
    Assert-Equal "$head | Last logged finished 2026-12-01T04:00:02.0000000+00:00" (Get-SweepScheduleSummary -TaskName "stub")
    $control = @(Invoke-SweepPreview -Anchor $f.Linked -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep -IncludeSchedule)
    $controlExit = $script:SweepExitCode
    Assert-Equal 0 $controlExit "control preview exit"

    $lock = [System.IO.File]::Open($log, "Open", "ReadWrite", "None")
    try {
        $problem = "History unavailable: could not read ${log}: "
        $summary = Get-SweepScheduleSummary -TaskName "stub"
        if (-not $summary.StartsWith("$head | $problem")) { throw "summary lost the task's result or the located problem: $summary" }
        Assert-Contains $summary "being used by another process"

        $preview = @(Invoke-SweepPreview -Anchor $f.Linked -CargoPath $script:Cargo -CargoSweepPath $script:FakeSweep -IncludeSchedule)
        Assert-Equal $controlExit $script:SweepExitCode "preview exit with a locked log"
        Assert-Equal $control.Count $preview.Count "preview lines"
        Assert-Contains ($preview -join "`n") "Schedule: $head | $problem"
        Assert-Contains $preview[-1] "Estimated from Cargo artifact sizes."

        $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
        Assert-Contains $status "Last result:       0x00000001"
        Assert-Contains $status "Log:               $log"
        Assert-Contains $status "`n$problem"
        if ($status.Contains("--- last run ---")) { throw "a tail was printed for an unreadable log:`n$status" }

        # The public entry, with Task Scheduler's CIM query answered by the same task.
        $quote = { param($Text) "'" + ($Text -replace "'", "''") + "'" }
        $shim = Join-Path $Root "status-shim.ps1"
        [System.IO.File]::WriteAllText($shim, @"
function global:Import-Module {}
function global:Get-CimInstance { [pscustomobject]@{ State = 'Ready'; Actions = @([pscustomobject]@{ Execute = 'powershell.exe'
    WorkingDirectory = $(& $quote $Root); Arguments = $(& $quote $arguments) }) } }
function global:Get-ScheduledTaskInfo { [pscustomobject]@{ NextRunTime = [datetime]'2026-12-03T04:00:00'
    LastRunTime = [datetime]'2026-12-02T04:00:00'; LastTaskResult = 1 } }
& $(& $quote $runner) -Operation status
exit `$LASTEXITCODE
"@)
        $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
        $public = Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList @(
            "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", $shim)
        $text = [System.Text.Encoding]::UTF8.GetString($public.Stdout)
        Assert-Equal 0 $public.ExitCode ($text + $public.Stderr)
        Assert-Contains $text "Last result:       0x00000001"
        Assert-Contains $text $problem
    } finally {
        $lock.Dispose()
    }
}

Invoke-Case "a scheduled run that cannot append its log still sweeps and exits nonzero" {
    param($Root)
    $f = New-PolicyFixture $Root
    $log = Join-Path $Root "logs\sweep.log"
    [void][System.IO.Directory]::CreateDirectory((Split-Path $log))
    [System.IO.File]::WriteAllText($log, "")
    $lock = [System.IO.File]::Open($log, "Open", "ReadWrite", "None")
    try {
        $run = Invoke-PublicSweep $f $Root @()
    } finally {
        $lock.Dispose()
    }
    $text = [System.Text.Encoding]::UTF8.GetString($run.Stdout)
    Assert-Equal 1 $run.ExitCode ($text + $run.Stderr)
    Assert-Contains $text "sweep: history unavailable: could not append to ${log}: "
    Assert-Contains $text "sweep finished"
    Assert-Equal @("sweep|--maxsize|80GB|$($f.Linked)>$($f.Linked)>$(Join-Path $f.Linked 'target')") (Get-FakeCalls)
    Assert-Equal 0 ([System.IO.FileInfo]$log).Length "log length"
}

Invoke-Case "a scheduled run whose log refuses writes after opening still sweeps and exits nonzero" {
    param($Root)
    $f = New-PolicyFixture $Root
    $log = Join-Path $Root "logs\sweep.log"
    [void][System.IO.Directory]::CreateDirectory((Split-Path $log))
    [System.IO.File]::WriteAllText($log, "")
    # The runner's open succeeds beside this handle; every write then falls in
    # the locked range and fails, as one to a full volume does.
    $holder = [System.IO.File]::Open($log, "Open", "ReadWrite", "ReadWrite")
    try {
        $holder.Lock(0, 1TB)
        $run = Invoke-PublicSweep $f $Root @()
    } finally {
        $holder.Dispose()
    }
    $text = [System.Text.Encoding]::UTF8.GetString($run.Stdout)
    Assert-Equal 1 $run.ExitCode ($text + $run.Stderr)
    Assert-Contains $text "sweep finished"
    Assert-Contains $text "sweep: history unavailable: could not write to ${log}: "
    Assert-Contains $text "locked a portion of the file"
    Assert-Equal @("sweep|--maxsize|80GB|$($f.Linked)>$($f.Linked)>$(Join-Path $f.Linked 'target')") (Get-FakeCalls)
    Assert-Equal $false (Test-Path (Join-Path $f.Linked "target\stale.bin")) "the linked checkout's stale artifact"
    Assert-Equal 0 ([System.IO.FileInfo]$log).Length "log length"
}

Invoke-Case "a directory at the registered log path is reported by both status forms" {
    param($Root)
    $runner = Join-Path $Root "scripts\windows-cargo-sweep.ps1"
    Write-Fixture $runner ""
    $log = Join-Path $Root "logs\cargo-sweep.log"
    function Get-SweepScheduledTask {
        return [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{ Execute = "powershell.exe"; WorkingDirectory = $Root
            Arguments = "-NoProfile -File `"$runner`" -Operation run -RepositoryAnchor `"$Root`" -MaxSizeGB 80 -LogPath `"$log`"" }) }
    }
    function Get-ScheduledTaskInfo {
        return [pscustomobject]@{ NextRunTime = [datetime]"2026-12-03T04:00:00"; LastRunTime = [datetime]"2026-12-02T04:00:00"
                                  LastTaskResult = 1 }
    }
    $ran = ([datetime]"2026-12-02T04:00:00").ToString("yyyy-MM-dd'T'HH:mm:sszzz", [System.Globalization.CultureInfo]::InvariantCulture)
    $head = "Ready | Next $([datetime]'2026-12-03T04:00:00') | Last result 0x00000001 $ran"
    $problem = "History unavailable: could not read ${log}: the path is a directory, not a log file"

    # Control: nothing at the path is no history, and no problem.
    Assert-Equal $head (Get-SweepScheduleSummary -TaskName "stub") "summary without a log"
    $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
    if ($status.Contains("History unavailable") -or $status.Contains("--- last run ---")) { throw "an absent log was reported:`n$status" }

    [void][System.IO.Directory]::CreateDirectory($log)
    Assert-Equal "$head | $problem" (Get-SweepScheduleSummary -TaskName "stub") "summary with a directory log"
    $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
    Assert-Contains $status "Last result:       0x00000001"
    Assert-Contains $status "Log:               $log"
    Assert-Contains $status "`n$problem"
    if ($status.Contains("--- last run ---")) { throw "a tail was printed for a directory log:`n$status" }
}

# Run a command line with $InputText on stdin, as sshd does for a login shell.
function Invoke-WithInput([string]$FilePath, [string]$Arguments, [string]$InputText, [hashtable]$Environment) {
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = $FilePath
    $start.Arguments = $Arguments
    $start.WorkingDirectory = $env:SystemRoot
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($name in $Environment.Keys) {
        $start.EnvironmentVariables[$name] = [string]$Environment[$name]
    }
    $process = [System.Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.StandardInput.Write($InputText)
        $process.StandardInput.Close()
        $process.WaitForExit()
        return [pscustomobject]@{ ExitCode = $process.ExitCode; Output = $stdout.Result + $stderr.Result }
    } finally {
        $process.Dispose()
    }
}

# What the remote loader cases share: the loader command as sweep-host.sh sends
# it, checked against cmd.exe's line limit, and a fallback checkout that predates
# the shipped helpers (only its entry file exists). A bundle carries this
# version's scripts; staging is the loader's TEMP, which it must leave empty.
function New-LoaderFixture([string]$Root) {
    $files = @{}
    foreach ($name in $script:ShippedScripts) {
        $files[$name] = [Convert]::ToBase64String([System.IO.File]::ReadAllBytes((Join-Path $script:Shipped $name)))
    }
    $loader = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes(
        [System.IO.File]::ReadAllText((Join-Path $script:Shipped "windows-sweep-remote.ps1"))))
    $command = "powershell.exe -NoProfile -NonInteractive -OutputFormat Text -ExecutionPolicy Bypass -EncodedCommand $loader"
    if ($command.Length -ge 8191) { throw "the loader command is $($command.Length) characters" }

    $coding = Join-Path $Root "coding dir"
    $checkout = Join-Path $coding "rusty-biscuit"
    [void][System.IO.Directory]::CreateDirectory($checkout)
    Invoke-FixtureGit $checkout init -q
    New-Crate $checkout "fallback"
    $oldEntry = Join-Path $checkout "scripts\windows-cargo-sweep.ps1"
    Write-Fixture $oldEntry "throw 'the destination copy must not run'`n"
    Invoke-FixtureGit $checkout add -A
    Invoke-FixtureGit $checkout commit -q -m fallback
    Write-Fixture (Join-Path $checkout "target\stale.bin") "artifact"
    $env:SWEEP_FAKE_LOG = Join-Path $Root "invocations.log"
    Write-Fixture $env:SWEEP_FAKE_LOG ""

    $fakeProfile = Join-Path $Root "profile"
    Write-Fixture (Join-Path $fakeProfile ".cargo\bin\placeholder") ""
    Copy-Item -LiteralPath $script:FakeSweep -Destination (Join-Path $fakeProfile ".cargo\bin\cargo-sweep.exe")
    $staging = Join-Path $Root "staging"
    [void][System.IO.Directory]::CreateDirectory($staging)
    return [pscustomobject]@{
        Command = $command; Checkout = $checkout; OldEntry = $oldEntry; Staging = $staging
        Files = $files
        Environment = @{
            CODING_DIR = $coding; TEMP = $staging; TMP = $staging; USERPROFILE = $fakeProfile
            LOCALAPPDATA = (Join-Path $Root "appdata")
            CARGO_HOME = $(if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" })
            RUSTUP_HOME = $(if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE ".rustup" })
        }
    }
}

function New-LoaderBundle($Fixture, [string]$Operation) {
    $json = ConvertTo-Json -Compress -Depth 3 -InputObject @{
        operation = $Operation; style = "plain"; clone = "x--y/rusty-biscuit"; files = $Fixture.Files }
    return [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($json))
}

$script:LoaderPowerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
$script:LoaderCmd = Join-Path $env:SystemRoot "System32\cmd.exe"

Invoke-Case "the remote loader previews an older checkout with the shipped policy through PowerShell" {
    param($Root)
    $l = New-LoaderFixture $Root
    $status = Invoke-WithInput $script:LoaderPowerShell "-NoProfile -c $(ConvertTo-SweepArgument $l.Command)" `
        (New-LoaderBundle $l "status") $l.Environment
    Assert-Equal 0 $status.ExitCode $status.Output
    Assert-Contains $status.Output "Sweep preview:"
    Assert-Contains $status.Output "  $($l.Checkout) (primary)"
    Assert-Equal @("sweep|--dry-run|--maxsize|80GB|$($l.Checkout)>$($l.Checkout)>$(Join-Path $l.Checkout 'target')") `
        (Get-FakeCalls) "status calls"
    Assert-Equal $true (Test-Path (Join-Path $l.Checkout "target\stale.bin"))
    Assert-Equal 0 @(Get-ChildItem -LiteralPath $l.Staging -Force).Count "staging after status"
}

Invoke-Case "the remote loader cleans an older checkout with the shipped policy through cmd" {
    param($Root)
    $l = New-LoaderFixture $Root
    $run = Invoke-WithInput $script:LoaderCmd "/d /c $($l.Command)" (New-LoaderBundle $l "run") $l.Environment
    Assert-Equal 0 $run.ExitCode $run.Output
    Assert-Contains $run.Output "Sweeping $($l.Checkout)"
    Assert-Equal @("sweep|--maxsize|80GB|$($l.Checkout)>$($l.Checkout)>$(Join-Path $l.Checkout 'target')") (Get-FakeCalls) "run calls"
    Assert-Equal $false (Test-Path (Join-Path $l.Checkout "target\stale.bin"))
    Assert-Equal "throw 'the destination copy must not run'`n" ([System.IO.File]::ReadAllText($l.OldEntry)) "fallback checkout untouched"
    Assert-Equal 0 @(Get-ChildItem -LiteralPath $l.Staging -Force).Count "staging after run"
}

Invoke-Case "the remote loader through cmd propagates a failed discovery and still removes its staging" {
    param($Root)
    $l = New-LoaderFixture $Root
    # A checkout that is not a repository fails discovery.
    Remove-Fixture (Join-Path $l.Checkout ".git")
    $failed = Invoke-WithInput $script:LoaderCmd "/d /c $($l.Command)" (New-LoaderBundle $l "run") $l.Environment
    Assert-Equal 1 $failed.ExitCode $failed.Output
    Assert-Contains $failed.Output "Nothing was cleaned."
    Assert-Equal @() @(Get-FakeCalls) "cargo-sweep calls"
    Assert-Equal 0 @(Get-ChildItem -LiteralPath $l.Staging -Force).Count "staging after failure"
}

Invoke-Case "task actions with missing or empty fields read as registered with a named blocker" {
    param($Root)
    $runner = Join-Path $Root "scripts\windows-cargo-sweep.ps1"
    Write-Fixture $runner ""
    $script:FixtureTask = $null
    function Get-SweepScheduledTask { return $script:FixtureTask }
    function Get-ScheduledTaskInfo { return $null }
    Assert-Equal $null (Get-SweepScheduleState "stub") "no registration"
    Assert-Equal "Not installed" (Get-SweepScheduleSummary -TaskName "stub")

    $control = "-NoProfile -File `"$runner`" -Operation run -RepositoryAnchor `"$Root`" -MaxSizeGB 80"
    function Assert-TaskShape($Actions, [string[]]$Blockers, $Runner, [switch]$Absent) {
        $script:FixtureTask = if ($Absent) { [pscustomobject]@{ State = "Ready" } } else {
            [pscustomobject]@{ State = "Ready"; Actions = $Actions } }
        $state = Get-SweepScheduleState "stub"
        if (-not $state) { throw "a registered task read as not installed" }
        Assert-Equal @($Blockers) @($state.Blockers) "blockers"
        Assert-Equal $Runner $state.Runner "runner"
        $summary = Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80
        if ($summary -notmatch '^Ready( \||$)') { throw "the registration was not kept: $summary" }
        foreach ($blocker in $Blockers) { Assert-Contains $summary $blocker }
        $status = (Write-SweepScheduleStatus -TaskName "stub") -join "`n"
        foreach ($blocker in $Blockers) { Assert-Contains $status "Startup blocked: $blocker" }
    }
    function New-Action($Arguments, $Directory = $Root, $Execute = "powershell.exe") {
        return [pscustomobject]@{ Execute = $Execute; Arguments = $Arguments; WorkingDirectory = $Directory }
    }
    Assert-TaskShape @(New-Action $control) @() $runner
    Assert-TaskShape @() @("No action is registered") $null
    # The action collection is validated whole before its first element is used. Absent and null
    # are not an empty collection, and a valid action never vouches for a malformed later one.
    Assert-TaskShape $null @("Action unknown: Actions is null") $null
    Assert-TaskShape $null @("Action unknown: the task reports no Actions") $null -Absent
    Assert-TaskShape 5 @("Action unknown: Actions is not a collection (Int32)") $null
    Assert-TaskShape "x" @("Action unknown: Actions is not a collection (String)") $null
    Assert-TaskShape (New-Action $control) @("Action unknown: Actions is not a collection (PSCustomObject)") $null
    Assert-TaskShape @($null, 5) @("Action unknown: Actions[0] is null") $null
    Assert-TaskShape @(5, "x") @("Action unknown: Actions[0] is not a program action") $null
    Assert-TaskShape @((New-Action $control), $null) @("Action unknown: Actions[1] is null") $null
    Assert-TaskShape @((New-Action $control), 5) @("Action unknown: Actions[1] is not a program action") $null
    Assert-TaskShape @((New-Action $control), [pscustomobject]@{ ClassId = "x" }) `
        @("Action unknown: Actions[1] is not a program action") $null
    # PowerShell refuses a repeated parameter, so neither value is the one the task runs with.
    Assert-TaskShape @(New-Action "$control -MaxSizeGB 8") @("Action unknown: Actions[0].Arguments repeats -MaxSizeGB") $null
    $script:FixtureTask = [pscustomobject]@{ State = "Ready"; Actions = @((New-Action $control), $null) }
    Assert-Equal "'stub' is registered; Action unknown: Actions[1] is null" (Get-SweepRegisteredText "stub")
    Assert-TaskShape @(New-Action $null) @("Runner unknown: powershell.exe ") $null
    Assert-TaskShape @(New-Action "") @("Runner unknown: powershell.exe ") $null
    Assert-TaskShape @(New-Action "-NoProfile -File") @("Runner unknown: powershell.exe -NoProfile -File") $null
    $gone = Join-Path $Root "gone"
    Assert-TaskShape @(New-Action $control $gone) @("Directory missing: $gone") $runner

    # The program Task Scheduler starts is checked on its own; each cell edits only Execute.
    $installed = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $removed = Join-Path $Root "removed PowerShell\powershell.exe"
    $empty = "Launcher unknown: the action's Execute field is empty"
    Assert-TaskShape @(New-Action $control -Execute $installed) @() $runner
    Assert-TaskShape @(New-Action $control -Execute "`"$installed`"") @() $runner
    Assert-TaskShape @(New-Action $control -Execute "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe") @() $runner
    Assert-TaskShape @(New-Action $control -Execute $removed) @("Launcher missing: $removed") $runner
    Assert-TaskShape @(New-Action $control -Execute "") @($empty) $runner
    Assert-TaskShape @(New-Action $control -Execute "  ") @($empty) $runner
    Assert-TaskShape @(New-Action $control -Execute $null) @($empty) $runner
    Assert-TaskShape @(New-Action $control -Execute "C:\a|b.exe") @("Launcher unknown: C:\a|b.exe is not a valid path") $runner
    # The runner and directory checks stay independent of the launcher's.
    Assert-TaskShape @(New-Action $control $gone -Execute $removed) @("Launcher missing: $removed", "Directory missing: $gone") $runner
    $noRunner = Join-Path $Root "no runner.ps1"
    Assert-TaskShape @(New-Action "-File `"$noRunner`"" -Execute $null) @($empty, "Runner missing: $noRunner") $noRunner

    # Only "not found" means not installed; any other query failure is shown, not hidden.
    function Get-SweepScheduledTask {
        Write-Error -Message "Access is denied." -Category PermissionDenied -ErrorAction Stop
    }
    Assert-Equal "Unknown | Registration unreadable: Access is denied." (Get-SweepScheduleSummary -TaskName "stub")
    $refused = $null
    try { Get-SweepScheduleState "stub" | Out-Null } catch { $refused = $_.Exception.Message }
    Assert-Equal "Access is denied." $refused "state query failure"
}

# A native stand-in for powershell.exe that records the arguments it receives, one per line.
$script:FakePowerShell = Join-Path $script:FakeHome "native\powershell.exe"
[void][System.IO.Directory]::CreateDirectory((Split-Path $script:FakePowerShell))
Add-Type -OutputType ConsoleApplication -OutputAssembly $script:FakePowerShell -TypeDefinition @'
using System;
using System.IO;
public static class FakePowerShell {
    public static int Main(string[] args) {
        File.WriteAllLines(Environment.GetEnvironmentVariable("FIXTURE_NATIVE_LOG"), args);
        string code = Environment.GetEnvironmentVariable("FIXTURE_PS_EXIT");
        return string.IsNullOrEmpty(code) ? 0 : int.Parse(code);
    }
}
'@

Invoke-Case "storage preflight from Git Bash reclaims only the building checkout with native arguments" {
    param($Root)
    $bash = Join-Path (Split-Path (Split-Path (Get-SweepGitPath))) "bin\bash.exe"
    if (-not (Test-Path -LiteralPath $bash -PathType Leaf)) { throw "Git Bash not found at $bash" }
    $f = New-ScopeFixture $Root
    $stubs = Join-Path $Root "stubs"
    [void][System.IO.Directory]::CreateDirectory($stubs)
    Copy-Item -LiteralPath $script:FakePowerShell -Destination (Join-Path $stubs "powershell.exe")
    # Shell stubs are joined with LF so a CRLF checkout of this file cannot break them.
    $scripts = @{
        "uname" = @('echo MINGW64_NT-10.0-26100')
        "cargo" = @('echo "{}"')
        "jq" = @('cat > /dev/null', 'printf "%s\n" "$FIXTURE_TARGET"')
        # No WSL distribution is reported, so the failure path never reaches wsl.exe.
        "reg.exe" = @('exit 0')
        "df" = @('state="$(cygpath -u "$FIXTURE")/df-calls"', 'n=$(cat "$state" 2>/dev/null || echo 0)',
                 'echo $((n + 1)) > "$state"', 'set -- $FIXTURE_FREE; shift "$n" 2>/dev/null || true',
                 'echo "Filesystem 1024-blocks Used Available Capacity Mounted"', 'echo "C: 100000000 1000 ${1:-0} 1% /c"')
    }
    foreach ($name in $scripts.Keys) {
        Write-Fixture (Join-Path $stubs $name) ((@("#!/bin/bash") + $scripts[$name]) -join "`n")
    }
    $native = Join-Path $Root "native.txt"
    $command = 'PATH="$(cygpath -u "$FIXTURE_STUBS"):$PATH"; exec bash "$(cygpath -u "$FIXTURE_SCRIPT")"'
    function Invoke-Preflight([string]$Free, [string]$Exit) {
        Remove-Item -LiteralPath (Join-Path $Root "df-calls"), $native -ErrorAction SilentlyContinue
        return Invoke-SweepProcess -FilePath $bash -WorkingDirectory (Join-Path $f.Linked "src") `
            -ArgumentList @("--noprofile", "--norc", "-c", $command) -Environment @{
                FIXTURE = $Root; FIXTURE_STUBS = $stubs; FIXTURE_SCRIPT = (Join-Path $PSScriptRoot "storage-preflight.sh")
                FIXTURE_TARGET = (Join-Path $f.Linked "target"); FIXTURE_FREE = $Free; FIXTURE_PS_EXIT = $Exit
                FIXTURE_NATIVE_LOG = $native; BISCUIT_BUILD_SWEEP_MAX_GB = "25" }
    }

    $restored = Invoke-Preflight "1024 62914560" ""
    Assert-Equal 0 $restored.ExitCode $restored.Stderr
    Assert-Contains $restored.Stderr "Cargo storage preflight restored 60.0 GiB free (required: 50 GiB)."
    $arguments = @([System.IO.File]::ReadAllLines($native))
    Assert-Equal @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "-Operation", "run", "-RepoRoot", "-MaxSizeGB", "25") `
        @($arguments[0..3] + $arguments[5..7] + $arguments[9..10]) "native arguments"
    Assert-Equal 11 $arguments.Count "native argument count"
    Assert-Equal ([RustyBiscuit.Sweep.Native]::Identify((Join-Path $PSScriptRoot "windows-cargo-sweep.ps1")).Path) `
        ([RustyBiscuit.Sweep.Native]::Identify($arguments[4]).Path) "-File"
    Assert-Equal $f.Linked ([RustyBiscuit.Sweep.Native]::Identify($arguments[8]).Path) "-RepoRoot"

    $failed = Invoke-Preflight "1024 1024" "3"
    Assert-Equal 1 $failed.ExitCode $failed.Stderr
    Assert-Contains $failed.Stderr "Automatic Cargo artifact reclaim failed with exit 3."
    Assert-Contains $failed.Stderr "Cargo storage preflight failed."
}

Remove-Fixture $script:FakeHome
Remove-Fixture $script:ScopeTemplate
Remove-Fixture $script:OutDirTemplate
Remove-Fixture $script:Shipped
Remove-Item Env:\SWEEP_FAKE_LOG -ErrorAction SilentlyContinue

Write-Output ""
Write-Output "windows-sweep: $script:Passed passed, $($script:Failures.Count) failed, $($script:Skips.Count) assertion(s) skipped"
foreach ($skip in $script:Skips) {
    Write-Output "skipped: $skip"
}
foreach ($failure in $script:Failures) {
    Write-Output "--- $failure"
}
if ($script:Failures.Count -gt 0) {
    exit 1
}
exit 0
