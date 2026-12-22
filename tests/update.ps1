# Windows PowerShell 5.1. Test the shipped launcher without executing an installer.
param([string]$Build=(Join-Path $PSScriptRoot '..\stage'),[switch]$Online)
$ErrorActionPreference='Stop'
$root=(Resolve-Path $Build).Path
$asm=[Reflection.Assembly]::LoadFrom("$root\KXR.exe")
$t=$asm.GetType('KestrelLauncher.UpdatePackage')
$static=[Reflection.BindingFlags]'Static,NonPublic'
$instance=[Reflection.BindingFlags]'Instance,NonPublic'
$select=$t.GetMethod('Select',$static)
$body=[Text.Encoding]::UTF8.GetBytes('KXR update test')
$sha=[Security.Cryptography.SHA256]::Create()
$digest='sha256:'+([BitConverter]::ToString($sha.ComputeHash($body))).Replace('-','').ToLowerInvariant()
$sha.Dispose()
$asset=@{name='KXR-1.10-Setup.exe';state='uploaded';size=$body.Length;digest=$digest;browser_download_url='https://github.com/AGVibecoder/KXR/releases/download/v1.10/KXR-1.10-Setup.exe'}
$release=@{tag_name='v1.10';draft=$false;prerelease=$false;assets=@($asset)}
function Select-TestOffer([string]$localVersion='v1.4'){
    $json=$release|ConvertTo-Json -Compress -Depth 6
    $select.Invoke($null,@($json.ToString(),$localVersion))
}
function Assert-Refused([scriptblock]$action) {
    try { $null=& $action } catch {
        $reason=$_.Exception.GetBaseException()
        if($reason -is [IO.InvalidDataException] -or $reason -is [OperationCanceledException]){return}
        throw
    }
    throw "Invalid update accepted"
}
if(!(Select-TestOffer) -or (Select-TestOffer 'v1.10.0') -or (Select-TestOffer 'v1.11')){throw 'Wrong version ordering'}
foreach($flag in 'draft','prerelease'){
    $release[$flag]=$true
    Assert-Refused {Select-TestOffer}
    $release[$flag]=$false
}
$release.tag_name='v1.10-rc1'
Assert-Refused {Select-TestOffer}
$release.tag_name='v1.10'
foreach($key in 'browser_download_url','digest','size','name','state'){
    $original=$asset[$key]
    $asset[$key]=@{browser_download_url='https://example.org/KXR-1.10-Setup.exe';digest='';size=-1;name='other.exe';state='starter'}[$key]
    Assert-Refused {Select-TestOffer}
    $asset[$key]=$original
}
'PASS version ordering, stable only, exact asset, repository and digest required'
$work=Join-Path ([IO.Path]::GetTempPath()) ('KXR-check-'+[guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($work)
function Test-Transfer([byte[]]$data,[switch]$Cancel){
    $offer=Select-TestOffer
    if($Cancel){$t.GetMethod('Cancel',$instance).Invoke($offer,$null)}
    $source=[IO.MemoryStream]::new($data)
    $dest=Join-Path $work ([guid]::NewGuid().ToString('N')+'.part')
    try {
        $t.GetMethod('CopyVerified',$instance).Invoke($offer,@($source.PSObject.BaseObject,$dest.ToString(),[Action[int]]{param($p)}))
        if(!(Test-Path $dest)){throw 'Missing download'}
    } finally {
        $source.Dispose()
        if(Test-Path -LiteralPath $dest){Remove-Item -LiteralPath $dest}
    }
}
Test-Transfer $body
Assert-Refused {Test-Transfer $body -Cancel}
Assert-Refused {Test-Transfer $body[1..($body.Length-1)]}
Assert-Refused {Test-Transfer ($body+@(0))}
$body[0]=0
Assert-Refused {Test-Transfer $body}
[IO.Directory]::Delete($work,$false)
'PASS transfer, cancellation, truncated, oversized and corrupt downloads'
if($Online){
    $json=(Invoke-WebRequest -UseBasicParsing -Uri 'https://api.github.com/repos/AGVibecoder/KXR/releases/latest' -Headers @{'User-Agent'='KXR-Update-QA'}).Content
    if(!$select.Invoke($null,@($json.ToString(),'v1.1'))){throw 'No offer for old version'}
    $null=$t.GetMethod('Latest',$static).Invoke($null,$null)
    'PASS live GitHub release lookup and installer selection'
}
