# Windows PowerShell 5.1 and PowerShell 7. Only this build gets these flags.
[CmdletBinding()]
param([switch]$Offline)

$ErrorActionPreference = 'Stop'
$root = (Get-Item -LiteralPath "$PSScriptRoot\..").FullName
$savedFlags = $env:CARGO_ENCODED_RUSTFLAGS
if (!(Test-Path -LiteralPath (Join-Path $root 'Cargo.toml'))) { throw 'Missing project manifest.' }
Push-Location -LiteralPath $root
try {
    $compiler = & rustc -vV
    if ($LASTEXITCODE -ne 0 -or $compiler -notcontains 'host: x86_64-pc-windows-msvc') {
        throw 'Use the x86_64-pc-windows-msvc Rust toolchain.'
    }
    # CARGO_ENCODED_RUSTFLAGS replaces the flags in .cargo/config.toml.
    $flags = @('-C', 'target-feature=+crt-static')
    foreach ($pair in @(
        @{ Src = $env:CARGO_HOME;  Dst = '/cargo' },
        @{ Src = $env:RUSTUP_HOME; Dst = '/rustup' },
        @{ Src = $HOME;            Dst = '/build' },
        @{ Src = $root;            Dst = '/md-converters-rust' },
        @{ Src = $env:CARGO_TARGET_DIR; Dst = '/build-output' }
    )) {
        if ($pair.Src) {
            $flags += "--remap-path-prefix=$($pair.Src)=$($pair.Dst)"
            $flags += "--remap-path-prefix=$($pair.Src.Replace('\', '/'))=$($pair.Dst)"
        }
    }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $buildArgs = @('build', '--locked', '--release', '--jobs', '8')
    if ($Offline) { $buildArgs += '--offline' }
    & cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed ($LASTEXITCODE)." }
}
finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $savedFlags
    Pop-Location
}
