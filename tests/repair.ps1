# Windows PowerShell 5.1. A damaged or missing D3D12Core.dll is made again from KXR's second copy before a start.
param([string]$Build=(Join-Path (Split-Path $PSScriptRoot) 'stage'),[string]$Launcher)
$ErrorActionPreference='Stop'
$root=(Resolve-Path $Build).Path
if(!$Launcher){$Launcher="$root\KXR.exe"}
$Launcher=(Resolve-Path $Launcher).Path
$asm=[Reflection.Assembly]::LoadFrom($Launcher)
$repair=$asm.GetType('KestrelLauncher.Portable').GetMethod('RepairDirect3D',[Reflection.BindingFlags]'Static,NonPublic')
$work=Join-Path ([IO.Path]::GetTempPath()) ('KXR-check-'+[guid]::NewGuid().ToString('N'))
$one="$work\bin\D3D12\D3D12Core.dll"; $two="$work\bin\OptiScalerRuntime\D3D12\D3D12Core.dll"
$good=[IO.File]::ReadAllBytes("$root\bin\D3D12\D3D12Core.dll"); $sha=(Get-FileHash "$root\bin\D3D12\D3D12Core.dll").Hash
foreach($f in $one,$two){[void][IO.Directory]::CreateDirectory((Split-Path $f))}
function Reset-Files{foreach($f in $one,$two){if(Test-Path $f){Set-ItemProperty $f IsReadOnly $false}; [IO.File]::WriteAllBytes($f,$good)}}
function Invoke-Repair{[string]$repair.Invoke($null,@([string]$work))}
function Assert-Good($what){
    foreach($f in $one,$two){if((Get-FileHash $f).Hash -ne $sha){throw "$what left $f broken"}}
    if(Get-ChildItem $work -Recurse -Force -Filter '*.tmp'){throw "$what left a temporary file"}
}
try {
    Reset-Files
    if(Invoke-Repair){throw 'Good files were touched'}
    $flipped=[byte[]]$good.Clone(); $flipped[$flipped.Length-5000]=$flipped[$flipped.Length-5000] -bxor 255
    foreach($f in $one,$two){
        foreach($case in 'one byte','cut off','empty','missing','read-only'){
            Reset-Files
            switch($case){
                'one byte' {[IO.File]::WriteAllBytes($f,$flipped)}
                'cut off' {$part=New-Object byte[] 100000; [Array]::Copy($good,$part,100000); [IO.File]::WriteAllBytes($f,$part)}
                'empty' {[IO.File]::WriteAllBytes($f,(New-Object byte[] 0))}
                'missing' {Remove-Item -LiteralPath $f}
                'read-only' {[IO.File]::WriteAllBytes($f,$flipped); Set-ItemProperty $f IsReadOnly $true}
            }
            if((Invoke-Repair) -notlike '*repaired from*'){throw "$case was not reported"}
            Assert-Good $case
        }
    }
    'PASS either copy repaired: one byte, cut off, empty, missing, read-only'
    # A whole file of another version stays. The launcher stands in for one.
    Reset-Files; Copy-Item $Launcher $one -Force; $own=(Get-FileHash $one).Hash
    if((Invoke-Repair) -or (Get-FileHash $one).Hash -ne $own){throw 'A file of another version was replaced'}
    # In use by another program: nothing is lost and the start goes on.
    Reset-Files; [IO.File]::WriteAllBytes($one,$flipped); $held=[IO.File]::Open($one,'Open','Read','Read')
    try {if((Invoke-Repair) -notlike '*could not be repaired*'){throw 'A file in use was not reported'}} finally {$held.Dispose()}
    if(!(Test-Path $one)){throw 'A file in use was lost'}
    foreach($f in $one,$two){[IO.File]::WriteAllBytes($f,(New-Object byte[] 0))}
    if((Invoke-Repair) -notlike '*both copies*Reinstall*'){throw 'Two broken copies were not reported'}
    'PASS another version kept, file in use, both copies broken'
} finally {
    foreach($f in $one,$two){if(Test-Path $f){Set-ItemProperty $f IsReadOnly $false}}
    [IO.Directory]::Delete($work,$true)
}
