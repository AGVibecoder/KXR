# Windows PowerShell 5.1. Updates from GTAHub: signed descriptions only. With -Online also the way there
# when GitHub cannot be reached, without installing anything.
param([string]$Build=(Join-Path (Split-Path $PSScriptRoot) 'stage'),[switch]$Online)
$ErrorActionPreference='Stop'
$root=(Resolve-Path $Build).Path
$asm=[Reflection.Assembly]::LoadFrom("$root\KXR.exe")
$t=$asm.GetType('KestrelLauncher.UpdatePackage'); $brand=$asm.GetType('KestrelLauncher.Brand')
$static=[Reflection.BindingFlags]'Static,NonPublic'; $instance=[Reflection.BindingFlags]'Instance,NonPublic'
$work=Join-Path ([IO.Path]::GetTempPath()) ('KXR-check-'+[guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($work)
function Assert-Refused([scriptblock]$action,$what){
    try {$null=& $action} catch {if($_.Exception.GetBaseException() -is [IO.InvalidDataException]){return}; throw}
    throw "$what accepted"
}
try {
    $sign=Join-Path (Split-Path $PSScriptRoot) 'installer\sign-update.ps1'
    $public=[string](& $sign -NewKey -Key "$work\key.xml"); $other=[string](& $sign -NewKey -Key "$work\other.xml")
    [IO.File]::WriteAllText("$work\KXR-9.9.1-Setup.exe",'KXR mirror test')
    $text=[IO.File]::ReadAllText([string](& $sign -Key "$work\key.xml" -Setup "$work\KXR-9.9.1-Setup.exe"))
    $from=$t.GetMethod('FromSigned',$static)
    function Read-Signed($text,$tag='v9.9.1',$key=$public){$from.Invoke($null,@([string]$text,[string]$tag,[string]$key))}
    $offer=Read-Signed $text
    if($t.GetField('Digest',$instance).GetValue($offer) -ne (Get-FileHash "$work\KXR-9.9.1-Setup.exe").Hash){throw 'Wrong checksum'}
    if($t.GetField('Url',$instance).GetValue($offer) -notlike 'https://git.gtahub.st/*/releases/download/v9.9.1/KXR-9.9.1-Setup.exe'){throw 'Wrong address'}
    Assert-Refused {Read-Signed $text 'v9.9.1' $other} 'Another key'
    Assert-Refused {Read-Signed $text 'v9.9.2'} 'An older installer as a newer one'
    Assert-Refused {Read-Signed ($text -replace 'size=\d+','size=16')} 'A changed size'
    $hash=[regex]::Match($text,'sha256=([a-f0-9]{64})').Groups[1].Value
    Assert-Refused {Read-Signed $text.Replace($hash,('0'*64))} 'A changed checksum'
    Assert-Refused {Read-Signed $text.Replace('9.9.1','9.9.2') 'v9.9.2'} 'A changed version'
    Assert-Refused {Read-Signed ($text -replace '(?s)signature=.*','')} 'No signature'
    Assert-Refused {Read-Signed ($text -replace '(?s)signature=.*',"signature=AAAA`n")} 'A made-up signature'
    Assert-Refused {Read-Signed ("x`n"+$text)} 'Text before the description'
    Assert-Refused {Read-Signed ''} 'Nothing'
    'PASS only descriptions signed by the right key, for the right version, unchanged'
    $newer=$t.GetMethod('MirrorTag',$static)
    function Read-Tag($json,$current){$newer.Invoke($null,@([string]$json,[string]$current))}
    $json='{"tag_name":"v9.9.1","draft":false,"prerelease":false}'
    if((Read-Tag $json 'v1.8.5') -ne 'v9.9.1' -or (Read-Tag $json 'v9.9.1') -or (Read-Tag $json 'v10.0')){throw 'Wrong version ordering'}
    Assert-Refused {Read-Tag $json.Replace('"prerelease":false','"prerelease":true') 'v1.0'} 'A test release'
    'PASS version ordering and stable only on GTAHub'
    $built=[string]$brand.GetField('UpdateKey').GetRawConstantValue()
    if($built -notmatch '^<RSAKeyValue>' -or $built -match '<D>|<P>|<Q>'){throw 'The launcher must hold the public key only'}
    'PASS the launcher holds the public key only'
    if($Online){
        # GitHub away: the check has to end at GTAHub's own release list, with no word about GitHub.
        $t.GetField('Api',$static).SetValue($null,'https://127.0.0.1:9/')
        [Net.ServicePointManager]::SecurityProtocol='Tls12'
        $live=Invoke-RestMethod -Uri ([string]$t.GetField('MirrorApi',$static).GetValue($null)) -Headers @{'User-Agent'='KXR-Update-QA'}
        $found=$t.GetMethod('Latest',$static).Invoke($null,$null)
        "PASS GitHub unreachable, GTAHub answered: newest there is $($live.tag_name), offered: $(if($found){$t.GetField('Tag',$instance).GetValue($found)}else{'nothing newer'})"
    }
} finally {[IO.Directory]::Delete($work,$true)}
