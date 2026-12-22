# Windows PowerShell 5.1, x64. Writes only to a new temporary profile.
param([string]$Build=(Join-Path $PSScriptRoot '..\stage'))
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $Build).Path
$asm=[Reflection.Assembly]::LoadFrom("$root\KXR.exe")
$store=$asm.GetType('KestrelLauncher.Store')
$launch=$asm.GetType('KestrelLauncher.Launch').GetMethod('EnvironmentFor',[Reflection.BindingFlags]'Static,NonPublic')
$dir=Join-Path ([IO.Path]::GetTempPath()) ('KXR-test-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path "$dir\data\7952987A" -Force | Out-Null
Copy-Item -LiteralPath "$root\runtime.env" -Destination $dir
function Read-TestProfile {
    $s=[Activator]::CreateInstance($store,[object[]]@($dir.ToString()))
    $s.Load(1920,1080)
    return $s
}
# Detect ultrawide on first launch, then reload on a different display.
$s=[Activator]::CreateInstance($store,[object[]]@($dir.ToString()))
$s.Load(2560,1080)
if($s.Get('resolution') -ne '2560x1080'){throw 'Ultrawide detection failed'}
$s.Set('resolution','1920x1080')
$s.Set('resolution','2560x1080')
$s.Save()
$s=Read-TestProfile
foreach($name in 'High FPS','Recommended','High FPS'){
    $updates=if($name -eq 'Recommended'){'0'}else{'1'}
    $s.Set('check_updates',$updates)
    # Start with both variable options enabled so the preset must clear them.
    $s.Set('frame_generator','mvfg')
    $s.Set('frame_generation','2x')
    $s.Set('mvfg_target','72')
    $s.Set('mvfg_strength','1')
    if($s.Get('mvfg_target') -ne '72' -or $s.Get('mvfg_strength') -ne '1'){throw 'Invalid variable setup'}
    $resolution=$s.Get('resolution')
    if($name -eq 'Recommended'){$s.ApplyRecommended(); $mode='native'}
    else{$s.ApplyHighFps(); $mode='quality'}
    $s=Read-TestProfile
    if($s.Get('check_updates') -ne $updates){throw "$name changed the startup update preference"}
    $vars=$launch.Invoke($null,@($s,$false))
    if($s.Get('resolution') -ne $resolution -or $s.Get('upscaler_mode') -ne $mode -or $s.Get('mvfg_target') -ne 'off' -or $s.Get('mvfg_strength') -ne '0'){throw "Settings mismatch for $name"}
    if($vars['LARP_FRAME_GENERATOR'] -ne 'xess' -or $vars['LARP_FRAME_GENERATION'] -ne '2x' -or $vars['LARP_MVFG_TARGET_FPS'] -or $vars['LARP_MVFG_AUTO_STRENGTH']){throw "Launch mismatch for $name"}
    if($vars['LARP_CACHE_DIR'] -ne "$dir\cache"){throw 'Unexpected cache directory'}
    $s.WriteEasyMenu()
    $schema=Get-Content "$dir\data\7952987A\kxr-easy.tsv" -Raw
    if($resolution -ne '2560x1080' -or $vars['LARP_RESOLUTION'] -ne '2560x1080'){throw "Ultrawide launch mismatch for $name"}
    if($schema -notmatch '(?m)^row\tresolution\t[^\r\n]*\t2560x1080\r?$' -or $schema -notmatch '(?m)^choice\t2560x1080\t'){throw 'Missing ultrawide menu choice'}
    foreach($row in 'frame_generator\t[^\r\n]*\txess','frame_generation\t[^\r\n]*\t2x','mvfg_target\t[^\r\n]*\toff','mvfg_strength\t[^\r\n]*\t0'){
        if([regex]::Matches($schema,"(?m)^row\t$row\r?$").Count -ne 2){throw "Check F10 and F11 for $row"}
    }
    $s.Set('mvfg_target','72')
    $vars=$launch.Invoke($null,@($s,$false))
    if($vars['LARP_MVFG_TARGET_FPS'] -ne '72'){throw "Manual variable target failed for $name"}
    "PASS $name, FSR $mode, fixed XeSS 2x, optional manual target"
}

# Test the game launch environment without starting the runtime.
$s.ApplyRecommended()
$s.Set('allow_rt','1')
foreach($key in 'reflection_opaque','reflection_glass','reflection_water'){
    if($s.Get($key) -ne 'auto'){throw "Unexpected reflection default for $key"}
}
$s.Set('reflection_opaque','full')
$s.Set('reflection_glass','half')
$s.Set('reflection_water','auto')
$s=Read-TestProfile
$vars=$launch.Invoke($null,@($s,$false))
if($vars['KXR_REFLECTIONS'] -ne '1' -or $vars['KXR_REFLECTION_LAYERS'] -ne 'full,half,auto'){throw 'Reflection choices did not reach gameplay'}
$vars=$launch.Invoke($null,@($s,$true))
if($vars['KXR_REFLECTIONS'] -ne '0' -or $vars['KXR_REFLECTION_LAYERS']){throw 'Reflection overrides entered pipeline preparation'}
$s.Set('allow_rt','0')
$vars=$launch.Invoke($null,@($s,$false))
if($vars['KXR_REFLECTIONS'] -ne '0' -or $vars['KXR_REFLECTION_LAYERS']){throw 'Reflection overrides remained active with RT disabled'}
'PASS reflection defaults, persistence, startup, RT off and pipeline preparation'

# The experimental buffer option: on unless turned off, kept by presets, launcher only.
$flags='KXR37_HEAP_REUSE','KXR37_HEAP_EARLY'
function Assert-Buffers($on,$what){
    foreach($flag in $flags){
        if(($launch.Invoke($null,@($s,$false))[$flag] -eq '1') -ne $on){throw "$flag is wrong: $what"}
        if($launch.Invoke($null,@($s,$true))[$flag]){throw "$flag entered pipeline preparation"}
    }
}
if($s.Get('buffer_reuse') -ne '1'){throw 'The buffer option is not on by default'}
Assert-Buffers $true 'default'
$s.Set('buffer_reuse','0')
$s=Read-TestProfile
Assert-Buffers $false 'turned off'
$s.ApplyHighFps(); $s.ApplyRecommended()
$s=Read-TestProfile
if($s.Get('buffer_reuse') -ne '0'){throw 'A preset changed the buffer option'}
$s.WriteEasyMenu()
if((Get-Content "$dir\data\7952987A\kxr-easy.tsv" -Raw) -match 'buffer_reuse'){throw 'Buffer reuse was offered in the game, where it cannot apply'}
$s.Set('buffer_reuse','1')
$s=Read-TestProfile
Assert-Buffers $true 'turned on again'
'PASS experimental buffer option'
