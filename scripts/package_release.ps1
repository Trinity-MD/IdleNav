param(
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

if (-not $Version) {
    $cargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
    if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        throw "Could not determine version from Cargo.toml"
    }
}

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin;$env:PATH"

$running = Get-Process -Name "idlenav" -ErrorAction SilentlyContinue
if ($running) {
    throw "idlenav.exe is currently running (PID $($running[0].Id)). Close IdleNav before building the release package."
}

Write-Host "==> Building IdleNav v$Version (release)..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed with exit code $LASTEXITCODE"
}

$ReleaseDir = Join-Path $RepoRoot "target\x86_64-pc-windows-gnullvm\release"
$ExePath = Join-Path $ReleaseDir "idlenav.exe"
$DllPath = Join-Path $ReleaseDir "WebView2Loader.dll"

if (-not (Test-Path $ExePath)) { throw "Missing $ExePath" }
if (-not (Test-Path $DllPath)) { throw "Missing $DllPath" }

$DistDir = Join-Path $RepoRoot "dist"
$StageDir = Join-Path $DistDir "stage"
$ExtDestDir = Join-Path $StageDir "extensions\blockidle-estado-extensao"
$ExtSrcDir = Join-Path $RepoRoot "extensions\blockidle-estado-extensao\v2"

if (Test-Path $StageDir) {
    Remove-Item $StageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $ExtDestDir -Force | Out-Null

Copy-Item $ExePath (Join-Path $StageDir "idlenav.exe") -Force
Copy-Item $DllPath (Join-Path $StageDir "WebView2Loader.dll") -Force
Copy-Item (Join-Path $RepoRoot "LICENSE") (Join-Path $StageDir "LICENSE") -Force

foreach ($extFile in @("manifest.json", "content.js", "catalog_fallback.js", "README.md")) {
    $srcFile = Join-Path $ExtSrcDir $extFile
    if (-not (Test-Path $srcFile)) {
        throw "Missing extension asset: $srcFile"
    }
    Copy-Item $srcFile (Join-Path $ExtDestDir $extFile) -Force
}

$ZipName = "IdleNav-Portable-v$Version.zip"
$ZipPath = Join-Path $DistDir $ZipName
if (Test-Path $ZipPath) {
    Remove-Item $ZipPath -Force
}
Write-Host "==> Creating portable ZIP: $ZipName" -ForegroundColor Cyan
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal

$IsccCandidates = @(
    (Get-Command "iscc" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe",
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")
) | Where-Object { $_ -and (Test-Path $_) }

$IsccExe = $IsccCandidates | Select-Object -First 1
if (-not $IsccExe) {
    throw "Inno Setup 6 (ISCC.exe) not found. Install JRSoftware.InnoSetup before packaging the installer."
}

$IssPath = Join-Path $RepoRoot "installer\idlenav.iss"
$SetupName = "IdleNav-Setup-v$Version.exe"
$SetupPath = Join-Path $DistDir $SetupName
if (Test-Path $SetupPath) {
    Remove-Item $SetupPath -Force
}

Write-Host "==> Building Inno Setup installer: $SetupName" -ForegroundColor Cyan
& $IsccExe "/DMyAppVersion=$Version" $IssPath
if ($LASTEXITCODE -ne 0) {
    throw "ISCC.exe failed with exit code $LASTEXITCODE"
}

if (-not (Test-Path $SetupPath)) {
    throw "Expected installer was not created: $SetupPath"
}

$ShaPath = Join-Path $DistDir "SHA256SUMS.txt"
$shaLines = @()
foreach ($artifact in @($SetupPath, $ZipPath)) {
    $hash = (Get-FileHash $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
    $name = Split-Path -Leaf $artifact
    $shaLines += "$hash  $name"
}
Set-Content -Path $ShaPath -Value $shaLines -Encoding UTF8

Write-Host "==> Release artifacts ready in ${DistDir}:" -ForegroundColor Green
Get-Item $SetupPath, $ZipPath, $ShaPath | Select-Object Name, Length, LastWriteTime
