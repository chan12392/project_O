# Build-time bundle only: installation needs neither a network connection nor Node on the user's PATH.
[CmdletBinding()]
param([string]$StageDir)

$ErrorActionPreference = 'Stop'
$revision = 'a4c0349dc3138577da6bd95c2fcc8f42baf64f02'
$srcTauri = Join-Path (Split-Path -Parent $PSScriptRoot) 'app/src-tauri'
$ownsStage = [string]::IsNullOrWhiteSpace($StageDir)
# Default: the gitignored target folder, on the repository's drive (see ConvertTo-ResourceKey).
$stage = if ($ownsStage) { Join-Path (Split-Path -Parent $PSScriptRoot) ('target/grafly-stage-' + [Guid]::NewGuid().ToString('N').Substring(0, 8)) } else { [IO.Path]::GetFullPath($StageDir) }
$source = Join-Path $stage 'source'
$bundle = Join-Path $stage 'bundle/grafly'
$node = (Get-Command node.exe -ErrorAction Stop).Source
$nodeVersion = (& $node --version).Trim()
if ($LASTEXITCODE -ne 0 -or $nodeVersion -notmatch '^v\d+\.\d+\.\d+$') { throw 'Could not determine the bundled Node version' }
if ([version]$nodeVersion.Substring(1) -lt [version]'22.12.0') { throw 'Grafly requires Node 22.12 or later' }
if ((& $node -p 'process.arch') -ne 'x64' -or $LASTEXITCODE -ne 0) { throw 'The Windows installer requires an x64 Node runtime' }

try {
    New-Item -ItemType Directory -Path $bundle -Force | Out-Null

    $shasumsPath = Join-Path $stage 'NODE-SHASUMS256.txt'
    Invoke-WebRequest -Uri "https://nodejs.org/dist/$nodeVersion/SHASUMS256.txt" -OutFile $shasumsPath
    $shasums = Get-Content -LiteralPath $shasumsPath -Raw
    $expectedNode = [regex]::Match($shasums, '(?m)^([0-9a-f]{64})\s+win-x64/node\.exe\r?$')
    if (-not $expectedNode.Success) { throw "Could not find win-x64/node.exe in official Node $nodeVersion SHASUMS256.txt" }
    $actualNodeSha = (Get-FileHash -LiteralPath $node -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualNodeSha -ne $expectedNode.Groups[1].Value) {
        throw "Bundled Node SHA-256 ($actualNodeSha) did not match official Node $nodeVersion win-x64/node.exe ($($expectedNode.Groups[1].Value))"
    }

    $oldPrompt = [Environment]::GetEnvironmentVariable('GIT_TERMINAL_PROMPT', 'Process')
    try {
        $env:GIT_TERMINAL_PROMPT = '0'
        & git clone --no-checkout --filter=blob:none https://github.com/chan12392/grafly.git $source | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'Could not fetch the pinned Grafly source' }
        & git -C $source checkout --detach $revision | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'Could not check out the pinned Grafly revision' }
        $actualRevision = (& git -C $source rev-parse HEAD).Trim()
        if ($LASTEXITCODE -ne 0 -or $actualRevision -ne $revision) { throw 'Grafly revision did not match' }
    } finally { [Environment]::SetEnvironmentVariable('GIT_TERMINAL_PROMPT', $oldPrompt, 'Process') }

    Push-Location $source
    try {
        & npm ci --omit=dev --omit=optional --ignore-scripts --no-audit --no-fund | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'Could not install Grafly runtime dependencies' }
        & npm audit --omit=dev --omit=optional --ignore-scripts --audit-level=low | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'Bundled Grafly runtime dependencies failed npm audit' }
    } finally { Pop-Location }

    foreach ($name in @('dist', 'node_modules', 'scripts', 'service', 'native', 'docs', 'THIRD_PARTY_NOTICES')) {
        $inputDir = Get-Item -LiteralPath (Join-Path $source $name) -Force
        $links = @($inputDir) + @(Get-ChildItem -LiteralPath $inputDir.FullName -Recurse -Force | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint })
        if (@($links | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }).Count -gt 0) { throw "Linked Grafly package content is not accepted: $name" }
        Copy-Item -LiteralPath $inputDir.FullName -Destination $bundle -Recurse
    }
    foreach ($name in @('package.json', 'package-lock.json', 'LICENSE', 'README.md', 'SECURITY.md', 'CONTRIBUTING.md', 'TELEMETRY.md')) {
        Copy-Item -LiteralPath (Join-Path $source $name) -Destination $bundle
    }
    Copy-Item -LiteralPath $node -Destination (Join-Path $bundle 'node.exe')
    Invoke-WebRequest -Uri "https://raw.githubusercontent.com/nodejs/node/$nodeVersion/LICENSE" -OutFile (Join-Path $bundle 'NODE-LICENSE.txt')
    # The published standardwebhooks package omits a license file; keep the MIT library license (libraries/LICENSE, not the spec repo root Apache-2.0 LICENSE).
    Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/standard-webhooks/standard-webhooks/b4d2c14fc5b4ccff3ff271e3b087dff812254c59/libraries/LICENSE' -OutFile (Join-Path $bundle 'STANDARD-WEBHOOKS-UPSTREAM-LICENSE.txt')
    & $node (Join-Path $PSScriptRoot 'check-grafly-licenses.mjs') $bundle | Out-Host
    if ($LASTEXITCODE -ne 0) { throw 'Grafly runtime license verification failed' }

    $shim = Join-Path $stage 'bundle/grafly.cmd'
    @'
@echo off
"%~dp0grafly\node.exe" "%~dp0grafly\dist\entry.js" %*
'@ | Set-Content -LiteralPath $shim -Encoding ascii
    # Tauri resolves resource keys against app/src-tauri and drops the drive letter of an absolute
    # key (C:/x became /x on the current drive, which broke builds of a repository on another drive
    # than TEMP), so the keys are relative paths.
    function ConvertTo-ResourceKey([string]$Path) {
        $relative = [IO.Path]::GetRelativePath($srcTauri, $Path)
        if ([IO.Path]::IsPathRooted($relative)) { throw "The Grafly stage must be on the repository's drive: $Path" }
        $relative.Replace('\', '/')
    }
    $resources = [ordered]@{}
    $resources[((ConvertTo-ResourceKey $bundle) + '/')] = 'grafly/'
    $resources[(ConvertTo-ResourceKey $shim)] = 'grafly.cmd'
    $config = Join-Path $stage 'grafly.tauri.json'
    [IO.File]::WriteAllText($config, (@{ bundle = @{ resources = $resources } } | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
    Write-Output $config
} catch {
    if ($ownsStage -and (Test-Path -LiteralPath $stage)) {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
    throw
}
