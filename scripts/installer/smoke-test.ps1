# Installer smoke test: silent install -> files, registry, o.exe, bundled Grafly -> silent uninstall.
#
# release.yml runs this before it publishes (ADR-0038), installer.yml on installer-related PRs.
# Meant for a disposable CI runner: it installs under -WorkRoot (default RUNNER_TEMP, else TEMP),
# opens no window and stops before touching anything when project_O is already installed.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Setup,
    # Also require valid Authenticode signatures on the installed project_O.exe and o.exe.
    [switch]$Signed,
    [string]$WorkRoot = $(if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() })
)
$ErrorActionPreference = 'Stop'

function Assert-That([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Invoke-O([string[]]$Arguments) {
    $out = & $o @Arguments | Out-String
    Write-Host "o $($Arguments -join ' ') -> exit $LASTEXITCODE"
    Write-Host $out
    Assert-That ($LASTEXITCODE -eq 0) "o $($Arguments -join ' ') failed (exit $LASTEXITCODE)"
    $out
}

$setupPath = (Resolve-Path -LiteralPath $Setup).Path
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\project_O'
Assert-That (-not (Test-Path -LiteralPath $uninstallKey)) 'project_O is already installed on this machine; leave it intact'
$work = Join-Path $WorkRoot ('project_O-smoke-' + [Guid]::NewGuid().ToString('N'))
$dir = Join-Path $work 'app'
# NSIS: /D= comes last and unquoted.
$install = Start-Process -FilePath $setupPath -ArgumentList "/S /D=$dir" -WindowStyle Hidden -Wait -PassThru
Assert-That ($install.ExitCode -eq 0) "silent install failed (exit $($install.ExitCode))"
foreach ($name in 'project_O.exe', 'o.exe', 'o-uninstall-data.exe', 'uninstall.exe', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'THIRD_PARTY_LICENSES.txt', 'grafly.cmd', 'grafly/node.exe', 'grafly/dist/entry.js', 'grafly/NODE-LICENSE.txt', 'grafly/NPM-LICENSES.txt') {
    Assert-That (Test-Path -LiteralPath (Join-Path $dir $name)) "missing installed file: $name"
}
$entry = Get-ItemProperty -LiteralPath $uninstallKey
Assert-That ($entry.UninstallString.Trim('"') -eq (Join-Path $dir 'uninstall.exe')) 'uninstall registry entry points elsewhere'
if ($Signed) {
    foreach ($name in 'project_O.exe', 'o.exe') {
        $status = (Get-AuthenticodeSignature -LiteralPath (Join-Path $dir $name)).Status
        Assert-That ($status -eq 'Valid') "installed $name is not validly signed ($status)"
    }
}

$o = Join-Path $dir 'o.exe'
$about = Invoke-O @('about', '--json') | ConvertFrom-Json
Assert-That ([bool]$about.version) 'o about --json has no version'
Assert-That (@($about.capabilities).Count -gt 0) 'o about --json has no capabilities'
$ram = Invoke-O @('ram', '--json') | ConvertFrom-Json
Assert-That ($null -ne $ram.enabled -and $null -ne $ram.percent) 'o ram --json is missing enabled/percent'
$project = Join-Path $work 'project'
New-Item -ItemType Directory -Path $project | Out-Null
[IO.File]::WriteAllText((Join-Path $project 'example.rs'), 'pub fn project_o_smoke(x: i32) -> i32 { x + 1 }')
git -C $project init --quiet
Assert-That ($LASTEXITCODE -eq 0) 'smoke project git init failed'
# Do not let an independently installed Node or Grafly satisfy this test.
$oldPath = $env:PATH
$gitDir = Split-Path -Parent (Get-Command git.exe).Source
try {
    $env:PATH = "$dir;$gitDir;$env:SystemRoot\System32;$env:SystemRoot"
    $built = Invoke-O @('graph', 'build', '--project', $project) | ConvertFrom-Json
    Assert-That ($built.ok -eq $true) 'bundled Grafly build failed'
    $answer = Invoke-O @('graph', 'ask', '--project', $project, 'project_o_smoke') | ConvertFrom-Json
    Assert-That (@($answer.hits | Where-Object { $_.title -like '*project_o_smoke*' }).Count -gt 0) 'bundled Grafly could not find the fixture symbol'
} finally { $env:PATH = $oldPath }
$plan = Join-Path $work 'plan.json'
@{
    title = 'release smoke'
    project = $project
    cards = @(
        @{ id = 'a'; provider = 'claude'; task = 'Create hello.txt containing hi.'; resources = @(@{ kind = 'project-path'; key = 'hello.txt'; mode = 'write' }) }
        @{ id = 'b'; provider = 'codex'; effort = 'low'; task = 'Create world.txt containing hi.'; resources = @(@{ kind = 'project-path'; key = 'world.txt'; mode = 'write' }) }
    )
} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $plan -Encoding utf8
# Policy check only: nothing is dispatched. `--profile own`: on the default project_O profile a
# Codex card needs the one-time sandbox check first (profile-not-ready, ADR-0040 amendment 1),
# which takes a logged-in Codex and a model call, so a fresh runner can never pass it.
Invoke-O @('check', '--profile', 'own', $plan) | Out-Null

$uninstall = Start-Process -FilePath (Join-Path $dir 'uninstall.exe') -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
Assert-That ($uninstall.ExitCode -eq 0) "silent uninstall failed (exit $($uninstall.ExitCode))"
# The NSIS uninstaller finishes from a temporary copy; give it a moment.
$deadline = (Get-Date).AddSeconds(60)
while (((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $uninstallKey)) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
Assert-That (-not (Test-Path -LiteralPath (Join-Path $dir 'project_O.exe'))) 'app files remain after uninstall'
Assert-That (-not (Test-Path -LiteralPath (Join-Path $dir 'o.exe'))) 'o.exe remains after uninstall'
Assert-That (-not (Test-Path -LiteralPath $uninstallKey)) 'uninstall registry key remains'
Write-Host 'PASS installer smoke: install, bundled Grafly, o about/ram/check, uninstall'
