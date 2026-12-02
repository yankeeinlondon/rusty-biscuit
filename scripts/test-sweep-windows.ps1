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

# A stand-in for cargo-sweep that records each invocation and answers from
# marker files in the target it is given: `fake-error` logs an error but exits
# zero, as cargo-sweep 0.8.0 can; `stale.bin` is removed by a real run.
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
}

Invoke-Case "the public script limits -RepoRoot runs and writes no log for a dry run" {
    param($Root)
    $f = New-PolicyFixture $Root
    $entry = Join-Path $PSScriptRoot "windows-cargo-sweep.ps1"
    $log = Join-Path $Root "logs\sweep.log"
    $common = @("-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", $entry, "-RepoRoot", $f.Linked,
                "-CargoPath", $script:Cargo, "-CargoSweepPath", $script:FakeSweep, "-LogPath", $log)
    $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $dry = Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList ($common + @("-DryRun"))
    Assert-Equal 0 $dry.ExitCode ([System.Text.Encoding]::UTF8.GetString($dry.Stdout) + $dry.Stderr)
    Assert-Equal $false (Test-Path (Join-Path $Root "logs")) "dry run log directory"
    Assert-Equal @("sweep|--dry-run|--maxsize|80GB|$($f.Linked)>$($f.Linked)>$(Join-Path $f.Linked 'target')") (Get-FakeCalls)

    Clear-FakeCalls
    Write-Fixture (Join-Path $f.Linked "target\fake-error") ""
    $run = Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList ($common + @("-MaxSizeGB", "7"))
    Assert-Equal 1 $run.ExitCode "partial failure exit"
    Assert-Equal @("sweep|--maxsize|7GB|$($f.Linked)>$($f.Linked)>$(Join-Path $f.Linked 'target')") (Get-FakeCalls)
    $logged = [System.IO.File]::ReadAllText($log)
    Assert-Contains $logged "sweep start roots=$($f.Linked) max=7GB"
    Assert-Contains $logged "sweep failed: Cargo size cap (7 GB) on $(Join-Path $f.Linked 'target')"
    Assert-Equal $true (Test-Path (Join-Path $f.Primary "target\stale.bin")) "primary untouched"
}

Invoke-Case "the status preview covers every worktree of its anchor and adds the schedule" {
    param($Root)
    $f = New-PolicyFixture $Root
    $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $result = Invoke-SweepProcess -FilePath $powerShell -WorkingDirectory $Root -ArgumentList @(
        "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", (Join-Path $PSScriptRoot "windows-sweep-preview.ps1"),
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
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $Checkout "scripts\$name")
    }
}

Invoke-Case "install from a linked worktree anchors a durable task at the primary" {
    param($Root)
    $base = Join-Path $Root "sched root"
    [void][System.IO.Directory]::CreateDirectory($base)
    $f = New-PolicyFixture $base
    Copy-SweepScripts $f.Primary
    $task = "RustyBiscuit-CargoSweep-Test-" + [guid]::NewGuid().ToString("N").Substring(0, 8)
    $log = Join-Path $Root "task logs\cargo-sweep.log"
    try {
        $installed = (Install-SweepSchedule -Source $f.Linked -MaxSizeGB 7 -CargoPath $script:Cargo `
            -CargoSweepPath $script:FakeSweep -LogPath $log -TaskName $task) -join "`n"
        $runner = Join-Path $f.Primary "scripts\windows-cargo-sweep.ps1"
        Assert-Contains $installed "Runner: $runner"
        $state = Get-SweepScheduleState $task
        Assert-Equal @($runner, $f.Primary, $f.Primary, $null, "7", $script:Cargo, $script:FakeSweep, $log, 0) @(
            $state.Runner, $state.WorkingDirectory, $state.RepositoryAnchor, $state.RepoRoot, $state.MaxSizeGB,
            $state.CargoPath, $state.CargoSweepPath, $state.LogPath, $state.Blockers.Count) "registered action"
        Assert-Contains (Get-SweepScheduleSummary $task -MaxSizeGB 80) "Cap 7 GB (manual 80 GB)"

        # The installing worktree goes away and another arrives: the registered
        # action still starts and covers the new worktree without a reinstall.
        Invoke-FixtureGit $f.Primary worktree remove --force $f.Linked
        $added = Join-Path $base "added three"
        Invoke-FixtureGit $f.Primary worktree add -q -b three $added
        Write-Fixture (Join-Path $added "target\stale.bin") "artifact"
        $run = Invoke-SweepProcess -FilePath $state.Execute -ArgumentList $state.Arguments -WorkingDirectory $state.WorkingDirectory
        Assert-Equal 0 $run.ExitCode ([System.Text.Encoding]::UTF8.GetString($run.Stdout) + $run.Stderr)
        Assert-Equal @("sweep|--maxsize|7GB|$($f.Primary)>$($f.Primary)>$(Join-Path $f.Primary 'target')",
                       "sweep|--maxsize|7GB|$added>$added>$(Join-Path $added 'target')") (Get-FakeCalls) "scheduled run"
        Assert-Equal $false (Test-Path (Join-Path $added "target\stale.bin"))
        Assert-Contains (Get-SweepScheduleSummary $task -MaxSizeGB 7) "Last logged finished"

        Assert-Equal "Removed scheduled task '$task'." ((Uninstall-SweepSchedule $task) -join "`n")
        Assert-Equal $null (Get-SweepScheduleState $task)
        Assert-Contains ((Uninstall-SweepSchedule $task) -join "`n") "is not installed; nothing to remove"
    } finally {
        Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
    }
}

Invoke-Case "install refuses an outdated primary before any scheduler command" {
    param($Root)
    $f = New-ScopeFixture $Root
    Write-Fixture (Join-Path $f.Primary "scripts\windows-cargo-sweep.ps1") "# an older runner`n"
    $script:SchedulerCalls = New-Object System.Collections.Generic.List[string]
    function Get-ScheduledTask { $script:SchedulerCalls.Add("Get-ScheduledTask") }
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

Invoke-Case "a failed replacement restores the previous task and names what is registered" {
    param($Root)
    $f = New-ScopeFixture $Root
    Copy-SweepScripts $f.Primary
    $old = [pscustomobject]@{ State = "Ready"; Actions = @([pscustomobject]@{
        Execute = "powershell.exe"; WorkingDirectory = "C:\old checkout"
        Arguments = '-File "C:\old checkout\scripts\windows-cargo-sweep.ps1" -RepoRoot "C:\old checkout"' }) }
    function Get-ScheduledTask { $script:Calls.Add("get"); return $script:Registered }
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
        if ($script:DropOnFailure) { $script:Registered = $null }
        throw "Access is denied."
    }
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
            Assert-Equal @("get", "export", "register", "get") $script:Calls
        }
    }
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
    function Get-ScheduledTask {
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

Invoke-Case "the remote loader runs the shipped policy on an older checkout through PowerShell and cmd" {
    param($Root)
    $files = @{}
    foreach ($name in $script:ShippedScripts) {
        $files[$name] = [Convert]::ToBase64String([System.IO.File]::ReadAllBytes((Join-Path $PSScriptRoot $name)))
    }
    function New-Bundle([string]$Operation) {
        $json = ConvertTo-Json -Compress -Depth 3 -InputObject @{ operation = $Operation; style = "plain"; clone = "x--y/rusty-biscuit"; files = $files }
        return [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($json))
    }
    $loader = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes(
        [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "windows-sweep-remote.ps1"))))
    $command = "powershell.exe -NoProfile -NonInteractive -OutputFormat Text -ExecutionPolicy Bypass -EncodedCommand $loader"
    if ($command.Length -ge 8191) { throw "the loader command is $($command.Length) characters" }

    # The fallback checkout predates the shipped helpers: only its entry file exists.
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
    $environment = @{
        CODING_DIR = $coding; TEMP = $staging; TMP = $staging; USERPROFILE = $fakeProfile
        LOCALAPPDATA = (Join-Path $Root "appdata")
        CARGO_HOME = $(if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" })
        RUSTUP_HOME = $(if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE ".rustup" })
    }
    $powerShell = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $cmd = Join-Path $env:SystemRoot "System32\cmd.exe"

    $status = Invoke-WithInput $powerShell "-NoProfile -c $(ConvertTo-SweepArgument $command)" (New-Bundle "status") $environment
    Assert-Equal 0 $status.ExitCode $status.Output
    Assert-Contains $status.Output "Sweep preview:"
    Assert-Contains $status.Output "  $checkout (primary)"
    Assert-Equal @("sweep|--dry-run|--maxsize|80GB|$checkout>$checkout>$(Join-Path $checkout 'target')") (Get-FakeCalls) "status calls"
    Assert-Equal $true (Test-Path (Join-Path $checkout "target\stale.bin"))
    Assert-Equal 0 @(Get-ChildItem -LiteralPath $staging -Force).Count "staging after status"

    Clear-FakeCalls
    $run = Invoke-WithInput $cmd "/d /c $command" (New-Bundle "run") $environment
    Assert-Equal 0 $run.ExitCode $run.Output
    Assert-Contains $run.Output "Sweeping $checkout"
    Assert-Equal @("sweep|--maxsize|80GB|$checkout>$checkout>$(Join-Path $checkout 'target')") (Get-FakeCalls) "run calls"
    Assert-Equal $false (Test-Path (Join-Path $checkout "target\stale.bin"))
    Assert-Equal "throw 'the destination copy must not run'`n" ([System.IO.File]::ReadAllText($oldEntry)) "fallback checkout untouched"
    Assert-Equal 0 @(Get-ChildItem -LiteralPath $staging -Force).Count "staging after run"

    # A checkout that is not a repository fails discovery; staging still goes.
    Remove-Fixture (Join-Path $checkout ".git")
    $failed = Invoke-WithInput $cmd "/d /c $command" (New-Bundle "run") $environment
    Assert-Equal 1 $failed.ExitCode $failed.Output
    Assert-Contains $failed.Output "Nothing was cleaned."
    Assert-Equal 0 @(Get-ChildItem -LiteralPath $staging -Force).Count "staging after failure"
}

Invoke-Case "task actions with missing or empty fields read as registered with a named blocker" {
    param($Root)
    $runner = Join-Path $Root "scripts\windows-cargo-sweep.ps1"
    Write-Fixture $runner ""
    $script:FixtureTask = $null
    function Get-ScheduledTask { return $script:FixtureTask }
    function Get-ScheduledTaskInfo { return $null }
    Assert-Equal $null (Get-SweepScheduleState "stub") "no registration"
    Assert-Equal "Not installed" (Get-SweepScheduleSummary -TaskName "stub")

    $control = "-NoProfile -File `"$runner`" -Operation run -RepositoryAnchor `"$Root`" -MaxSizeGB 80"
    function Assert-TaskShape($Actions, [string[]]$Blockers, $Runner) {
        $script:FixtureTask = [pscustomobject]@{ State = "Ready"; Actions = $Actions }
        $state = Get-SweepScheduleState "stub"
        if (-not $state) { throw "a registered task read as not installed" }
        Assert-Equal @($Blockers) @($state.Blockers) "blockers"
        Assert-Equal $Runner $state.Runner "runner"
        $summary = Get-SweepScheduleSummary -TaskName "stub" -MaxSizeGB 80
        foreach ($blocker in $Blockers) { Assert-Contains $summary $blocker }
    }
    function New-Action($Arguments, $Directory = $Root) {
        return [pscustomobject]@{ Execute = "powershell.exe"; Arguments = $Arguments; WorkingDirectory = $Directory }
    }
    Assert-TaskShape @(New-Action $control) @() $runner
    Assert-TaskShape @() @("No action is registered") $null
    Assert-TaskShape $null @("No action is registered") $null
    Assert-TaskShape @(New-Action $null) @("Runner unknown: powershell.exe ") $null
    Assert-TaskShape @(New-Action "") @("Runner unknown: powershell.exe ") $null
    Assert-TaskShape @(New-Action "-NoProfile -File") @("Runner unknown: powershell.exe -NoProfile -File") $null
    $gone = Join-Path $Root "gone"
    Assert-TaskShape @(New-Action $control $gone) @("Directory missing: $gone") $runner

    # Only "not found" means not installed; any other query failure is shown, not hidden.
    function Get-ScheduledTask {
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
