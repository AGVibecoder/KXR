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
if(!$s.RecommendedActive() -or $s.Get('upscaler') -ne 'fsr41' -or $s.ReadGameValues()['reflection_quality'] -ne 'ultra'){throw 'A new install does not start on Recommended'}
# Settings from before stay as they are: the launcher's own, or the game's in a folder without them.
foreach($old in 'launcher-settings.ini','data\7952987A\settings.ini'){
    $kept=Join-Path ([IO.Path]::GetTempPath()) ('KXR-test-'+[guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path "$kept\data\7952987A" -Force | Out-Null
    [IO.File]::WriteAllText("$kept\$old",$(if($old -like 'data*'){"reflection_quality = low`r`n"}else{"upscaler = off`r`nstrict_shaders = 0`r`n"}))
    $o=[Activator]::CreateInstance($store,[object[]]@($kept.ToString())); $o.Load(2560,1080)
    if($o.RecommendedActive()){throw "Recommended replaced the settings in $old"}
    if($old -like 'data*'){if($o.ReadGameValues()['reflection_quality'] -ne 'low'){throw 'The game settings changed'}}
    elseif($o.Get('upscaler') -ne 'off' -or $o.Get('strict_shaders') -ne '0'){throw 'The launcher settings changed'}
    Remove-Item -LiteralPath $kept -Recurse -Force
}
'PASS new installs start on Recommended, older settings are kept'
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
$s.ApplyConsole()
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
if($s.Get('draw_threads') -ne 'auto'){throw 'Draw preparation is not automatic by default'}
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

# The experimental shader option: on unless turned off, the same in the game and in shader compiling, kept by presets.
foreach($gone in 'reflection_denoiser','half_light','background_loading','coarse_shading'){ if([IO.File]::ReadAllText("$PSScriptRoot\..\launcher\src\Options.cs") -match ('"'+$gone+'"')){throw "$gone is still offered"} }
foreach($pair in ,@('strict_shaders','LARP_STRICT_SIGNATURES')){
    if($s.Get($pair[0]) -ne '1'){throw "$($pair[0]) is not on by default"}
    foreach($v in '0','1'){
        $s.Set($pair[0],$v); $s.ApplyHighFps(); $s.ApplyRecommended(); $s=Read-TestProfile
        if($s.Get($pair[0]) -ne $v){throw "A preset changed $($pair[0])"}
        foreach($preload in $false,$true){if($launch.Invoke($null,@($s,$preload))[$pair[1]] -ne $v){throw "$($pair[1]) is not $v"}}
    }
}
function Assert-Strict($want,$what){
    foreach($preload in $false,$true){
        if($launch.Invoke($null,@($s,$preload))['LARP_STRICT_SIGNATURES'] -ne $want){throw "LARP_STRICT_SIGNATURES is wrong: $what, compiling $preload"}
    }
}
if($s.Get('strict_shaders') -ne '1'){throw 'The shader option is not on'}
Assert-Strict '1' 'turned on'
$s.Set('strict_shaders','0')
$s=Read-TestProfile
Assert-Strict '0' 'turned off'
$s.ApplyHighFps(); $s.ApplyRecommended()
$s=Read-TestProfile
Assert-Strict '0' 'after presets'
$s.WriteEasyMenu()
if((Get-Content "$dir\data\7952987A\kxr-easy.tsv" -Raw) -match 'strict_shaders'){throw 'The shader option was offered in the game, where it cannot apply'}
$s.Set('strict_shaders','1')
$s=Read-TestProfile
Assert-Strict '1' 'turned on again'
'PASS experimental shader option'

# Film grain: off unless chosen, kept by a restart, turned off by every preset, offered in the game and passed to it.
if($s.Get('film_grain') -ne 'off' -or $launch.Invoke($null,@($s,$false))['LARP_FILM_GRAIN'] -ne 'off'){throw 'Film grain is not off by default'}
foreach($v in 'light','medium','strong'){
    $s.Set('film_grain',$v); $s=Read-TestProfile
    if($s.Get('film_grain') -ne $v -or $launch.Invoke($null,@($s,$false))['LARP_FILM_GRAIN'] -ne $v){throw "Film grain $v was not kept or passed on"}
}
$s.WriteEasyMenu(); if((Get-Content "$dir\data\7952987A\kxr-easy.tsv" -Raw) -notmatch 'film_grain'){throw 'Film grain is not offered in the F menus'}
foreach($name in 'ApplyHighFps','ApplyPs5Pro','ApplyConsole','ApplyInGame','ApplyRecommended'){
    $s.Set('film_grain','strong'); [void]$s.$name(); $s=Read-TestProfile
    if($s.Get('film_grain') -ne 'off'){throw "$name left film grain on"}
}
'PASS film grain, off in every preset'

# Every preset leaves the colours as the game draws them.
foreach($name in 'Recommended','High FPS','PS5 Pro','Console'){
    if($name -eq 'High FPS'){$s.ApplyHighFps()}elseif($name -eq 'PS5 Pro'){$s.ApplyPs5Pro()}elseif($name -eq 'Recommended'){$s.ApplyRecommended()}else{$s.ApplyConsole()}
    if($s.Get('saturation') -ne '1.00'){throw "Saturation is not 1.00 in $name"}
}
'PASS saturation 1.00 in every preset'

# Global illumination goes from Medium to High; a saved Ultra becomes High.
foreach($pair in 'medium=medium','high=high','ultra=high'){
    $ask,$want=$pair -split '='
    $s.Set('gi_quality',$ask); $s=Read-TestProfile
    if($s.Get('gi_quality') -ne $want -or $s.ReadGameValues()['global_illumination_quality'] -ne $want){throw "Global illumination $ask is not $want"}
}
$ini="$dir\data\7952987A\settings.ini"
[IO.File]::WriteAllText($ini,([IO.File]::ReadAllText($ini) -replace '(?m)^global_illumination_quality\s*=.*$','global_illumination_quality = ultra'))
$s=Read-TestProfile; $s.EnsureGlobalIllumination()
if($s.ReadGameValues()['global_illumination_quality'] -ne 'high'){throw 'Ultra global illumination stayed in the game settings'}
'PASS global illumination up to High'

# Recommended turns neural rendering off, also when it was set in the game.
$s.Set('neural_rendering','50%'); $s.Set('ui_f10_neural_rendering','1')
$s.WriteEasyMenu()
if($launch.Invoke($null,@($s,$false))['LARP_NEURAL_RENDERING'] -ne 'off' -or (Get-Content "$dir\data\7952987A\kxr-easy.tsv" -Raw) -match 'neural_rendering'){throw 'Neural rendering was offered without its files'}
New-Item -ItemType Directory -Path "$dir\bin\nr-dropin" -Force | Out-Null
Set-Content "$dir\bin\nr-dropin\nvngx_dlssnr.dll" 'test'
$s.WriteEasyMenu()
if((Get-Content "$dir\data\7952987A\kxr-easy.tsv" -Raw) -notmatch 'neural_rendering'){throw 'Neural rendering is not offered with its files'}
if($launch.Invoke($null,@($s,$false))['LARP_NEURAL_RENDERING'] -ne '50%'){throw 'Neural rendering did not reach the game'}
$s.ApplyRecommended(); $s=Read-TestProfile
if($s.Get('neural_rendering') -ne 'off' -or $s.Get('ui_f10_neural_rendering') -eq '1' -or $launch.Invoke($null,@($s,$false))['LARP_NEURAL_RENDERING'] -ne 'off' -or !$s.RecommendedActive()){throw 'Recommended left neural rendering on'}
'PASS neural rendering only with its files, off in Recommended'

# Recommended lighting, texture detail and depth of field, also after another preset, in the launcher and in the game's file.
$s.ApplyHighFps(); $s.UpdateGameSettingsIni([string[][]]@(,[string[]]@('texture_detail','2 levels down'))); $s.ApplyRecommended(); $s=Read-TestProfile
$default=$asm.GetType('KestrelLauncher.Opts').GetField('InGame',[Reflection.BindingFlags]'Static,Public,NonPublic').GetValue($null)
$lighting=[ordered]@{lighting_quality='low';reflection_quality='ultra';gi_quality='high';allow_rt='1';reflection_opaque='full';reflection_glass='full';reflection_water='half';volumetrics_quality=$default;volumetrics_lighting=$default;texture_detail=$default;depth_of_field='on'}
foreach($key in $lighting.Keys){if($s.Get($key) -ne $lighting[$key]){throw "Recommended $key is '$($s.Get($key))', not '$($lighting[$key])'"}}
$file=$s.ReadGameValues()
foreach($pair in 'lighting_quality=low','reflection_quality=ultra','global_illumination_quality=high','volumetrics_quality=default','volumetrics_lighting_quality=default','texture_detail=default'){
    $field,$want=$pair -split '='; if($file[$field] -ne $want){throw "Recommended writes $field=$($file[$field]), not $want"}
}
if($launch.Invoke($null,@($s,$false))['LARP_DOF'] -ne 'on'){throw 'Recommended does not launch with depth of field on'}
if($launch.Invoke($null,@($s,$false))['KXR_REFLECTION_LAYERS'] -ne 'full,full,half'){throw 'Recommended reflections did not reach the game'}
if(!$s.RecommendedActive()){throw 'Recommended is not active after a restart'}
'PASS Recommended lighting, texture detail and depth of field'

# PS5 Pro style: every value is one its option offers, reaches the game's file and the launch,
# survives a restart, and leaves nothing behind when another preset is chosen.
$flags=[Reflection.BindingFlags]'Static,NonPublic'
$picture=$store.GetProperty('Ps5ProPicture',$flags).GetValue($null)
$map=@{}; foreach($m in $store.GetField('GameSettingMap').GetValue($null)){$map[$m[0]]=$m[1]}
$opts=$asm.GetType('KestrelLauncher.Opts'); $any=[Reflection.BindingFlags]'Static,Public,NonPublic'
$get=$opts.GetMethod('Get',$any,$null,[type[]]@([string]),$null)
$inGame=$opts.GetField('InGame',$any).GetValue($null)
$member=[Reflection.BindingFlags]'Instance,Public,NonPublic'
foreach($p in $picture){
    $o=$get.Invoke($null,@($p[0])); $choices=$o.GetType().GetField('Choices',$member).GetValue($o)
    if($choices -and $p[1] -ne $inGame){
        $values=foreach($c in $choices){$c.GetType().GetField('Value',$member).GetValue($c)}
        if($values -notcontains $p[1]){throw "PS5 Pro style: $($p[0]) has no choice $($p[1])"}
    }
}
$s.ApplyRecommended(); $s.Set('allow_rt','0'); $resolution=$s.Get('resolution')
$s.ApplyPs5Pro(); $s=Read-TestProfile
foreach($key in 'reflection_opaque','reflection_glass','reflection_water'){if($s.Get($key) -ne 'auto'){throw "PS5 Pro style changed $key"}}
if(!$s.Ps5ProActive() -or $s.RecommendedActive() -or $s.HighFpsActive() -or $s.ConsoleActive()){throw 'PS5 Pro style is not the active preset after a restart'}
if($s.Get('resolution') -ne $resolution){throw 'PS5 Pro style changed the resolution'}
$file=$s.ReadGameValues()
foreach($p in $picture){
    if(!$map.ContainsKey($p[0])){continue}
    $want=if($p[1] -eq $inGame){'default'}else{$p[1]}
    if($file[$map[$p[0]]] -ne $want){throw "PS5 Pro style: $($map[$p[0]]) is '$($file[$map[$p[0]]])' in the game's file, not $want"}
}
$vars=$launch.Invoke($null,@($s,$false))
foreach($pair in 'LARP_UPSCALER=fsr','LARP_FRAME_GENERATOR=xess','LARP_FRAME_GENERATION=2x','KXR_REFLECTIONS=1'){
    $k,$v=$pair -split '='; if($vars[$k] -ne $v){throw "PS5 Pro style launches with $k=$($vars[$k])"}
}
if([math]::Abs([double]::Parse($vars['LARP_UPSCALER_SCALE'],[Globalization.CultureInfo]::InvariantCulture)-2/3) -gt 0.01){throw "PS5 Pro style renders at $($vars['LARP_UPSCALER_SCALE'])"}
$s.Set('reflection_quality','low'); if($s.Ps5ProActive()){throw 'A changed setting still counts as PS5 Pro style'}
$s.ApplyPs5Pro(); $s.ApplyRecommended()
if($s.Ps5ProActive() -or !$s.RecommendedActive() -or $s.Get('lighting_quality') -ne 'low' -or $s.Get('bvh_quality') -ne $inGame){throw 'PS5 Pro style left settings behind'}
$s.ApplyPs5Pro(); $s.ApplyConsole(); if($s.Ps5ProActive() -or !$s.ConsoleActive()){throw 'Console Default did not replace PS5 Pro style'}
'PASS PS5 Pro style, FSR quality, fixed XeSS 2x, values, restart and switching'

# A grouped switch puts the player's own values back when it goes off, also after a restart.
$rt=[ordered]@{reflection_quality='ultra';rt_local_shadows='low';rt_lod_light_shadows='off';rt_dynamic_shadows='off';volumetrics_quality='default'}
function Assert-Fields($want,$what){$f=$s.ReadGameValues(); foreach($k in $want.Keys){if($f[$k] -ne $want[$k]){throw "$k is '$($f[$k])', not '$($want[$k])': $what"}}}
$s.ApplyRecommended(); $s.Set('lod_scale','1.5')
foreach($round in 1,2){
    $s.Set('light_rt','1'); $s.Set('high_fps_detail','1'); $s=Read-TestProfile
    if($s.Get('light_rt') -ne '1' -or $s.Get('high_fps_detail') -ne '1'){throw 'The switches did not turn on'}
    Assert-Fields @{reflection_quality='low';volumetrics_quality='low';lod_scale='0.75'} 'switches on'
    $s.Set('light_rt','0'); $s.Set('high_fps_detail','0'); $s=Read-TestProfile
    Assert-Fields $rt "after turning Lighter ray tracing off, round $round"
    Assert-Fields @{lod_scale='1.5';tree_quality='default'} "after turning Lighter world detail off, round $round"
}
$s.Set('light_rt','0'); Assert-Fields $rt 'turned off while it was off'
$s.Set('lod_scale',$default); if(!$s.RecommendedActive()){throw 'Recommended is not active after the switches'}
# A preset wins over what a switch remembered.
$s.Set('light_rt','1'); $s.ApplyHighFps(); $s.Set('light_rt','0')
Assert-Fields @{reflection_quality='default';rt_local_shadows='default'} 'an older value came back after a preset'
$s.ApplyRecommended(); Assert-Fields $rt 'Recommended'
'PASS switches put your own values back'

# The controller speaker: on unless turned off, kept by presets and a restart, and passed to the game.
if($s.Get('ds_speaker') -ne '1' -or $launch.Invoke($null,@($s,$false))['LARP_DS_SPEAKER'] -ne '1'){throw 'The controller speaker is not on by default'}
$s.Set('ds_speaker','0'); $s.ApplyRecommended(); $s.ApplyPs5Pro(); $s=Read-TestProfile
if($s.Get('ds_speaker') -ne '0' -or $launch.Invoke($null,@($s,$false))['LARP_DS_SPEAKER'] -ne '0'){throw 'The controller speaker does not stay off'}
$s.Set('ds_speaker','1')
'PASS controller speaker option'
