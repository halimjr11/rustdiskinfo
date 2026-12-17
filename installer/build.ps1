param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$compiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
if (!(Test-Path $compiler)) { $compiler = (Get-Command ISCC.exe).Source }
& $compiler "/DAppVersion=$Version" "$PSScriptRoot\RustDiskInfo.iss"
if ($LASTEXITCODE) { throw "Installer compilation failed" }

$setup = 'dist/RustDiskInfo-Setup-x64.exe'
$binary = 'target/release/RustDiskInfo.exe'
$checksums = foreach ($file in @($setup, $binary)) {
    $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path $file -Leaf)"
}
$checksums | Set-Content dist/SHA256SUMS.txt -Encoding ascii

# Exercise the installer only inside the disposable GitHub Actions runner.
if ($env:GITHUB_ACTIONS -eq 'true') {
    $dir = Join-Path $env:RUNNER_TEMP 'RustDiskInfoTest'
    $flags = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
    $install = Start-Process -FilePath $setup -ArgumentList "$flags /DIR=`"$dir`"" -Wait -PassThru -WindowStyle Hidden
    if ($install.ExitCode) { throw "Install failed: $($install.ExitCode)" }
    $installed = Join-Path $dir 'RustDiskInfo.exe'
    if ((Get-FileHash $installed).Hash -ne (Get-FileHash $binary).Hash) {
        throw 'Installed executable differs from build'
    }
    $remove = Start-Process -FilePath "$dir\unins000.exe" -ArgumentList $flags -Wait -PassThru -WindowStyle Hidden
    if ($remove.ExitCode -or (Test-Path $installed)) { throw 'Uninstall failed' }
}
