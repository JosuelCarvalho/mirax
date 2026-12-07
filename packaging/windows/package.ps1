<#
.SYNOPSIS
  Gera os pacotes do Mirax para Windows em dist\:
    mirax-<versão>-x86_64-windows.zip        (versão portátil)
    mirax-<versão>-x86_64-windows-setup.exe  (instalador Inno Setup, por usuário)
    SHA256SUMS                               (dos dois arquivos acima)

  Esses nomes são um contrato com o atualizador do app
  (crates/mirax-infrastructure/src/update/assets.rs): não renomeie.

.PARAMETER SkipBuild
  Usa os .exe já compilados em target\release (não roda o cargo).

.EXAMPLE
  pwsh packaging/windows/package.ps1
#>
param(
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Dist = Join-Path $Root 'dist'
$Bin = Join-Path $Root 'target\release'

# Versão do [workspace.package] do Cargo.toml (fonte única da versão).
$cargo = Get-Content (Join-Path $Root 'Cargo.toml') -Raw
$section = [regex]::Match($cargo, '(?ms)^\[workspace\.package\](.*?)(^\[|\z)').Groups[1].Value
$Version = [regex]::Match($section, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $Version) { throw 'versão não encontrada em [workspace.package] do Cargo.toml' }
Write-Host "Mirax $Version"

if (-not $SkipBuild) {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'cargo build falhou' }
}
foreach ($exe in 'mirax.exe', 'mirax-overlay.exe') {
    if (-not (Test-Path (Join-Path $Bin $exe))) { throw "não encontrado: $Bin\$exe" }
}

New-Item -ItemType Directory -Force -Path $Dist | Out-Null
$ZipName = "mirax-$Version-x86_64-windows.zip"
$SetupName = "mirax-$Version-x86_64-windows-setup.exe"

# --- .zip portátil: uma pasta raiz com os dois .exe, licença e leia-me ---
$StageRoot = Join-Path ([IO.Path]::GetTempPath()) "mirax-pacote-$([guid]::NewGuid())"
$Stage = Join-Path $StageRoot "mirax-$Version-x86_64-windows"
New-Item -ItemType Directory -Force -Path $Stage | Out-Null
try {
    Copy-Item (Join-Path $Bin 'mirax.exe'), (Join-Path $Bin 'mirax-overlay.exe') $Stage
    Copy-Item (Join-Path $Root 'LICENSE') (Join-Path $Stage 'LICENSE.txt')
    Copy-Item (Join-Path $Root 'README.md'), (Join-Path $Root 'CHANGELOG.md') $Stage
    $Zip = Join-Path $Dist $ZipName
    if (Test-Path $Zip) { Remove-Item $Zip }
    Compress-Archive -Path $Stage -DestinationPath $Zip -CompressionLevel Optimal
} finally {
    Remove-Item -Recurse -Force $StageRoot -ErrorAction SilentlyContinue
}
Write-Host "OK: dist\$ZipName"

# --- Instalador (Inno Setup 6) ---
# (Sintaxe compatível com o Windows PowerShell 5.1 e com o pwsh 7.)
$iscc = $null
$found = Get-Command iscc.exe -ErrorAction SilentlyContinue
if ($found) { $iscc = $found.Source }
if (-not $iscc) {
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    )
    $iscc = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}
if (-not $iscc) { throw 'ISCC.exe (Inno Setup 6) não encontrado. Instale: choco install innosetup' }
& $iscc /Qp "/DAppVersion=$Version" "/DRepoDir=$Root" "/DBinDir=$Bin" "/DOutputDir=$Dist" `
    (Join-Path $PSScriptRoot 'mirax.iss')
if ($LASTEXITCODE -ne 0) { throw 'iscc falhou' }
if (-not (Test-Path (Join-Path $Dist $SetupName))) { throw "instalador não gerado: $SetupName" }
Write-Host "OK: dist\$SetupName"

# --- SHA256SUMS no formato do sha256sum (minúsculas, dois espaços, LF) ---
$lines = foreach ($name in $ZipName, $SetupName) {
    $hash = (Get-FileHash -Algorithm SHA256 (Join-Path $Dist $name)).Hash.ToLowerInvariant()
    "$hash  $name"
}
$sums = ($lines -join "`n") + "`n"
[IO.File]::WriteAllText((Join-Path $Dist 'SHA256SUMS'), $sums, (New-Object Text.UTF8Encoding $false))
Write-Host "OK: dist\SHA256SUMS"
Get-Content (Join-Path $Dist 'SHA256SUMS')
