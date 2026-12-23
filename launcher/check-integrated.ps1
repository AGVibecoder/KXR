param([string]$Stage = "$PSScriptRoot\..\stage-integrated")
$ErrorActionPreference = 'Stop'
$stagePath = (Resolve-Path -LiteralPath $Stage).Path
$assembly = [Reflection.Assembly]::LoadFrom("$stagePath\KXR.exe")
$storeType = $assembly.GetType("KestrelLauncher.Store", $true)
$environmentFor = $assembly.GetType("KestrelLauncher.Launch", $true).GetMethod(
    "EnvironmentFor", [Reflection.BindingFlags]'Static,NonPublic')
$root = Join-Path "$PSScriptRoot\..\obj" ("Integrated-check-" + [guid]::NewGuid().ToString("N"))
[void][IO.Directory]::CreateDirectory($root)
Copy-Item -LiteralPath "$stagePath\runtime.env" -Destination $root
function Read-IntegratedStore {
    $store = [Activator]::CreateInstance($storeType, [object[]]@([string]$root))
    $store.Load(1920,1080)
    return $store
}
$rows=@(
    @('tree_mesh_range','TREE_LOD_SCALE','1','2'),
    @('sun_atlas','SUN_SHADOW_QUALITY','off','high'),
    @('base_quality_profile','CONSOLE_PRESET','default','ps5pro'),
    @('phone_exposure','PHONE_EXPOSURE_FIX','0','1'),
    @('ds_speaker','DS_SPEAKER','1','0'),
    @('ds_touchpad','DS_TOUCHPAD','off','split')
)
function Assert-Controls($store, $column) {
    foreach ($preload in $false,$true) {
        $map=$environmentFor.Invoke($null,@($store, $preload))
        foreach ($switch in Get-Content -LiteralPath "$PSScriptRoot\..\tests\handoff.env") {
            $key,$value = $switch -split '=',2
            if ($key -eq 'LARP_LOG' -and !$preload) {$value='off'}
            if ($map[$key] -ne $value) {throw "Missing or incorrect switch $key"}
        }
        if (($map['LARP_PRELOAD'] -eq '1') -ne $preload) {throw 'Wrong preload mode'}
        foreach ($row in $rows) {
            $name=$row[0]
            $expected=$row[$column]
            if ($store.Get($name) -ne $expected) {throw "Stored $name differs from $expected"}
            if ($expected -eq 'default') {$expected=$null}
            $actual=$map['LARP_'+$row[1]]
            if ($actual -ne $expected) {throw "Launch value for $name is '$actual', expected '$expected'"}
        }
        if ($map['LARP_FRAME_GENERATION'] -ne 'off' -or $map['LARP_FRAME_GENERATOR'] -or $map['LARP_MVFG_TARGET_FPS']) {
            throw 'Unexpected frame generation'
        }
    }
}
$s=Read-IntegratedStore
$s.Set('frame_generator','mvfg')
$s.Set('frame_generation','off')
$s.Set('mvfg_target','off')
Assert-Controls $s 2
foreach ($row in $rows) {$s.Set($row[0],$row[3])}
$s=Read-IntegratedStore
Assert-Controls $s 3
$s.WriteEasyMenu()
$menu = [IO.File]::ReadAllText("$root\data\7952987A\kxr-easy.tsv").Split([string[]]@("advanced"),2,[StringSplitOptions]::None)
foreach ($row in $rows) {
    $id="row	$($row[0])	"
    if ($menu[0].Contains($id) -or !$menu[1].Contains($id)) {throw "F11 row failed for $id"}
}
'PASS - combined profile, five advanced controls, clean defaults, saved choices, F11, FG off and both launch modes'
