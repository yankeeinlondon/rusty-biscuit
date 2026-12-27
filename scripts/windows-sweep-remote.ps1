# Remote entry for `just sweep HOST` / `just sweep-status HOST` on native
# Windows. sweep-host.sh sends this file as -EncodedCommand (under cmd.exe's
# 8,191-character limit) and, on stdin, a Base64 UTF-8 JSON bundle with
# operation, style, clone, and the calling version's sweep scripts. The
# destination checkout is only the repository anchor; its files are never
# read or changed, so an older checkout runs the caller's policy.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$bundle = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd().Trim())) | ConvertFrom-Json
$coding = if ($env:CODING_DIR) { $env:CODING_DIR } else { Join-Path $env:USERPROFILE 'coding' }
$repo = Join-Path $coding 'rusty-biscuit'
if (-not (Test-Path -LiteralPath (Join-Path $repo 'scripts\windows-cargo-sweep.ps1'))) {
    $task = Get-ScheduledTask -TaskName 'RustyBiscuit-CargoSweep' -ErrorAction SilentlyContinue
    $repo = @($task.Actions | ForEach-Object { $_.WorkingDirectory }) | Select-Object -First 1
    if (-not $repo -or -not (Test-Path -LiteralPath (Join-Path $repo 'scripts\windows-cargo-sweep.ps1'))) {
        $repo = Join-Path $coding $bundle.clone
    }
}
if (-not (Test-Path -LiteralPath (Join-Path $repo 'scripts\windows-cargo-sweep.ps1'))) {
    throw "No sweep checkout found on $env:COMPUTERNAME."
}
$stage = Join-Path $env:TEMP ('rusty-biscuit-sweep-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
$code = 1
try {
    foreach ($name in 'windows-cargo-sweep.ps1', 'windows-sweep-preview.ps1', 'windows-sweep-scope.ps1', 'windows-sweep-policy.ps1', 'windows-sweep-schedule.ps1') {
        [IO.File]::WriteAllBytes((Join-Path $stage $name), [Convert]::FromBase64String($bundle.files.$name))
    }
    if ($bundle.operation -eq 'status') {
        & (Join-Path $stage 'windows-sweep-preview.ps1') -Style $bundle.style -RepositoryAnchor $repo
    } else {
        Write-Output "Sweeping $repo"
        & (Join-Path $stage 'windows-cargo-sweep.ps1') -Operation run -Wait -RepositoryAnchor $repo
    }
    $code = $LASTEXITCODE
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
exit $code
