# Regression checks for the native Windows sweep scripts.
#
# Run with: powershell.exe -NoProfile -NonInteractive -File scripts/test-sweep-windows.ps1
# Exits nonzero when any case fails. Uses real Git and Cargo against
# temporary repositories; nothing outside the temporary directory changes.

$ErrorActionPreference = "Stop"
Set-StrictMode -Version 2.0
. (Join-Path $PSScriptRoot "windows-sweep-scope.ps1")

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

function Invoke-Case([string]$Name, [scriptblock]$Body) {
    $scratch = Join-Path ([System.IO.Path]::GetTempPath()) ("sweep-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    [void][System.IO.Directory]::CreateDirectory($scratch)
    try {
        & $Body ([RustyBiscuit.Sweep.Native]::Identify($scratch).Path)
        $script:Passed++
        Write-Output "ok   $Name"
    } catch {
        $script:Failures.Add("$Name`n  $($_.Exception.Message)`n$($_.ScriptStackTrace)")
        Write-Output "FAIL $Name"
    } finally {
        Remove-Fixture $scratch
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
# independent clone.
function New-ScopeFixture([string]$Root) {
    $fixture = [pscustomobject]@{
        Root = $Root
        Primary = Join-Path $Root "repo"
        Linked = Join-Path $Root "linked one"
        Locked = Join-Path $Root "locked two"
        Clone = Join-Path $Root "repo\vendor\clone"
    }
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

$script:Cargo = (Get-Command cargo.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source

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
        Assert-Equal @() @($scope.Issues | ForEach-Object { "$($_.Location): $($_.Detail)" }) "issues from $launch"
        $results += ConvertTo-Json -Compress -Depth 4 -InputObject @(
            @($selection.Roots | ForEach-Object { $_.Resolved }),
            @($scope.Targets | ForEach-Object { $_.Path + "|" + (@($_.Users | ForEach-Object { $_.Path }) -join ",") }),
            @($selection.Skipped | ForEach-Object { $_.Reason }))
    }
    Assert-Equal $results[0] $results[1] "launch from linked"
    Assert-Equal $results[0] $results[2] "launch from locked"
    $selection = Get-SweepSelection -Anchor $f.Linked
    Assert-Equal @($f.Primary, $f.Linked, $f.Locked) @($selection.Roots | ForEach-Object { $_.Resolved })
    Assert-Equal @("primary|False|False", "linked|False|False", "linked|True|True") `
        @($selection.Roots | ForEach-Object { "$($_.Origin)|$($_.Locked)|$($_.Detached)" })
    Assert-Equal @("prunable") @($selection.Skipped | ForEach-Object { $_.Reason })
    $scope = Get-SweepTargets -Selection $selection -CargoPath $script:Cargo
    Assert-Equal @((Join-Path $f.Primary "target"), (Join-Path $f.Linked "target"), (Join-Path $f.Locked "target")) `
        @($scope.Targets | ForEach-Object { $_.Path })
    Assert-Equal @($false, $false, $false) @($scope.Targets | ForEach-Object { $_.Present })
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
