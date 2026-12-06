# Use the normal Rust installation, or the optional checkout-local portable toolchain.
$CargoArgs = $args
$ErrorActionPreference = 'Stop'
if ($CargoArgs.Count -gt 0 -and $CargoArgs[0] -in @('native-release-plan', 'native-release')) {
    & node (Join-Path $PSScriptRoot 'rust-native-build-identity.mjs') @CargoArgs
    exit $LASTEXITCODE
}
$repo = Split-Path $PSScriptRoot -Parent
$portable = Join-Path $repo '.local-rust'
if (Test-Path (Join-Path $portable 'cargo/bin/cargo.exe')) {
    $env:CARGO_HOME = Join-Path $portable 'cargo'
    $env:RUSTUP_HOME = Join-Path $portable 'rustup'
    $env:PATH = "$(Join-Path $portable 'cargo/bin');$env:PATH"
    $mingw = Get-ChildItem $portable -Directory -Filter 'llvm-mingw-*-ucrt-x86_64' | Select-Object -First 1
    if ($mingw) {
        $env:RUSTUP_TOOLCHAIN = '1.100.1-x86_64-pc-windows-gnullvm'
        $env:PATH = "$(Join-Path $mingw.FullName 'bin');$env:PATH"
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $mingw.FullName 'bin/x86_64-w64-mingw32-clang.exe'
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
        $env:CC_x86_64_pc_windows_gnu = $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
        $env:AR_x86_64_pc_windows_gnu = Join-Path $mingw.FullName 'bin/llvm-ar.exe'
        $env:CC_x86_64_pc_windows_gnullvm = $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
        $env:AR_x86_64_pc_windows_gnullvm = $env:AR_x86_64_pc_windows_gnu
        $env:CXX_x86_64_pc_windows_gnullvm = Join-Path $mingw.FullName 'bin/x86_64-w64-mingw32-clang++.exe'
    }
}
Push-Location (Join-Path $repo 'rust')
try { & cargo @CargoArgs; $result = $LASTEXITCODE } finally { Pop-Location }
exit $result
