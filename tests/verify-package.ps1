param([Parameter(Mandatory=$true)][string]$Source,[Parameter(Mandatory=$true)][string]$Installed)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $Source).Path
$dir=(Resolve-Path -LiteralPath $Installed).Path
$asm=[Reflection.Assembly]::LoadFrom("$dir\KXR.exe")
if(Test-Path -LiteralPath "$dir\KXR-Portable.txt"){
    $prepare=$asm.GetType('KestrelLauncher.Portable').GetMethod('Prepare',[Reflection.BindingFlags]'Static,NonPublic')
    foreach($attempt in 1,2){$prepare.Invoke($null,@([string]$dir))}
}
$all=@(Get-ChildItem -LiteralPath $root -File -Recurse -Force)
$other=@(Get-ChildItem -LiteralPath $dir -File -Recurse -Force | Where-Object Name -NotMatch '^(KXR-Portable\.txt|unins\d+\.(exe|dat|msg))$')
if ($all.Count -ne $other.Count){throw "Unexpected file count $($other.Count) / $($all.Count)"}
foreach($entry in $all){
    $rel=$entry.FullName.Substring($root.Length+1)
    if($rel -match '(^|\\)(cache|saves|logs|data|launcher-settings.ini|game-dir.txt|kxr-storage.txt|.*WebView.*|.*\.(dmp|pdb|log|bak))($|\\)'){throw "Unexpected $rel"}
    $file=Join-Path $dir $rel
    if((Get-FileHash -LiteralPath $entry.FullName).Hash -ne (Get-FileHash -LiteralPath $file).Hash){throw "File failed verification $rel"}
}
"PASS $($all.Count) files matched the clean stage"
$asm=[Reflection.Assembly]::LoadFrom("$dir\KXR.exe")
if($asm.GetName().Version.ToString() -ne '1.8.2.0'){throw 'Wrong launcher'}
# The version the launcher shows, logs and compares updates with is the packaged one.
$shown=$asm.GetType('KestrelLauncher.Brand').GetField('Version').GetRawConstantValue()
$number=[version]($shown.TrimStart('v')+$(if($shown -notmatch '\..*\.'){'.0'}))
if($number -ne $asm.GetName().Version -and "$number.0" -ne $asm.GetName().Version.ToString()){throw "The launcher calls itself $shown"}
$own=@{tag_name=$shown;draft=$false;prerelease=$false;assets=@()}|ConvertTo-Json -Compress
if($asm.GetType('KestrelLauncher.UpdatePackage').GetMethod('Select',[Reflection.BindingFlags]'Static,NonPublic').Invoke($null,@([string]$own,[string]$shown))){throw 'The launcher offers itself as an update'}
$launch=$asm.GetType('KestrelLauncher.Launch')
$flags=[Reflection.BindingFlags]'Static,NonPublic'
$checkXeSS=$launch.GetMethod('VerifyXeSS',$flags)
$null=$checkXeSS.Invoke($null,@("$dir\bin\xess"))
try {
    $null=$checkXeSS.Invoke($null,@("$dir\missing-xess"))
    throw 'Missing XeSS components were accepted'
} catch [System.Management.Automation.MethodInvocationException] {
    if($_.Exception.GetBaseException().Message -notlike '*choose another frame generator*'){throw}
}
'PASS bundled XeSS components and recovery message for missing DLLs'
$verify=$launch.GetMethod('VerifyRuntime',$flags)
foreach($rel in 'bin\kxr37-n7.exe','bin\OptiScalerRuntime\kxr37-n7.exe'){
    $null=$verify.Invoke($null,@("$dir\$rel"))
}
$store=[Activator]::CreateInstance($asm.GetType('KestrelLauncher.Store'),[object[]]@([string]$dir))
$store.Load(1920,1080)
if($store.Get('setup_done') -eq '1' -or $store.GameFolderOk() -or !$store.RuntimeOk){throw 'Unexpected setup state'}
$result=$launch.GetMethod('Start').Invoke($null,@($store,$false,$null))
if(!$result.Error -or $result.Process){throw 'Did not reject missing game'}
foreach($mode in $true,$false){
    $map=$launch.GetMethod('EnvironmentFor',$flags).Invoke($null,@($store,$mode))
    if($map['LARP_BUILD_NAME'] -ne "KXR $shown" -or $map['LARP_KEEP_GRAPHICS_PIPELINES'] -ne '1'){throw 'Runtime name or pipeline retention failed'}
    foreach($line in Get-Content "$PSScriptRoot\handoff.env"){
        $key,$value=$line -split '=',2
        if($key -eq 'LARP_LOG' -and !$mode){$value='off'}
        if($map[$key] -ne $value){throw "Unexpected $key"}
    }
}
'PASS launcher version, clean first run, both runtime digests, missing game, release flags and preload'


