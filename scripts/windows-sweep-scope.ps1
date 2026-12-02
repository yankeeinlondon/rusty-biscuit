# Checkout and Cargo target scope for the native Windows sweep.
#
# The Windows counterpart of scripts/sweep_scope.py, with the same record
# semantics and ordering: a default sweep selects every live worktree Git has
# registered for the repository, primary checkout first; an explicit root
# selects only itself while the repository's other worktrees stay protected;
# and every physical Cargo output directory is recorded once with all the
# selected checkouts that use it.
#
# Discovery failures throw a RustyBiscuit.Sweep.ScopeException before anything
# is cleaned. Problems found while assessing individual targets are returned as
# issue records and mark the result incomplete.
#
# Windows PowerShell 5.1 and .NET Framework only. Dot-source this file.
# Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Required behavior").
# sweep-schedule-contract: 1

$script:SweepContractMarker = "# sweep-schedule-contract: 1"
# The scheduled action loads these from the primary checkout's scripts folder,
# so each must carry the contract marker before a task may point there.
$script:SweepContractFiles = @(
    "windows-cargo-sweep.ps1"
    "windows-sweep-scope.ps1"
    "windows-sweep-policy.ps1"
    "windows-sweep-schedule.ps1"
)
# Inherited overrides would point Git at the caller's repository instead of
# the directory each command names.
$script:SweepGitOverrides = @(
    "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE", "GIT_PREFIX"
)

if (-not ("RustyBiscuit.Sweep.Native" -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace RustyBiscuit.Sweep {
    public sealed class ScopeException : Exception {
        public readonly string Location;
        public readonly string Code;
        public readonly string Detail;
        public ScopeException(string location, string code, string detail)
            : base(location + ": " + detail) {
            Location = location;
            Code = code;
            Detail = detail;
        }
    }

    // A directory's physical identity and its final, simplified spelling.
    public sealed class FileIdentity {
        public string Key;
        public ulong Volume;
        public string Path;
    }

    // A checkout NestedCheckout found; Removable when a pass deletes it whole
    // rather than only the build output it holds.
    public sealed class NestedCheckoutResult {
        public string Path;
        public bool Removable;
    }

    public sealed class VolumeSpace {
        public string Root;
        public ulong Volume;
        public ulong Total;
        public ulong Free;
    }

    public static class Native {
        const uint OpenExisting = 3;
        const uint BackupSemantics = 0x02000000;
        const uint ShareAll = 7;
        const int FileIdInfoClass = 0x12;

        [StructLayout(LayoutKind.Sequential)]
        struct FileIdInfo {
            public ulong VolumeSerialNumber;
            public ulong IdLow;
            public ulong IdHigh;
        }

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern SafeFileHandle CreateFileW(string name, uint access, uint share, IntPtr security,
                                                 uint disposition, uint flags, IntPtr template);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern uint GetFinalPathNameByHandleW(SafeFileHandle handle, StringBuilder path, uint size, uint flags);

        [DllImport("kernel32.dll", SetLastError = true)]
        static extern bool GetFileInformationByHandleEx(SafeFileHandle handle, int infoClass, out FileIdInfo info,
                                                        uint size);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool GetVolumePathNameW(string path, StringBuilder root, uint size);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool GetDiskFreeSpaceExW(string directory, out ulong freeToCaller, out ulong total,
                                               out ulong totalFree);

        // Win32 error 2 or 3 means the path does not exist; anything else,
        // such as 5 (access denied), leaves its scope undetermined.
        public static bool IsMissing(Win32Exception error) {
            return error.NativeErrorCode == 2 || error.NativeErrorCode == 3;
        }

        // Opens the path through any junction or symbolic link, so aliases of
        // one directory report the same key. FILE_ID_INFO carries 128-bit IDs,
        // which ReFS needs.
        public static FileIdentity Identify(string path) {
            using (SafeFileHandle handle = CreateFileW(path, 0, ShareAll, IntPtr.Zero, OpenExisting,
                                                       BackupSemantics, IntPtr.Zero)) {
                if (handle.IsInvalid) {
                    throw new Win32Exception(Marshal.GetLastWin32Error(), path);
                }
                FileIdInfo info;
                if (!GetFileInformationByHandleEx(handle, FileIdInfoClass, out info,
                                                  (uint)Marshal.SizeOf(typeof(FileIdInfo)))) {
                    throw new Win32Exception(Marshal.GetLastWin32Error(), path);
                }
                StringBuilder final = new StringBuilder(1024);
                uint length = GetFinalPathNameByHandleW(handle, final, (uint)final.Capacity, 0);
                if (length >= final.Capacity) {
                    final = new StringBuilder((int)length + 1);
                    length = GetFinalPathNameByHandleW(handle, final, (uint)final.Capacity, 0);
                }
                if (length == 0) {
                    throw new Win32Exception(Marshal.GetLastWin32Error(), path);
                }
                FileIdentity identity = new FileIdentity();
                identity.Volume = info.VolumeSerialNumber;
                identity.Key = info.VolumeSerialNumber.ToString("X16") + ":" + info.IdHigh.ToString("X16")
                    + info.IdLow.ToString("X16");
                identity.Path = Simplify(final.ToString());
                return identity;
            }
        }

        // The `\\?\` prefix is how the API spells every final path; callers and
        // logs use the ordinary drive or UNC form.
        public static string Simplify(string path) {
            if (path.StartsWith(@"\\?\UNC\", StringComparison.Ordinal)) {
                return @"\\" + path.Substring(8);
            }
            if (path.StartsWith(@"\\?\", StringComparison.Ordinal)) {
                return path.Substring(4);
            }
            return path;
        }

        // The .NET JSON reader stops after the first value and ignores what
        // follows, so callers check that only whitespace trails it. Returns
        // the index just past the first top-level object or array, or -1.
        public static int JsonValueEnd(string text) {
            int depth = 0;
            bool quoted = false, escaped = false;
            for (int i = 0; i < text.Length; i++) {
                char c = text[i];
                if (quoted) {
                    if (escaped) { escaped = false; }
                    else if (c == '\\') { escaped = true; }
                    else if (c == '"') { quoted = false; }
                } else if (c == '"') {
                    quoted = true;
                } else if (c == '{' || c == '[') {
                    depth++;
                } else if ((c == '}' || c == ']') && --depth == 0) {
                    return i + 1;
                }
            }
            return -1;
        }

        // cargo-sweep treats any directory holding `.fingerprint` as a
        // profile, so a checkout holding one of these has output it reaches.
        static readonly HashSet<string> ReachableOutput = new HashSet<string>(
            new string[] { ".fingerprint", "incremental" }, StringComparer.OrdinalIgnoreCase);

        // Whether a ReachableOutput directory lies anywhere below `checkout`.
        // Junctions, links, and `.git` are not entered; an unreadable
        // directory throws, because reachable output cannot be ruled out.
        static bool HoldsBuildOutput(DirectoryInfo checkout) {
            Stack<DirectoryInfo> pending = new Stack<DirectoryInfo>();
            pending.Push(checkout);
            while (pending.Count > 0) {
                foreach (DirectoryInfo child in pending.Pop().GetDirectories()) {
                    if ((child.Attributes & FileAttributes.ReparsePoint) != 0
                        || string.Equals(child.Name, ".git", StringComparison.OrdinalIgnoreCase)) {
                        continue;
                    }
                    if (ReachableOutput.Contains(child.Name)) {
                        return true;
                    }
                    pending.Push(child);
                }
            }
            return false;
        }

        // Profile subdirectories whose entries cargo-sweep removes whole. It
        // removes only hash-named entries there; every entry counts as
        // removable so the rule does not depend on its name parser beyond the
        // profile itself.
        static readonly HashSet<string> ProfileArtifactDirs = new HashSet<string>(
            new string[] { "build", "deps", "native", ".fingerprint" }, StringComparer.OrdinalIgnoreCase);

        // Whether cargo-sweep removes a profile entry called `name` whole,
        // mirroring cargo-sweep 0.8's `hash_from_path_name`: the text before
        // the first `.` must end in `-` and sixteen hex digits.
        static bool SweepRemovableName(string name) {
            int dot = name.IndexOf('.');
            string stem = dot < 0 ? name : name.Substring(0, dot);
            int dash = stem.LastIndexOf('-');
            if (dash < 0 || stem.Length - dash - 1 != 16) {
                return false;
            }
            for (int i = dash + 1; i < stem.Length; i++) {
                if (!Uri.IsHexDigit(stem[i])) {
                    return false;
                }
            }
            return true;
        }

        // The first Git checkout below `target`, in ordinal path order, that
        // the size pass could harm, or null. Removable is true when the
        // checkout lies inside something cargo-sweep deletes whole: any entry
        // of a profile's `build`, `deps`, `native` or `.fingerprint`, or a
        // hash-named entry of the profile itself, where a profile is any
        // directory holding `.fingerprint`. A build script's OUT_DIR
        // (`build\<unit>-<hash>\out`) is such a place whatever the checkout
        // holds. Otherwise the checkout is reported when it holds build
        // output of its own (HoldsBuildOutput). A source-only checkout outside
        // those subtrees, such as one directly under the target, is passed
        // over with its subtree. Junctions and links are not entered, and the
        // search stops at each checkout. An unreadable directory throws,
        // leaving the target unassessed.
        public static NestedCheckoutResult NestedCheckout(string target) {
            Stack<Tuple<DirectoryInfo, bool, bool>> pending = new Stack<Tuple<DirectoryInfo, bool, bool>>();
            pending.Push(Tuple.Create(new DirectoryInfo(target), false, false));
            while (pending.Count > 0) {
                Tuple<DirectoryInfo, bool, bool> item = pending.Pop();
                DirectoryInfo directory = item.Item1;
                bool removable = item.Item2, artifacts = item.Item3;
                FileSystemInfo[] entries = directory.GetFileSystemInfos();
                Array.Sort(entries, (left, right) => StringComparer.Ordinal.Compare(left.Name, right.Name));
                bool checkout = false, profile = false;
                foreach (FileSystemInfo entry in entries) {
                    if (string.Equals(entry.Name, ".git", StringComparison.OrdinalIgnoreCase)) {
                        checkout = true;
                    } else if (string.Equals(entry.Name, ".fingerprint", StringComparison.OrdinalIgnoreCase)) {
                        profile = true;
                    }
                }
                if (checkout) {
                    if (removable || HoldsBuildOutput(directory)) {
                        NestedCheckoutResult found = new NestedCheckoutResult();
                        found.Path = directory.FullName;
                        found.Removable = removable;
                        return found;
                    }
                    continue;
                }
                for (int i = entries.Length - 1; i >= 0; i--) {
                    DirectoryInfo child = entries[i] as DirectoryInfo;
                    if (child == null || (child.Attributes & FileAttributes.ReparsePoint) != 0) {
                        continue;
                    }
                    pending.Push(Tuple.Create(child,
                        removable || artifacts || (profile && SweepRemovableName(child.Name)),
                        profile && ProfileArtifactDirs.Contains(child.Name)));
                }
            }
            return null;
        }

        public static VolumeSpace Space(string path) {
            StringBuilder root = new StringBuilder(1024);
            if (!GetVolumePathNameW(path, root, (uint)root.Capacity)) {
                throw new Win32Exception(Marshal.GetLastWin32Error(), path);
            }
            ulong available, total, free;
            if (!GetDiskFreeSpaceExW(root.ToString(), out available, out total, out free)) {
                throw new Win32Exception(Marshal.GetLastWin32Error(), root.ToString());
            }
            VolumeSpace space = new VolumeSpace();
            space.Root = root.ToString();
            space.Volume = Identify(space.Root).Volume;
            space.Total = total;
            space.Free = available;
            return space;
        }
    }
}
'@
}
Add-Type -AssemblyName System.Runtime.Serialization

function New-SweepScopeError([string]$Location, [string]$Code, [string]$Detail) {
    return New-Object RustyBiscuit.Sweep.ScopeException -ArgumentList $Location, $Code, $Detail
}

function New-SweepIssue([string]$Location, [string]$Code, [string]$Detail) {
    return [pscustomobject]@{ Location = $Location; Code = $Code; Detail = $Detail }
}

# Quote one argument so CommandLineToArgvW and the C runtime read it back
# unchanged, including empty strings, spaces, quotes, and trailing backslashes.
function ConvertTo-SweepArgument([string]$Value) {
    if ($Value.Length -gt 0 -and $Value -notmatch '[\s"]') {
        return $Value
    }
    $builder = New-Object System.Text.StringBuilder
    [void]$builder.Append('"')
    $slashes = 0
    foreach ($character in $Value.ToCharArray()) {
        if ($character -eq '\') {
            $slashes++
            continue
        }
        if ($character -eq '"') {
            [void]$builder.Append([char]92, 2 * $slashes + 1)
        } elseif ($slashes -gt 0) {
            [void]$builder.Append([char]92, $slashes)
        }
        $slashes = 0
        [void]$builder.Append($character)
    }
    [void]$builder.Append([char]92, 2 * $slashes)
    [void]$builder.Append('"')
    return $builder.ToString()
}

# Run a program and return its exit code, raw stdout bytes, and stderr text.
# Both streams are drained concurrently so neither can fill and stall the child.
function Invoke-SweepProcess {
    param(
        [Parameter(Mandatory)] [string]$FilePath,
        [string[]]$ArgumentList = @(),
        [Parameter(Mandatory)] [string]$WorkingDirectory,
        [hashtable]$Environment = @{},
        [string[]]$RemoveEnvironment = @()
    )
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = $FilePath
    $start.Arguments = (@($ArgumentList | ForEach-Object { ConvertTo-SweepArgument $_ }) -join " ")
    $start.WorkingDirectory = $WorkingDirectory
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardErrorEncoding = New-Object System.Text.UTF8Encoding -ArgumentList $false
    foreach ($name in $RemoveEnvironment) {
        $start.EnvironmentVariables.Remove($name)
    }
    foreach ($name in $Environment.Keys) {
        $start.EnvironmentVariables[$name] = [string]$Environment[$name]
    }
    $process = [System.Diagnostics.Process]::Start($start)
    try {
        $process.StandardInput.Close()
        $stdout = New-Object System.IO.MemoryStream
        $copy = $process.StandardOutput.BaseStream.CopyToAsync($stdout)
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        $copy.Wait()
        return [pscustomobject]@{
            ExitCode = $process.ExitCode
            Stdout = $stdout.ToArray()
            Stderr = $stderr.Result.Trim()
        }
    } finally {
        $process.Dispose()
    }
}

function Get-SweepGitPath {
    $command = Get-Command git.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $command) {
        throw (New-SweepScopeError "git.exe" "git-unavailable" "cannot find git.exe on PATH")
    }
    return $command.Source
}

function Invoke-SweepGit([string]$Directory, [string[]]$Arguments) {
    $git = Get-SweepGitPath
    try {
        return Invoke-SweepProcess -FilePath $git -ArgumentList (@("-C", $Directory) + $Arguments) `
            -WorkingDirectory ([System.IO.Path]::GetTempPath()) -RemoveEnvironment $script:SweepGitOverrides `
            -Environment @{ GIT_TERMINAL_PROMPT = "0"; LC_ALL = "C"; LANGUAGE = "C" }
    } catch [System.ComponentModel.Win32Exception] {
        throw (New-SweepScopeError $Directory "git-unavailable" "cannot run git: $(Get-SweepErrorText $_)")
    }
}

function Test-SweepNotRepository($Result) {
    return $Result.ExitCode -eq 128 -and $Result.Stderr -match "not a git repository"
}

# One absolute path from `git rev-parse`, or $null when $Directory is outside Git.
function Get-SweepGitRevParse([string]$Directory, [string]$Flag) {
    $result = Invoke-SweepGit $Directory @("rev-parse", "--path-format=absolute", $Flag)
    if (Test-SweepNotRepository $result) {
        return $null
    }
    $text = [System.Text.Encoding]::UTF8.GetString($result.Stdout)
    if ($result.ExitCode -ne 0 -or -not $text.EndsWith("`n") -or $text.Length -lt 2) {
        $reason = if ($result.Stderr) { $result.Stderr } else { "exit $($result.ExitCode)" }
        throw (New-SweepScopeError $Directory "git-rev-parse-failed" "git rev-parse $Flag failed: $reason")
    }
    return $text.Substring(0, $text.Length - 1)
}

# The identity of an existing path, or $null when it does not exist. Any other
# failure, such as access denied, propagates as a Win32Exception.
function Get-SweepIdentity([string]$Path) {
    try {
        return [RustyBiscuit.Sweep.Native]::Identify($Path)
    } catch [System.ComponentModel.Win32Exception] {
        if ([RustyBiscuit.Sweep.Native]::IsMissing($_.Exception)) {
            return $null
        }
        throw
    } catch [System.Management.Automation.MethodInvocationException] {
        $inner = $_.Exception.InnerException
        if ($inner -is [System.ComponentModel.Win32Exception] -and [RustyBiscuit.Sweep.Native]::IsMissing($inner)) {
            return $null
        }
        throw $inner
    }
}

function Get-SweepIdentityKey([string]$Path) {
    $identity = Get-SweepIdentity $Path
    if ($null -eq $identity) {
        return $null
    }
    return $identity.Key
}

# The message of an error, preferring the .NET exception a method call wrapped.
function Get-SweepErrorText($ErrorRecord) {
    $exception = $ErrorRecord.Exception
    if ($exception -is [System.Management.Automation.MethodInvocationException] -and $exception.InnerException) {
        $exception = $exception.InnerException
    }
    return $exception.Message
}

function Get-SweepVolumeSpace([string]$Path) {
    try {
        return [RustyBiscuit.Sweep.Native]::Space($Path)
    } catch [System.Management.Automation.MethodInvocationException] {
        throw $_.Exception.InnerException
    }
}

# Whether a `.git` entry exists in $Directory. A missing entry is $false; an
# unreadable one throws, because it leaves the checkout boundary unknown.
function Test-SweepGitEntry([string]$Directory) {
    try {
        [void][System.IO.File]::GetAttributes((Join-Path $Directory ".git"))
        return $true
    } catch [System.IO.FileNotFoundException], [System.IO.DirectoryNotFoundException] {
        return $false
    } catch [System.Management.Automation.MethodInvocationException] {
        $inner = $_.Exception.InnerException
        if ($inner -is [System.IO.FileNotFoundException] -or $inner -is [System.IO.DirectoryNotFoundException]) {
            return $false
        }
        throw $inner
    }
}

# Split `git worktree list --porcelain -z` output into ordered attribute maps.
# Each record is NUL-terminated attributes closed by an empty attribute, and
# must open with exactly one nonempty `worktree` attribute. Values are kept
# verbatim; unknown attributes are kept for forward compatibility.
function ConvertFrom-SweepWorktreeList([byte[]]$Data, [string]$Location) {
    $text = [System.Text.Encoding]::UTF8.GetString($Data)
    if (-not $text.EndsWith("`0`0")) {
        throw (New-SweepScopeError $Location "worktree-list-invalid" "the worktree list is empty or unterminated")
    }
    $records = New-Object System.Collections.Generic.List[object]
    foreach ($chunk in $text.Substring(0, $text.Length - 2).Split([string[]]@("`0`0"), [System.StringSplitOptions]::None)) {
        $attributes = [ordered]@{}
        $index = 0
        foreach ($raw in $chunk.Split([char]0)) {
            $space = $raw.IndexOf(" ")
            $key = if ($space -lt 0) { $raw } else { $raw.Substring(0, $space) }
            $value = if ($space -lt 0) { $null } else { $raw.Substring($space + 1) }
            $number = $records.Count + 1
            if ($index -eq 0 -and $key -cne "worktree") {
                throw (New-SweepScopeError $Location "worktree-list-invalid" "record $number does not start with a worktree path")
            }
            if ($key -ceq "worktree" -and $attributes.Contains("worktree")) {
                throw (New-SweepScopeError $Location "worktree-list-invalid" "record $number repeats its worktree path")
            }
            if ($key -ceq "worktree" -and -not $value) {
                throw (New-SweepScopeError $Location "worktree-list-invalid" "record $number has an empty worktree path")
            }
            if (-not $attributes.Contains($key)) {
                $attributes[$key] = $value
            }
            $index++
        }
        $records.Add($attributes)
    }
    return , $records
}

function New-SweepCheckout {
    param($Path, $Identity, $Origin, $Cwd, $Scope, $Checkout, $CheckoutKey, $Repository,
          [bool]$Locked = $false, [bool]$Detached = $false)
    return [pscustomobject]@{
        Path = $Path
        Resolved = $Identity.Path
        Key = $Identity.Key
        Origin = $Origin
        Cwd = $Cwd
        Scope = $Scope
        Checkout = $Checkout
        CheckoutKey = $CheckoutKey
        Repository = $Repository
        Locked = $Locked
        Detached = $Detached
    }
}

# List the live worktrees of the repository containing $Anchor, primary first.
# Bare, prunable, and missing registrations are skipped with their reason, as
# is a path that now belongs to another repository or repeats an earlier
# worktree through an alias. Any failure to establish membership throws.
function Get-SweepWorktrees([string]$Anchor) {
    $commonDir = Get-SweepGitRevParse $Anchor "--git-common-dir"
    if ($null -eq $commonDir) {
        throw (New-SweepScopeError $Anchor "outside-git" "not inside a Git repository; pass -RepoRoot explicitly")
    }
    try {
        $repository = Get-SweepIdentity $commonDir
    } catch {
        throw (New-SweepScopeError $commonDir "git-common-dir-unreadable" (Get-SweepErrorText $_))
    }
    if ($null -eq $repository) {
        throw (New-SweepScopeError $commonDir "git-common-dir-unreadable" "the Git directory does not exist")
    }
    $listing = Invoke-SweepGit $Anchor @("worktree", "list", "--porcelain", "-z")
    if ($listing.ExitCode -ne 0) {
        $reason = if ($listing.Stderr) { $listing.Stderr } else { "exit $($listing.ExitCode)" }
        throw (New-SweepScopeError $Anchor "worktree-list-failed" "git worktree list failed: $reason")
    }
    $records = ConvertFrom-SweepWorktreeList $listing.Stdout $Anchor

    $found = [pscustomobject]@{
        CommonDir = $commonDir
        Repository = $repository.Key
        Primary = $records[0]["worktree"]
        PrimaryState = "present"
        Checkouts = New-Object System.Collections.Generic.List[object]
        Skipped = New-Object System.Collections.Generic.List[object]
    }
    $seen = @{}
    for ($index = 0; $index -lt $records.Count; $index++) {
        $record = $records[$index]
        $path = $record["worktree"]
        $origin = if ($index -eq 0) { "primary" } else { "linked" }
        $skip = $null
        $detail = ""
        if ($record.Contains("bare")) {
            $skip = "bare"
        } elseif ($record.Contains("prunable")) {
            # Git also calls a worktree prunable when a permission error hides
            # its `.git`, so only a confirmed absence is a stale registration.
            try {
                if (-not (Test-SweepGitEntry $path)) {
                    $skip = "prunable"
                    $detail = [string]$record["prunable"]
                }
            } catch {
                throw (New-SweepScopeError $path "worktree-unreadable" "cannot inspect registered worktree: $(Get-SweepErrorText $_)")
            }
        }
        $identity = $null
        if (-not $skip) {
            try {
                $identity = Get-SweepIdentity $path
            } catch {
                throw (New-SweepScopeError $path "worktree-unreadable" "cannot inspect registered worktree: $(Get-SweepErrorText $_)")
            }
            if ($null -eq $identity) {
                $skip = "missing"
            }
        }
        if (-not $skip) {
            $memberCommon = Get-SweepGitRevParse $path "--git-common-dir"
            $top = Get-SweepGitRevParse $path "--show-toplevel"
            try {
                $sameRepository = $null -ne $memberCommon -and (Get-SweepIdentityKey $memberCommon) -eq $repository.Key
                $sameCheckout = $null -ne $top -and (Get-SweepIdentityKey $top) -eq $identity.Key
            } catch {
                throw (New-SweepScopeError $path "worktree-unreadable" "cannot confirm worktree identity: $(Get-SweepErrorText $_)")
            }
            if (-not ($sameRepository -and $sameCheckout)) {
                $skip = "foreign"
                $detail = if ($top) { "belongs to the Git checkout at $top" } else { "is no longer a Git checkout" }
            } elseif ($seen.ContainsKey($identity.Key)) {
                $skip = "alias"
                $detail = "repeats an earlier worktree through another path"
            }
        }
        if ($skip) {
            $found.Skipped.Add([pscustomobject]@{ Path = $path; Reason = $skip; Detail = $detail })
            if ($index -eq 0) {
                $found.PrimaryState = $skip
            }
            continue
        }
        $seen[$identity.Key] = $true
        $found.Checkouts.Add((New-SweepCheckout -Path $path -Identity $identity -Origin $origin -Cwd $identity.Path `
            -Scope $identity.Path -Checkout $identity.Path -CheckoutKey $identity.Key -Repository $repository.Key `
            -Locked ($record.Contains("locked")) -Detached ($record.Contains("detached"))))
    }
    return $found
}

# The sweep's selection. Without -Roots, every live worktree of the
# repository containing $Anchor. With -Roots, exactly those directories in
# order with aliases removed: one inside a Git checkout runs Cargo from that
# checkout's top level, one outside Git from itself, and every registered
# worktree of each repository represented is protected.
function Get-SweepSelection {
    param(
        [Parameter(Mandatory)] [string]$Anchor,
        [string[]]$Roots = @()
    )
    $selection = [pscustomobject]@{
        Roots = New-Object System.Collections.Generic.List[object]
        Protected = New-Object System.Collections.Generic.List[object]
        Skipped = New-Object System.Collections.Generic.List[object]
        Explicit = $Roots.Count -gt 0
    }
    if ($Roots.Count -eq 0) {
        $worktrees = Get-SweepWorktrees $Anchor
        foreach ($checkout in $worktrees.Checkouts) {
            $selection.Roots.Add($checkout)
            $selection.Protected.Add($checkout)
        }
        foreach ($skip in $worktrees.Skipped) {
            $selection.Skipped.Add($skip)
        }
        return $selection
    }

    $repositories = @{}
    $seen = @{}
    foreach ($given in $Roots) {
        $path = if ([System.IO.Path]::IsPathRooted($given)) { $given } else { Join-Path $Anchor $given }
        try {
            $identity = Get-SweepIdentity $path
        } catch {
            throw (New-SweepScopeError $given "root-unreadable" "cannot inspect the requested sweep root: $(Get-SweepErrorText $_)")
        }
        if ($null -eq $identity) {
            throw (New-SweepScopeError $given "root-missing" "the requested sweep root does not exist")
        }
        if (-not [System.IO.Directory]::Exists($identity.Path)) {
            throw (New-SweepScopeError $given "root-not-directory" "the requested sweep root is not a directory")
        }
        if ($seen.ContainsKey($identity.Key)) {
            continue
        }
        $seen[$identity.Key] = $true

        $top = Get-SweepGitRevParse $identity.Path "--show-toplevel"
        if ($null -eq $top) {
            $selection.Roots.Add((New-SweepCheckout -Path $given -Identity $identity -Origin "explicit" `
                -Cwd $identity.Path -Scope $identity.Path -Checkout $null -CheckoutKey $null -Repository $null))
            continue
        }
        $worktrees = Get-SweepWorktrees $identity.Path
        if (-not $repositories.ContainsKey($worktrees.Repository)) {
            $repositories[$worktrees.Repository] = $worktrees
            foreach ($checkout in $worktrees.Checkouts) {
                $selection.Protected.Add($checkout)
            }
            foreach ($skip in $worktrees.Skipped) {
                $selection.Skipped.Add($skip)
            }
        }
        try {
            $topIdentity = Get-SweepIdentity $top
        } catch {
            throw (New-SweepScopeError $top "worktree-unreadable" (Get-SweepErrorText $_))
        }
        $owner = $worktrees.Checkouts | Where-Object { $null -ne $topIdentity -and $_.Key -eq $topIdentity.Key } |
            Select-Object -First 1
        if (-not $owner) {
            throw (New-SweepScopeError $given "root-unregistered" "the Git checkout at $top is not a live registered worktree of its repository")
        }
        $selection.Roots.Add((New-SweepCheckout -Path $given -Identity $identity -Origin "explicit" `
            -Cwd $owner.Resolved -Scope $identity.Path -Checkout $owner.Resolved -CheckoutKey $owner.Key `
            -Repository $worktrees.Repository -Locked $owner.Locked -Detached $owner.Detached))
    }
    return $selection
}

function Test-SweepAbsolutePath($Value) {
    return $Value -is [string] -and $Value -match '^(?:[A-Za-z]:[\\/]|\\\\[^\\]|//[^/])'
}

# Validate the fields of `cargo metadata` that sweep relies on, reading typed
# JSON members so a missing, null, or mistyped value stays distinguishable.
# Returns the target directory and member manifest paths, or throws a
# ScopeException whose location names the manifest and field.
function ConvertFrom-SweepCargoMetadata([string]$Text, [string]$Manifest) {
    function Fail([string]$Field, [string]$Detail) {
        $suffix = if ($Field) { ": $Field" } else { "" }
        $prefix = if ($Field) { "$Field " } else { "" }
        throw (New-SweepScopeError "$Manifest (cargo metadata$suffix)" "cargo-metadata-invalid" "$prefix$Detail")
    }
    function Members($Element) {
        $names = @{}
        foreach ($child in $Element.ChildNodes) {
            if ($child.NodeType -ne [System.Xml.XmlNodeType]::Element) {
                continue
            }
            # JSON keys that are not XML names are carried in an `item` attribute.
            $name = if ($child.LocalName -eq "item" -and $child.NamespaceURI -eq "item") {
                $child.GetAttribute("item")
            } else {
                $child.LocalName
            }
            if ($names.ContainsKey($name)) {
                Fail "" "malformed metadata: duplicate key '$name'"
            }
            $names[$name] = $child
        }
        return $names
    }
    function Describe($Element) {
        if ($null -eq $Element) { return "nothing" }
        $type = $Element.GetAttribute("type")
        if ($type -eq "string") { return '"' + $Element.InnerText + '"' }
        if ($type -eq "null") { return "null" }
        return $type
    }

    $document = New-Object System.Xml.XmlDocument
    try {
        $bytes = (New-Object System.Text.UTF8Encoding -ArgumentList $false).GetBytes($Text)
        $reader = [System.Runtime.Serialization.Json.JsonReaderWriterFactory]::CreateJsonReader(
            $bytes, [System.Xml.XmlDictionaryReaderQuotas]::Max)
        try {
            $document.Load($reader)
        } finally {
            $reader.Close()
        }
    } catch {
        Fail "" "malformed metadata: $(Get-SweepErrorText $_)"
    }
    $end = [RustyBiscuit.Sweep.Native]::JsonValueEnd($Text)
    if ($end -ge 0 -and $Text.Substring($end).Trim().Length -gt 0) {
        Fail "" "malformed metadata: unexpected content after the JSON document"
    }
    $root = $document.DocumentElement
    if ($root.GetAttribute("type") -ne "object") {
        Fail "" "metadata is not a JSON object"
    }
    $members = Members $root
    if (-not $members.ContainsKey("target_directory")) {
        Fail "target_directory" "is missing"
    }
    $target = $members["target_directory"]
    if ($target.GetAttribute("type") -ne "string" -or -not (Test-SweepAbsolutePath $target.InnerText)) {
        Fail "target_directory" "must be a nonempty absolute path, got $(Describe $target)"
    }
    if (-not $members.ContainsKey("packages")) {
        Fail "packages" "is missing"
    }
    $packages = $members["packages"]
    if ($packages.GetAttribute("type") -ne "array") {
        Fail "packages" "must be an array, got $(Describe $packages)"
    }
    $manifests = New-Object System.Collections.Generic.List[string]
    $index = 0
    foreach ($package in @($packages.ChildNodes | Where-Object { $_.NodeType -eq [System.Xml.XmlNodeType]::Element })) {
        $path = $null
        if ($package.GetAttribute("type") -eq "object") {
            $fields = Members $package
            if ($fields.ContainsKey("manifest_path")) {
                $path = $fields["manifest_path"]
            }
        }
        if ($null -eq $path -or $path.GetAttribute("type") -ne "string" -or -not (Test-SweepAbsolutePath $path.InnerText)) {
            Fail "packages[$index].manifest_path" "must be a nonempty absolute path, got $(Describe $path)"
        }
        $manifests.Add($path.InnerText)
        $index++
    }
    return [pscustomobject]@{ TargetDirectory = $target.InnerText; Manifests = $manifests }
}

function Get-SweepPathKey([string]$Path) {
    return [System.IO.Path]::GetFullPath($Path).TrimEnd('\', '/').ToUpperInvariant()
}

# Resolve $Path through junctions and links, or its deepest existing ancestor
# with the missing components appended. Access errors propagate.
function Resolve-SweepExisting([string]$Path) {
    $missing = New-Object System.Collections.Generic.List[string]
    $current = [System.IO.Path]::GetFullPath($Path)
    while ($true) {
        $identity = Get-SweepIdentity $current
        if ($null -ne $identity) {
            break
        }
        $parent = [System.IO.Path]::GetDirectoryName($current)
        if (-not $parent) {
            throw (New-Object System.IO.DirectoryNotFoundException -ArgumentList "no existing ancestor of $Path")
        }
        $missing.Insert(0, [System.IO.Path]::GetFileName($current))
        $current = $parent
    }
    $resolved = $identity.Path
    foreach ($name in $missing) {
        $resolved = Join-Path $resolved $name
    }
    return [pscustomobject]@{
        Path = $resolved
        Identity = if ($missing.Count -eq 0) { $identity } else { $null }
    }
}

# Identity keys of $Path and each existing ancestor, nearest first.
function Get-SweepAncestry([string]$Path, [hashtable]$Cache) {
    if (-not $Cache.ContainsKey($Path)) {
        $keys = New-Object System.Collections.Generic.List[string]
        $current = $Path
        while ($current) {
            $identity = Get-SweepIdentity $current
            if ($null -ne $identity) {
                $keys.Add($identity.Key)
            }
            $current = [System.IO.Path]::GetDirectoryName($current)
        }
        $Cache[$Path] = $keys
    }
    return $Cache[$Path]
}

function Get-SweepEnclosingCheckout([string]$Path) {
    $current = $Path
    while ($current) {
        if (Test-SweepGitEntry $current) {
            return $current
        }
        $current = [System.IO.Path]::GetDirectoryName($current)
    }
    return $null
}

# Resolve the Cargo output of every selected root, one record per physical
# target, in first-owner order: the selection's root order, and within a root
# its own manifest before nested ones in sorted path order. A target that is a
# checkout, contains a known checkout or any other checkout cleanup could
# harm (see NestedCheckout, searched once per physical target), or lies inside an
# unselected checkout is reported in Skipped and never cleaned. Problems assessing a target or
# directory are returned in Issues and leave that part of the scope in place.
function Get-SweepTargets {
    param(
        [Parameter(Mandatory)] $Selection,
        [Parameter(Mandatory)] [string]$CargoPath
    )
    $state = @{
        Targets = New-Object System.Collections.Specialized.OrderedDictionary
        Skipped = New-Object System.Collections.Specialized.OrderedDictionary
        Issues = New-Object System.Collections.Generic.List[object]
        Metadata = @{}
        TargetKeys = @{}
        Ancestry = @{}
        # Each searched target's nested checkout ($null for none, $false when
        # the search failed), by identity key.
        Nested = @{}
        Known = New-Object System.Collections.Generic.List[object]
        Selected = @{}
    }
    # A target may not be, or contain, any registered checkout or any selected
    # root, including an explicit root outside Git.
    $knownKeys = @{}
    foreach ($group in @($Selection.Protected, $Selection.Roots)) {
        foreach ($checkout in $group) {
            if (-not $knownKeys.ContainsKey($checkout.Key)) {
                $knownKeys[$checkout.Key] = $true
                $state.Known.Add($checkout)
            }
        }
    }
    foreach ($root in $Selection.Roots) {
        if ($root.CheckoutKey) {
            $state.Selected[$root.CheckoutKey] = $true
        }
    }

    function Probe([string]$Manifest, $Root) {
        $key = Get-SweepPathKey $Manifest
        if ($state.Metadata.ContainsKey($key)) {
            return $state.Metadata[$key]
        }
        try {
            # Discovery must never download a toolchain or reach the network.
            $result = Invoke-SweepProcess -FilePath $CargoPath -WorkingDirectory $Root.Cwd `
                -RemoveEnvironment $script:SweepGitOverrides `
                -Environment @{ RUSTUP_AUTO_INSTALL = "0"; CARGO_NET_OFFLINE = "true" } `
                -ArgumentList @("metadata", "--offline", "--locked", "--no-deps", "--format-version", "1",
                                "--manifest-path", $Manifest)
        } catch {
            $state.Issues.Add((New-SweepIssue $Manifest "cargo-unavailable" "cannot run cargo metadata: $(Get-SweepErrorText $_)"))
            return $null
        }
        if ($result.ExitCode -ne 0) {
            $lines = @($result.Stderr -split "`r?`n" | Where-Object { $_ })
            $last = if ($lines.Count) { $lines[-1] } else { "no diagnostics" }
            $state.Issues.Add((New-SweepIssue $Manifest "cargo-metadata-failed" "cargo metadata exited $($result.ExitCode): $last"))
            return $null
        }
        try {
            $parsed = ConvertFrom-SweepCargoMetadata ([System.Text.Encoding]::UTF8.GetString($result.Stdout)) $Manifest
        } catch [RustyBiscuit.Sweep.ScopeException] {
            $state.Issues.Add((New-SweepIssue $_.Exception.Location $_.Exception.Code $_.Exception.Detail))
            return $null
        }
        $entry = [pscustomobject]@{ Target = $parsed.TargetDirectory; Manifest = $Manifest }
        $members = New-Object System.Collections.Generic.List[string]
        $members.Add($Manifest)
        $members.AddRange($parsed.Manifests)
        foreach ($member in $members) {
            $memberKey = Get-SweepPathKey $member
            if (-not $state.Metadata.ContainsKey($memberKey)) {
                $state.Metadata[$memberKey] = $entry
            }
        }
        return $entry
    }

    function Add-Target([string]$Configured, [string]$Manifest, $Root) {
        try {
            $resolved = Resolve-SweepExisting $Configured
            $identity = $resolved.Identity
            $enclosing = Get-SweepEnclosingCheckout $resolved.Path
            $enclosingKey = if ($enclosing) { Get-SweepIdentityKey $enclosing } else { $null }
            $contained = @()
            if ($null -ne $identity) {
                $contained = @($state.Known | Where-Object { (Get-SweepAncestry $_.Resolved $state.Ancestry) -contains $identity.Key })
            }
        } catch {
            $state.Issues.Add((New-SweepIssue $Configured "target-unreadable" "cannot establish whether the target is in scope: $(Get-SweepErrorText $_)"))
            return
        }
        $reason = $null
        if ($enclosing -and $null -ne $identity -and $enclosingKey -eq $identity.Key) {
            $reason = "checkout-root"; $detail = "is the Git checkout at $enclosing"
        } elseif ($contained.Count -gt 0) {
            $reason = "contains-checkout"; $detail = "contains the Git checkout at $($contained[0].Path)"
        } elseif ($enclosing -and -not $state.Selected.ContainsKey($enclosingKey)) {
            $reason = "unselected-checkout"; $detail = "is inside the unselected Git checkout at $enclosing"
        } elseif ($null -ne $identity) {
            if (-not $state.Nested.ContainsKey($identity.Key)) {
                try {
                    $state.Nested[$identity.Key] = [RustyBiscuit.Sweep.Native]::NestedCheckout($resolved.Path)
                } catch {
                    $state.Nested[$identity.Key] = $false
                    $state.Issues.Add((New-SweepIssue $resolved.Path "target-unreadable" "cannot search the target for nested Git checkouts: $(Get-SweepErrorText $_)"))
                }
            }
            $nested = $state.Nested[$identity.Key]
            if ($nested -is [bool]) {
                return
            }
            if ($nested) {
                $harm = if ($nested.Removable) { "which a cleanup pass could delete" } else { "which holds Cargo build output" }
                $reason = "contains-checkout"; $detail = "contains the Git checkout at $($nested.Path), $harm"
            }
        }
        if ($reason) {
            $existing = $state.Skipped[$resolved.Path]
            if ($null -eq $existing) {
                $state.Skipped[$resolved.Path] = [pscustomobject]@{
                    Path = $resolved.Path; Reason = $reason; Detail = $detail; Users = @($Root.Path)
                }
            } elseif ($existing.Users -notcontains $Root.Path) {
                $existing.Users = @($existing.Users) + @($Root.Path)
            }
            return
        }
        $key = if ($null -ne $identity) { $identity.Key } else { "absent:" + (Get-SweepPathKey $resolved.Path) }
        $target = $state.Targets[$key]
        if ($null -eq $target) {
            $state.Targets[$key] = [pscustomobject]@{
                Path = $resolved.Path
                Configured = $Configured
                Key = if ($null -ne $identity) { $identity.Key } else { $null }
                Volume = if ($null -ne $identity) { $identity.Volume } else { $null }
                Present = $null -ne $identity
                Manifest = $Manifest
                Owner = $Root
                Users = New-Object System.Collections.Generic.List[object]
            }
            $state.Targets[$key].Users.Add($Root)
            if ($null -ne $identity) {
                $state.TargetKeys[$identity.Key] = $true
            }
        } elseif (-not ($target.Users | Where-Object { $_.Key -eq $Root.Key })) {
            $target.Users.Add($Root)
        }
    }

    # Nested manifests worth asking Cargo about, in sorted path order. Hidden
    # directories, nested checkouts, junctions and links, and output
    # directories are not entered. A manifest qualifies when a `target` entry
    # sits beside it, or, when the scope root has no manifest of its own, when
    # it is the first manifest on its branch.
    function Search-Manifests($Root, [bool]$HasManifest) {
        $stack = New-Object System.Collections.Generic.Stack[object]
        $stack.Push(@($Root.Scope, $false))
        while ($stack.Count -gt 0) {
            $directory, $covered = $stack.Pop()
            try {
                $entries = ([System.IO.DirectoryInfo]$directory).GetFileSystemInfos()
                $order = [string[]]@($entries | ForEach-Object { $_.Name })
                [System.Array]::Sort($order, $entries, [System.StringComparer]::Ordinal)
            } catch {
                $state.Issues.Add((New-SweepIssue $directory "directory-unreadable" "cannot search for Cargo projects: $(Get-SweepErrorText $_)"))
                continue
            }
            $names = @{}
            foreach ($entry in $entries) {
                $names[$entry.Name] = $entry
            }
            if ($directory -ne $Root.Scope) {
                if ($names.ContainsKey(".git")) {
                    continue
                }
                $manifest = $names["Cargo.toml"]
                if ($null -ne $manifest -and $manifest -is [System.IO.FileInfo]) {
                    if ($names.ContainsKey("target") -or -not ($HasManifest -or $covered)) {
                        $found = Probe $manifest.FullName $Root
                        if ($found) {
                            Add-Target $found.Target $found.Manifest $Root
                        }
                        $covered = $true
                    }
                }
            }
            $children = New-Object System.Collections.Generic.List[object]
            foreach ($entry in $entries) {
                if ($entry -isnot [System.IO.DirectoryInfo] -or $entry.Name.StartsWith(".") -or $entry.Name -eq "target") {
                    continue
                }
                if ($entry.Attributes -band [System.IO.FileAttributes]::ReparsePoint) {
                    continue
                }
                if ($state.TargetKeys.Count -gt 0) {
                    try {
                        $identity = Get-SweepIdentity $entry.FullName
                    } catch {
                        $state.Issues.Add((New-SweepIssue $entry.FullName "directory-unreadable" "cannot inspect directory: $(Get-SweepErrorText $_)"))
                        continue
                    }
                    if ($null -ne $identity -and $state.TargetKeys.ContainsKey($identity.Key)) {
                        continue
                    }
                }
                $children.Add(@($entry.FullName, $covered))
            }
            for ($index = $children.Count - 1; $index -ge 0; $index--) {
                $stack.Push($children[$index])
            }
        }
    }

    foreach ($root in $Selection.Roots) {
        $manifest = Join-Path $root.Scope "Cargo.toml"
        $hasManifest = [System.IO.File]::Exists($manifest)
        if ($hasManifest) {
            $found = Probe $manifest $root
            if ($found) {
                Add-Target $found.Target $found.Manifest $root
            }
        }
        Search-Manifests $root $hasManifest
    }
    # Windows PowerShell 5.1 throws "Argument types do not match" for @() over
    # some empty collections, so copy each one into a plain array.
    $targets = New-Object object[] $state.Targets.Count
    $state.Targets.Values.CopyTo($targets, 0)
    $skipped = New-Object object[] $state.Skipped.Count
    $state.Skipped.Values.CopyTo($skipped, 0)
    return [pscustomobject]@{
        Targets = $targets
        Skipped = $skipped
        Issues = $state.Issues.ToArray()
        Complete = $state.Issues.Count -eq 0
    }
}

# Confirm a selected checkout still is what discovery recorded. Returns $null
# when unchanged, otherwise an issue at its resolved path coded "$Code-missing",
# "$Code-changed", or "$Code-unreadable". A Git checkout whose .git entry is
# gone counts as missing.
function Test-SweepCheckout($Checkout, [string]$Code = "checkout", [string]$Subject = "the selected checkout") {
    try {
        $identity = Get-SweepIdentity $Checkout.Resolved
        if ($null -eq $identity -or ($Checkout.Checkout -and -not (Test-SweepGitEntry $Checkout.Checkout))) {
            return New-SweepIssue $Checkout.Resolved "$Code-missing" "$Subject no longer exists"
        }
        if ($identity.Key -ne $Checkout.Key -or
            ($Checkout.Checkout -and (Get-SweepIdentityKey $Checkout.Checkout) -ne $Checkout.CheckoutKey)) {
            return New-SweepIssue $Checkout.Resolved "$Code-changed" "$Subject was replaced"
        }
    } catch {
        return New-SweepIssue $Checkout.Resolved "$Code-unreadable" "cannot confirm $($Subject): $(Get-SweepErrorText $_)"
    }
    return $null
}

# Confirm a target and its owner still are what discovery recorded. Run before
# each destructive pass. Returns $null when unchanged, otherwise an issue
# naming what moved; the target is then left in place. The target's other
# users are not checked here: losing one does not stop the owner's pass.
function Test-SweepTarget($Target) {
    $moved = Test-SweepCheckout $Target.Owner "owner" "the checkout that uses this target"
    if ($moved) {
        return $moved
    }
    try {
        $resolved = Resolve-SweepExisting $Target.Configured
    } catch {
        return New-SweepIssue $Target.Path "target-unreadable" "cannot confirm the target: $(Get-SweepErrorText $_)"
    }
    $key = if ($null -ne $resolved.Identity) { $resolved.Identity.Key } else { $null }
    if ($resolved.Path -ne $Target.Path -or $key -ne $Target.Key) {
        return New-SweepIssue $Target.Path "target-changed" "the target was moved, replaced, or created since discovery"
    }
    return $null
}

# Return the primary checkout a schedule may anchor to, or throw naming why
# not. The primary is the first entry Git lists, even when it is bare or
# missing; a linked worktree is never substituted. Its scripts folder must
# carry the contract marker in every file the scheduled action loads.
function Assert-SweepPrimaryAnchor([string]$Anchor) {
    $worktrees = Get-SweepWorktrees $Anchor
    $primary = $worktrees.Primary
    $retry = "Update the primary checkout at $primary to a revision with the current sweep scripts, then rerun 'just install-sweep'."
    if ($worktrees.PrimaryState -ne "present") {
        $state = switch ($worktrees.PrimaryState) {
            "bare" { "is a bare repository" }
            "missing" { "does not exist" }
            "prunable" { "is a stale registration" }
            default { "is not a usable checkout" }
        }
        throw (New-SweepScopeError $primary "primary-unusable" "the primary checkout $state. $retry")
    }
    $checkout = $worktrees.Checkouts[0]
    $outdated = @()
    foreach ($name in $script:SweepContractFiles) {
        $path = Join-Path (Join-Path $checkout.Resolved "scripts") $name
        $marked = $false
        try {
            $marked = @([System.IO.File]::ReadAllLines($path) | Where-Object { $_ -ceq $script:SweepContractMarker }).Count -gt 0
        } catch {
            $marked = $false
        }
        if (-not $marked) {
            $outdated += "scripts/$name"
        }
    }
    if ($outdated.Count -gt 0) {
        throw (New-SweepScopeError $primary "primary-outdated" "the primary checkout lacks the current sweep scripts ($($outdated -join ', ')). $retry")
    }
    return $checkout
}
