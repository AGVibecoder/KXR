param([Parameter(Mandatory)][string]$Installed)
$ErrorActionPreference='Stop'
$dir=Join-Path $PSScriptRoot 'components'
if(Test-Path -LiteralPath $dir){throw 'Use a fresh source extraction.'}
$installedPath=(Resolve-Path -LiteralPath $Installed).Path
$files=foreach($line in Get-Content -LiteralPath "$PSScriptRoot\components.sha256"){
    if($line -notmatch '^([A-F0-9]{64})  ([a-z0-9_.\\ -]+)$'){throw 'Invalid manifest'}
    $path=$Matches[2]
    $expected=$Matches[1]
    if($path.Contains('..') -or [IO.Path]::IsPathRooted($path)){throw 'Invalid file path'}
    $file=Join-Path $installedPath $path
    if((Get-FileHash -LiteralPath $file).Hash -ne $expected){throw "Unexpected file content in $path. Use a clean installation with the matching libraries."}
    $path
}
foreach($entry in $files){
    $dest=Join-Path $dir $entry
    [void][IO.Directory]::CreateDirectory((Split-Path $dest))
    Copy-Item -LiteralPath (Join-Path $installedPath $entry) -Destination $dest
}
"Restored $($files.Count) verified components."
