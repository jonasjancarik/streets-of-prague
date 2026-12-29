# Run from a shell configured for the repo Windows Rust toolchain.
param(
    [Parameter(Mandatory)][string]$Model,
    [Parameter(Mandatory)][string]$Driver,
    [Parameter(Mandatory)][string]$InputPng,
    [Parameter(Mandatory)][string]$OutputPng
)
$ErrorActionPreference = 'Stop'
$Model = (Resolve-Path -LiteralPath $Model).Path
$Driver = (Resolve-Path -LiteralPath $Driver).Path
$InputPng = (Resolve-Path -LiteralPath $InputPng).Path
$OutputPng = [IO.Path]::GetFullPath($OutputPng, $PWD.Path)
if (Test-Path -LiteralPath $OutputPng) { throw 'Choose a new output file' }
if ((Get-FileHash -LiteralPath $Model).Hash -ne 'DCC0DC2414AEDEC4A8E084647070383BE068554042587180C20C784D4772D36F') {
    throw 'Only the tested local NeuralScreen 2.6.5 build is supported'
}
if ((Get-AuthenticodeSignature -LiteralPath $Driver).Status -ne 'Valid') { throw 'Invalid driver signature' }
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
cargo build --locked --manifest-path "$PSScriptRoot/Cargo.toml"
if ($LASTEXITCODE) { throw 'Cargo build failed' }
# Keep this experimental host separate from both the game and NeuralScreen.
$work = New-Item -ItemType Directory -Path (Join-Path $env:CARGO_TARGET_DIR ([guid]::NewGuid().ToString()))
$hostFile = Join-Path $work 'nvngx.dll'
$modelFile = Join-Path $work 'nvngx_dlssnr.dll'
$old = $env:SOP_NR_DIRECT
try {
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR/debug/dlss-wgpu-nr-probe.exe" -Destination $hostFile
    Copy-Item -LiteralPath $Model -Destination $modelFile
    $env:SOP_NR_DIRECT = '1'
    node "$PSScriptRoot/queued.mjs" $hostFile $Driver $InputPng $OutputPng
    $code = $LASTEXITCODE
    if (Test-Path -LiteralPath "$OutputPng.log") { Get-Content -LiteralPath "$OutputPng.log" }
    if ($code -ne 0 -or !(Test-Path -LiteralPath $OutputPng)) { throw "Probe failed ($code)" }
} finally {
    $env:SOP_NR_DIRECT = $old
    Remove-Item -LiteralPath $hostFile,$modelFile -ErrorAction SilentlyContinue
    if (!(Get-ChildItem -LiteralPath $work.FullName -Force)) { Remove-Item -LiteralPath $work.FullName }
}
