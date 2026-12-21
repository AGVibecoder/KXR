param([string]$Compiler='ISCC.exe',[switch]$SkipCompile,[switch]$StageOnly,[switch]$CodeOnly)
$ErrorActionPreference='Stop'
$originalTarget=$env:CARGO_TARGET_DIR
$originalFlags=$env:CARGO_ENCODED_RUSTFLAGS
Push-Location $PSScriptRoot
try {
$root=$PSScriptRoot
$env:CARGO_TARGET_DIR=Join-Path $root 'obj'
$stage=Join-Path $root 'stage'
$tools=Join-Path $root 'Tools'
$webInstaller="$tools/MicrosoftEdgeWebView2RuntimeInstallerX64.exe"
if(!$SkipCompile){
    Push-Location runtime
    try {
        $env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$PWD=KXR","--remap-path-prefix=$env:USERPROFILE=build",'-C','link-arg=/PDBALTPATH:%_PDB%') -join [char]31
        cargo build --locked --release -p larp
        if($LASTEXITCODE){throw 'Runtime build failed'}
    } finally { Pop-Location }
}
if(Test-Path $stage){throw 'Build in a clean, empty stage directory. Archive the existing stage first.'}
if($CodeOnly){
    $package=Join-Path $tools 'WebView2-1.0.3537.50.zip'
    [void][IO.Directory]::CreateDirectory($tools)
    if(!(Test-Path -LiteralPath $package)){
        Invoke-WebRequest -Uri 'https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3537.50/microsoft.web.webview2.1.0.3537.50.nupkg' -OutFile $package
    }
    if((Get-FileHash -LiteralPath $package).Hash -ne '5EA526BBD728ADDA0DA4D31219267E96460494A427E4894C4E09D9F320F4B9AA'){
        throw 'Unexpected WebView2 package. Check the download in Tools.'
    }
    $sdk=Join-Path $env:CARGO_TARGET_DIR 'webview-sdk'
    Expand-Archive -LiteralPath $package -DestinationPath $sdk -Force
    Copy-Item -LiteralPath 'defaults' -Destination $stage -Recurse
    Copy-Item "$sdk/lib/net462/Microsoft.Web.WebView2.Core.dll","$sdk/runtimes/win-x64/native/WebView2Loader.dll",'LICENSE' -Destination $stage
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
        if(!(Test-Path -LiteralPath (Join-Path $stage $relative))){throw "Unlisted default $relative"}
        Copy-Item -LiteralPath $item.FullName -Destination (Join-Path $stage $relative) -Force
    }
}
$runtime="$env:CARGO_TARGET_DIR/release/larp.exe"
$hash=(Get-FileHash $runtime).Hash
foreach($dir in 'bin','bin/OptiScalerRuntime'){
    Copy-Item $runtime "$stage/$dir/kxr37-n7.exe"
}
Copy-Item 'runtime/target/shader-replace' "$stage/bin/shader-replace" -Recurse
if((Get-ChildItem "$stage/bin/shader-replace" -Filter '*.dxil' -File -Recurse).Count -ne 176){throw 'Incomplete shader replacements'}
$opts=Get-Content 'launcher/src/Options.cs' -Raw
$opts -replace 'const string RuntimeHash = "[A-F0-9]{64}"', ('const string RuntimeHash = "'+$hash+'"') |Set-Content "$env:CARGO_TARGET_DIR\Options.cs" -Encoding utf8BOM
$fw="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$refs = foreach ($name in 'System','System.Core','System.Drawing','System.Windows.Forms','System.Web.Extensions','System.Management','Microsoft.VisualBasic','System.IO.Compression','System.IO.Compression.FileSystem') { "/r:$fw\$name.dll" }
$res = Get-ChildItem -File 'launcher/ui' | ForEach-Object { "/resource:$($_.FullName),ui/$($_.Name)" }
$src = @(Get-ChildItem -File 'launcher/src' -Filter '*.cs' | Where-Object Name -ne 'Options.cs' | ForEach-Object FullName) + @("$env:CARGO_TARGET_DIR\Options.cs")
& "$fw/csc.exe" /nologo /optimize+ /target:winexe /platform:x64 /utf8output /win32icon:launcher\res\launcher.ico /win32manifest:launcher\res\app.manifest "/out:$stage\KXR.exe" "/r:$stage\Microsoft.Web.WebView2.Core.dll" $refs $res $src
if ($LASTEXITCODE) {throw 'Launcher build failed'}
if($StageOnly -or $CodeOnly){return}
if((Get-FileHash $webInstaller).Hash -ne '6CC7C2C8B4B220AAC1D593AA80B1BEC425933CFC5C57F2A0156409FC13580E01'){throw 'Unexpected WebView2 installer'}
$cert=Get-AuthenticodeSignature $webInstaller
if($cert.Status -ne 'Valid' -or $cert.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation,'){throw 'Unverified WebView2 installer'}
[void][IO.Directory]::CreateDirectory((Join-Path $root 'dist'))
& $Compiler /Q 'installer/KXR.iss'
if($LASTEXITCODE){throw 'Installer build failed'}
'KXR 1.1 built'
} finally {
    $env:CARGO_TARGET_DIR=$originalTarget
    $env:CARGO_ENCODED_RUSTFLAGS=$originalFlags
    Pop-Location
}
