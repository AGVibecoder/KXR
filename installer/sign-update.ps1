# Windows PowerShell 5.1. Writes the signed description of an installer that the launcher needs to take an
# update from GTAHub. The private key stays outside the repository; the launcher holds the public half
# (Brand.UpdateKey in launcher/src/Options.cs).
#   -NewKey  makes a key at -Key and prints the public half. An existing key is never replaced.
param([Parameter(Mandatory)][string]$Key,[string]$Setup,[switch]$NewKey)
$ErrorActionPreference='Stop'
$rsa=New-Object Security.Cryptography.RSACryptoServiceProvider 3072
$rsa.PersistKeyInCsp=$false
try {
    if($NewKey){
        if(Test-Path -LiteralPath $Key){throw 'There is a key already'}
        [IO.File]::WriteAllText($Key,$rsa.ToXmlString($true))
        $rsa.ToXmlString($false)
        return
    }
    $rsa.FromXmlString([IO.File]::ReadAllText($Key))
    $file=Get-Item -LiteralPath $Setup
    if($file.Name -notmatch '^KXR-(\d+(\.\d+){1,3})-Setup\.exe$'){throw 'Not a KXR installer name'}
    $version=$Matches[1]
    $hash=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $text="KXR update 1`nversion=v$version`nfile=$($file.Name)`nsize=$($file.Length)`nsha256=$hash`n"
    $signature=[Convert]::ToBase64String($rsa.SignData([Text.Encoding]::ASCII.GetBytes($text),'SHA256'))
    $out=Join-Path $file.DirectoryName "KXR-$version-update.txt"
    [IO.File]::WriteAllText($out,$text+"signature=$signature`n",[Text.Encoding]::ASCII)
    $out
} finally {$rsa.Dispose()}
