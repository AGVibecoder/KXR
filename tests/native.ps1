param([Parameter(Mandatory=$true)][string]$Build, [string]$Images)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName WindowsFormsIntegration,PresentationCore,PresentationFramework,WindowsBase,System.Windows.Forms
$stage=(Resolve-Path -LiteralPath $Build).Path
$asm=[Reflection.Assembly]::LoadFrom("$stage\KXR.exe")
if($asm.GetReferencedAssemblies().Name -match 'WebView|CefSharp' -or ($asm.GetManifestResourceNames() -match '\.(html|css|js)$')){throw 'Unexpected browser component'}
$root=Join-Path $env:TEMP ('KXR-native-test-'+[guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
Copy-Item -LiteralPath "$stage\runtime.env" -Destination $root
$store=[Activator]::CreateInstance($asm.GetType('KestrelLauncher.Store'),[object[]]@([string]$root))
$store.Load(2560,1080)
$store.Set('check_updates','0')
$store.ApplyRecommended()
$type=$asm.GetType('KestrelLauncher.PlayerView')
$private=[Reflection.BindingFlags]'Instance,NonPublic,Public'
function Render-Page($label){
    $view.Measure([Windows.Size]::new(1240,760))
    $view.Arrange([Windows.Rect]::new(0,0,1240,760))
    $view.UpdateLayout()
    $image=[Windows.Media.Imaging.RenderTargetBitmap]::new(1240,760,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $image.Render($view)
    if($Images){
        $enc=[Windows.Media.Imaging.PngBitmapEncoder]::new()
        $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
        $out=[IO.File]::Create((Join-Path $Images "$label.png"))
        try{$enc.Save($out)}finally{$out.Dispose()}
    }
    "Rendered $label"
}
try{
    $form=[Activator]::CreateInstance($asm.GetType('KestrelLauncher.MainForm'),[object[]]@($store))
    $view=[Activator]::CreateInstance($type,$private,$null,[object[]]@($form,$store),$null)
    $form.GetType().GetField('_view',$private).SetValue($form,$view)
    foreach($page in 'Setup','Play','Settings','Advanced','Tools','Mods','Credits','Presets','Report'){
        $type.GetMethod('Go',$private).Invoke($view,@($page))
        Render-Page $page
        if($page -eq 'Setup'){
            foreach($step in 1,2){
                $type.GetField('setup',$private).SetValue($view,$step)
                $type.GetMethod('RefreshPage',$private).Invoke($view,$null)
                Render-Page "Setup$step"
            }
        }
        if($page -eq 'Advanced'){
            foreach($cat in $asm.GetType('KestrelLauncher.Advanced').GetMethod('Categories').Invoke($null,@('AMD Radeon'))){
                $type.GetField('category',$private).SetValue($view,$cat.id)
                $type.GetMethod('RefreshPage',$private).Invoke($view,$null)
                $view.UpdateLayout()
            }
        }
    }
    'PASS native views'
    # Simulate a process that exited well after the startup window.
    $ft=$form.GetType()
    foreach($code in 0,17){
        $child=Start-Process -FilePath "$PSHOME\powershell.exe" -ArgumentList "-NoProfile -Command exit $code" -WindowStyle Hidden -PassThru -Wait
        try {
            $ft.GetField('_game',$private).SetValue($form,$child.PSObject.BaseObject)
            $ft.GetField('_started',$private).SetValue($form,[DateTime]::UtcNow.AddMinutes(-2))
            $ft.GetMethod('WatchGame',$private).Invoke($form,@($true))
            $ft.GetMethod('CheckGame',$private).Invoke($form,$null)
            $phase=$type.GetField('phase',$private).GetValue($view)
            if($code -eq 0 -and $phase -ne 'exited'){throw 'Normal exit reported as a failure'}
            if($code -eq 17 -and ($phase -ne 'failed' -or $type.GetField('toast',$private).GetValue($view).Child.Text -notmatch '0x00000011')){throw 'Missing late exit code'}
        } finally { $child.Dispose() }
    }
    'PASS normal exit and late nonzero exit'
} catch { $_.Exception.ToString();exit 1 } finally { if($form){$form.Dispose()} }

