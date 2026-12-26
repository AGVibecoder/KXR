using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Threading;
using Dict = System.Collections.Generic.Dictionary<string,object>;

namespace KestrelLauncher
{
    // One desktop view shares the runtime's Store, option schema and action handlers.
    internal sealed class PlayerView : Grid
    {
        readonly MainForm form;
        readonly Store st;
        readonly Grid body = new Grid();
        readonly Border toast = new Border();
        readonly DispatcherTimer timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(5) };
        readonly Viewbox sky;
        readonly StackPanel nav = Row();
        readonly TextBlock progress = Text("",12);
        ScrollViewer scroll;
        TextBlock hint, detail;
        TextBox logPreview;
        Dict storage;
        bool moveCache = true;
        string page, category = "game", query = "", update = "", phase = "", lastResult = "";
        string download = "";
        Button updateButton;
        string UpdateLabel() {
            return download != "" ? download+" · Cancel" : update=="" ? "Check for updates" : "Update to "+update;
        }
        int setup;
        Dictionary<string,string> baseline;
        HashSet<string> menu;
        static readonly string[] pages = { "Play", "Settings", "Mods", "Credits" };
        const string ink = "#FFF6F0", muted = "#B7ABBC", hot = "#FF9A63";
        static Brush Paint(string hex) { return (Brush)new BrushConverter().ConvertFromString(hex); }
        static Brush Sunset() { return new LinearGradientBrush(Color.FromRgb(255,144,63), Color.FromRgb(255,43,123),0); }
        static Stream Asset(string name) { return typeof(PlayerView).Assembly.GetManifestResourceStream("ui/"+name); }
        static object Layout(string name) { using (var stream=Asset(name)) return XamlReader.Load(stream); }
        static TextBlock Text(string text, double size=14, string color=ink, bool bold=false)
        {
            return new TextBlock { Text=text, Foreground=Paint(color), FontSize=size, TextWrapping=TextWrapping.Wrap,
                FontWeight=bold?FontWeights.SemiBold:FontWeights.Normal, VerticalAlignment=VerticalAlignment.Center };
        }
        static TextBlock Title(string text, double size=29)
        {
            var t=Text(text.ToUpperInvariant(),size,ink,true);
            t.FontFamily=new FontFamily("Segoe UI"); t.FontWeight=FontWeights.Black; t.FontStyle=FontStyles.Italic;
            return t;
        }
        static StackPanel Stack(params UIElement[] items)
        {
            var panel=new StackPanel();
            foreach(var item in items) if(item!=null) panel.Children.Add(item);
            return panel;
        }
        static StackPanel Row(params UIElement[] items)
        {
            var s=Stack(items);s.Orientation=Orientation.Horizontal;s.VerticalAlignment=VerticalAlignment.Center;return s;
        }
        static DockPanel Line(UIElement start,UIElement end)
        {
            var d=new DockPanel();DockPanel.SetDock(end,Dock.Right);d.Children.Add(end);d.Children.Add(start);return d;
        }
        static Border Box(UIElement child,double pad=14,string bg="#E016121B",double radius=12)
        {
            return new Border { Child=child, Padding=new Thickness(pad), Background=Paint(bg), CornerRadius=new CornerRadius(radius),
                BorderBrush=Paint("#29C6ABBE"),BorderThickness=new Thickness(1),Margin=new Thickness(0,0,0,12) };
        }
        static TextBlock Label(string title)
        {
            var t=Text(title.ToUpperInvariant(),12,muted,true);t.Margin=new Thickness(3,14,0,9);return t;
        }
        static Button Btn(string name, Action run, bool accent=false)
        {
            var b=new Button {Content=name,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,3,7,3),FontSize=13};
            if(accent) {b.Background=Sunset();b.Foreground=Paint("#190912");b.FontWeight=FontWeights.Bold;}
            b.Click+=(sender,e)=>{e.Handled=true; run();};return b;
        }
        static ScrollViewer Scroller(UIElement child)
        {
            return new ScrollViewer { Content=child, VerticalScrollBarVisibility=ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled, PanningMode=PanningMode.VerticalOnly };
        }
        void Cmd(string action,params string[] pairs) { form.Command(action,pairs); }
        void Set(string key,string value) { Cmd("set","k",key,"v",value); }
        void Open(string what) { Cmd("open","what",what); }
        static string Read(Dict d,string k)
        {
            object v; return d!=null && d.TryGetValue(k,out v) ? Convert.ToString(v) : "";
        }
        void Alert(string msg, bool error=false)
        {
            toast.Background=Paint(error?"#FF672337":"#FC302336");toast.Child=Text(msg,14);
            toast.Visibility=Visibility.Visible;timer.Stop();timer.Start();
        }
        internal PlayerView(MainForm owner,Store store)
        {
            form=owner;st=store;
            Resources=(ResourceDictionary)Layout("theme.xaml");
            TextElementFont();
            Background=Paint("#0A080F"); ClipToBounds=true;
            sky=(Viewbox)Layout("skyline.xaml");
            for(int i=0;i<3;i++) {
                var lamp=sky.FindName("Beacon"+i) as FrameworkElement;
                if(lamp==null) continue;
                var blink=new DoubleAnimationUsingKeyFrames { Duration=TimeSpan.FromSeconds(2.1),RepeatBehavior=RepeatBehavior.Forever,BeginTime=TimeSpan.FromSeconds(i*.27) };
                blink.KeyFrames.Add(new DiscreteDoubleKeyFrame(1,KeyTime.FromTimeSpan(TimeSpan.Zero)));
                blink.KeyFrames.Add(new DiscreteDoubleKeyFrame(.08,KeyTime.FromTimeSpan(TimeSpan.FromSeconds(.25))));
                lamp.BeginAnimation(OpacityProperty,blink);
            }
            Children.Add(sky);
            var tint=new LinearGradientBrush {StartPoint=new Point(0,.5), EndPoint=new Point(1,.5)};
            tint.GradientStops.Add(new GradientStop(Color.FromArgb(157,9,6,13),0));
            tint.GradientStops.Add(new GradientStop(Color.FromArgb(12,9,6,13),.79));
            Children.Add(new Border {Background=tint,IsHitTestVisible=false});
            body.Margin=new Thickness(28,66,28,20);Children.Add(body);
            var img=new BitmapImage();
            using(var file=Asset("logo.png")){img.BeginInit();img.CacheOption=BitmapCacheOption.OnLoad;img.StreamSource=file;img.EndInit();img.Freeze();}
            var logo=new Image{Source=img,Width=32,Height=32,Margin=new Thickness(19,0,9,0)};
            var brand=Title("KXR",18);brand.Margin=new Thickness(0,0,38,0);
            var windows=Row();
            foreach(var pair in new[]{"–|min","□|max","×|close"}) {
                var parts=pair.Split('|');
                var button=Btn(parts[0],()=>Cmd("win","a",parts[1]));button.FontSize=17;button.Background=Brushes.Transparent;
                button.BorderBrush=Brushes.Transparent;button.Margin=new Thickness(0);button.Width=46;
                windows.Children.Add(button);
            }
            var head=Line(Row(logo,brand,nav),windows);
            head.Height=55;head.VerticalAlignment=VerticalAlignment.Top;head.Background=Paint("#660B090E");
            head.MouseLeftButtonDown+=(s,e)=>{ if(!e.Handled) Cmd("win","a",e.ClickCount==2?"max":"drag"); };
            Children.Add(head);
            toast.HorizontalAlignment=HorizontalAlignment.Center;toast.VerticalAlignment=VerticalAlignment.Bottom;
            toast.Margin=new Thickness(0,0,0,26);toast.Padding=new Thickness(20,12,20,12);toast.CornerRadius=new CornerRadius(10);
            toast.MaxWidth=640;toast.Visibility=Visibility.Collapsed;toast.MouseDown+=(s,e)=>toast.Visibility=Visibility.Collapsed;
            timer.Tick+=(s,e)=>{toast.Visibility=Visibility.Collapsed;timer.Stop();};Children.Add(toast);
            foreach(string side in new[]{"l","r","t","b","tl","tr","bl","br"}) {
                var edge=new Border{Background=Brushes.Transparent};
                if(side.Contains("l")||side.Contains("r")) {edge.HorizontalAlignment=side.Contains("l")?HorizontalAlignment.Left:HorizontalAlignment.Right;edge.Width=side.Length==1?4:9;}
                if(side.Contains("t")||side.Contains("b")) {edge.VerticalAlignment=side.Contains("t")?VerticalAlignment.Top:VerticalAlignment.Bottom;edge.Height=side.Length==1?4:9;}
                edge.Cursor=side.Length>1?(side=="tl"||side=="br"?Cursors.SizeNWSE:Cursors.SizeNESW):side=="l"||side=="r"?Cursors.SizeWE:Cursors.SizeNS;
                edge.MouseLeftButtonDown+=(s,e)=>Cmd("win","a","resize","d",side);Children.Add(edge);
            }
            AllowDrop=true;
            DragOver+=(s,e)=>{ e.Effects=page=="Mods"&&e.Data.GetDataPresent(DataFormats.FileDrop)?DragDropEffects.Copy:DragDropEffects.None;e.Handled=true; };
            Drop+=(s,e)=>{if(page=="Mods"&&e.Data.GetDataPresent(DataFormats.FileDrop))form.AddDroppedFiles((string[])e.Data.GetData(DataFormats.FileDrop));};
            page=st.Get("setup_done")=="1"||form.Running?"Play":"Setup";
        }
        void TextElementFont()
        {
            System.Windows.Documents.TextElement.SetFontFamily(this,new FontFamily("Segoe UI"));
            System.Windows.Documents.TextElement.SetFontSize(this,13);
            System.Windows.Documents.TextElement.SetForeground(this,Paint(ink));
            TextOptions.SetTextFormattingMode(this,TextFormattingMode.Display);
        }
        void Go(string next)
        {
            page=next;scroll=null;query="";setup=0;baseline=null;
            RefreshPage();
        }
        internal void RefreshPage()
        {
            var offset=scroll==null?0:scroll.VerticalOffset;
            if(page=="Report" && logPreview!=null && logPreview.IsLoaded)return;
            scroll=null;body.Children.Clear();nav.Children.Clear();
            menu=new HashSet<string>(Store.MenuKeys(form.Adapter));
            sky.Opacity=page=="Play"?1:.135;
            foreach(string name in pages) {
                bool active=name==page || (name=="Settings"&&page=="Advanced");
                var b=Btn(name.ToUpperInvariant(),()=>Go(name));b.Background=Brushes.Transparent;b.BorderBrush=Brushes.Transparent;
                b.Foreground=Paint(active?ink:muted);b.Margin=new Thickness(0);b.Padding=new Thickness(17,10,17,8);
                var strip=new Border{Height=3,Width=39,Background=active?Sunset():Brushes.Transparent};
                nav.Children.Add(Stack(b,strip));
            }
            if(page=="Play") Home();
            else if(page=="Settings"||page=="Advanced") Settings();
            else {
                var panel=new StackPanel{MaxWidth=920};
                if(page=="Mods") ModPage(panel);
                else if(page=="Credits") Credits(panel);
                else if(page=="Setup") Setup(panel);
                else if(page=="Report") Report(panel);
                else if(page=="Presets") Presets(panel);
                else Tools(panel);
                scroll=Scroller(panel);body.Children.Add(scroll);
            }
            if(scroll!=null && offset>0) {
                var current=scroll;
                Dispatcher.BeginInvoke(DispatcherPriority.Loaded,new Action(()=>current.ScrollToVerticalOffset(offset)));
            }
        }
        string PresetName()
        {
            if(st.HighFpsActive())return "High FPS";
            if(st.RecommendedActive())return "Recommended";
            if(st.Ps5ProActive())return "PS5 Pro style";
            if(st.InGameActive())return "Set settings ingame";
            if(st.ConsoleActive())return "Console Default";
            var name=st.ActiveCustomPreset();return String.IsNullOrEmpty(name)?"Custom":name;
        }
        string Value(string key,string raw=null)
        {
            var o=Opts.Get(key);string v=raw??st.Get(key);
            var c=o.Choices==null?null:o.Choices.FirstOrDefault(x=>x.Value==v);
            return o.Kind==Kind.Toggle?(v=="1"?"On":"Off"):c==null?v:st.ChoiceLabel(o,c);
        }
        void Home()
        {
            var hero=Stack();
            hero.Margin=new Thickness(17,0,0,0);
            var tag=Text("K E S T R E L    ×    R Y U K I",13,"#DDC4CF",true);
            var word=Title("KXR",156);word.FontFamily=new FontFamily("Segoe UI Semibold");word.FontWeight=FontWeights.Bold;word.Margin=new Thickness(-5,-28,0,-12);
            word.Foreground=new LinearGradientBrush(Color.FromRgb(255,253,250),Color.FromRgb(255,171,125),90);
            var screen=System.Windows.Forms.Screen.FromHandle(form.Handle).Bounds;
            hero.Children.Add(tag);hero.Children.Add(word);
            hero.Children.Add(Text(Brand.Version+"     ·     "+form.Adapter+"     ·     "+screen.Width+" × "+screen.Height+" display",14,"#E7D5DB"));
            updateButton=Btn(UpdateLabel(),()=>{
                if(download!="") Cmd("cancelUpdate");
                else if(update=="") Cmd("checkUpdate");
                else Cmd("installUpdate","tag",update);
            });
            var actions=Row(updateButton,
                Btn("Report a problem",()=>Go("Report")),Btn("Setup",()=>Go("Setup")));
            actions.Margin=new Thickness(0,13,0,0);hero.Children.Add(actions);
            var heroBox=new Viewbox {Child=hero,Stretch=Stretch.Uniform,StretchDirection=StretchDirection.DownOnly,HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,0,190)};
            body.Children.Add(heroBox);
            var play=Btn(form.Preparing?"PREPARING":form.Running?"RUNNING":"PLAY",()=>{
                if(!st.GameFolderOk()) Go("Setup");else Cmd("play");
            },true);
            play.FontStyle=FontStyles.Normal;play.FontSize=26;play.FontWeight=FontWeights.Bold;play.MinWidth=188;play.Height=66;play.IsEnabled=!form.Running&&!form.StorageBusy&&download=="";
            play.RenderTransform=new SkewTransform(-11,0,0,32);
            var left=Stack(Label("Preset"),Btn(PresetName()+"   ⌄",()=>Go("Presets")));
            string fg=st.Get("frame_generation")=="off"?"Frame gen off":Value("frame_generator").Split('(')[0].Trim()+"  "+Value("frame_generation");
            int w,h;st.OutputSize(out w,out h);
            var summary=Row(left,Btn(w+" × "+h,()=>Go("Settings")),Btn(Value("upscaler")+"  ·  "+Value("upscaler_mode"),()=>Go("Settings")),Btn(fg,()=>Go("Settings")));
            left.Margin=new Thickness(0,-20,18,0);
            var info=new Viewbox{Child=summary,Stretch=Stretch.Uniform,StretchDirection=StretchDirection.DownOnly,HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(0,0,22,0)};
            var bar=Box(Line(info,play),22,"#F00F0C13",16);bar.VerticalAlignment=VerticalAlignment.Bottom;bar.Margin=new Thickness(8,0,8,2);
            body.Children.Add(bar);
            if(form.Running||phase=="starting"||phase=="building"||phase=="benching") {
                var status=Text(progress.Text.Length>0?progress.Text:"KXR is running",13);
                status.Margin=new Thickness(0,0,12,0);live=status;
                var p=Box(Line(status,form.Preparing||form.Benchmarking?Btn("Stop",Stop):Btn("Open logs",()=>Open("logs"))),8);
                p.Margin=new Thickness(8,0,8,126);p.VerticalAlignment=VerticalAlignment.Bottom;body.Children.Add(p);
            }
        }
        TextBlock live;
        void Stop()
        {
            if(Confirm("Stop this session?")) Cmd("stop");
        }
        bool Confirm(string message)
        {
            return System.Windows.Forms.MessageBox.Show(form,message,"KXR",System.Windows.Forms.MessageBoxButtons.YesNo,
                System.Windows.Forms.MessageBoxIcon.Question,System.Windows.Forms.MessageBoxDefaultButton.Button2)==System.Windows.Forms.DialogResult.Yes;
        }

        void Settings()
        {
            bool easy=page=="Settings";
            var root=new DockPanel(); body.Children.Add(root);
            var find=new TextBox{Text=query,Width=194,ToolTip="Search settings",Margin=new Thickness(10,4,0,4)};
            var top=Line(Row(Btn("Easy",()=>Go("Settings"),easy),Btn("Advanced",()=>Go("Advanced"),!easy),
                Btn("Presets",()=>Go("Presets")),Btn("Cache & tools",()=>Go("Tools"))), Row(Text("Search",13,muted),find));
            DockPanel.SetDock(top,Dock.Top);top.Margin=new Thickness(0,0,10,12);root.Children.Add(top);
            var sidebar=new StackPanel{Width=232,Margin=new Thickness(16,0,2,0)};
            hint=Text("Setting details",16,ink,true);detail=Text("Point to a setting to see what it changes.",13,muted);
            detail.Margin=new Thickness(0,9,0,0);
            sidebar.Children.Add(Box(Stack(Label("Current preset"),Text(PresetName(),16,ink,true),Btn("Manage presets",()=>Go("Presets")))));
            sidebar.Children.Add(Box(Stack(hint,detail)));
            var sideScroll=Scroller(sidebar); DockPanel.SetDock(sideScroll,Dock.Right);root.Children.Add(sideScroll);
            var side=Stack();
            if(!easy){
                foreach(var c in Advanced.Categories(form.Adapter)) {
                    var tab=Btn(c.t,()=>{category=c.id;Go("Advanced");},c.id==category&&query=="");
                    tab.MinWidth=148;side.Children.Add(tab);
                }
                var list=Scroller(side);DockPanel.SetDock(list,Dock.Left);list.Margin=new Thickness(0,0,10,0);root.Children.Add(list);
            }
            scroll=Scroller(null);root.Children.Add(scroll);
            Action fill=()=>{
                var cols=new Grid();
                bool wide=easy && (ActualWidth==0 || ActualWidth>=1130);
                var a=new StackPanel{Margin=new Thickness(0,0,8,0)};
                var b=new StackPanel{Margin=new Thickness(8,0,8,0)};
                cols.Children.Add(a);
                if(wide) {
                    cols.ColumnDefinitions.Add(new ColumnDefinition());cols.ColumnDefinitions.Add(new ColumnDefinition());
                    Grid.SetColumn(b,1);cols.Children.Add(b);
                }
                int left=0,right=0;
                Action<string,IEnumerable<string>> group=(title,keys)=>{
                    var items=keys.Where(Opts.ByKey.ContainsKey).Where(st.Offered).Where(k=>query==""||(title+" "+Opts.Get(k).Label+" "+k).IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0).ToArray();
                    if(items.Length==0)return;
                    var dest=(!wide||left<=right)?a:b;
                    if(dest==a)left+=1+items.Length;else right+=1+items.Length;
                    dest.Children.Add(Label(title));
                    var section=Stack();
                    foreach(var k in items)section.Children.Add(Setting(k,easy));
                    dest.Children.Add(Box(section,1));
                };
                if(easy) foreach(var sec in Easy.Sections)group(sec[0],sec.Skip(1));
                else foreach(var cat in Advanced.Categories(form.Adapter).Where(c=>query!=""||c.id==category)){
                    foreach(var sec in cat.groups??new[]{cat}) group(sec.t,sec.keys);
                    if(query=="" && cat.cache) a.Children.Add(Btn("Manage cache & build shaders",()=>Go("Tools")));
                    if(query=="" && cat.tools) a.Children.Add(Btn("Game folders, saves & benchmark",()=>Go("Tools")));
                }
                if(left==0) a.Children.Add(Text("No settings match your search.",15,muted));
                scroll.Content=cols;
            };
            fill();
            find.TextChanged+=(s,e)=>{query=find.Text.Trim();fill();scroll.ScrollToTop();};
            find.KeyDown+=(s,e)=>{if(e.Key==Key.Escape)find.Clear();};
        }
        FrameworkElement Setting(string key,bool easy=false,string presetDefault=null)
        {
            var o=Opts.Get(key);string value=st.Get(key);
            var heading=Text(easy?Easy.Label(key):o.Label,13,ink,true);
            var name=Stack(heading);name.VerticalAlignment=VerticalAlignment.Center;name.Margin=new Thickness(0,0,8,0);
            bool reflectionLayer=Array.IndexOf(Store.ReflectionLayers,key)>=0;
            if(reflectionLayer) {
                string effective=value=="auto"||st.Get("gi_quality")!="high"?"Half":Value(key);
                name.Children.Add(Text(st.Get("allow_rt")=="1"?"Resolution · "+effective+" · restart":"Requires ray tracing",11,muted));
            }
            if(presetDefault!=null)name.Children.Add(Text("Preset’s default  ·  "+Value(key,presetDefault),12,muted));
            bool can=menu.Contains(key)&&key!="gi_quality";
            bool managed=can && st.Get("ui_f10_"+key)=="1";
            FrameworkElement input;
            if(o.Kind==Kind.Folder) {
                var path=key=="game_dir"?st.GameDir:value;
                input=Btn("Browse…",()=>Cmd(key=="game_dir"?"pickGame":"pickFolder","k",key));
                if(path!="") name.Children.Add(Text(path,11,muted));
            } else if(o.Kind==Kind.Toggle) {
                var toggle=new CheckBox {IsChecked=value=="1", VerticalAlignment=VerticalAlignment.Center,ToolTip=o.Label};
                toggle.Click+=(s,e)=>Set(key,toggle.IsChecked==true?"1":"0");
                if(can){
                    var ingame=Btn("Set in game",()=>Set(key,"@f10"));
                    ingame.FontSize=11;ingame.Foreground=Paint(managed?hot:muted);ingame.Padding=new Thickness(5,5,5,5);
                    ingame.Background=Brushes.Transparent;ingame.BorderBrush=Brushes.Transparent;
                    input=Row(ingame,toggle);
                } else input=toggle;
            } else if(o.Choices!=null){
                var select=new ComboBox {Width=easy?174:238,VerticalAlignment=VerticalAlignment.Center,ToolTip=Value(key)};
                var values=new List<string>();
                if(can) {values.Add("@f10");select.Items.Add(managed?"Set in game · "+Value(key):"Set in game");}
                foreach(var choice in o.Choices){
                    values.Add(choice.Value);select.Items.Add(st.ChoiceLabel(o,choice));
                }
                select.SelectedIndex=values.IndexOf(managed?"@f10":value);
                select.PreviewMouseWheel+=(s,e)=>{if(!select.IsDropDownOpen&&scroll!=null){e.Handled=true;scroll.ScrollToVerticalOffset(scroll.VerticalOffset-e.Delta);}};
                select.SelectionChanged+=(s,e)=>{if(select.SelectedIndex>=0)Set(key,values[select.SelectedIndex]);};
                input=select;
            } else {
                var field=new TextBox{Text=value,Width=160};input=field;
                field.LostKeyboardFocus+=(s,e)=>{if(field.Text!=value&&field.IsLoaded) Set(key,field.Text);};
                field.KeyDown+=(s,e)=>{if(e.Key==Key.Enter)Set(key,field.Text);};
            }
            if(reflectionLayer && st.Get("allow_rt")!="1")input.IsEnabled=false;
            input.VerticalAlignment=VerticalAlignment.Center;
            var reset=Btn("↺",()=>Set(key,o.Default??""));reset.ToolTip="Reset to default";reset.Padding=new Thickness(5,3,5,3);
            reset.BorderBrush=Brushes.Transparent;reset.Background=Brushes.Transparent;reset.Foreground=Paint(muted);
            reset.Visibility=key=="game_dir"||(!managed&&value==o.Default)?Visibility.Collapsed:Visibility.Visible;
            var line=Line(name,Row(reset,input));
            var wrapper=new Border{Child=line,MinHeight=51,Padding=new Thickness(13,7,12,7),Background=Brushes.Transparent,
                BorderThickness=new Thickness(0,0,0,1),BorderBrush=Paint("#1EB09BAF")};
            string help=(o.Help??"")+(can?"\n\nSet in game uses "+(Easy.Editable(key)?"F10":"F11")+". Your changes carry over.":"");
            wrapper.ToolTip=help;
            wrapper.MouseEnter+=(s,e)=>{if(hint!=null){hint.Text=o.Label;detail.Text=help;}wrapper.Background=Paint("#14FE9A76");};
            wrapper.MouseLeave+=(s,e)=>wrapper.Background=Brushes.Transparent;
            return wrapper;
        }
        void PresetList(StackPanel panel)
        {
            var selected=PresetName();
            panel.Children.Add(Label("Built-in presets    /    "+selected));
            foreach(string item in new[]{"Recommended|presetRecommended|Native FSR 4.1, Ultra reflections at full resolution, fixed XeSS 2×",
              "High FPS|presetHighFps|FSR 4.1 Quality, lighter world detail, fixed XeSS 2×",
              "PS5 Pro style|presetPs5Pro|Higher lighting, shadows and reflections, FSR 4.1 Quality, fixed XeSS 2×. For 16 GB cards",
              "Console Default|presetConsole|Console graphics with high global illumination",
              "Set settings ingame|presetInGame|Adjust graphics with F10 and advanced settings with F11"}) {
                var p=item.Split('|');
                var apply=Btn(p[0]==selected?"Selected":"Apply",()=>Cmd(p[1]),p[0]==selected);
                apply.IsEnabled=!form.Running;
                panel.Children.Add(Box(Line(Stack(Text(p[0],16,ink,true),Text(p[2],13,muted)),apply)));
            }
            panel.Children.Add(Label("Your presets"));
            foreach(var name in st.CustomPresets()){
                var edit=new TextBox{Text=name,Margin=new Thickness(0,3,15,3)};
                panel.Children.Add(Box(Line(edit,Row(Btn("Load",()=>Cmd("presetLoad","name",name)),
                 Btn("Rename",()=>Cmd("presetRename","name",name,"next",edit.Text)),
                 Btn("Delete",()=>{if(Confirm("Delete preset “"+name+"”?"))Cmd("presetDelete","name",name);}))),8));
            }
            var field=new TextBox{MaxLength=64,Margin=new Thickness(0,3,14,3),ToolTip="Preset name"};
            panel.Children.Add(Line(field,Btn("Save current settings",()=>Cmd("presetSave","name",field.Text),true)));
        }
        void Presets(StackPanel panel)
        {
            panel.Children.Add(Line(Title("Presets"),Btn("Back to settings",()=>Go("Settings"))));
            panel.Children.Add(Text("Your display resolution stays the same.",14,muted));PresetList(panel);
        }
        void Setup(StackPanel panel)
        {
            panel.Children.Add(Label("SETUP     /     "+(setup+1)+" OF 3"));
            panel.Children.Add(Title(new[]{"Game files","Choose a preset","Display & graphics"}[setup]));
            if(setup==0){
                panel.Children.Add(Label("Game installation"));
                panel.Children.Add(Box(Setting("game_dir"),1));
                var found=st.GameFiles().Concat(new[]{st.RuntimeOk}).ToArray();
                var files=new[]{"game_scarlett_master.exe","appdata0.rpf","ttdb_graphics.ttpf","shaders.rpf","MicrosoftGame.config","KXR runtime"};
                var list=Stack();
                for(int i=0;i<found.Length;i++)list.Children.Add(Text((found[i]?"✓  ":"×  ")+files[i],14,found[i]?"#83E7C3":"#FFA585"));
                panel.Children.Add(Box(Line(list,Btn("Import saves from a folder",()=>Cmd("importSaves")))));
                Cache(panel,true);
            } else if(setup==1)PresetList(panel);
            else {
                var list=Stack();
                if(baseline==null)baseline=new Dictionary<string,string>();
                foreach(var k in new[]{"resolution","display_mode","hdr","hdr_paper_white","hdr_peak","renodx","upscaler","upscaler_mode","sharpening","frame_generator","frame_generation","mvfg_target","mvfg_strength","after_launch"}) {
                    if(!baseline.ContainsKey(k))baseline[k]=st.Get(k);
                    list.Children.Add(Setting(k,false,baseline[k]));
                }
                panel.Children.Add(Box(list,1));
            }
            var next=Btn(setup==2?"Finish setup":"Continue",()=>{
                if(setup==2){Set("setup_done","1");Go("Play");}
                else {setup++;scroll=null;RefreshPage();}
            },true);
            next.IsEnabled=st.GameFolderOk()&&!form.StorageBusy;
            panel.Children.Add(Row(setup==0?Btn("Refresh",()=>Cmd("refresh")):Btn("Back",()=>{setup--;baseline=null;scroll=null;RefreshPage();}),next));
        }

        Button StorageButton(string title,string operation)
        {
            var b=Btn(title,()=>Cmd("storageAction","action",operation,"move",moveCache?"1":"0"));
            b.IsEnabled=!form.StorageBusy&&!form.Running&&storage!=null;return b;
        }
        void Cache(StackPanel panel,bool initial)
        {
            panel.Children.Add(Label("Shader & cache location"));
            if(storage==null && !form.StorageBusy)Cmd("storageInfo");
            var move=new CheckBox { Content="Move existing cache",IsChecked=moveCache,Margin=new Thickness(0,8,0,8)};
            move.Click+=(s,e)=>moveCache=move.IsChecked==true;
            var controls=Row(StorageButton("Browse…","browse"),Btn("Refresh",()=>Cmd("storageInfo")));
            if(Read(storage,"custom")=="True")controls.Children.Add(StorageButton("Reset location","reset"));
            if(!initial)controls.Children.Add(StorageButton("Clear KXR cache…","clear"));
            var status=Text(storage==null?"Checking location…":Read(storage,"path"),14,ink,true);
            panel.Children.Add(Box(Stack(status,Text(Read(storage,"usage")+"   "+Read(storage,"free"),13,muted),
                Text(Read(storage,"error"),12,hot),move,controls)));
            if(!initial && (Read(storage,"amdPath")!=""||Read(storage,"amdError")!="")){
                bool moved=Read(storage,"amdMoved")=="True";
                panel.Children.Add(Label("AMD driver cache    /    Experimental"));
                panel.Children.Add(Box(Stack(Text(Read(storage,"amdPath")+"   "+Read(storage,"amdUsage")+"   "+Read(storage,"amdFree")),
                    Text("Shared across all DirectX games. Close GPU apps first. Restore the location before disconnecting the drive or uninstalling KXR.",13,muted),
                    Read(storage,"amdError")==""?(UIElement)StorageButton(moved?"Restore AMD location…":"Move AMD cache…",moved?"restore":"amd"):Text(Read(storage,"amdError"),13,hot))));
            }
        }
        void Tools(StackPanel panel)
        {
            panel.Children.Add(Line(Title("Cache & tools"),Btn("Back to settings",()=>Go("Settings"))));
            panel.Children.Add(Label("Game files"));
            panel.Children.Add(Box(Stack(Text(st.GameDir),Row(Btn("Choose game",()=>Cmd("pickGame")),Btn("Import saves",()=>Cmd("importSaves")),
                Btn("Save data",()=>Open("data")),Btn("Game folder",()=>Open("game")),Btn("Logs",()=>Open("logs")),Btn("KXR folder",()=>Open("app"))))));
            panel.Children.Add(Label("Pipelines"));
            var prep=Btn("Build shader cache now",()=>{if(Confirm("Prepare pipelines now? KXR will close the game after preparation."))Cmd("buildCache");},true);
            prep.IsEnabled=!form.Running&&!form.StorageBusy&&st.GameFolderOk();
            panel.Children.Add(Box(Line(Text("Prepare shaders and pipelines on this PC before playing. This may take several minutes.",14,muted),prep)));
            Cache(panel,false);
            panel.Children.Add(Label("Benchmark"));
            var bench=Btn("Standard run",()=>StartBench(true));
            var custom=Btn("Current settings",()=>StartBench(false));
            custom.IsEnabled=bench.IsEnabled=Bench.Available(st)&&!form.Running&&!form.StorageBusy;
            panel.Children.Add(Row(bench,custom,Btn("Results folder",()=>Open("results")),Btn("Benchmark log",()=>Open("benchlog"))));
            if(!Bench.Available(st))panel.Children.Add(Text("Benchmark components unavailable.",13,muted));
            if(lastResult!="")panel.Children.Add(Text(lastResult,14,hot));
            foreach(var entry in Bench.History(st,5))panel.Children.Add(Box(Stack(Text(Read(entry,"date")+"    ·    "+Result(entry)),Text(Read(entry,"settings"),12,muted))));
        }
        void StartBench(bool standard)
        {
            if(Confirm("Start the benchmark? Keep the game focused for the full route."))Cmd("bench","standard",standard?"true":"false");
        }
        static string Result(Dict row)
        {
            return Read(row,"avg")+" FPS     ·     1% low "+Read(row,"low")+"     ·     P99 "+Read(row,"p99")+" ms";
        }
        void ModPage(StackPanel panel)
        {
            panel.Children.Add(Line(Title("Mods"),Row(Btn("Open folder",()=>Open("mods")),Btn("Add mods",()=>Cmd("modsAdd"),true))));
            panel.Children.Add(Box(Setting("mods_enabled"),1));
            panel.Children.Add(Text("Drop trusted mod files here or choose Add mods. Changes apply on the next launch.",14,muted));
            panel.Children.Add(Label("Installed mods"));
            var mods=Mods.List(st);
            if(mods.Count==0)panel.Children.Add(Box(Text("No installed mods.",14,muted)));
            foreach(var item in mods) {
                var file=Read(item,"file");
                var toggle=new CheckBox { IsChecked=Read(item,"on")=="True",VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,10,0) };
                toggle.Click+=(s,e)=>Cmd("modToggle","file",file,"on",toggle.IsChecked==true?"true":"false");
                panel.Children.Add(Box(Line(Stack(Text(file=="kxr-coop.asi"?"KXR co-op":file,16,ink,true),Text(file=="kxr-coop.asi"?"Press F7 in the game to host, join with a code, or practice with a pretend player.":Read(item,"desc")+"   "+Read(item,"version"),12,muted)),
                    Row(toggle,Btn("Remove",()=>{if(Confirm("Remove "+file+"?"))Cmd("modRemove","file",file);})))));
            }
            panel.Children.Add(Label("Save backups"));
            var backup=Btn("Back up my saves",()=>Cmd("saveBackup"),true);
            backup.IsEnabled=!form.Running;
            panel.Children.Add(Box(Line(Text("Copy your saves before you try a mod. Backups stay until you delete them in the save-backups folder.",14,muted),backup)));
            foreach(var name in SaveBackups.List(st.AppDir).Take(5)) {
                var copy=name;
                var restore=Btn("Restore",()=>{if(Confirm("Restore the saves from "+SaveBackups.Show(copy)+"? KXR backs up your current saves first."))Cmd("saveRestore","name",copy);});
                restore.IsEnabled=!form.Running;
                panel.Children.Add(Box(Line(Text(SaveBackups.Show(copy),15),restore)));
            }
            if(Mods.Elsewhere(st).Any())panel.Children.Add(Text("Other mod files were found outside the managed mods folder.",13,hot));
        }
        void Credits(StackPanel panel)
        {
            panel.Children.Add(Title("Credits"));
            using(var reader=new StreamReader(Asset("credits.txt"))) {
                string line;while((line=reader.ReadLine())!=null){
                    string[] p=line.Split('|');if(p.Length<2)continue;
                    panel.Children.Add(Label(p[0]));panel.Children.Add(Text(p[1],15));
                }
            }
        }
        void Report(StackPanel panel)
        {
            panel.Children.Add(Title("Report a problem"));
            panel.Children.Add(Text("GitHub receives the summary and any included excerpt when the draft opens. Review personal details before opening it. The issue only becomes public when you submit it.",14,muted));
            panel.Children.Add(Label("What happened?"));
            var note=new TextBox{AcceptsReturn=true,MaxLength=580,Height=104,TextWrapping=TextWrapping.Wrap,VerticalContentAlignment=VerticalAlignment.Top,VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
            panel.Children.Add(note);
            var include=new CheckBox{Content="Include a play log excerpt",Margin=new Thickness(0,17,0,12),IsChecked=false};
            panel.Children.Add(include);
            logPreview=new TextBox{AcceptsReturn=true,MaxLength=420,TextWrapping=TextWrapping.Wrap,Height=144,VerticalContentAlignment=VerticalAlignment.Top,
                VerticalScrollBarVisibility=ScrollBarVisibility.Auto,IsEnabled=false};
            panel.Children.Add(logPreview);
            include.Click+=(s,e)=>logPreview.IsEnabled=include.IsChecked==true;
            Cmd("previewReportLog");
            panel.Children.Add(Row(Btn("Cancel",()=>Go("Play")),Btn("Save cleaned log",()=>Cmd("saveReportLog")),
                Btn("Open GitHub draft",()=>Cmd("report","text",note.Text,"log",include.IsChecked==true?logPreview.Text:""),true)));
        }
        internal void Notify(string type,object data)
        {
            var d=data as Dict;
            switch(type){
                case "toast": Alert(Read(d,"text"),Read(d,"kind")=="error");break;
                case "storageInfo": storage=d;if(page=="Tools"||page=="Setup"&&setup==0)RefreshPage();break;
                case "storageBusy": if(page=="Tools"||page=="Setup")RefreshPage();break;
                case "storageProgress": Alert(Convert.ToString(data));break;
                case "reportLog": if(logPreview!=null)logPreview.Text=Convert.ToString(data);break;
                case "reportOpened": Go("Play");break;
                case "download":
                    bool wasDownloading=download!="";
                    download=Read(d,"label");
                    if(page=="Play") {
                        if(wasDownloading!=(download!="")) RefreshPage();
                        else if(updateButton!=null) updateButton.Content=UpdateLabel();
                    }
                    break;
                case "update": update=Read(d,"tag");if(page=="Play")RefreshPage();break;
                case "launch":
                    phase=Read(d,"phase");
                    progress.Text=phase=="building"?"Preparing pipelines…":phase=="starting"?"Starting KXR…":phase=="benching"?"Starting benchmark…":"";
                    if(phase=="failed" || phase=="built") {
                        Go("Play");Alert(Read(d,"text"),phase=="failed");
                    } else if(phase=="starting"||phase=="building"||phase=="benching")Go("Play");
                    else if(page=="Play")RefreshPage();
                    break;
                case "progress": case "benchProgress":
                    progress.Text=type=="progress"?Convert.ToString(data):Read(d,"text");
                    if(live!=null)live.Text=progress.Text;break;
                case "benchDone": lastResult=Result(d);phase="";Go("Tools");Alert(lastResult);break;
            }
        }
    }
}
