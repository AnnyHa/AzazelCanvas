# Build only. Keep the original RC14 installer source and delivery unchanged.
param(
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$DesktopHash,
    [string]$ISCC = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$ErrorActionPreference = 'Stop'
$template = Join-Path $PSScriptRoot 'AzazelCanvas.iss'
if ((Get-FileHash -LiteralPath $template).Hash -ne 'B8B9A51D70F1EDD6298E7931F99B103FDF82210206811031F4BAB4EAC09535F6') {
    throw 'RC14 setup template changed. Review it before building RC18.'
}
$delivery = (Resolve-Path -LiteralPath "$PSScriptRoot\..\target\delivery\1.0.0-rc.18-Lacre").Path
$binary = Get-Item -LiteralPath "$delivery\AzazelCanvas.exe"
if ($binary.VersionInfo.ProductVersion -cne '1.0.0-rc.18' -or (Get-FileHash -LiteralPath $binary.FullName).Hash -ne $DesktopHash) {
    throw 'Unexpected RC18 payload.'
}
$setup = "$delivery\AzazelCanvas-1.0.0-rc.18-x64-Setup.exe"
if (Test-Path -LiteralPath $setup) { throw 'An RC18 installer already exists.' }
$source = [IO.File]::ReadAllText($template)
$source = $source.Replace('1.0.0-rc.14', '1.0.0-rc.18').Replace('1.0.0.14', '1.0.0.18').Replace('1.0.0-rc.12', '1.0.0-rc.17')
$source = $source.Replace('DE666278E382DC38BDB4FCD100CD213B754B8F37BA1DB888F9BF3C15B5F2A8F8', '5A244131E48E09AA5190D885000EA6E48195D6127CAA8D228B39AE1769D7480C')
$source = $source.Replace('#if Version != "1.0.0-rc.18"', ('#if (Version != "1.0.0-rc.18") || (Digest != "' + $DesktopHash.ToUpperInvariant() + '")'))
$temporary = Join-Path $PSScriptRoot ("RC18-" + [guid]::NewGuid() + ".iss")
try {
    [IO.File]::WriteAllText($temporary, $source, [Text.UTF8Encoding]::new($true))
    & $ISCC /Qp "/DReleaseDir=$delivery" $temporary
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed: $LASTEXITCODE" }
    if ((Get-FileHash -LiteralPath $binary.FullName).Hash -ne $DesktopHash) { throw 'Payload changed while packaging.' }
    Get-FileHash -LiteralPath $binary.FullName, $setup
} finally {
    if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary }
}
