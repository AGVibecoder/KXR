param([Parameter(Mandatory)][string]$Stage,[Parameter(Mandatory)][string]$Output)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $Stage).Path
$items=@(Get-ChildItem -LiteralPath $root -Force -Recurse)
if($items|Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}){throw 'Stage contains a link'}
$files=@($items|Where-Object {!$_.PSIsContainer})
$paths=@($files|ForEach-Object {[IO.Path]::GetRelativePath($root,$_.FullName).Replace('\','/')})
$allowed=@('KXR.exe','LICENSE.txt','bin/kxr37-n7.exe','bin/OptiScalerRuntime/kxr37-n7.exe','bin/vise/plugins/kxr-devmenu.asi','bin/OptiScalerRuntime/vise/plugins/kxr-devmenu.asi')
$allowed+=Get-Content "$PSScriptRoot/../components.sha256"|ForEach-Object {($_ -split '  ',2)[1].Replace('\','/')}
$allowed+=@('CREDITS.md','README.txt','runtime.env','bin/mods/PUT MODS HERE.txt','bin/OptiScalerRuntime/OptiScaler.ini','bin/OptiScalerRuntime/vise/vise.ini','bin/vise/vise.ini')
foreach($file in $allowed){if($file -notin $paths){throw "Missing package file $file"}}
foreach($entry in $paths){
    if($entry -notin $allowed -and $entry -notmatch '^bin/shader-replace/[a-zA-Z0-9_./-]+\.(dxil|interface|views)$'){throw "Unexpected file $entry"}
}
if(($paths -match '\.dxil$').Count -ne 179){throw 'Wrong DXIL file count'}
$omit=@(Get-Content "$PSScriptRoot/../obj/duplicates.txt" | ForEach-Object {
    $sha,$source,$target=$_.Split('|')
    foreach($part in $source,$target){if((Get-FileHash -LiteralPath (Join-Path $root $part)).Hash -ne $sha){throw "Duplicate mismatch for $part"}}
    $target.Replace('\','/')
})
$archive=[IO.Compression.ZipFile]::Open($Output,[IO.Compression.ZipArchiveMode]::Create)
try {
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$PSScriptRoot/portable.txt",'KXR/KXR-Portable.txt')
    for($i=0;$i -lt $paths.Count;$i++){
        if($paths[$i] -in $omit){continue}
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$files[$i].FullName,'KXR/'+$paths[$i],[IO.Compression.CompressionLevel]::Optimal)
    }
} finally {$archive.Dispose()}
"Portable archive contains $($paths.Count-$omit.Count+1) files"
