using System.Text.RegularExpressions;
// Kestrel launcher: a borderless window holding one WebView2 page (ui\),
// served from this exe's resources. The page asks, this file does:
// settings, presets, mods, and starting the game.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Net;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;

namespace KestrelLauncher
{
    internal static class Program
    {
        [DllImport("user32.dll")] private static extern bool SetProcessDpiAwarenessContext(IntPtr value);
        [DllImport("user32.dll")] internal static extern bool PostMessage(IntPtr hwnd, int msg, IntPtr w, IntPtr l);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] internal static extern int RegisterWindowMessage(string name);
        internal static readonly int ShowMessage = RegisterWindowMessage("KXR.Launcher.Show");

        [STAThread]
        private static void Main()
        {
            try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch (EntryPointNotFoundException) { }
            string appDir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
            string missing = MissingComponents(appDir);
            if (missing != null) {
                MessageBox.Show(missing, "KXR", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            RunLauncher(appDir);
        }

        internal static string MissingComponents(string appDir)
        {
            foreach (string file in new[] { "Microsoft.Web.WebView2.Core.dll", "WebView2Loader.dll" }) {
                if (!File.Exists(Path.Combine(appDir, file)))
                    return "KXR cannot open because " + file + " is missing.\n\nRun KXR Setup again to restore the missing files.";
            }
            return null;
        }

        // Keep WebView types out of the startup check on incomplete installations.
        [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
        private static void RunLauncher(string appDir)
        {
            bool first;
            using (var one = new Mutex(true, "Local\\KXR.Launcher." + appDir.ToLowerInvariant().GetHashCode().ToString("x"), out first))
            {
                if (!first) { PostMessage(new IntPtr(0xffff), ShowMessage, IntPtr.Zero, IntPtr.Zero); return; }
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                var screen = Screen.PrimaryScreen.Bounds;
                var st = new Store(appDir);
                st.Load(screen.Width, screen.Height);
                Application.Run(new MainForm(st));
            }
        }
    }

    internal sealed partial class MainForm : Form
    {
        private readonly Store _st;
        private CoreWebView2Environment _env;
        private CoreWebView2Controller _ctl;
        private CoreWebView2 _web;
        private readonly JavaScriptSerializer _json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };
        private Process _game;
        private bool _building;
        private DateTime _started;
        private System.Windows.Forms.Timer _watch;
        private string _gpu = "";
        private string _update;
        private const string Host = "https://kestrel.local/";

        public MainForm(Store st)
        {
            _st = st;
            Text = "KXR v1.1";
            BackColor = Color.FromArgb(10, 9, 13);
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.Sizable;
            try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch (ArgumentException) { }
            float scale;
            using (var g = CreateGraphics()) scale = g.DpiX / 96f;
            var work = Screen.PrimaryScreen.WorkingArea;
            Size = new Size(Math.Min((int)(1240 * scale), work.Width - 40), Math.Min((int)(760 * scale), work.Height - 40));
            MinimumSize = new Size((int)(1000 * scale), (int)(640 * scale));
            AttachRunningGame();
            // The lab's VISE installation belongs to its manual profile.
            new Thread(DetectGpu) { IsBackground = true }.Start();
            if (_st.Get("check_updates") != "0") new Thread(() => CheckUpdate(false)) { IsBackground = true }.Start();
        }

        // ---------------------------------------------------------------- window chrome

        [DllImport("dwmapi.dll")] private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);
        [DllImport("user32.dll")] private static extern bool ReleaseCapture();
        [DllImport("user32.dll")] private static extern IntPtr SendMessage(IntPtr hwnd, int msg, IntPtr w, IntPtr l);
        [DllImport("user32.dll")] private static extern bool IsZoomed(IntPtr hwnd);
        [DllImport("user32.dll")] private static extern int GetSystemMetrics(int index);
        [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hwnd);
        [StructLayout(LayoutKind.Sequential)] private struct RECT { public int Left, Top, Right, Bottom; }

        // The window always opens whole on its screen: no bigger than the work area (above the
        // taskbar), centered on it. A minimum size larger than a small or scaled screen is cut down too.
        protected override void OnLoad(EventArgs e)
        {
            base.OnLoad(e);
            FitToScreen();
        }

        private void FitToScreen()
        {
            var work = Screen.FromHandle(Handle).WorkingArea;
            int margin = Math.Min(24, work.Height / 40);
            int w = Math.Min(Width, work.Width - 2 * margin), h = Math.Min(Height, work.Height - 2 * margin);
            MinimumSize = new Size(Math.Min(MinimumSize.Width, w), Math.Min(MinimumSize.Height, h));
            Bounds = new Rectangle(work.Left + (work.Width - w) / 2, work.Top + (work.Height - h) / 2, w, h);
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            int on = 1, round = 2, border = 0x00302B36 /* BGR */, caption = 0x000D090A;
            DwmSetWindowAttribute(Handle, 20, ref on, 4);       // dark mode frame
            DwmSetWindowAttribute(Handle, 33, ref round, 4);    // rounded corners
            DwmSetWindowAttribute(Handle, 34, ref border, 4);   // border colour
            DwmSetWindowAttribute(Handle, 35, ref caption, 4);  // caption colour
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            // CreateGraphics can create the handle in the constructor, before
            // a message loop exists. Start WebView only on the running UI loop.
            BeginInvoke(new Action(InitWeb));
        }

        protected override void WndProc(ref Message m)
        {
            const int WM_NCCALCSIZE = 0x83, WM_NCACTIVATE = 0x86;
            if (m.Msg == WM_NCCALCSIZE && m.WParam != IntPtr.Zero)
            {
                // The page draws the whole window, title bar included.
                if (IsZoomed(Handle))
                {
                    var r = (RECT)Marshal.PtrToStructure(m.LParam, typeof(RECT));
                    int f = GetSystemMetrics(32 /* SM_CXSIZEFRAME */) + GetSystemMetrics(92 /* SM_CXPADDEDBORDER */);
                    r.Left += f; r.Top += f; r.Right -= f; r.Bottom -= f;
                    Marshal.StructureToPtr(r, m.LParam, false);
                }
                m.Result = IntPtr.Zero;
                return;
            }
            if (m.Msg == WM_NCACTIVATE) { m.Result = new IntPtr(1); return; } // no frame repaint flicker
            if (m.Msg == Program.ShowMessage) { BringBack(); return; }
            base.WndProc(ref m);
        }

        private void BringBack()
        {
            if (!Visible) Show();
            if (WindowState == FormWindowState.Minimized) WindowState = FormWindowState.Normal;
            Activate();
            SetForegroundWindow(Handle);
        }

        protected override void OnResize(EventArgs e)
        {
            base.OnResize(e);
            if (_ctl != null) _ctl.Bounds = ClientRectangle;
            if (_web != null) Send("win", new Dictionary<string, object> { { "max", IsZoomed(Handle) } });
        }

        protected override void OnMove(EventArgs e)
        {
            base.OnMove(e);
            if (_ctl != null) _ctl.NotifyParentWindowPositionChanged();
        }

        private void WindowAction(string a, string d)
        {
            const int WM_NCLBUTTONDOWN = 0xA1;
            switch (a)
            {
                case "drag":
                    ReleaseCapture();
                    SendMessage(Handle, WM_NCLBUTTONDOWN, new IntPtr(2), IntPtr.Zero);
                    break;
                case "resize":
                    int ht = d == "l" ? 10 : d == "r" ? 11 : d == "t" ? 12 : d == "tl" ? 13 : d == "tr" ? 14 : d == "b" ? 15 : d == "bl" ? 16 : d == "br" ? 17 : 0;
                    if (ht == 0 || IsZoomed(Handle)) return;
                    ReleaseCapture();
                    SendMessage(Handle, WM_NCLBUTTONDOWN, new IntPtr(ht), IntPtr.Zero);
                    break;
                case "min": WindowState = FormWindowState.Minimized; break;
                case "max": WindowState = IsZoomed(Handle) ? FormWindowState.Normal : FormWindowState.Maximized; break;
                case "close": Close(); break;
            }
        }

        // ---------------------------------------------------------------- web view

        private async void InitWeb()
        {
            try
            {
                var options = new CoreWebView2EnvironmentOptions("--disable-features=msEdgeTranslate --disable-background-networking");
                string profile = Path.Combine(_st.AppDir, "cache", "launcher-ui");
                Directory.CreateDirectory(profile);
                _env = await CoreWebView2Environment.CreateAsync(null, profile, options);
                if (IsDisposed || Disposing) return;
                _ctl = await _env.CreateCoreWebView2ControllerAsync(Handle);
                if (IsDisposed || Disposing) { _ctl.Close(); return; }
                _ctl.DefaultBackgroundColor = BackColor;
                _ctl.Bounds = ClientRectangle;
                _web = _ctl.CoreWebView2;
                var s = _web.Settings;
                bool dev = Environment.GetEnvironmentVariable("KESTREL_LAUNCHER_DEVTOOLS") == "1";
                s.AreDevToolsEnabled = dev;
                s.AreDefaultContextMenusEnabled = dev;
                s.AreBrowserAcceleratorKeysEnabled = dev;
                s.IsStatusBarEnabled = false;
                s.IsZoomControlEnabled = false;
                s.IsPinchZoomEnabled = false;
                s.IsSwipeNavigationEnabled = false;
                s.IsGeneralAutofillEnabled = false;
                s.IsPasswordAutosaveEnabled = false;
                _web.AddWebResourceRequestedFilter(Host + "*", CoreWebView2WebResourceContext.All);
                _web.WebResourceRequested += OnResource;
                _web.WebMessageReceived += OnMessage;
                _web.NewWindowRequested += (o, e) => { e.Handled = true; };
                _web.NavigationStarting += (o, e) => { if (!e.Uri.StartsWith(Host, StringComparison.OrdinalIgnoreCase)) e.Cancel = true; };
                _web.Navigate(Host + "index.html");
            }
            catch (WebView2RuntimeNotFoundException)
            {
                if (IsDisposed || Disposing) return;
                if (MessageBox.Show("KXR needs the Microsoft Edge WebView2 Runtime.\n\nOpen the download page?",
                    "KXR v1.1", MessageBoxButtons.YesNo, MessageBoxIcon.Information) == DialogResult.Yes)
                    Shell("https://developer.microsoft.com/microsoft-edge/webview2/");
                Close();
            }
            catch (Exception ex)
            {
                if (IsDisposed || Disposing) return;
                try
                {
                    Directory.CreateDirectory(Path.Combine(_st.AppDir, "logs"));
                    File.WriteAllText(Path.Combine(_st.AppDir, "logs", "launcher-error.txt"), ex.ToString());
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
                MessageBox.Show("The launcher could not start its window.\n\n" + ex.Message, "KXR v1.1", MessageBoxButtons.OK, MessageBoxIcon.Error);
                Close();
            }
        }

        private void OnResource(object sender, CoreWebView2WebResourceRequestedEventArgs e)
        {
            string path = new Uri(e.Request.Uri).AbsolutePath.TrimStart('/');
            Stream body = null;
            if (path.StartsWith("art/", StringComparison.OrdinalIgnoreCase))
            {
                // Optional backdrop pictures the player puts in <Kestrel>\art.
                string name = Path.GetFileName(Uri.UnescapeDataString(path.Substring(4)));
                string file = Path.Combine(_st.AppDir, "art", name);
                if (IsPicture(name) && File.Exists(file)) body = new MemoryStream(File.ReadAllBytes(file));
            }
            else
            {
                body = typeof(MainForm).Assembly.GetManifestResourceStream("ui/" + path);
            }
            string type = path.EndsWith(".html") ? "text/html; charset=utf-8" : path.EndsWith(".css") ? "text/css; charset=utf-8" :
                path.EndsWith(".js") ? "text/javascript; charset=utf-8" : path.EndsWith(".png") ? "image/png" :
                path.EndsWith(".svg") ? "image/svg+xml" : path.EndsWith(".webp") ? "image/webp" : "image/jpeg";
            e.Response = body == null
                ? _env.CreateWebResourceResponse(null, 404, "Not Found", "")
                : _env.CreateWebResourceResponse(body, 200, "OK", "Content-Type: " + type + "\r\nCache-Control: no-store");
        }

        private static bool IsPicture(string name)
        {
            string ext = Path.GetExtension(name).ToLowerInvariant();
            return ext == ".jpg" || ext == ".jpeg" || ext == ".png" || ext == ".webp";
        }

        private void Send(string type, object data)
        {
            if (_web == null) return;
            var msg = new Dictionary<string, object> { { "t", type }, { "d", data } };
            _web.PostWebMessageAsJson(_json.Serialize(msg));
        }

        private void Toast(string text, string kind)
        {
            Send("toast", new Dictionary<string, object> { { "text", text }, { "kind", kind ?? "info" } });
        }

        private static string Str(Dictionary<string, object> d, string key)
        {
            object v;
            return d != null && d.TryGetValue(key, out v) && v != null ? Convert.ToString(v, System.Globalization.CultureInfo.InvariantCulture) : "";
        }

        private void OnMessage(object sender, CoreWebView2WebMessageReceivedEventArgs e)
        {
            Dictionary<string, object> m;
            try { m = _json.Deserialize<Dictionary<string, object>>(e.WebMessageAsJson); }
            catch (ArgumentException) { return; }
            string t = Str(m, "t");
            try
            {
                switch (t)
                {
                    case "ready": PushState(); Send("win", new Dictionary<string, object> { { "max", IsZoomed(Handle) } }); if (_update != null) SendUpdate(); break;
                    case "win": WindowAction(Str(m, "a"), Str(m, "d")); break;
                    case "set":
                        string key = Str(m, "k");
                        if (Opts.ByKey.ContainsKey(key) || key == "setup_done" || (key.StartsWith("ui_") && key.Length < 32)) _st.Set(key, Str(m, "v"));
                        if (_st.AutoChanges.Length > 0) Toast("Adjusted automatically · " + _st.AutoChanges, "info");
                        PushState();
                        break;
                    case "presetHighFps":
                        if (GameRunning()) { Toast("Close the game first.", "info"); break; }
                        _st.ApplyHighFps();
                        Toast("High FPS applied. Resolution unchanged.", "ok");
                        PushState();
                        break;
                    case "presetRecommended":
                        if (GameRunning()) { Toast("Close the game first.", "info"); break; }
                        _st.ApplyRecommended();
                        Toast("Recommended applied. Resolution unchanged.", "ok");
                        PushState();
                        break;
                    case "presetInGame":
                        if (GameRunning()) { Toast("Close the game first.", "info"); break; }
                        _st.ApplyInGame();
                        Toast("Adjust settings with F10 or F11. Current values kept.", "ok");
                        PushState();
                        break;
                    case "presetConsole":
                        if (GameRunning()) { Toast("Close the game first.", "info"); break; }
                        _st.ApplyConsole();
                        Toast("Console Default applied. Resolution unchanged.", "ok");
                        PushState();
                        break;
                    case "presetSave":
                        string err = _st.SaveCustomPreset(Str(m, "name"));
                        if (err == null) Toast("Saved preset \"" + Store.SanitizePresetName(Str(m, "name")) + "\".", "ok"); else Toast(err, "error");
                        PushState();
                        break;
                    case "presetLoad":
                        string selected = Str(m, "name");
                        string loadError = _st.LoadCustomPreset(selected);
                        if (loadError == null) Toast("Loaded “" + selected + "”.", "ok"); else Report(loadError);
                        if (loadError == null && _st.AutoChanges.Length > 0) Toast("Adjusted automatically · " + _st.AutoChanges, "info");
                        PushState();
                        break;
                    case "presetRename": Report(_st.RenameCustomPreset(Str(m, "name"), Str(m, "next"))); PushState(); break;
                    case "presetDelete": Report(_st.DeleteCustomPreset(Str(m, "name"))); PushState(); break;
                    case "storageInfo": StorageInfo(); break;
                    case "storageAction": StorageAction(Str(m, "action"), Str(m, "move") == "1"); break;
                    case "pickGame": PickGame(); break;
                    case "pickFolder": PickFolder(Str(m, "k")); break;
                    case "play": Play(false); break;
                    case "buildCache": Play(true); break;
                    case "open": Open(Str(m, "what")); break;
                    case "modsAdd": AddModsDialog(); break;
                    case "modsDrop":
                        var files = new List<string>();
                        if (e.AdditionalObjects != null)
                            foreach (var o in e.AdditionalObjects) { var f = o as CoreWebView2File; if (f != null) files.Add(f.Path); }
                        InstallMods(files);
                        break;
                    case "modToggle": Report(Mods.Toggle(_st, Str(m, "file"), Str(m, "on") == "True" || Str(m, "on") == "true")); PushState(); break;
                    case "modRemove": Report(Mods.Remove(_st, Str(m, "file"))); PushState(); break;
                    case "importSaves": ImportSaves(); break;
                    case "refresh": PushState(); break;
                    case "bench": RunBench(Str(m, "standard") == "True" || Str(m, "standard") == "true"); break;
                    case "checkUpdate": new Thread(() => CheckUpdate(true)) { IsBackground = true }.Start(); break;
                    case "previewReportLog": PreviewReportLog(); break;
                    case "saveReportLog": SaveReportLog(); break;
                    case "report": ReportProblem(Str(m, "text"), Str(m, "log")); break;
                    case "stop":
                        if ((_building || _bench != null) && GameRunning()) { try { _game.Kill(); } catch (Exception) { } }
                        break;
                }
            }
            catch (Exception ex) { Toast(ex.Message, "error"); }
        }

        private void Report(string error) { if (error != null) Toast(error, "error"); }

        // ---------------------------------------------------------------- state for the page

        private void PushState()
        {
            var schema = new List<object>();
            foreach (var o in Opts.ByKey.Values)
            {
                var item = new Dictionary<string, object>();
                item["k"] = o.Key;
                item["l"] = o.Label;
                item["h"] = o.Help ?? "";
                item["kind"] = o.Kind.ToString().ToLowerInvariant();
                item["def"] = o.Default ?? "";
                if (o.Choices != null) item["c"] = o.Choices
                    .Select(c => new object[] { _st.ChoiceLabel(o, c), c.Value }).ToArray();
                schema.Add(item);
            }
            var files = _st.GameFiles();
            int ow, oh;
            _st.OutputSize(out ow, out oh);
            var screen = Screen.FromHandle(Handle).Bounds;
            var state = new Dictionary<string, object>();
            state["version"] = LocalVersion();
            state["values"] = _st.Snapshot();
            state["easy"] = Easy.Sections.Select(section => new {
                t = section[0], keys = section.Skip(1).ToArray()
            }).ToArray();
            state["easyLabels"] = Easy.Sections.SelectMany(s => s.Skip(1)).ToDictionary(k => k, Easy.Label);
            state["schema"] = schema;
            state["menuKeys"] = Store.MenuKeys(_gpu);
            state["preset"] = new Dictionary<string, object> {
                { "inGame", _st.InGameActive() },
                { "highFps", _st.HighFpsActive() },
                { "recommended", _st.RecommendedActive() },
                { "console", _st.ConsoleActive() },
                { "custom", _st.CustomPresets() }, { "activeCustom", _st.ActiveCustomPreset() } };
            state["game"] = new Dictionary<string, object> {
                { "dir", _st.GameDir }, { "exe", files[0] }, { "appdata", files[1] }, { "ttdb", files[2] }, { "shaders", files[3] }, { "manifest", files[4] },
                { "runtime", _st.RuntimeOk }, { "ok", _st.GameFolderOk() } };
            state["mods"] = new Dictionary<string, object> {
                { "list", Mods.List(_st) }, { "dir", Mods.Dir(_st) }, { "elsewhere", Mods.Elsewhere(_st) } };
            state["running"] = GameRunning();
            state["building"] = _building;
            state["bench"] = new Dictionary<string, object> {
                { "available", Bench.Available(_st) }, { "running", _bench != null }, { "history", Bench.History(_st, 5) } };
            state["screen"] = screen.Width + "x" + screen.Height;
            state["output"] = ow + "x" + oh;
            state["gpu"] = _gpu;
            state["firstRun"] = _st.Get("setup_done") != "1";
            state["advanced"] = Advanced.Categories(_gpu);
            state["atlas"] = Opts.AtlasKeys;
            var art = new List<string>();
            try
            {
                string artDir = Path.Combine(_st.AppDir, "art");
                if (Directory.Exists(artDir)) art = Directory.GetFiles(artDir).Select(Path.GetFileName).Where(IsPicture).OrderBy(n => n).Take(24).ToList();
            }
            catch (IOException) { }
            state["art"] = art;
            Send("state", state);
        }

        private string LocalVersion()
        {
            return Brand.Version;
        }

        private void DetectGpu()
        {
            try
            {
                using (var q = new System.Management.ManagementObjectSearcher("SELECT Name FROM Win32_VideoController"))
                {
                    var names = q.Get().Cast<System.Management.ManagementObject>().Select(o => Convert.ToString(o["Name"]))
                        .Where(n => !string.IsNullOrEmpty(n) && n.IndexOf("Basic", StringComparison.OrdinalIgnoreCase) < 0 &&
                                    n.IndexOf("Virtual", StringComparison.OrdinalIgnoreCase) < 0).ToList();
                    // Prefer a discrete card when there are two.
                    _gpu = names.OrderByDescending(n => n.IndexOf("RX", StringComparison.Ordinal) >= 0 || n.IndexOf("RTX", StringComparison.Ordinal) >= 0 || n.IndexOf("Arc", StringComparison.Ordinal) >= 0).FirstOrDefault() ?? "";
                }
            }
            catch (Exception) { _gpu = ""; }
            _st.MenuGpu = _gpu;
            if (_gpu.Length > 0) BeginInvokeSafe(PushState);
        }

        private void BeginInvokeSafe(Action a)
        {
            try { if (IsHandleCreated && !IsDisposed) BeginInvoke(a); } catch (InvalidOperationException) { }
        }

        // ---------------------------------------------------------------- updates (GitHub releases)

        // At start (when "Check for updates at start" is on) and from the Play page's button.
        private void CheckUpdate(bool manual)
        {
            string tag = null;
            bool failed = false;
            try
            {
                ServicePointManager.SecurityProtocol = (SecurityProtocolType)3072;
                var req = (HttpWebRequest)WebRequest.Create("https://api.github.com/repos/" + Brand.Repo + "/releases/latest");
                req.UserAgent = "KXR-Launcher";
                req.Accept = "application/vnd.github+json";
                req.Timeout = 8000;
                using (var resp = req.GetResponse())
                using (var r = new StreamReader(resp.GetResponseStream()))
                {
                    var d = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(r.ReadToEnd());
                    tag = Str(d, "tag_name");
                }
            }
            catch (WebException e) {
                var response = e.Response as HttpWebResponse;
                failed = response == null || response.StatusCode != HttpStatusCode.NotFound;
                if (response != null) response.Close();
            }
            catch (Exception) { failed = true; }
            bool newer = !failed && !String.IsNullOrEmpty(tag) && Newer(tag, Brand.Version);
            if (newer) _update = tag;
            BeginInvokeSafe(() =>
            {
                if (newer) SendUpdate();
                if (!manual) return;
                Send("updateChecked", null);
                if (failed) Toast("Could not reach GitHub. Check your connection and try again.", "error");
                else if (String.IsNullOrEmpty(tag)) Toast("No public stable KXR release is available yet.", "info");
                else if (newer) Toast("KXR " + tag + " is out. Click the update chip at the top to get it.", "ok");
                else Toast("KXR " + Brand.Version + " is up to date.", "info");
            });
        }

        private void SendUpdate() { Send("update", new Dictionary<string, object> { { "tag", _update } }); }

        private static bool Newer(string remote, string local)
        {
            Func<string, int[]> parts = s => (s ?? "").Trim().TrimStart('v', 'V').Split('.', '-', '_')
                .Select(p => { int n; return int.TryParse(p, out n) ? n : -1; }).TakeWhile(n => n >= 0).ToArray();
            int[] a = parts(remote), b = parts(local);
            if (a.Length == 0) return false;
            for (int i = 0; i < Math.Max(a.Length, b.Length); i++)
            {
                int x = i < a.Length ? a[i] : 0, y = i < b.Length ? b[i] : 0;
                if (x != y) return x > y;
            }
            return false;
        }

        // ---------------------------------------------------------------- pickers and folders

        private void PickGame()
        {
            using (var dlg = new OpenFileDialog())
            {
                dlg.Title = "Find " + Brand.TitleExe;
                dlg.Filter = Brand.TitleExe + "|" + Brand.TitleExe + "|Programs (*.exe)|*.exe";
                string cur = _st.GameDir;
                if (Directory.Exists(cur)) dlg.InitialDirectory = cur;
                if (dlg.ShowDialog(this) == DialogResult.OK) _st.Set("game_dir", Path.GetDirectoryName(dlg.FileName));
            }
            PushState();
        }

        private void PickFolder(string key)
        {
            Opt o;
            if (!Opts.ByKey.TryGetValue(key, out o) || o.Kind != Kind.Folder) return;
            using (var dlg = new FolderBrowserDialog())
            {
                dlg.Description = o.Label;
                string cur = _st.Get(key).Trim().Trim('"');
                if (Directory.Exists(cur)) dlg.SelectedPath = cur;
                if (dlg.ShowDialog(this) == DialogResult.OK) _st.Set(key, dlg.SelectedPath);
            }
            PushState();
        }

        private void Open(string what)
        {
            switch (what)
            {
                case "logs": Directory.CreateDirectory(Path.Combine(_st.AppDir, "logs")); Shell(Path.Combine(_st.AppDir, "logs")); break;
                case "log": if (File.Exists(_st.LogFile)) Shell(_st.LogFile); else Toast("No play.log yet: it appears after the first launch.", "info"); break;
                case "mods": Directory.CreateDirectory(Mods.Dir(_st)); Shell(Mods.Dir(_st)); break;
                case "data": Directory.CreateDirectory(_st.DataGameDir); Shell(_st.DataGameDir); break;
                case "art": Directory.CreateDirectory(Path.Combine(_st.AppDir, "art")); Shell(Path.Combine(_st.AppDir, "art")); break;
                case "game": if (Directory.Exists(_st.GameDir)) Shell(_st.GameDir); break;
                case "app": Shell(_st.AppDir); break;
                case "release": Shell("https://github.com/" + Brand.Repo + "/releases/latest"); break;
                case "issues": Shell("https://github.com/" + Brand.Repo + "/issues"); break;
                case "results": Directory.CreateDirectory(Bench.ResultsDir(_st)); Shell(Bench.ResultsDir(_st)); break;
                case "benchlog":
                    string bl = Path.Combine(_st.AppDir, "logs", "bench.log");
                    if (File.Exists(bl)) Shell(bl); else Toast("No bench.log yet.", "info");
                    break;
            }
        }

        private static void Shell(string target)
        {
            try { Process.Start(new ProcessStartInfo(target) { UseShellExecute = true }); } catch (Exception) { }
        }

        // ---------------------------------------------------------------- mods

        private void AddModsDialog()
        {
            using (var dlg = new OpenFileDialog())
            {
                dlg.Title = "Add mods";
                dlg.Multiselect = true;
                dlg.Filter = "Mods (*.asi, *.dll, *.zip)|*.asi;*.dll;*.zip|All files (*.*)|*.*";
                if (dlg.ShowDialog(this) == DialogResult.OK) InstallMods(dlg.FileNames);
            }
        }

        private void InstallMods(IEnumerable<string> files)
        {
            var list = files.ToList();
            if (list.Count == 0) return;
            if (GameRunning()) { Toast("Close the game before changing mods.", "error"); return; }
            int added;
            string problems = Mods.Install(_st, list, out added);
            if (added > 0) Toast(added == 1 ? "Mod installed. It loads next time you play." : added + " mods installed. They load next time you play.", "ok");
            if (problems != null) Toast(problems, "error");
            PushState();
        }

        // ---------------------------------------------------------------- saves

        // Saves from anywhere: another Kestrel, larp or other build, its data or saves folder,
        // or a folder holding several builds. Every build keeps a save as
        // saves\<player id>\00000000-0000-0000-0000-00007952987a\...; the newest one found wins.
        private void ImportSaves()
        {
            if (GameRunning()) { Toast("Close the game before importing saves.", "error"); return; }
            string picked;
            using (var dlg = new FolderBrowserDialog())
            {
                dlg.Description = "Choose a folder containing compatible saves. KXR searches the folder and its subfolders for the newest saves.";
                if (dlg.ShowDialog(this) != DialogResult.OK) return;
                picked = dlg.SelectedPath;
            }
            Toast("Looking for saves in " + picked + "…", "info");
            new Thread(() =>
            {
                List<string> found;
                try { found = FindSaves(picked, _st.AppDir); }
                catch (Exception ex) { BeginInvoke(new Action(() => Toast("Could not search there: " + ex.Message, "error"))); return; }
                BeginInvoke(new Action(() => CopySaves(found, picked)));
            }) { IsBackground = true }.Start();
        }

        private const string TitleSaveFolder = "00000000-0000-0000-0000-00007952987a";
        private static readonly HashSet<string> SkipDirs = new HashSet<string>(StringComparer.OrdinalIgnoreCase) {
            "cache", "pipelines", "shader-replace", "shader-cache", "target", "target-portable", ".git", "node_modules", "logs", "results",
            "OptiScalerRuntime", "dlss", "dlss5nr", "fsr", "D3D12", "Scenes", "Windows", "Program Files", "Program Files (x86)",
            "$Recycle.Bin", "System Volume Information" };

        // The saves folders under root (not this install's own), newest first.
        private static List<string> FindSaves(string root, string ownApp)
        {
            var roots = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var stop = DateTime.UtcNow.AddSeconds(30);
            var todo = new Stack<KeyValuePair<string, int>>();
            todo.Push(new KeyValuePair<string, int>(root, 0));
            string own = Path.GetFullPath(ownApp).TrimEnd('\\');
            while (todo.Count > 0 && DateTime.UtcNow < stop)
            {
                var cur = todo.Pop();
                string[] subs;
                try { subs = Directory.GetDirectories(cur.Key); } catch (Exception) { continue; }
                foreach (string d in subs)
                {
                    string name = Path.GetFileName(d);
                    if (string.Equals(name, TitleSaveFolder, StringComparison.OrdinalIgnoreCase))
                    {
                        // saves\<player id>\<title>: the saves root is two up, or one up if there is no player folder.
                        string player = Path.GetDirectoryName(d);
                        string pid = Path.GetFileName(player);
                        bool isPlayer = pid.Length == 16 && pid.All(Uri.IsHexDigit);
                        roots.Add(isPlayer ? Path.GetDirectoryName(player) : player);
                        continue;
                    }
                    if (cur.Value >= 10 || SkipDirs.Contains(name)) continue;
                    try
                    {
                        var info = new DirectoryInfo(d);
                        if ((info.Attributes & FileAttributes.ReparsePoint) != 0) continue;
                    }
                    catch (Exception) { continue; }
                    if (string.Equals(Path.GetFullPath(d).TrimEnd('\\'), own, StringComparison.OrdinalIgnoreCase)) continue;
                    todo.Push(new KeyValuePair<string, int>(d, cur.Value + 1));
                }
            }
            return roots.OrderByDescending(LastPlayed).ToList();
        }

        private static DateTime LastPlayed(string savesRoot)
        {
            try { return Directory.EnumerateFiles(savesRoot, "*", SearchOption.AllDirectories).Select(File.GetLastWriteTime).DefaultIfEmpty(DateTime.MinValue).Max(); }
            catch (Exception) { return DateTime.MinValue; }
        }

        private void CopySaves(List<string> found, string picked)
        {
            if (GameRunning()) { Toast("Close the game before importing saves.", "error"); return; }
            if (found.Count == 0) { Toast("No saves found in " + picked + ". Pick the folder of the build you played with (or a folder holding it).", "error"); return; }
            string src = found[0];
            string dst = Path.Combine(_st.DataGameDir, "saves");
            string backup = null;
            try
            {
                if (Directory.Exists(dst) && Directory.EnumerateFileSystemEntries(dst).Any())
                {
                    backup = dst + ".backup-" + DateTime.Now.ToString("yyyyMMdd-HHmmss");
                    Directory.Move(dst, backup);
                }
                Copy(src, dst);
            }
            catch (Exception ex) { Toast("The saves could not be copied: " + ex.Message, "error"); return; }
            string from = src.StartsWith(picked, StringComparison.OrdinalIgnoreCase) && src.Length > picked.Length ? src.Substring(picked.TrimEnd('\\').Length + 1) : src;
            Toast("Saves imported from " + from + " (last played " + LastPlayed(src).ToString("d MMM HH:mm") + ")" +
                  (found.Count > 1 ? ", the newest of " + found.Count + " found" : "") + "." +
                  (backup != null ? " Your previous saves are in " + Path.GetFileName(backup) + "." : ""), "ok");
            PushState();
        }
        private static void Copy(string src, string dst)
        {
            Directory.CreateDirectory(dst);
            foreach (string f in Directory.GetFiles(src)) File.Copy(f, Path.Combine(dst, Path.GetFileName(f)), true);
            foreach (string d in Directory.GetDirectories(src)) Copy(d, Path.Combine(dst, Path.GetFileName(d)));
        }

        // ---------------------------------------------------------------- the game

        private bool GameRunning()
        {
            try { return _game != null && !_game.HasExited; } catch (InvalidOperationException) { return false; }
        }

        // Started from elsewhere (or by an earlier launcher): follow it, so Play cannot start a second one.
        private void AttachRunningGame()
        {
            try
            {
                foreach (var p in Process.GetProcessesByName(Path.GetFileNameWithoutExtension(Brand.Exe)))
                {
                    string path = "";
                    try { path = p.MainModule.FileName; } catch (Exception) { }
                    if (String.Equals(path, _st.RuntimeExe, StringComparison.OrdinalIgnoreCase) ||
                        String.Equals(path, _st.OptiRuntimeExe, StringComparison.OrdinalIgnoreCase)) { _game = p; WatchGame(true); return; }
                }
            }
            catch (Exception) { }
        }

        private void Play(bool buildCache)
        {
            if (_storageBusy) { Send("launch", Phase("failed", "Wait for the cache operation to finish.", null)); return; }
            if (GameRunning()) { Toast(_building ? "The shader cache is still building." : "KXR is already running.", "info"); return; }
            var r = Launch.Start(_st, buildCache);
            if (r.Error != null) { Send("launch", Phase("failed", r.Error, null)); return; }
            if (r.Process == null) { Send("launch", Phase("failed", "The game closed straight away.", LogTail())); return; }
            _game = r.Process;
            _building = buildCache;
            _started = DateTime.UtcNow;
            Send("launch", Phase(buildCache ? "building" : "starting", null, null));
            WatchGame(false);
        }

        private static Dictionary<string, object> Phase(string phase, string text, string log)
        {
            return new Dictionary<string, object> { { "phase", phase }, { "text", text ?? "" }, { "log", log ?? "" } };
        }

        private bool _windowSeen;
        private void WatchGame(bool attached)
        {
            _windowSeen = attached;
            if (_watch != null) _watch.Dispose();
            _watch = new System.Windows.Forms.Timer { Interval = 400 };
            _watch.Tick += delegate { CheckGame(); };
            _watch.Start();
        }

        private void CheckGame()
        {
            var game = _game;
            if (game == null) { _watch.Stop(); return; }
            bool exited;
            try { exited = game.HasExited; } catch (InvalidOperationException) { exited = true; }
            if (_bench != null) { BenchTick(game, exited); return; }
            if (exited)
            {
                _watch.Stop();
                int code = -1;
                try { code = game.ExitCode; } catch (InvalidOperationException) { }
                bool wasBuilding = _building;
                _building = false;
                _game = null;
                _st.ReloadGame();
                if (Visible) BringBack();
                if (wasBuilding)
                {
                    string text = code == 0 ? "Shader cache built." : code == 2 ? "Shader cache partly built." :
                        code == 32 ? "Pipeline memory ran out. Close other GPU apps and try again." : "The shader cache build failed (code " + code + ").";
                    Send("launch", Phase(code == 0 || code == 2 ? "built" : "failed", text, code == 0 || code == 2 ? null : LogTail()));
                }
                else if (!_windowSeen || (DateTime.UtcNow - _started).TotalSeconds < 20 && code != 0)
                    Send("launch", Phase("failed", "The game closed (code " + code + ").", LogTail()));
                else Send("launch", Phase("exited", null, null));
                PushState();
                return;
            }
            if (_building) { Send("progress", ProgressLine()); return; }
            if (_st.RefreshMenus()) PushState();
            if (_windowSeen) return;
            bool shown = false;
            try { game.Refresh(); shown = game.MainWindowHandle != IntPtr.Zero; } catch (InvalidOperationException) { }
            // Some starts take long to show a window; past 90 s the game is up as far as we can tell.
            if (!shown && (DateTime.UtcNow - _started).TotalSeconds < 90) { Send("progress", ProgressLine()); return; }
            _windowSeen = true;
            Send("launch", Phase("running", null, null));
            string after = _st.Get("after_launch");
            if (after == "close")
            {
                // Nothing left to do here: the game logs to logs\play.log by itself.
                var bye = new System.Windows.Forms.Timer { Interval = 900 };
                bye.Tick += delegate { bye.Stop(); Close(); };
                bye.Start();
            }
            else if (after == "minimize") WindowState = FormWindowState.Minimized;
        }

        private string ProgressLine()
        {
            string tail = LogTail(4000);
            const string tag = "kestrel preload: ";
            string line = tail.Split('\n').Select(l => l.Trim()).LastOrDefault(l => l.IndexOf(tag, StringComparison.Ordinal) >= 0);
            return line == null ? "" : line.Substring(line.IndexOf(tag, StringComparison.Ordinal) + tag.Length);
        }

        // ---------------------------------------------------------------- the benchmark

        private BenchRun _bench;
        private DateTime _benchRead, _benchWorld;

        private void RunBench(bool standard)
        {
            if (GameRunning()) { Toast("Close the game before running the benchmark.", "error"); return; }
            if (!_st.GameFolderOk()) { Toast("Tell KXR where the game is first.", "error"); return; }
            string error;
            var run = Bench.Prepare(_st, standard, _gpu, out error);
            if (run == null) { Send("launch", Phase("failed", error, null)); return; }
            var r = Launch.Start(_st, false, run);
            if (r.Error != null) { Send("launch", Phase("failed", r.Error, null)); return; }
            if (r.Process == null) { Send("launch", Phase("failed", "The game closed straight away.", LogTail(6000, run.LogFile))); return; }
            _game = r.Process;
            _bench = run;
            _building = false;
            _started = DateTime.UtcNow;
            _benchRead = DateTime.MinValue;
            _benchWorld = DateTime.MinValue;
            Send("launch", Phase("benching", null, null));
            WatchGame(false);
            PushState();
        }

        private void BenchTick(Process game, bool exited)
        {
            var run = _bench;
            if (!exited && (DateTime.UtcNow - _benchRead).TotalSeconds < 2) return;
            _benchRead = DateTime.UtcNow;
            var p = Bench.Read(run.LogFile);
            double elapsed = (DateTime.UtcNow - _started).TotalSeconds;
            string fail = null;
            if (p.Whole == null)
            {
                if (p.Failed != null) fail = "The route could not run: " + p.Failed;
                else if (exited) fail = "The game closed before the route was over.";
                else if (!p.World && elapsed > 1500) fail = "No world after 25 minutes. A first run can spend that long building shaders: play once, then try again.";
                else if (!p.Seen && elapsed > 300) fail = "The benchmark could not attach to the game (its script extender did not start). bench.log and bench-vise.log in logs say more.";
                else if (p.World && _benchWorld != DateTime.MinValue && (DateTime.UtcNow - _benchWorld).TotalSeconds > run.RouteSeconds + 300) fail = "The route did not finish in time.";
            }
            if (p.Whole == null && fail == null)
            {
                if (p.World && _benchWorld == DateTime.MinValue) _benchWorld = DateTime.UtcNow;
                double done = p.World ? Math.Min(0.99, (DateTime.UtcNow - _benchWorld).TotalSeconds / Math.Max(1, run.RouteSeconds)) : 0;
                string text = !p.World ? (elapsed < 30 ? "Starting the game…" : "Loading into the world. A first run also builds shaders, which takes longer.")
                    : p.Current > 0 ? "Zone " + p.Current + " of 3: " + Pretty(p.CurrentName) : "In the world. The flight starts in a moment.";
                Send("benchProgress", new Dictionary<string, object> {
                    { "world", p.World }, { "done", done }, { "text", text },
                    { "zones", p.Zones.Select(z => new Dictionary<string, object> { { "name", Pretty(z.Name) }, { "avg", Bench.N(z.AverageFps) }, { "low", Bench.N(z.LowFps) } }).ToList() } });
                return;
            }

            // Over: the game closed, the runtime folder back as it was.
            _watch.Stop();
            if (!exited) { try { game.Kill(); game.WaitForExit(15000); } catch (Exception) { } }
            Bench.Uninstall(_st, run.RuntimeDir);
            _bench = null;
            _game = null;
            _st.ReloadGame();
            BringBack();
            if (fail != null) Send("launch", Phase("failed", fail, LogTail(6000, run.LogFile)));
            else
            {
                string setup = run.Standard ? Bench.StandardSetup(run) : BenchSetup();
                string file = null;
                try { file = Bench.Save(_st, p, _gpu, setup); } catch (Exception ex) { Toast("The result could not be saved: " + ex.Message, "error"); }
                Send("benchDone", new Dictionary<string, object> {
                    { "avg", Bench.N(p.Whole.AverageFps) }, { "low", Bench.N(p.Whole.LowFps) }, { "p99", Bench.N(p.Whole.P99Ms) },
                    { "worst", Bench.N(p.Whole.WorstMs, "0") }, { "setup", setup }, { "file", file != null ? Path.GetFileName(file) : "" },
                    { "zones", p.Zones.Select(z => new Dictionary<string, object> {
                        { "name", Pretty(z.Name) }, { "avg", Bench.N(z.AverageFps) }, { "low", Bench.N(z.LowFps) }, { "worst", Bench.N(z.WorstMs, "0") } }).ToList() } });
            }
            PushState();
        }

        private static string Pretty(string zone)
        {
            if (string.IsNullOrEmpty(zone)) return "";
            string s = zone.Replace('-', ' ');
            return char.ToUpperInvariant(s[0]) + s.Substring(1);
        }

        private string Label(string key)
        {
            Opt o;
            string v = _st.Get(key);
            if (!Opts.ByKey.TryGetValue(key, out o) || o.Choices == null) return v;
            var c = o.Choices.FirstOrDefault(x => x.Value == v);
            return c != null ? _st.ChoiceLabel(o, c) : v;
        }

        // The settings a result was measured with, in a line.
        private string BenchSetup()
        {
            var parts = new List<string>();
            parts.Add((_st.RecommendedActive() ? "Recommended" : _st.HighFpsActive() ? "High FPS" : _st.ConsoleActive() ? "Console Default" : "Custom") + " settings");
            parts.Add(Label("resolution"));
            parts.Add(Label("upscaler") + " " + Label("upscaler_mode"));
            parts.Add(Label("frame_generator") + " " + Label("frame_generation") + ", target " + Label("mvfg_target"));
            parts.Add(_st.Get("light_rt") == "1" ? "lighter ray tracing" : "RT local shadows " + Label("rt_local_shadows"));
            parts.Add("cap " + Label("fps"));
            if (_st.Get("vsync") == "1") parts.Add("V-Sync");
            return string.Join(", ", parts.Where(x => !string.IsNullOrWhiteSpace(x)).ToArray());
        }

        // ---------------------------------------------------------------- report a problem

        // A preview never leaves the launcher until the user opens a draft.
        private string _reportLog = "";
        private void PreviewReportLog()
        {
            _reportLog = CleanReport(LogTail(256 * 1024, _st.LogFile, 400));
            string excerpt = _reportLog;
            if (excerpt.Length > 420) {
                int start = excerpt.Length - 420;
                int next = excerpt.IndexOf('\n', start);
                // Discard a partial line where possible.
                if (next >= 0 && next < excerpt.Length - 1) start = next + 1;
                if (char.IsLowSurrogate(excerpt[start])) start++;
                excerpt = excerpt.Substring(start);
            }
            Send("reportLog", excerpt);
        }

        private void SaveReportLog()
        {
            if (_reportLog.Length == 0) { Toast("There is no play log to save yet.", "info"); return; }
            using (var dlg = new SaveFileDialog { Filter = "Text file (*.txt)|*.txt", FileName = "KXR-play-log.txt", OverwritePrompt = true }) {
                if (dlg.ShowDialog(this) != DialogResult.OK) return;
                File.WriteAllText(dlg.FileName, _reportLog, new UTF8Encoding(false));
                Toast("Review the file and drag it into your GitHub issue to attach it.", "ok");
            }
        }

        private string CleanReport(string text)
        {
            var value = Scrub(text).Replace("\r", "");
            // Omit credential-bearing lines and mask other local paths and contact details.
            value = Regex.Replace(value, @"(?im)^.*(?:\b(?:authorization|bearer|password|passwd|cookie|secret|token|api[_-]?key)\b|(?:access|refresh|auth)[_-]?token|gh[pousr]_|github_pat_).*$", "[sensitive line removed]");
            value = Regex.Replace(value, @"(?i)(?:[a-z]:[\\/]|\\\\|file://|https?://)[^\n]*", "[path or link removed]");
            value = Regex.Replace(value, @"(?i)[\w.+-]+@[\w.-]+\.[a-z]{2,}", "[email]");
            value = Regex.Replace(value, @"\b(?:\d{1,3}\.){3}\d{1,3}\b", "[address]");
            return Regex.Replace(value, @"[\x00-\x08\x0b-\x1f\x7f]", "").Trim();
        }

        private string IssueDraft(string what, string log)
        {
            var sb = new StringBuilder();
            sb.AppendLine("Launcher   KXR " + LocalVersion());
            sb.AppendLine("Windows    " + WindowsName());
            sb.AppendLine("GPU        " + (_gpu.Length > 0 ? _gpu : "unknown"));
            sb.AppendLine("Screen     " + Screen.FromHandle(Handle).Bounds.Width + "x" + Screen.FromHandle(Handle).Bounds.Height);
            sb.AppendLine("Settings   " + BenchSetup());
            int mods = Mods.List(_st).Count(x => { object on; return x.TryGetValue("on", out on) && on is bool && (bool)on; });
            sb.AppendLine("Mods       " + (_st.Get("mods_enabled") == "0" ? "off" : mods + " on"));
            sb.AppendLine("Game files " + (_st.GameFolderOk() ? "found" : "incomplete"));
            string note = CleanReport(what);
            string summary = CleanReport(sb.ToString());
            string excerpt = CleanReport(log).Replace((char)96, '\'');
            string body = "**What happened**\n" + (note.Length > 0 ? note : "_Describe the problem here._") +
                "\n\n**System**\n" + summary;
            if (excerpt.Length != 0)
                body += "\n\n**play.log excerpt**\n" + String.Join("\n", excerpt.Split('\n').Select(l => "    " + l));
            return "https://github.com/" + Brand.Repo + "/issues/new?title=KXR%20report&body=" + Uri.EscapeDataString(body);
        }

        private void ReportProblem(string what, string log)
        {
            var url = IssueDraft(what, log);
            if (url.Length > 2000) {
                Toast("Shorten the description or excerpt, then try again. You can attach a saved log on GitHub.", "error");
                return;
            }
            try {
                Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });
                Send("reportOpened", null);
            } catch (Exception) { Toast("Could not open GitHub. Check your default browser.", "error"); }
        }

        private string Scrub(string text)
        {
            if (string.IsNullOrEmpty(text)) return text ?? "";
            var swaps = new List<KeyValuePair<string, string>>();
            Action<string, string> Add = (from, to) => { if (!string.IsNullOrEmpty(from) && from.TrimEnd('\\').Length > 0) swaps.Add(new KeyValuePair<string, string>(from.TrimEnd('\\'), to)); };
            Add(_st.AppDir, "<KXR>");
            Add(_st.GameDir, "<game>");
            Add(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "<user>");
            Add(Environment.UserName, "<user>");
            Add(Environment.MachineName, "<pc>");
            foreach (var s in swaps.OrderByDescending(s => s.Key.Length))
                text = System.Text.RegularExpressions.Regex.Replace(text, System.Text.RegularExpressions.Regex.Escape(s.Key), s.Value.Replace("$", "$$"), System.Text.RegularExpressions.RegexOptions.IgnoreCase);
            return text;
        }

        private static string WindowsName()
        {
            try
            {
                using (var k = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
                {
                    if (k != null)
                    {
                        string name = Convert.ToString(k.GetValue("ProductName")), disp = Convert.ToString(k.GetValue("DisplayVersion")), build = Convert.ToString(k.GetValue("CurrentBuild"));
                        int b; if (int.TryParse(build, out b) && b >= 22000) name = name.Replace("Windows 10", "Windows 11");
                        return (name + " " + disp + " (build " + build + ")").Trim();
                    }
                }
            }
            catch (Exception) { }
            return Environment.OSVersion.VersionString;
        }

        private string LogTail(int bytes = 6000, string file = null, int lines = 14)
        {
            try
            {
                using (var f = new FileStream(file ?? _st.LogFile, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                {
                    if (f.Length > bytes) f.Seek(-bytes, SeekOrigin.End);
                    using (var r = new StreamReader(f, Encoding.UTF8))
                    {
                        string text = System.Text.RegularExpressions.Regex.Replace(r.ReadToEnd(), @"\x1b\[[0-9;]*m", "");
                        var all = text.Split('\n').Select(l => l.TrimEnd('\r')).Where(l => l.Trim().Length > 0).ToList();
                        if (f.Length > bytes && all.Count > 0) all.RemoveAt(0);
                        return string.Join("\n", all.Skip(Math.Max(0, all.Count - lines)).ToArray());
                    }
                }
            }
            catch (IOException) { return ""; }
            catch (UnauthorizedAccessException) { return ""; }
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (_storageBusy) { e.Cancel = true; Toast("Please wait for the cache operation to finish.", "info"); return; }
            _st.Save();
            base.OnFormClosing(e);
        }
    }
}

