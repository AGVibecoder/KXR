param([Parameter(Mandatory=$true)][string]$Build)
# Dragged mods end up where they work, and can be switched and removed from there.
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
$r=Join-Path $env:TEMP ('KXR-mods-test-'+[guid]::NewGuid().ToString('N')); $stage=(Resolve-Path $Build).Path
try{
    [void][IO.Directory]::CreateDirectory("$r\bin\vise\plugins"); [void][IO.Directory]::CreateDirectory("$r\bin\mods"); [void][IO.Directory]::CreateDirectory("$r\in")
    Copy-Item "$stage\runtime.env" $r; 'x' | Set-Content "$r\bin\vise\vise_core.dll"; 'own vise_plugin_init' | Set-Content "$r\bin\vise\plugins\kxr-devmenu.asi"
    $asm=[Reflection.Assembly]::LoadFrom("$stage\KXR.exe"); $st=[Activator]::CreateInstance($asm.GetType('KestrelLauncher.Store'),[object[]]@([string]$r)); $st.Load(2560,1080); $m=$asm.GetType('KestrelLauncher.Mods')
    function Make-Zip($name,$files){ $z=[IO.Compression.ZipFile]::Open("$r\in\$name",'Create'); foreach($k in $files.Keys){ $w=New-Object IO.StreamWriter $z.CreateEntry($k).Open(); $w.Write($files[$k]); $w.Dispose() }; $z.Dispose(); "$r\in\$name" }
    function Add-Mod($file){ $a=New-Object object[] 3; $a[0]=$st; $a[1]=[string[]]@($file); $a[2]=0; $e=$m.GetMethod('Install').Invoke($null,$a); @{added=$a[2];problem=[string]$e} }
    function Get-Names { ($m.GetMethod('List').Invoke($null,@($st)) | ForEach-Object { "$($_['file'])=$($_['on'])" }) -join ',' }
    function Invoke-Mod($name,$list){ $a=New-Object object[] $list.Count; for($i=0;$i -lt $list.Count;$i++){$a[$i]=$list[$i]}; $e=$m.GetMethod($name).Invoke($null,$a); if($e){throw $e} }
    $x=Add-Mod (Make-Zip 'house.zip' @{'house.dll'='plain';'House/data.txt'='1'}); if($x.added -ne 1 -or !(Test-Path "$r\bin\mods\House\data.txt")){throw 'plain mod'}
    $x=Add-Mod (Make-Zip 'boats.zip' @{'boats.asi'='.. vise_plugin_init ..'}); if($x.added -ne 1 -or (Test-Path "$r\bin\mods\boats.asi") -or !(Test-Path "$r\bin\vise\plugins\boats.asi")){throw 'VISE mod'}
    if((Get-Names) -ne 'boats.asi=True,house.dll=True'){throw "list: $(Get-Names)"}
    Invoke-Mod 'Toggle' @($st,'boats.asi',$false); if(!(Test-Path "$r\bin\vise\plugins\boats.asi.off") -or (Get-Names) -notmatch 'boats.asi=False'){throw 'switch off'}
    Invoke-Mod 'Toggle' @($st,'boats.asi',$true); if((Get-Names) -notmatch 'boats.asi=True'){throw 'switch on'}
    # Put in by hand, with Explorer.
    'hand vise_plugin_init' | Set-Content "$r\bin\mods\hand.asi"; if((Get-Names) -notmatch 'hand.asi=True' -or !(Test-Path "$r\bin\vise\plugins\hand.asi")){throw 'by hand'}
    'PASS mods go where they work'
    $x=Add-Mod (Make-Zip 'logos.zip' @{'a/carswap.dll'='x';'a/logos-installeur.exe'='x'}); if($x.added -ne 0 -or $x.problem -notmatch 'own installer' -or (Test-Path "$r\bin\mods\carswap.dll")){throw 'logos'}
    if(!(Test-Path "$r\bin\vise\plugins\kxr-devmenu.asi")){throw 'own plugin'}
    'PASS a mod with its own installer is explained'
}catch{ $_.Exception.ToString(); exit 1 }finally{ Remove-Item -LiteralPath $r -Recurse -Force -ErrorAction SilentlyContinue }
