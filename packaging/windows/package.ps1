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

  Assinatura de código (opcional): se a variável de ambiente
  MIRAX_SIGN_THUMBPRINT trouxer o SHA-1 de um certificado do repositório do
  usuário (Cert:\CurrentUser\My), os dois .exe, o instalador e o
  desinstalador são assinados com o signtool (SHA-256 + carimbo de data/hora).
  MIRAX_SIGN_TIMESTAMP_URL troca o servidor de carimbo. Sem a variável, nada
  é assinado. Ver docs/WINDOWS-ASSINATURA.md.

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

# --- Assinatura (opcional) ---
$Thumb = $env:MIRAX_SIGN_THUMBPRINT
$Stamp = if ($env:MIRAX_SIGN_TIMESTAMP_URL) { $env:MIRAX_SIGN_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }
$SignTool = $null
if ($Thumb) {
    $found = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($found) { $SignTool = $found.Source }
    if (-not $SignTool) {
        $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        $SignTool = Get-ChildItem $kits -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } |
            Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $SignTool) { throw 'MIRAX_SIGN_THUMBPRINT definido, mas signtool.exe (Windows SDK) não foi encontrado' }
    Write-Host "Assinando com o certificado $Thumb ($SignTool)"
}

function Invoke-Sign {
    param([string[]]$Files)
    if (-not $Thumb) { return }
    & $SignTool sign /fd sha256 /tr $Stamp /td sha256 /sha1 $Thumb @Files
    if ($LASTEXITCODE -ne 0) { throw "signtool falhou em: $($Files -join ', ')" }
}

New-Item -ItemType Directory -Force -Path $Dist | Out-Null
# Assinados antes de entrar no .zip e no instalador.
Invoke-Sign -Files (Join-Path $Bin 'mirax.exe'), (Join-Path $Bin 'mirax-overlay.exe')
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
$isccArgs = @('/Qp', "/DAppVersion=$Version", "/DRepoDir=$Root", "/DBinDir=$Bin", "/DOutputDir=$Dist")
if ($Thumb) {
    # O Inno assina o instalador e o desinstalador com este comando ($q = aspas,
    # $f = arquivo). O SHA-1 não é segredo; a chave privada fica no repositório
    # de certificados.
    $isccArgs += '/DSigned=1'
    $isccArgs += ('/Smirax=$q' + $SignTool + '$q sign /fd sha256 /tr ' + $Stamp + ' /td sha256 /sha1 ' + $Thumb + ' $f')
}
& $iscc @isccArgs (Join-Path $PSScriptRoot 'mirax.iss')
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
