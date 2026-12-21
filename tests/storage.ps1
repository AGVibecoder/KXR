# Windows PowerShell x64. All data and the optional NTFS junction live in a new test folder.
param([string]$Build=(Join-Path $PSScriptRoot '..\stage'), [switch]$TestJunction)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $Build).Path
$asm=[Reflection.Assembly]::LoadFrom("$root\KXR.exe")
$cache=$asm.GetType('KestrelLauncher.CacheStorage')
$work=Join-Path (Split-Path $root) ('storage-fixture-'+[guid]::NewGuid().ToString("N"))
$local=Join-Path $work 'Original'
$base=Join-Path $local 'cache'
$custom=Join-Path $work 'SSD test'
$amd=Join-Path $work 'MockAMD\DxcCache'
New-Item -ItemType Directory -Path "$base\launcher-ui","$base\shaders\item","$base\images","$base\dstorage","$base\pipelines","$local\data",$custom,$amd |Out-Null
Copy-Item "$root\runtime.env" $local
function Assert-Kxr($condition,$name){if(!$condition){throw $name}}
function Expect-Blocked([scriptblock]$test){$blocked=$false;try{&$test|Out-Null}catch{$blocked=$true};if(!$blocked){throw "Unexpected success for $test"}}
$files='shaders\item\one','pipelines\two','images\three','dstorage\four'
foreach($name in $files){Set-Content -LiteralPath "$base\$name" -Value $name}
Set-Content "$base\launcher-ui\profile" 'UI'
Set-Content "$local\data\save" 'save'
Set-Content "$base\unrelated.txt" 'other'
$dest=$cache::Destination($custom,$false)
$store=[Activator]::CreateInstance($asm.GetType('KestrelLauncher.Store'),[object[]]@($local.ToString()))
$store.Load(1920,1080)
$envFor=$asm.GetType('KestrelLauncher.Launch').GetMethod('EnvironmentFor',[Reflection.BindingFlags]'Static,NonPublic')
Expect-Blocked { $cache::Change($local,$cache::Destination("$base\shaders",$false),$true) }
$lock=[IO.File]::Open("$base\pipelines\two",'Open','Read','None')
try{Expect-Blocked { $cache::Change($local,$dest,$true) }}finally{$lock.Dispose()}
Assert-Kxr ($cache::Current($local) -eq $base) 'Locked source path changed'
foreach($name in $files){Assert-Kxr ((Get-Content "$base\$name") -eq $name) 'Lost original'}
$cache::Change($local,$dest,$true)
foreach($name in $files){Assert-Kxr (((Get-Content "$dest\$name") -eq $name) -and !(Test-Path "$base\$name")) 'Copy or retirement failed'}
foreach($preload in $true,$false){
  $vars=$envFor.Invoke($null,@($store,$preload))
  Assert-Kxr ($vars['LARP_CACHE_DIR'] -eq $dest -and $vars['LARP_PIPELINE_CACHE_DIR'] -eq "$dest\pipelines" -and $vars['LARP_DATA_DIR'] -eq "$local\data") 'Runtime path mismatch'
}
$store.ApplyHighFps()
$store.ApplyRecommended()
Assert-Kxr ($cache::Prepare($local) -eq $dest) 'Preset overrode cache path'
$cache::Change($local,$base,$false)
Set-Content "$base\images\existing" 'preserve'
Expect-Blocked {$cache::Change($local,$dest,$true)}
$cache::Change($local,$dest,$false)
$cache::Clear($local)
Assert-Kxr ((Test-Path "$base\images\existing") -and !(Test-Path "$dest\pipelines\two")) 'Clear scope'
Rename-Item -LiteralPath $dest -NewName 'disconnected'
Expect-Blocked {$cache::Prepare($local)}
$cache::Change($local,$base,$false)
Assert-Kxr ($cache::Prepare($local) -eq $base) 'Reset after drive loss'
$cache::Clear($local)
foreach($file in "$base\launcher-ui\profile","$base\unrelated.txt","$local\data\save"){Assert-Kxr (Test-Path $file) 'Non-cache file removed'}
'PASS move, locked file, overlap, conflicts, clear, preset independence, preload, game, missing drive and reset'
if($TestJunction){
    $drive=$cache::Destination($custom,$true)
    Set-Content "$amd\one.parc" 'original'
    $lock=[IO.File]::Open("$amd\one.parc",'Open','Read','None')
    try{Expect-Blocked {$cache::Redirect($amd,$drive)}}finally{$lock.Dispose()}
    Assert-Kxr (!(Test-Path -LiteralPath $drive) -and ((Get-Content "$amd\one.parc") -eq 'original')) 'AMD rollback failed'
    $cache::Redirect($amd,$drive)
    Assert-Kxr (($cache::AmdPath($amd) -eq $drive) -and ((Get-Content "$amd\one.parc") -eq 'original')) 'Junction lookup'
    Set-Content "$amd\two.parc" 'second'
    Assert-Kxr ((Get-Content "$drive\two.parc") -eq 'second') 'New write bypassed junction'
    $cache::Redirect($amd,$amd)
    Assert-Kxr (!(Test-Path $drive) -and ($cache::AmdPath($amd) -eq $amd) -and ((Get-Content "$amd\two.parc") -eq 'second') -and ((Get-Content "$amd\one.parc") -eq 'original')) 'Restore mismatch'
    'PASS simulated AMD move, write through junction, busy file rollback and restore'
}


