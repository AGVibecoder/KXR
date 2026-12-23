param([string]$Stage = "$PSScriptRoot\..\stage")
$ErrorActionPreference = 'Stop'
$stagePath = (Resolve-Path -LiteralPath $Stage).Path
$assembly = [Reflection.Assembly]::LoadFrom("$stagePath\KXR.exe")
$storeType = $assembly.GetType("KestrelLauncher.Store", $true)
$environmentFor = $assembly.GetType("KestrelLauncher.Launch", $true).GetMethod(
    "EnvironmentFor", [Reflection.BindingFlags]'Static,NonPublic')
$root = Join-Path "$PSScriptRoot\..\obj" ("camera-check-" + [guid]::NewGuid().ToString("N"))
[void][IO.Directory]::CreateDirectory($root)
Copy-Item -LiteralPath "$stagePath\runtime.env" -Destination $root
function Read-CameraStore {
    $store = [Activator]::CreateInstance($storeType, [object[]]@([string]$root))
    $store.Load(1920,1080)
    return $store
}
function Assert-CameraState($store, $v, $d) {
    foreach ($preload in $false,$true) {
        $map = $environmentFor.Invoke($null,@($store, $preload))
        if ($map['LARP_VIGNETTE'] -ne $v -or $map['LARP_DOF'] -ne $d) {
            throw "Unexpected camera choices for preload=$preload. Expected vignette=$v, DOF=$d"
        }
    }
}
function Assert-Haze($store, $want) {
    foreach ($preload in $false,$true) {
        $have = $environmentFor.Invoke($null,@($store, $preload))['LARP_HEAT_HAZE']
        if ($have -ne $want) { throw "Heat haze is '$have' for preload=$preload, not '$want'" }
    }
}
$s = Read-CameraStore
Assert-CameraState $s $null $null
Assert-Haze $s $null
$s.Set('heat_haze','off')
$s = Read-CameraStore
Assert-Haze $s 'off'
$s.WriteEasyMenu()
if (![IO.File]::ReadAllText("$root\data\7952987A\kxr-easy.tsv").Split([string[]]@("advanced"),2,[StringSplitOptions]::None)[0].Contains("row`theat_haze`tHeat haze`t-`toff")) { throw 'Heat haze is not in the F10 menu' }
foreach ($preset in 'ApplyRecommended','ApplyHighFps','ApplyPs5Pro','ApplyConsole') {
    $s.Set('heat_haze','off'); $s.$preset(); $s = Read-CameraStore
    Assert-Haze $s $null
}
$s.Set('heat_haze','@f10')
[IO.File]::WriteAllText("$root\data\7952987A\kxr-f10.ini","KXR-F10-1`nheat_haze`toff`n")
$s = Read-CameraStore
Assert-Haze $s 'off'
$s.Set('heat_haze','@game'); $s.ApplyConsole(); $s.Set('saturation','1.00')
$s = Read-CameraStore
Assert-CameraState $s $null $null
$s.Set('vignette','off')
$s.Set('depth_of_field','on')
$s = Read-CameraStore
Assert-CameraState $s 'off' 'on'
$s.WriteEasyMenu()
$menu = [IO.File]::ReadAllText("$root\data\7952987A\kxr-easy.tsv").Split([string[]]@("advanced"),2,[StringSplitOptions]::None)[0]
foreach($row in "section`tCamera effects","row`tvignette`tVignetting`t-`toff","row`tdepth_of_field`tDepth of field`t-`ton") {
    if (!$menu.Contains($row)) {throw "Missing F10 row $row"}
}
if ($s.SaveCustomPreset("Camera")) { throw "Cannot save camera preset" }
$s.Set("vignette","@f10")
$s.Set("depth_of_field","@f10")
[IO.File]::WriteAllText("$root\data\7952987A\kxr-f10.ini","KXR-F10-1`nvignette`ton`ndepth_of_field`toff`n")
$s = Read-CameraStore
Assert-CameraState $s 'on' 'off'
if ($s.Get("ui_f10_depth_of_field") -ne "1" -or $s.Get("ui_f10_vignette") -ne "1") {throw 'Lost F10 control'}
$s.Set('motion_blur','on')
$s.ApplyRecommended()
$s=Read-CameraStore
Assert-CameraState $s 'off' 'on'
if (!$s.RecommendedActive() -or $s.Get('motion_blur') -ne 'off' -or $s.ReadGameValues()['motion_blur'] -ne 'off') {throw 'Recommended camera defaults lost after restart'}
$s.WriteEasyMenu()
$menu = [IO.File]::ReadAllText("$root\data\7952987A\kxr-easy.tsv").Split([string[]]@("advanced"),2,[StringSplitOptions]::None)[0]
foreach($pair in 'vignette=off','depth_of_field=on','motion_blur=off') {
    $key,$want=$pair -split '='
    if($menu -notmatch "(?m)^row\t$key\t[^\t]+\t[^\t]+\t$want\r?$"){throw "Wrong F10 value for $key"}
}
if ($s.LoadCustomPreset("Camera")) {throw "Cannot load camera preset"}
Assert-CameraState $s 'off' 'on'
$s.ApplyConsole()
Assert-CameraState $s $null $null
"PASS - camera defaults, both launch modes, F10 menu and carryover, custom and built-in presets"

