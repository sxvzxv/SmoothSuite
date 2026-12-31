$ErrorActionPreference="Stop"
Set-Location $PSScriptRoot
$env:CARGO_HOME="$env:LOCALAPPDATA/SmoothBuild/cargo"
$env:RUSTUP_HOME="$env:LOCALAPPDATA/SmoothBuild/rustup"
$env:PATH="$env:CARGO_HOME/bin;$env:LOCALAPPDATA/SmoothBuild/llvm-mingw-20261215-ucrt-x86_64/bin;$env:PATH"
$env:RUSTFLAGS="-L native=$env:LOCALAPPDATA/SmoothBuild/gcc";
$env:CARGO_PROFILE_RELEASE_LTO="false"
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS="12"
cargo build --locked --release
if ($LASTEXITCODE -eq 0) { Copy-Item 'target/release/smooth.exe' 'target/release/SmoothSuite.exe' -Force }
exit $LASTEXITCODE
