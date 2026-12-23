# Windows PowerShell 5.1. Save backups on made-up saves in a new temporary folder.
param([Parameter(Mandatory=$true)][string]$Build)
$ErrorActionPreference='Stop'
$asm=[Reflection.Assembly]::LoadFrom("$((Resolve-Path $Build).Path)\KXR.exe")
$t=$asm.GetType('KestrelLauncher.SaveBackups'); $f=[Reflection.BindingFlags]'Static,NonPublic'
function Call($name,$a){ $list=New-Object object[] $a.Count; for($i=0;$i -lt $a.Count;$i++){$list[$i]=[string]$a[$i]}; $t.GetMethod($name,$f).Invoke($null,$list) }
function Assert-Kxr($ok,$what){ if(!$ok){throw $what} }
$app=Join-Path $env:TEMP ('KXR-backup-test-'+[guid]::NewGuid().ToString('N')); $saves="$app\data\7952987A\saves"; $file="$saves\0009000000000001\t\SARC0015~x\v2\0"
New-Item -ItemType Directory -Force $app | Out-Null
$none=$false; try{ [void](Call Make @($app,$saves)) }catch{$none=$true}; Assert-Kxr $none 'Backed up nothing'
New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null; [IO.File]::WriteAllText($file,'first')
$one=Call Make @($app,$saves); [IO.File]::WriteAllText($file,'second'); [IO.File]::WriteAllText("$saves\new",'x')
$kept=Call Restore @($app,$saves,$one)
Assert-Kxr ([IO.File]::ReadAllText($file) -eq 'first' -and !(Test-Path "$saves\new")) 'Restore is not the backup'
Assert-Kxr ($kept -ne $one -and @(Call List @(,$app)).Count -eq 2) 'Current saves were not kept'
[void](Call Restore @($app,$saves,$kept)); Assert-Kxr ([IO.File]::ReadAllText($file) -eq 'second') 'The kept saves did not come back'
'PASS back up, restore and keep the current saves'
$before=@(Call List @(,$app)).Count; $refused=$false; try{ [void](Call Restore @($app,$saves,'..\..')) }catch{$refused=$true}
Assert-Kxr ($refused -and [IO.File]::ReadAllText($file) -eq 'second' -and @(Call List @(,$app)).Count -eq $before) 'Took an unknown backup'
$lock=[IO.File]::Open($file,'Open','Read','None'); $refused=$false; try{ [void](Call Restore @($app,$saves,$one)) }catch{$refused=$true}finally{$lock.Close()}
Assert-Kxr ($refused -and [IO.File]::ReadAllText($file) -eq 'second') 'A save in use was touched'
Assert-Kxr (!(Get-ChildItem $app -Recurse -Directory | Where-Object Name -match '\.(restoring|replaced)$')) 'Leftover folders'
'PASS unknown backup and saves in use leave everything as it was'
Remove-Item -Recurse -Force $app
