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
} catch { $_.Exception.ToString();exit 1 } finally { if($form){$form.Dispose()} }

