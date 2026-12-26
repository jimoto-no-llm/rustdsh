#!/usr/bin/env pwsh
# rdsh installer for native Windows, with optional WSL side-install.
# Release checklist (Issue #7, docs only):
# 1) bump version in Cargo.toml, 2) cargo build/test/regress green,
# 3) commit + push, 4) cargo publish (needs crates.io token + verified email),
# 5) refresh live install via install.ps1 -AsDsh (or install.sh --as-dsh in WSL)
# and verify `dsh --version` delegation, 6) confirm sync-dsh.sh picks up
# the new version on its next run.
#   .\install.ps1                  # build + install rdsh
#   .\install.ps1 -AsDsh           # also shadow dsh (backs up to dsh-orig)
#   .\install.ps1 -Restore         # restore the backed-up original dsh
#   .\install.ps1 -Prefix DIR      # custom install dir
#   .\install.ps1 -Wsl             # also install inside WSL via install.sh
#   .\install.ps1 -FromRelease      # prebuilt binary from GitHub Releases (no Rust needed)
#   .\install.ps1 -FromRelease -Version v0.1.2  # pinned release
#   .\install.ps1 -FromRelease -NoChecksum      # skip SHA-256 only after typing YES at a terminal
#   .\install.ps1 -Desktop         # also attach the rdsh starter + default third-party (sound, gitview, intelligent-ui) plugins to Desktop
#   .\install.ps1 -NoSetup         # skip the first-run setup screen and the Start menu shortcut
# -FromRelease verifies the Windows archive against this repository's
# The bundled plugins archive (rdsh-plugins.tar.gz) is fetched from the same
# release and verified against release-plugins-digests.tsv, so a release-only
# install still gets the rdsh settings tab; skip it with RDSH_SKIP_PLUGINS=1.
# release-digests-windows.tsv, fetched from its fixed canonical URL; the release
# origin's .sha256 sidecar is never trusted. RDSH_RELEASE_BASE only moves the
# download, it never moves the registry. The four Unix archives stay in
# release-digests.tsv: the published installers reject that file once it names
# any other asset, so the Windows pin lives in its own ledger.
param(
  [switch]$AsDsh,
  [switch]$Restore,
  [string]$Prefix = '',
  [switch]$NoRustup,
  [switch]$Wsl,
  [switch]$FromRelease,
  [switch]$Desktop,
  [string]$Version = 'latest',
  [switch]$NoChecksum,
  [switch]$NoSetup,
  [switch]$NoRuntime,
  [switch]$WithCodex,
  [switch]$RuntimeOnly
)
$ErrorActionPreference = 'Stop'
$Repo = Split-Path -Parent $MyInvocation.MyCommand.Path
if ([string]::IsNullOrEmpty($Prefix)) { $Prefix = "$env:LOCALAPPDATA/rdsh/bin" }
$script:ManagedDshEntry = $null
$OriginFile = Join-Path $env:USERPROFILE '.config/rdsh/origin'
# Trusted digest registry for the release archives. Never make it follow
# RDSH_RELEASE_BASE or another environment value: the release origin must not
# choose the digests that verify its own archive.
$ReleaseDigestsUrl = 'https://raw.githubusercontent.com/jimoto-no-llm/rustdsh/main/release-digests-windows.tsv'
$ReleaseAsset = 'rdsh-windows-x64.zip'
$ReleaseMember = 'rdsh.exe'
# The bundled plugin tree, so a release-only install can attach the rdsh
# settings tab and the update banner without a checkout.
$PluginDigestsUrl = 'https://raw.githubusercontent.com/jimoto-no-llm/rustdsh/main/release-plugins-digests.tsv'
$PluginAsset = 'rdsh-plugins.tar.gz'

function Ensure-AgentRuntime {
  if ($NoRuntime -or $env:RDSH_SKIP_RUNTIME -eq '1') { return }
  $runtime = Join-Path $env:USERPROFILE '.local/share/rdsh/runtime'
  $privateBin = Join-Path $runtime 'bin'
  $node = Get-Command node -ErrorAction SilentlyContinue
  $npm = Get-Command npm.cmd -ErrorAction SilentlyContinue
  $major = 0
  if ($node) { try { $major = [int]((& $node.Source --version).TrimStart('v').Split('.')[0]) } catch { $major = 0 } }
  if ($major -lt 24 -or -not $npm) {
    $arch = 'x64'
    $sha = 'd2046d28c2c3dcd211ac5145c0bf30e2047ef9dfb306693c8c6e2eccd8b95fa5'
    if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { $arch = 'arm64'; $sha = 'a0c807319fede24c4a0d8f84564c82a619bd313b16b10c007c383c2609e99171' }
    $nodeDir = Join-Path $runtime "node-v24.22.1-win-$arch"
    if (-not (Test-Path (Join-Path $nodeDir 'node.exe'))) {
      Write-Host '[1/3] Installing verified Node.js 24.22.1 without Administrator...'
      $work = Join-Path ([IO.Path]::GetTempPath()) ('rdsh-node-' + [guid]::NewGuid().ToString('N'))
      New-Item -ItemType Directory -Path $work | Out-Null
      try {
        $archive = Join-Path $work 'node.zip'
        Invoke-WebRequest -UseBasicParsing -Uri "https://nodejs.org/dist/v24.22.1/node-v24.22.1-win-$arch.zip" -OutFile $archive
        if ((Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant() -ne $sha) { throw 'Node.js checksum mismatch; nothing was executed' }
        Expand-Archive -LiteralPath $archive -DestinationPath $work
        New-Item -ItemType Directory -Force -Path $runtime | Out-Null
        Move-Item -LiteralPath (Join-Path $work "node-v24.22.1-win-$arch") -Destination $nodeDir
      } finally { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
    }
    $nodeProgram = Join-Path $nodeDir 'node.exe'
    $npmProgram = Join-Path $nodeDir 'npm.cmd'
    $env:Path = "$nodeDir;$env:Path"
  } else { $nodeProgram = $node.Source; $npmProgram = $npm.Source }
  $existingDsh = Get-Command dsh -ErrorAction SilentlyContinue
  $needDsh = $true
  if ($existingDsh) { try { $needDsh = ((& $existingDsh.Source --version) -notmatch '^\d+\.\d+\.') } catch { $needDsh = $true } }
  if ($env:DSH_ORIG_BIN -or $env:RDSH_ORIG_BIN) { $needDsh = $false }
  New-Item -ItemType Directory -Force -Path $runtime, $privateBin, $Prefix | Out-Null
  Write-Host '[2/3] Preparing private pnpm and DSH runtime...'
  $packages = @('pnpm@10.34.9')
  if ($WithCodex) { $packages += '@openai/codex@0.166.0' }
  if ($needDsh) { $packages += '@deepseek-ai/dsh@0.2.2-rc.5' }
  # Keep the upstream DSH entry/tool bytes; repair only private runtime dependencies.
  $runtimePolicy = @'
const fs = require('node:fs');
const file = process.argv[2];
let metadata;
try { metadata = fs.lstatSync(file); } catch (error) { if (error.code !== 'ENOENT') throw error; }
if (metadata && !metadata.isFile()) throw new Error('Invalid private runtime manifest');
const manifest = metadata ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
if (!manifest || typeof manifest !== 'object' || Array.isArray(manifest)) throw new Error('Invalid private runtime manifest');
if (manifest.overrides !== undefined && (!manifest.overrides || typeof manifest.overrides !== 'object' || Array.isArray(manifest.overrides))) throw new Error('Invalid private runtime overrides');
manifest.private = true;
manifest.overrides = { ...manifest.overrides, undici: '8.12.3', 'zod@>=4 <4.6.7': '4.6.7', '@modelcontextprotocol/client': '2.3.1', fflate: '0.8.3' };
fs.writeFileSync(file, JSON.stringify(manifest, null, 2) + '\n', { mode: 0o600 });
'@
  $runtimePolicy | & $nodeProgram - (Join-Path $runtime 'package.json')
  if ($LASTEXITCODE -ne 0) { throw 'Private runtime policy preparation failed' }
  & $npmProgram install --prefix $runtime --ignore-scripts --no-audit --no-fund --registry=https://registry.npmjs.org --strict-ssl=true @packages
  if ($LASTEXITCODE -ne 0) { throw 'Private runtime installation failed' }
  $pnpmScript = Join-Path $runtime 'node_modules/pnpm/bin/pnpm.cjs'
  if (-not (Test-Path -LiteralPath $pnpmScript)) { throw 'pnpm package is incomplete' }
  $pnpmWrapper = "@echo off`r`nsetlocal DisableDelayedExpansion`r`nchcp 65001 >nul`r`n`"$nodeProgram`" `"$pnpmScript`" %*`r`n"
  [IO.File]::WriteAllText((Join-Path $privateBin 'pnpm.cmd'), $pnpmWrapper)
  if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) { [IO.File]::WriteAllText((Join-Path $Prefix 'pnpm.cmd'), $pnpmWrapper) }
  if ($needDsh) {
    $dshScript = Join-Path $runtime 'node_modules/@deepseek-ai/dsh/lib/bin.js'
    if (-not (Test-Path -LiteralPath $dshScript)) { throw 'DSH package is incomplete' }
    $dshWrapper = "@echo off`r`nsetlocal DisableDelayedExpansion`r`nchcp 65001 >nul`r`nset `"PATH=$privateBin;$([IO.Path]::GetDirectoryName($nodeProgram));%PATH%`"`r`n`"$nodeProgram`" `"$dshScript`" %*`r`n"
    $privateDsh = Join-Path $privateBin 'dsh.cmd'
    [IO.File]::WriteAllText($privateDsh, $dshWrapper)
    if (-not (Test-Path (Join-Path $Prefix 'dsh.cmd'))) { [IO.File]::WriteAllText((Join-Path $Prefix 'dsh.cmd'), $dshWrapper) }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $OriginFile) | Out-Null
    [IO.File]::WriteAllText($OriginFile, $dshScript + "`n")
    $script:ManagedDshEntry = $dshScript
  }
  if ($WithCodex) {
    $codexScript = Join-Path $runtime 'node_modules/@openai/codex/bin/codex.js'
    if (-not (Test-Path -LiteralPath $codexScript)) { throw 'login helper is incomplete' }
    [IO.File]::WriteAllText((Join-Path $privateBin 'codex.cmd'), "@echo off`r`nsetlocal DisableDelayedExpansion`r`nchcp 65001 >nul`r`n`"$nodeProgram`" `"$codexScript`" %*`r`n")
    & (Join-Path $privateBin 'codex.cmd') --version
    if ($LASTEXITCODE -ne 0) { throw 'login helper verification failed' }
  }
  $env:Path = "$privateBin;$Prefix;$env:Path"
  & (Join-Path $privateBin 'pnpm.cmd') --version
  if ($LASTEXITCODE -ne 0) { throw 'Private pnpm verification failed' }
  if (Get-Command dsh -ErrorAction SilentlyContinue) { & dsh --version }
  if ($LASTEXITCODE -ne 0) { throw 'DSH verification failed' }
  Write-Host '[3/3] Agent runtime ready. Next: model setup.'
}

if ($RuntimeOnly) { Ensure-AgentRuntime; exit 0 }

function Ensure-Cargo {
  if (Get-Command cargo -ErrorAction SilentlyContinue) { return }
  if ($NoRustup) { throw 'cargo not found (drop -NoRustup to auto-install rustup)' }
  if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    if (Get-Command winget -ErrorAction SilentlyContinue) {
      winget install -e --id Rustlang.Rustup --silent --accept-package-agreements --accept-source-agreements
    } else {
      $init = Join-Path $env:TEMP 'rustup-init.exe'
      # Keep this fixed archive version and digest paired; do not fetch the digest beside the binary.
      $rustupVersion = '1.29.1'
      $expectedHash = '6f4bef66261261fcb43131be8720bab817d403a09edec7455c371974b90bdb7e'
      $url = "https://static.rust-lang.org/rustup/archive/$rustupVersion/x86_64-pc-windows-msvc/rustup-init.exe"
      try {
        Invoke-WebRequest -Uri $url -OutFile $init
        $actualHash = (Get-FileHash -LiteralPath $init -Algorithm SHA256).Hash
        if ($actualHash -ne $expectedHash) { throw 'rustup-init SHA-256 mismatch; refusing to run' }
        & $init -y --profile minimal --default-toolchain stable
      } finally {
        Remove-Item -LiteralPath $init -Force -ErrorAction SilentlyContinue
      }
    }
  }
  $env:PATH = "$env:USERPROFILE/.cargo/bin;$env:PATH"
  if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'cargo still missing after rustup (restart the shell and retry)' }
}

function Add-ToUserPath([string]$Dir) {
  $cur = [Environment]::GetEnvironmentVariable('Path', 'User')
  if ($cur -notlike "*$Dir*") {
    [Environment]::SetEnvironmentVariable('Path', "$cur;$Dir", 'User')
    $env:PATH = "$env:PATH;$Dir"
    Write-Host "added to user PATH: $Dir (new shells pick it up)"
  }
}

function Get-ReleaseDigestManifest([string]$Destination) {
  # Normally the fixed canonical registry. A file:// release base -- which only
  # the tests use -- may instead point RDSH_RELEASE_DIGESTS at a local copy so
  # the offline installer fixture never needs the network. A remote base never
  # consults it: the release origin must not choose the digests that verify its
  # own archive.
  $source = $env:RDSH_RELEASE_DIGESTS
  if (-not [string]::IsNullOrEmpty($source)) {
    if ($env:RDSH_RELEASE_BASE -cnotlike 'file://*') {
      Write-Host 'warning: ignoring RDSH_RELEASE_DIGESTS (needs a file:// RDSH_RELEASE_BASE)'
      $source = ''
    } elseif (-not [System.IO.Path]::IsPathRooted($source)) {
      Write-Host "warning: ignoring RDSH_RELEASE_DIGESTS=$source (needs an absolute path)"
      $source = ''
    }
  }
  if (-not [string]::IsNullOrEmpty($source)) {
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "no local digest registry at $source" }
    Write-Host "warning: using local digest registry $source (file:// release base)"
    Copy-Item -LiteralPath $source -Destination $Destination -Force
    return
  }
  Invoke-WebRequest -Uri $ReleaseDigestsUrl -OutFile $Destination
}

function Read-ReleaseDigestManifest([string]$Path) {
  # Parse the trusted Windows registry the way install.sh's
  # validate_release_digest_manifest parses the Unix one: comments and blank
  # lines are ignored, exactly one 'latest' row names a stable release, every
  # other row pins a known asset of a well-formed version with a 64-hex digest,
  # a version/asset pair never repeats, and the latest release pins the Windows
  # archive itself. Only $ReleaseAsset is known here: the Unix archives live in
  # release-digests.tsv, which this file deliberately does not reuse.
  # Returns @{ Latest = 'vX.Y.Z'; Digests = @{ '<version> <asset>' = '<sha256>' } }
  # or $null when the registry must be refused.
  $versionPattern = '\Av[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?\z'
  $knownAssets = @($ReleaseAsset)
  $latest = ''
  $latestRows = 0
  $latestAssets = 0
  $digests = @{}
  $versions = @{}
  foreach ($line in @(Get-Content -LiteralPath $Path)) {
    if ($line -match '^[ \t]*#' -or $line.Trim().Length -eq 0) { continue }
    $fields = $line.Trim() -split '[ \t]+'
    if ($fields[0] -ceq 'latest') {
      $latestRows++
      if ($latestRows -ne 1 -or $fields.Count -ne 2 -or $fields[1] -cnotmatch $versionPattern -or $fields[1].Contains('-')) { return $null }
      $latest = $fields[1]
      continue
    }
    if ($fields.Count -ne 3 -or $fields[0] -cnotmatch $versionPattern -or $knownAssets -cnotcontains $fields[1] -or $fields[2] -cnotmatch '\A[0-9a-fA-F]{64}\z') { return $null }
    $key = "$($fields[0]) $($fields[1])"
    if ($digests.ContainsKey($key)) { return $null }
    $digests[$key] = $fields[2]
    $versions[$fields[0]] = $true
    if ($fields[0] -ceq $latest) { $latestAssets++ }
  }
  if ($latestRows -ne 1 -or -not $versions.ContainsKey($latest) -or $latestAssets -ne 1) { return $null }
  return @{ Latest = $latest; Digests = $digests }
}

function Assert-ReleaseSha256([string]$Path, [string]$Expected) {
  # install.sh's verify_sha256: only a 64-hex pin is acceptable, and the file's
  # digest is compared case-insensitively.
  if ($Expected -cnotmatch '\A[0-9a-fA-F]{64}\z') { throw 'invalid pinned SHA-256' }
  $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
  if ($actual -ieq $Expected) { Write-Host 'checksum ok'; return }
  throw "release checksum mismatch (expected $Expected, got $actual); refusing install"
}

function Assert-ReleaseArchiveMembers([string]$Archive) {
  # install.sh accepts only an archive whose single member is the rdsh binary,
  # and checks that before extraction so a traversal entry can never be written.
  try { Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue | Out-Null } catch { }
  $zip = $null
  try {
    $zip = [System.IO.Compression.ZipFile]::OpenRead($Archive)
    $members = @($zip.Entries | ForEach-Object { $_.FullName })
  } catch {
    throw "release archive is not a readable zip; refusing install ($($_.Exception.Message))"
  } finally {
    if ($null -ne $zip) { $zip.Dispose() }
  }
  if ($members.Count -ne 1 -or $members[0] -cne $ReleaseMember) {
    throw "release archive must contain only $ReleaseMember; refusing install"
  }
}

function Save-ReleaseAsset([string]$Uri, [string]$OutFile) {
  # A file:// release base exists only for the offline installer fixtures;
  # everything else is https. Invoke-WebRequest cannot read file:// URLs.
  if ($Uri -clike 'file://*') {
    $path = $Uri.Substring('file://'.Length)
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "no local release asset at $path" }
    Copy-Item -LiteralPath $path -Destination $OutFile -Force
    return
  }
  Invoke-WebRequest -Uri $Uri -OutFile $OutFile
}

function Get-PluginDigestManifest([string]$Destination) {
  # The bundled plugins archive has its own ledger, fetched from the same fixed
  # canonical URL as the Windows one. Same trust rule: only a file:// release
  # base (tests) may substitute a local copy, so a remote origin never chooses
  # the digests that verify its own archive.
  $source = $env:RDSH_PLUGIN_DIGESTS
  if (-not [string]::IsNullOrEmpty($source)) {
    if ($env:RDSH_RELEASE_BASE -cnotlike 'file://*') {
      Write-Host 'warning: ignoring RDSH_PLUGIN_DIGESTS (needs a file:// RDSH_RELEASE_BASE)'
      $source = ''
    } elseif (-not [System.IO.Path]::IsPathRooted($source)) {
      Write-Host "warning: ignoring RDSH_PLUGIN_DIGESTS=$source (needs an absolute path)"
      $source = ''
    }
  }
  if (-not [string]::IsNullOrEmpty($source)) {
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "no local plugins digest registry at $source" }
    Copy-Item -LiteralPath $source -Destination $Destination -Force
    return
  }
  Invoke-WebRequest -Uri $PluginDigestsUrl -OutFile $Destination
}

function Read-PluginDigestManifest([string]$Path) {
  # Same shape as Read-ReleaseDigestManifest, but a ledger with no rows is the
  # state before any release publishes the archive: it means 'nothing to
  # install', not 'the ledger is broken'.
  # Returns @{ Latest = 'vX.Y.Z' or ''; Digests = @{ '<version> <asset>' = '<sha256>' } }
  # or $null when the ledger must be refused.
  $versionPattern = '\Av[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?\z'
  $latest = ''
  $latestRows = 0
  $latestAssets = 0
  $rows = 0
  $digests = @{}
  $versions = @{}
  foreach ($line in @(Get-Content -LiteralPath $Path)) {
    if ($line -match '^[ \t]*#' -or $line.Trim().Length -eq 0) { continue }
    $fields = $line.Trim() -split '[ \t]+'
    if ($fields[0] -ceq 'latest') {
      $latestRows++
      if ($latestRows -ne 1 -or $fields.Count -ne 2 -or $fields[1] -cnotmatch $versionPattern -or $fields[1].Contains('-')) { return $null }
      $latest = $fields[1]
      continue
    }
    if ($fields.Count -ne 3 -or $fields[0] -cnotmatch $versionPattern -or $fields[1] -cne $PluginAsset -or $fields[2] -cnotmatch '\A[0-9a-fA-F]{64}\z') { return $null }
    $key = "$($fields[0]) $($fields[1])"
    if ($digests.ContainsKey($key)) { return $null }
    $digests[$key] = $fields[2]
    $versions[$fields[0]] = $true
    $rows++
    if ($fields[0] -ceq $latest) { $latestAssets++ }
  }
  if ($rows -eq 0 -and $latestRows -eq 0) { return @{ Latest = ''; Digests = @{} } }
  if ($latestRows -ne 1 -or -not $versions.ContainsKey($latest) -or $latestAssets -ne 1) { return $null }
  return @{ Latest = $latest; Digests = $digests }
}

function Install-ReleasePlugins([string]$Base, [string]$RequestedVersion, [string]$ShareRoot) {
  # Fetch the bundled plugins archive for the release and unpack it next to the
  # binary, where the launcher already probes for bundled plugins. Returns the
  # plugins directory, or $null when this release ships no archive.
  $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('rdsh-plugins-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Force -Path $tmp | Out-Null
  try {
    $ledger = Join-Path $tmp 'release-plugins-digests.tsv'
    Get-PluginDigestManifest $ledger
    $manifest = Read-PluginDigestManifest $ledger
    if ($null -eq $manifest) { throw 'trusted plugins digest registry is invalid' }
    if ($manifest.Digests.Count -eq 0) { return $null }
    if ([string]::IsNullOrEmpty($RequestedVersion) -or $RequestedVersion -ceq 'latest') { $version = $manifest.Latest }
    else {
      $version = $RequestedVersion
      if (-not $version.StartsWith('v')) { $version = "v$version" }
    }
    if (-not [regex]::IsMatch($version, '\A[0-9A-Za-z.-]+\z') -or
        -not [regex]::IsMatch($version, '\Av[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?\z')) {
      throw "invalid release version: $version"
    }
    $expected = $manifest.Digests["$version $PluginAsset"]
    if ([string]::IsNullOrEmpty($expected)) { throw "no pinned plugins archive for release $version" }
    $archive = Join-Path $tmp 'plugins.tar.gz'
    $url = "$Base/download/$version/$PluginAsset"
    Write-Host "fetching release asset $version/$PluginAsset"
    Save-ReleaseAsset $url $archive
    Assert-ReleaseSha256 $archive $expected
    $tar = Get-Command tar -ErrorAction SilentlyContinue
    if (-not $tar) { throw 'tar.exe is required to unpack the plugins archive' }
    # List before extracting so a traversal entry can never be written.
    $members = @(& $tar.Source -tzf $archive)
    if ($LASTEXITCODE -ne 0) { throw 'could not list the plugins archive' }
    $installerSeen = $false
    foreach ($member in $members) {
      $name = ($member -replace '\\', '/').TrimEnd('/')
      if (($name -ceq 'plugins' -or $name.StartsWith('plugins/')) -and ($name -split '/') -cnotcontains '..') {
        if ($name -ceq 'plugins/install.sh') { $installerSeen = $true }
        continue
      }
      throw "plugins archive contains a path outside plugins/: $name"
    }
    if (-not $installerSeen) { throw 'plugins archive has no plugins/install.sh' }
    $destination = Join-Path $ShareRoot 'plugins'
    New-Item -ItemType Directory -Force -Path $ShareRoot | Out-Null
    # Unpack beside the live tree and swap, so a failure keeps the old plugins.
    $stage = Join-Path $ShareRoot ('.plugins.stage.' + [Guid]::NewGuid().ToString('N'))
    $staged = Join-Path $stage 'plugins'
    $previous = Join-Path $stage 'old'
    $keepStage = $false
    New-Item -ItemType Directory -Path $stage | Out-Null
    try {
      & $tar.Source -xzf $archive -C $stage plugins
      if ($LASTEXITCODE -ne 0) { throw 'could not unpack the plugins archive' }
      if (-not (Test-Path -LiteralPath (Join-Path $staged 'install.sh') -PathType Leaf)) { throw 'plugins archive has no plugins/install.sh' }
      if (Test-Path -LiteralPath $destination) { Move-Item -LiteralPath $destination -Destination $previous }
      try { Move-Item -LiteralPath $staged -Destination $destination }
      catch {
        if (Test-Path -LiteralPath $previous) {
          try { Move-Item -LiteralPath $previous -Destination $destination }
          catch { $keepStage = $true; Write-Host "previous plugins kept at $previous" }
        }
        throw
      }
    } finally {
      if (-not $keepStage) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
    }
    return $destination
  } finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

function Confirm-ChecksumBypass([string]$Version, [string]$Asset) {
  # The escape hatch stays explicit and interactive: -NoChecksum alone is not
  # enough, and the answer must be exactly YES at a terminal.
  if ([Console]::IsInputRedirected) { throw 'checksum bypass requires a terminal for confirmation; refusing' }
  try { $answer = Read-Host "NoChecksum skips SHA-256 verification for $Version/$Asset. Type YES to continue" }
  catch { throw 'could not read checksum-bypass confirmation; refusing' }
  if ($answer -cne 'YES') { throw 'checksum bypass not confirmed; refusing' }
  Write-Host 'checksum bypass confirmed interactively'
}

if ($Restore) {
  $backup = Join-Path $Prefix 'dsh-orig.exe'
  if (-not (Test-Path $backup)) { throw "no backup at $backup" }
  $cur = Join-Path $Prefix 'dsh.exe'
  if ((Test-Path $cur) -and (& $cur doctor 2>$null | Select-String 'rdsh' -Quiet)) {
    Move-Item $backup $cur -Force
    Write-Host 'restored original dsh'
  } else { throw "$cur does not look like rdsh; refusing" }
  exit 0
}

if ($FromRelease) {
  $base = $env:RDSH_RELEASE_BASE
  if ([string]::IsNullOrEmpty($base)) { $base = 'https://github.com/jimoto-no-llm/rustdsh/releases' }
  else { Write-Host 'warning: custom release base in use (RDSH_RELEASE_BASE); the trusted digest registry remains canonical' }
  $tmpd = Join-Path ([System.IO.Path]::GetTempPath()) ("rdsh-rel-" + [System.Guid]::NewGuid().ToString("N"))
  New-Item -ItemType Directory -Force -Path $tmpd | Out-Null
  try {
    $manifest = $null
    # latest always resolves through the registry; a pinned -Version skips it
    # only under the explicit bypass, which still needs a typed YES below.
    if (-not $NoChecksum -or $Version -ceq 'latest') {
      $manifestPath = Join-Path $tmpd 'release-digests-windows.tsv'
      try { Get-ReleaseDigestManifest $manifestPath }
      catch { throw "could not fetch the trusted release digest registry; refusing release install ($($_.Exception.Message))" }
      $manifest = Read-ReleaseDigestManifest $manifestPath
      if ($null -eq $manifest) { throw 'trusted release digest registry is invalid; refusing release install' }
    }
    if ($Version -ceq 'latest') { $version = $manifest.Latest }
    else {
      $version = $Version
      if (-not $version.StartsWith('v')) { $version = "v$version" }
    }
    # The version is interpolated into the download URL, so reject anything
    # outside its alphabet first. \A..\z matches the whole value, not the first
    # line of a value such as a version plus a newline and more path.
    if (-not [regex]::IsMatch($version, '\A[0-9A-Za-z.-]+\z') -or
        -not [regex]::IsMatch($version, '\Av[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?\z')) {
      throw "invalid release version: $version"
    }
    $expectedHash = ''
    if ($null -ne $manifest) {
      $expectedHash = $manifest.Digests["$version $ReleaseAsset"]
      if ([string]::IsNullOrEmpty($expectedHash) -and -not $NoChecksum) {
        throw "no pinned checksum for release $version asset $ReleaseAsset; refusing release install"
      }
    }
    $url = "$base/download/$version/$ReleaseAsset"
    Write-Host "fetching $url"
    if ($NoChecksum) { Confirm-ChecksumBypass $version $ReleaseAsset }
    Invoke-WebRequest -Uri $url -OutFile (Join-Path $tmpd 'pkg.zip')
    if (-not $NoChecksum) { Assert-ReleaseSha256 (Join-Path $tmpd 'pkg.zip') $expectedHash }
    Assert-ReleaseArchiveMembers (Join-Path $tmpd 'pkg.zip')
    Expand-Archive -Path (Join-Path $tmpd 'pkg.zip') -DestinationPath $tmpd -Force
    $builtExe = Join-Path $tmpd 'rdsh.exe'
    if (-not (Test-Path -LiteralPath $builtExe -PathType Leaf)) { throw 'release archive has no rdsh.exe' }
    & $builtExe --version | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "release rdsh.exe failed to run (exit $LASTEXITCODE); refusing install" }
    New-Item -ItemType Directory -Force -Path $Prefix | Out-Null
    Copy-Item $builtExe (Join-Path $Prefix 'rdsh.exe') -Force
  } finally { Remove-Item $tmpd -Recurse -Force -ErrorAction SilentlyContinue }
} else {
  Ensure-Cargo
  & cargo build --release --manifest-path (Join-Path $Repo 'Cargo.toml')
  New-Item -ItemType Directory -Force -Path $Prefix | Out-Null
  Copy-Item (Join-Path $Repo 'target/release/rdsh.exe') (Join-Path $Prefix 'rdsh.exe') -Force
}
Write-Host "installed $(Join-Path $Prefix 'rdsh.exe')"
Add-ToUserPath $Prefix

if ($AsDsh) {
  $dsh = Join-Path $Prefix 'dsh.exe'
  $backup = Join-Path $Prefix 'dsh-orig.exe'
  $found = Get-Command dsh -ErrorAction SilentlyContinue
  if (Test-Path $backup) { throw "backup exists: $backup (use -Restore first)" }
  if ($found -and ($found.Source -ne $dsh)) {
    Copy-Item $found.Source $backup -Force
    New-Item -ItemType Directory -Force -Path (Split-Path $OriginFile) | Out-Null
    if ($script:ManagedDshEntry) { [IO.File]::WriteAllText($OriginFile, $script:ManagedDshEntry + "`n") } else { [IO.File]::WriteAllText($OriginFile, $backup + "`n") }
    Write-Host "backed up original dsh -> $backup"
  } elseif (-not $found) {
    Write-Host 'no existing dsh on PATH; rdsh will be found as dsh via Prefix'
  }
  Copy-Item (Join-Path $Prefix 'rdsh.exe') $dsh -Force
  Write-Host "installed rdsh as $dsh (revert: .\install.ps1 -Restore)"
}

if ($Wsl) {
  if (-not (Get-Command wsl -ErrorAction SilentlyContinue)) { throw 'wsl not found' }
  $nix = ((& wsl wslpath -a "$Repo") | Out-String).Trim()
  $wargs = @()
  if ($AsDsh) { $wargs += '--as-dsh' }
  if ($NoRustup) { $wargs += '--no-rustup' }
  if ($Desktop) { $wargs += '--desktop' }
  & wsl bash "$nix/install.sh" @wargs
}

Write-Host '--- rdsh doctor ---'
& (Join-Path $Prefix 'rdsh.exe') doctor | Select-Object -First 12

# The web profile gets the essential rdsh plugins (Settings -> rdsh tab, update
# banner, phone-width layout). A checkout attaches them from its own plugins/
# directory; a release-only install fetches the bundled tree that CD publishes
# next to the release archives. Neither path fails the install.
Ensure-AgentRuntime
$rdshExe = Join-Path $Prefix 'rdsh.exe'
if ($env:RDSH_SKIP_PLUGINS -ne '1') {
  $checkoutPlugins = Join-Path $Repo 'plugins'
  $pluginsAttached = $false
  if (Test-Path -LiteralPath (Join-Path $checkoutPlugins 'install.sh') -PathType Leaf) {
    & $rdshExe plugins install --profile web --plugins-dir $checkoutPlugins
    $pluginsAttached = ($LASTEXITCODE -eq 0)
  } else {
    if ([string]::IsNullOrEmpty($base)) { $base = 'https://github.com/jimoto-no-llm/rustdsh/releases' }
    $shareRoot = Join-Path (Split-Path -Parent $Prefix) 'share/rdsh'
    try {
      $unpackedPlugins = Install-ReleasePlugins $base $Version $shareRoot
      if ($null -eq $unpackedPlugins) {
        Write-Host 'note: this release ships no bundled plugins archive; the rdsh settings tab stays off'
      } else {
        & $rdshExe plugins install --profile web
        $pluginsAttached = ($LASTEXITCODE -eq 0)
      }
    } catch {
      Write-Host "note: could not fetch the bundled plugins archive ($($_.Exception.Message))"
      Write-Host 'next: clone the repository and run rdsh plugins install --profile web --plugins-dir .\plugins'
    }
  }
  if ($pluginsAttached) { Write-Host 'note: restart the web UI to load the settings tab and the update banner' }
  else { Write-Host 'note: the rdsh settings tab stays off until the plugins are attached' }
}

# DeepSeek Harness Desktop (Electron) keeps its own reserved profile; the npm
# dsh CLI cannot manage it, so plugin attachment goes through the Desktop
# command runtime. Detection is read-only and never fails the install.
$rdshExe = Join-Path $Prefix 'rdsh.exe'
$desktopStatus = & $rdshExe desktop status 2>$null
if ($desktopStatus -match 'desktop profile: .*(initialized)') {
  if ($Desktop) {
    Write-Host '--- DeepSeek Harness Desktop ---'
    & $rdshExe desktop install --plugins-dir (Join-Path $Repo 'plugins') --compute
    if ($LASTEXITCODE -eq 0) {
      Write-Host 'note: quit and reopen DeepSeek Harness to load the plugins'
    } else {
      Write-Host "note: Desktop plugin attach failed; run 'rdsh desktop status' for the next step"
    }
  } else {
    Write-Host "next: rdsh desktop install --plugins-dir . attaches the rdsh plugins to the Desktop app"
  }
}

# First run for people who have never used a terminal tool: offer the original
# dsh when npm can install it, add a Start menu entry that reopens setup, and
# open the browser setup screen. Only at an interactive console, never in CI.
# Japanese text is base64 UTF-8: this file stays ASCII (no BOM before the
# shebang) and Windows PowerShell 5.1 would misread raw UTF-8.
$Interactive = [Environment]::UserInteractive -and -not [Console]::IsInputRedirected -and -not $env:CI
$Ja = (Get-UICulture).Name -like 'ja*'
function Text([string]$JaBase64, [string]$EnText) {
  if ($Ja) { [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($JaBase64)) } else { $EnText }
}
if ($Interactive -and -not $NoSetup) {
  try {
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'rdsh'
    New-Item -ItemType Directory -Force -Path $menu | Out-Null
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut((Join-Path $menu (Text 'cmRzaCDjgrvjg4Pjg4jjgqLjg4Pjg5cubG5r' 'rdsh setup.lnk')))
    $link.TargetPath = Join-Path $Prefix 'rdsh.exe'
    $link.Arguments = 'setup --web'
    $link.WorkingDirectory = $env:USERPROFILE
    $link.IconLocation = (Join-Path $Prefix 'rdsh.exe') + ',0'
    $link.Description = 'rdsh first-run setup'
    $link.Save()
    Write-Host (Text '44K544K/44O844OI44Oh44OL44Ol44O844Gr44CMcmRzaCDjgrvjg4Pjg4jjgqLjg4Pjg5fjgI3jgpLov73liqDjgZfjgb7jgZfjgZ/vvIjjgYLjgajjgYvjgonoqK3lrprjgpLplovjgY3nm7TjgZvjgb7jgZnvvIk=' "added 'rdsh setup' to the Start menu (reopen setup any time)")
  } catch { Write-Host ((Text '44K544K/44O844OI44Oh44OL44Ol44O844G444Gu6L+95Yqg44Gv44K544Kt44OD44OX44GX44G+44GX44GfOiA=' 'skipped the Start menu shortcut: ') + $_.Exception.Message) }
  Write-Host (Text '44OW44Op44Km44K244Gn44K744OD44OI44Ki44OD44OX55S76Z2i44KS6ZaL44GN44G+44GZ44CC57WC44KP44Gj44Gf44KJ55S76Z2i44Gu44CM44K744OD44OI44Ki44OD44OX44KS57WC44GI44KL44CN44KS5oq844GX44Gm44GP44Gg44GV44GE44CC' 'Opening the setup screen in your browser. Press "Finish setup" there when you are done.')
  & (Join-Path $Prefix 'rdsh.exe') setup --web
} else {
  Write-Host "next: run 'rdsh setup --web' to connect a model in your browser (GPT subscription via OAuth needs no API key)"
}
