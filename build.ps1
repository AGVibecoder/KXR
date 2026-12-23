param([string]$Compiler='ISCC.exe',[switch]$SkipCompile,[switch]$StageOnly,[switch]$CodeOnly,[switch]$HandoffTest,
      [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$StageName='stage')
$ErrorActionPreference='Stop'
$originalTarget=$env:CARGO_TARGET_DIR
$originalFlags=$env:CARGO_ENCODED_RUSTFLAGS
Push-Location $PSScriptRoot
try {
$root=$PSScriptRoot
$env:CARGO_TARGET_DIR=Join-Path $root 'obj'
if ($StageName -ne 'stage' -and $StageName -notlike 'stage-*') {throw 'Use a stage- prefix for alternate outputs'}
if($HandoffTest -and (!$StageOnly -or $StageName -notlike 'stage-*')){
    throw 'The combined test requires -StageOnly and a separate -StageName stage-<name>'
}
$stage=Join-Path $root $StageName
if(!$SkipCompile){
    Push-Location runtime
    try {
        $env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$PWD=KXR","--remap-path-prefix=$env:USERPROFILE=build","--remap-path-prefix=$(if($env:CARGO_HOME){$env:CARGO_HOME}else{"$env:USERPROFILE\.cargo"})=cargo",'-C','link-arg=/PDBALTPATH:%_PDB%') -join [char]31
        cargo build --locked --release -p larp -p kxr-devmenu
        if($LASTEXITCODE){throw 'Runtime build failed'}
    } finally { Pop-Location }
}
if(Test-Path $stage){throw 'Build in a clean, empty stage directory. Archive the existing stage first.'}
if($CodeOnly){
    Copy-Item -LiteralPath 'defaults' -Destination $stage -Recurse
    Copy-Item -LiteralPath 'LICENSE' -Destination $stage
} else {
    # Never stage a whole installation or a developer's local files.
    foreach($line in Get-Content -LiteralPath 'components.sha256'){
        if($line -notmatch '^([A-F0-9]{64})  ([a-z0-9_.\\ -]+)$'){throw 'Invalid manifest'}
        $entry=$Matches[2]
        $pin=$Matches[1]
        if($entry.Contains('..') -or [IO.Path]::IsPathRooted($entry)){throw 'Invalid component path'}
        $src=Join-Path 'components' $entry
        if((Get-FileHash -LiteralPath $src).Hash -ne $pin){throw "Component mismatch in $entry"}
        $dest=Join-Path $stage $entry
        [void][IO.Directory]::CreateDirectory((Split-Path $dest))
        Copy-Item -LiteralPath $src -Destination $dest
    }
    foreach($item in Get-ChildItem -LiteralPath 'defaults' -File -Recurse){
        $relative=[IO.Path]::GetRelativePath((Resolve-Path defaults).Path,$item.FullName)
        if ($relative -notin @('README.txt','CREDITS.md','runtime.env','bin\mods\PUT MODS HERE.txt','bin\OptiScalerRuntime\OptiScaler.ini','bin\OptiScalerRuntime\vise\vise.ini','bin\vise\vise.ini')){throw "Unlisted default $relative"}
        [void][IO.Directory]::CreateDirectory((Split-Path (Join-Path $stage $relative)))
        Copy-Item -LiteralPath $item.FullName -Destination (Join-Path $stage $relative) -Force
    }
}
if($HandoffTest){
    $profile=Get-Content -LiteralPath 'tests/handoff.env'
    $keys=@{}
    foreach($line in $profile){
        if($line -notmatch '^(LARP_[A-Z0-9_]+)=([a-z0-9_]+)$' -or $keys.ContainsKey($Matches[1])){
            throw "Unexpected or duplicate test switch $line"
        }
        $keys[$Matches[1]]=$true
    }
    $base=Get-Content -LiteralPath "$stage/runtime.env" | Where-Object { !$keys.ContainsKey(($_ -split '=',2)[0]) }
    (@($base)+$profile) | Set-Content -LiteralPath "$stage/runtime.env" -Encoding utf8NoBOM
}
$runtime="$env:CARGO_TARGET_DIR/release/larp.exe"
$hash=(Get-FileHash $runtime).Hash
foreach($dir in 'bin','bin/OptiScalerRuntime'){
    Copy-Item $runtime "$stage/$dir/kxr37-n7.exe"
    # The F8 menu's half that VISE loads.
    [void][IO.Directory]::CreateDirectory("$stage/$dir/vise/plugins")
    Copy-Item "$env:CARGO_TARGET_DIR/release/kxr_devmenu.dll" "$stage/$dir/vise/plugins/kxr-devmenu.asi"
}
$shaders=Get-ChildItem 'runtime/target/shader-replace' -Recurse -File
if($shaders | Where-Object Extension -NotIn '.dxil','.interface','.views'){throw 'Unexpected file in shader output'}
Copy-Item 'runtime/target/shader-replace' "$stage/bin/shader-replace" -Recurse
if((Get-ChildItem "$stage/bin/shader-replace" -Filter '*.dxil' -File -Recurse).Count -ne 179){throw 'Incomplete shader replacements'}
# Package each distinct binary once. The same pinned paths are used for setup and portable initialization.
$pairs=New-Object 'System.Collections.Generic.List[string]'
$seen=@{}
foreach($line in (@(Get-Content 'components.sha256') + @("$hash  bin\kxr37-n7.exe","$hash  bin\OptiScalerRuntime\kxr37-n7.exe"))){
    $digest,$rel=$line -split '  ',2
    if($rel -notmatch '\.(dll|exe)$'){continue}
    if($seen.ContainsKey($digest)){$pairs.Add("$digest|$($seen[$digest])|$rel")}
    else{$seen[$digest]=$rel}
}
$pairs | Set-Content "$env:CARGO_TARGET_DIR/duplicates.txt" -Encoding ascii
$skip=@('bin\OptiScalerRuntime\OptiScaler.ini')
$files=foreach($pair in $pairs){
    $digest,$from,$to=$pair.Split('|')
    $skip+=$to
    'Source: "..\{#StageName}\'+$from+'"; DestDir: "{app}\'+(Split-Path $to)+'"; DestName: "'+(Split-Path $to -Leaf)+'"; Flags: ignoreversion'
}
@('Source: "..\{#StageName}\*"; DestDir: "{app}"; Excludes: "'+($skip -join ',')+'"; Flags: ignoreversion recursesubdirs createallsubdirs')+$files | Set-Content "$env:CARGO_TARGET_DIR/package.iss" -Encoding ascii
$opts=Get-Content 'launcher/src/Options.cs' -Raw
$opts -replace 'const string RuntimeHash = "[A-F0-9]{64}"', ('const string RuntimeHash = "'+$hash+'"') |Set-Content "$env:CARGO_TARGET_DIR\Options.cs" -Encoding utf8BOM
$fw="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$refs = foreach ($name in 'System','System.Core','System.Drawing','System.Windows.Forms','System.Web.Extensions','System.Management','Microsoft.VisualBasic','System.IO.Compression','System.IO.Compression.FileSystem') { "/r:$fw\$name.dll" }
$refs += foreach ($name in 'WindowsBase','PresentationCore','PresentationFramework','WindowsFormsIntegration') { "/r:$fw\WPF\$name.dll" }
$res = Get-ChildItem -File 'launcher/ui' | ForEach-Object { "/resource:$($_.FullName),ui/$($_.Name)" }
$res += "/resource:$env:CARGO_TARGET_DIR/duplicates.txt,duplicates.txt"
$src = @(Get-ChildItem -File 'launcher/src' -Filter '*.cs' | Where-Object Name -ne 'Options.cs' | ForEach-Object FullName) + @("$env:CARGO_TARGET_DIR\Options.cs")
& "$fw/csc.exe" /nologo /optimize+ /target:winexe /platform:x64 /utf8output /win32icon:launcher\res\launcher.ico /win32manifest:launcher\res\app.manifest "/out:$stage\KXR.exe" "/r:$fw\System.Xaml.dll" $refs $res $src
if ($LASTEXITCODE) {throw 'Launcher build failed'}
if($StageOnly -or $CodeOnly){return}
[void][IO.Directory]::CreateDirectory((Join-Path $root 'dist'))
& $Compiler /Q "/DStageName=$StageName" 'installer/KXR.iss'
if($LASTEXITCODE){throw 'Installer build failed'}
& "$root/installer/portable.ps1" -Stage $stage -Output "$root/dist/KXR-1.8.2-Portable.zip"
'KXR 1.8.2 built'
} finally {
    $env:CARGO_TARGET_DIR=$originalTarget
    $env:CARGO_ENCODED_RUSTFLAGS=$originalFlags
    Pop-Location
}
