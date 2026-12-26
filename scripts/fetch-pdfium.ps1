param(
    [string]$OutDir = (Join-Path (Split-Path -Parent $PSScriptRoot) "src-tauri\resources")
)

$ErrorActionPreference = "Stop"
$DllPath = Join-Path $OutDir "pdfium.dll"

if (Test-Path $DllPath) {
    $len = (Get-Item $DllPath).Length
    if ($len -gt 1000000) {
        Write-Host "pdfium.dll already present ($len bytes) at $DllPath"
        exit 0
    }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$Url = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8230/pdfium-win-x64.tgz"
$TmpTgz = Join-Path $env:TEMP "pdfium-win-x64-8230.tgz"
$TmpExtract = Join-Path $env:TEMP "pdfium-win-x64-8230"

Write-Host "Downloading PDFium Windows x64 binary..."
Invoke-WebRequest -Uri $Url -OutFile $TmpTgz -UseBasicParsing

if (Test-Path $TmpExtract) {
    Remove-Item -Recurse -Force $TmpExtract
}
New-Item -ItemType Directory -Force -Path $TmpExtract | Out-Null

tar -xzf $TmpTgz -C $TmpExtract
$ExtractedDll = Join-Path $TmpExtract "bin\pdfium.dll"
if (-not (Test-Path $ExtractedDll)) {
    throw "bin\pdfium.dll not found inside archive"
}

Copy-Item -Path $ExtractedDll -Destination $DllPath -Force
Remove-Item -Force $TmpTgz -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $TmpExtract -ErrorAction SilentlyContinue

$finalLen = (Get-Item $DllPath).Length
Write-Host "Installed pdfium.dll ($finalLen bytes) to $DllPath"
