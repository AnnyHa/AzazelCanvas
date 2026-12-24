[CmdletBinding()]
param(
    [string]$Story = (Join-Path $PSScriptRoot '..\..\target\story-rc5\x86_64-pc-windows-msvc\debug\AzazelStory.exe'),
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$exe = (Get-Item -LiteralPath $Story).FullName
if ([IO.Path]::GetFileName($exe) -ne 'AzazelStory.exe') { throw 'Select AzazelStory.exe, not the editor.' }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new directory for this run.' }
$out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
foreach ($width in 400, 572, 607, 608, 1122) {
    $trace = Join-Path $out "layout-$width.jsonl"
    $log = Join-Path $out "layout-$width.stderr.txt"
    $process = Start-Process -FilePath $exe -ArgumentList '--audit', "--width=$width" `
        -RedirectStandardOutput $trace -RedirectStandardError $log -PassThru
    if (!$process.WaitForExit(90000)) {
        throw "Story did not finish at $width. Close the audit window (PID $($process.Id)) and inspect $log."
    }
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "Layout audit failed at $width. Inspect $trace and $log." }
    $rows = @(Get-Content -LiteralPath $trace -Encoding UTF8 | ForEach-Object { ConvertFrom-Json -InputObject $_ })
    if ($rows.Count -ne 40) { throw "Incomplete audit: $trace" }
    for ($i = 0; $i -lt 40; $i++) {
        $row = $rows[$i]
        if ($row.case -ne $i -or $row.errors.Count -ne 0 -or $row.tabs.Count -ne 5) {
            throw "Unexpected measurement at $width, case $i."
        }
    }
    [pscustomobject]@{ Width = $width; Frames = $rows.Count; Scale = $rows[0].scale; Trace = $trace }
}
