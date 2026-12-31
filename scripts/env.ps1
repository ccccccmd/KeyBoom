# Dot-source this file to use a project-local rustup without changing the user PATH.
$root = Split-Path -Parent $PSScriptRoot
if (Test-Path -LiteralPath "$root\.tools\cargo\bin\cargo.exe") {
    $env:CARGO_HOME = "$root\.tools\cargo"
    $env:RUSTUP_HOME = "$root\.tools\rustup"
    $env:Path = "$env:CARGO_HOME\bin;$env:Path"
}
