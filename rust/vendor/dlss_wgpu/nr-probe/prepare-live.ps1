# Prepare a local Windows x64 worker. Nothing is installed in the game or on PATH.
param(
    [Parameter(Mandatory)][string]$Model,
    [Parameter(Mandatory)][string]$Driver,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
$Driver = (Resolve-Path -LiteralPath $Driver).Path
$Model = (Resolve-Path -LiteralPath $Model).Path
if ((Get-FileHash -LiteralPath $Model).Hash -ne 'DCC0DC2414AEDEC4A8E084647070383BE068554042587180C20C784D4772D36F') {
    throw 'Only the tested local NeuralScreen 2.6.5 build is supported'
}
if ((Split-Path $Driver -Leaf) -ne '_nvngx.dll' -or (Get-AuthenticodeSignature -LiteralPath $Driver).Status -ne 'Valid') {
    throw 'Expected a signed _nvngx.dll from the active driver'
}
if (Test-Path -LiteralPath $Destination) { throw 'Choose a new private directory for this build' }
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
cargo build --locked --release --manifest-path "$PSScriptRoot/Cargo.toml"
if ($LASTEXITCODE) { throw 'Worker build failed' }
$dir = New-Item -ItemType Directory -Path $Destination
Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR/release/dlss-wgpu-nr-probe.exe" -Destination (Join-Path $dir 'nvngx.dll')
Copy-Item -LiteralPath $Model -Destination (Join-Path $dir 'nvngx_dlssnr.dll')
Set-Content -LiteralPath (Join-Path $dir 'driver.txt') -Value $Driver -Encoding utf8NoBOM
Set-Content -LiteralPath (Join-Path $dir 'driver.sha256') -Value (Get-FileHash -LiteralPath $Driver).Hash -Encoding utf8NoBOM
$env:SOP_NR_HOME = $dir.FullName
Write-Host "SOP_NR_HOME=$env:SOP_NR_HOME"
