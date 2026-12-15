$ErrorActionPreference = "Stop"

$LauncherRoot = Split-Path -Parent $PSScriptRoot
$Version = (Get-Content "$LauncherRoot\package.json" | ConvertFrom-Json).version
$OutDir = Join-Path $LauncherRoot "release_v$Version"
$StageDir = "D:\FMRedux\.tmp\portable_stage_$Version"

$env:TEMP = "D:\FMRedux\.tmp"
$env:TMP = "D:\FMRedux\.tmp"
$env:PATH = "D:\FMRedux\.tools\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
New-Item -ItemType Directory -Force -Path $env:TEMP, $OutDir, $StageDir | Out-Null

Write-Host "[1/5] Running Rust unit & integration tests..." -ForegroundColor Cyan
Push-Location "$LauncherRoot\src-tauri"
cargo test
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
Pop-Location

Write-Host "[2/5] Building frontend (tsc && vite build)..." -ForegroundColor Cyan
Push-Location $LauncherRoot
pnpm build
if ($LASTEXITCODE -ne 0) { throw "pnpm build failed" }

Write-Host "[3/5] Building Tauri release executable & NSIS installer..." -ForegroundColor Cyan
pnpm tauri build
if ($LASTEXITCODE -ne 0) { throw "pnpm tauri build failed" }
Pop-Location

Write-Host "[4/5] Packaging deliverables & SHA256SUMS.txt..." -ForegroundColor Cyan
$NsisSetup = Get-ChildItem "$LauncherRoot\src-tauri\target\release\bundle\nsis\*${Version}*-setup.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $NsisSetup) { throw "NSIS setup for v$Version not found!" }
$SetupName = "FMRedux_Launcher_${Version}_x64-setup.exe"
$SetupDest = Join-Path $OutDir $SetupName
Copy-Item $NsisSetup.FullName $SetupDest -Force

Copy-Item "$LauncherRoot\src-tauri\target\release\FMReduxLauncher.exe" "$StageDir\FMReduxLauncher.exe" -Force
Copy-Item "$LauncherRoot\src-tauri\target\release\WebView2Loader.dll" "$StageDir\WebView2Loader.dll" -Force
Copy-Item "$LauncherRoot\LICENSE" "$StageDir\LICENSE" -Force
Copy-Item "$LauncherRoot\DISCLAIMER.md" "$StageDir\DISCLAIMER.md" -Force

$ZipName = "FMRedux_Launcher_${Version}_portable_x64.zip"
$ZipDest = Join-Path $OutDir $ZipName
if (Test-Path $ZipDest) { Remove-Item $ZipDest -Force }
Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipDest -CompressionLevel Optimal
Remove-Item $StageDir -Recurse -Force

$SetupHash = (Get-FileHash $SetupDest -Algorithm SHA256).Hash.ToLower()
$ZipHash = (Get-FileHash $ZipDest -Algorithm SHA256).Hash.ToLower()
$Sums = @"
$SetupHash  $SetupName
$ZipHash  $ZipName
"@
Set-Content -Path (Join-Path $OutDir "SHA256SUMS.txt") -Value $Sums -Encoding UTF8

$LatestJson = @{
  version = $Version
  releasedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  downloadUrl = "https://cdn.fmredux.com/launcher/$SetupName"
  sha256 = $SetupHash
  notes = "v0.0.4: BepInEx indirme/çıkarma çakışma (incomplete deflate / os error 2) düzeltmesi + otomatik tekrar deneme, genişletilmiş FM27 klasör algılama, hata telemetrisi temizliği ve güncel Spiker v5.5.0 & TV Yayın v5.1.0 kataloğu."
} | ConvertTo-Json -Depth 4
Set-Content -Path (Join-Path $OutDir "latest.json") -Value $LatestJson -Encoding UTF8

Write-Host "[5/5] Scanning deliverables with Windows Defender (MpCmdRun.exe)..." -ForegroundColor Cyan
$MpCmd = "C:\Program Files\Windows Defender\MpCmdRun.exe"
if (Test-Path $MpCmd) {
  & $MpCmd -Scan -ScanType 3 -File $SetupDest
  if ($LASTEXITCODE -ne 0) { throw "Defender scan flagged $SetupDest (exit $LASTEXITCODE)" }
  & $MpCmd -Scan -ScanType 3 -File $ZipDest
  if ($LASTEXITCODE -ne 0) { throw "Defender scan flagged $ZipDest (exit $LASTEXITCODE)" }
} else {
  Write-Warning "MpCmdRun.exe not found; skipping local Defender scan."
}

Write-Host "`nDONE -> $OutDir" -ForegroundColor Green
Get-ChildItem $OutDir -File | Select-Object Name, Length
