using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

namespace KestrelLauncher
{
    // Only the stable release of this repository may supply an installer.
    internal sealed class UpdatePackage
    {
        internal readonly string Tag, Name, Url, Digest;
        internal readonly long Size;
        private const string Api = "https://api.github.com/repos/" + Brand.Repo + "/releases/latest";

        private UpdatePackage(string tag, string name, string url, string hash, long size)
        {
            Tag = tag; Name = name; Url = url; Digest = hash; Size = size;
        }

        private static Version ParseVersion(string tag)
        {
            Version version;
            if (tag == null || !Regex.IsMatch(tag, @"\Av[0-9]+(?:\.[0-9]+){1,3}\z") ||
                !Version.TryParse(tag.Substring(1), out version))
                throw new InvalidDataException("Invalid KXR release version.");
            return new Version(version.Major, version.Minor, Math.Max(0, version.Build), Math.Max(0, version.Revision));
        }

        internal static UpdatePackage Select(string json, string current)
        {
            var release = new JavaScriptSerializer().Deserialize<Dictionary<string,object>>(json);
            if (release == null || !Object.Equals(release["draft"],false) || !Object.Equals(release["prerelease"],false))
                throw new InvalidDataException("Expected a published stable KXR release.");
            var tag = release["tag_name"] as string;
            if (ParseVersion(tag) <= ParseVersion(current)) return null;
            var name = "KXR-" + tag.Substring(1) + "-Setup.exe";
            var url = "https://github.com/" + Brand.Repo + "/releases/download/" + tag + "/" + name;
            foreach (object value in (System.Collections.IEnumerable)release["assets"])
            {
                var asset = value as Dictionary<string,object>;
                if (asset == null || !Object.Equals(asset["name"],name)) continue;
                object digest;
                long size;
                if (!Object.Equals(asset["state"],"uploaded") || !Object.Equals(asset["browser_download_url"],url) ||
                    !asset.TryGetValue("digest",out digest) ||
                    !Regex.IsMatch(digest as string ?? "", @"\Asha256:[a-fA-F0-9]{64}\z") ||
                    !long.TryParse(Convert.ToString(asset["size"]),out size) || size <= 0 || size > 1024L*1024*1024)
                    throw new InvalidDataException("The update could not be verified. Please check again later.");
                return new UpdatePackage(tag,name,url,((string)digest).Substring(7),size);
            }
            throw new InvalidDataException("The installer for " + tag + " is not available yet.");
        }

        private static HttpWebRequest Request(string url)
        {
            var request = (HttpWebRequest)WebRequest.Create(url);
            request.UserAgent = "KXR-Launcher/" + Brand.Version;
            request.AllowAutoRedirect = false;
            request.Timeout = 15000;
            request.ReadWriteTimeout = 30000;
            return request;
        }

        internal static UpdatePackage Latest()
        {
            ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
            var request = Request(Api);
            request.Accept = "application/vnd.github+json";
            using (var response = (HttpWebResponse)request.GetResponse())
            using (var reader = new StreamReader(response.GetResponseStream()))
            {
                if (response.StatusCode != HttpStatusCode.OK) throw new IOException("Unexpected update response.");
                return Select(reader.ReadToEnd(), Brand.Version);
            }
        }

        private volatile HttpWebRequest active;
        private volatile bool cancelled;
        internal bool Cancelled { get { return cancelled; } }

        // Setup may still hold its file for a moment when it reopens the launcher.
        internal static void CleanInstalledPackage(string root)
        {
            string dir = Path.Combine(root, ".update");
            string file = Path.Combine(dir, "KXR-" + Brand.Version.Substring(1) + "-Setup.exe");
            for (int i = 0; i < 30; ++i)
            {
                try {
                    if (!File.Exists(file) || (File.GetAttributes(dir) & FileAttributes.ReparsePoint) != 0 ||
                        (File.GetAttributes(file) & FileAttributes.ReparsePoint) != 0) return;
                    File.Delete(file);
                    return;
                }
                catch (IOException) { Thread.Sleep(500); }
                // Windows may report access denied until the running setup image exits.
                catch (UnauthorizedAccessException) { Thread.Sleep(500); }
            }
        }
        internal void Cancel()
        {
            cancelled = true;
            var pending = active;
            if (pending != null) pending.Abort();
        }

        private void CheckCancelled()
        {
            if (cancelled) throw new OperationCanceledException();
        }

        internal void CopyVerified(Stream input, string file, Action<int> progress)
        {
            int last = -1;
            long total = 0;
            byte[] buffer = new byte[128 * 1024];
            using (var output = new FileStream(file, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                int count;
                while ((count = input.Read(buffer,0,buffer.Length)) != 0)
                {
                    CheckCancelled();
                    total += count;
                    if (total > Size) throw new InvalidDataException("Unexpected installer size.");
                    output.Write(buffer,0,count);
                    int percent = (int)(100 * total / Size);
                    if (last != percent) { progress(percent); last = percent; }
                }
            }
            CheckCancelled();
            if (total != Size || !String.Equals(Launch.RuntimeDigest(file),Digest,StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("The download failed verification. Your installation is unchanged.");
        }

        internal string Download(string root, Action<int> progress)
        {
            var folder = Path.Combine(root,".update");
            Directory.CreateDirectory(folder);
            if ((File.GetAttributes(folder) & FileAttributes.ReparsePoint) != 0)
                throw new IOException("The update folder must be a regular directory.");
            var file = Path.Combine(folder, Name);
            var part = file + "." + Guid.NewGuid().ToString("N") + ".part";
            try
            {
                var uri = new Uri(Url);
                for (int i=0; i<4; i++)
                {
                    active = Request(uri.AbsoluteUri);
                    CheckCancelled();
                    using (var response = (HttpWebResponse)active.GetResponse())
                    {
                        if (response.StatusCode == HttpStatusCode.OK)
                        {
                            using (var input = response.GetResponseStream()) CopyVerified(input,part,progress);
                            CheckCancelled();
                            if (File.Exists(file)) File.Delete(file);
                            File.Move(part,file);
                            return file;
                        }
                        Uri next;
                        if ((int)response.StatusCode < 300 || (int)response.StatusCode >= 400 ||
                            !Uri.TryCreate(uri, response.Headers["Location"],out next) ||
                            next.Scheme != Uri.UriSchemeHttps || !next.IsDefaultPort || next.UserInfo.Length != 0 ||
                            (next.Host != "github.com" && next.Host != "release-assets.githubusercontent.com" &&
                             next.Host != "objects.githubusercontent.com"))
                            throw new IOException("Unexpected installer download location.");
                        uri = next;
                    }
                }
                throw new IOException("Too many download redirects.");
            }
            finally
            {
                active = null;
                try { File.Delete(part); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            }
        }

        internal void Install(string file, string root)
        {
            CheckCancelled();
            // Hold a read lock through process creation. No shell or arguments from the release metadata.
            using (var held = File.Open(file, FileMode.Open, FileAccess.Read, FileShare.Read))
            {
                if (held.Length != Size || !String.Equals(Launch.RuntimeDigest(file),Digest,StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("The downloaded installer changed.");
                var args = "/SILENT /NORESTART /NOCLOSEAPPLICATIONS /RELAUNCH=1 /DIR=\"" + root +
                           "\" /KXRWAIT=\"" + Program.LauncherMutex(root) + "\"";
                using (var setup = Process.Start(new ProcessStartInfo(file,args) {
                    UseShellExecute=false, WorkingDirectory=Path.GetDirectoryName(file)
                })) if (setup == null) throw new IOException("Cannot start KXR Setup.");
            }
        }
    }

    internal sealed partial class MainForm
    {
        private bool _checking;
        private bool _downloading;

        private void CheckUpdate(bool manual)
        {
            if (_checking || _downloading) return;
            _checking = true;
            if (manual) Toast("Checking for updates...", "info");
            new Thread(() => {
                UpdatePackage offer = null;
                string error = null;
                try { offer = UpdatePackage.Latest(); }
                catch (InvalidDataException ex) { error = ex.Message; }
                catch (Exception) { error = "Could not check for updates. Check your connection and try again."; }
                BeginInvokeSafe(() => {
                    _checking = false;
                    _update = offer;
                    ShowUpdate();
                    if (manual)
                        Toast(error ?? (offer == null ? "KXR " + Brand.Version + " is up to date." :
                            "Choose Update to " + offer.Tag + " to install and restart KXR."), error == null ? "info" : "error");
                });
            }) { IsBackground = true }.Start();
        }

        private void ShowUpdate()
        {
            Send("update",new Dictionary<string,object>{{"tag",_update == null ? "" : _update.Tag}});
        }

        private bool ReadyForUpdate()
        {
            if (!GameRunning()) AttachRunningGame();
            if (!GameRunning() && !_storageBusy && !_building && _bench == null) return true;
            Toast("Close the game and let any cache or benchmark work finish before updating.", "info");
            return false;
        }

        private void InstallUpdate(string tag)
        {
            var offer = _update;
            if (_checking || _downloading || offer == null || tag != offer.Tag || !ReadyForUpdate()) return;
            if (MessageBox.Show(this,"Download and install KXR " + tag + " (" + (int)Math.Ceiling(offer.Size / 1048576.0) +
                " MiB) in this folder?\n\n" + _st.AppDir +
                "\n\nKXR will restart. Your saves, settings, game path and cache will stay in place.",
                "KXR update", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
            StartDownload(offer);
        }

        private void StartDownload(UpdatePackage offer)
        {
            _downloading = true;
            Send("download",new Dictionary<string,object>{{"label","Connecting..."}});
            new Thread(() => {
                string file = null, error = null;
                try {
                    file = offer.Download(_st.AppDir, percent => BeginInvokeSafe(() =>
                        Send("download",new Dictionary<string,object>{{"label",
                            percent == 100 ? "Verifying..." : "Downloading " + percent + "%"}})));
                } catch (Exception ex) { error = ex.Message; }
                BeginInvokeSafe(() => {
                    _downloading = false;
                    Send("download",new Dictionary<string,object>{{"label",""}});
                    if (file == null || offer.Cancelled) {
                        _update = null;
                        ShowUpdate();
                        if (offer.Cancelled) Toast("Download cancelled. Your installation is unchanged.","info");
                        else Toast("Update stopped. " + error,"error");
                        return;
                    }
                    if (!ReadyForUpdate()) return;
                    try {
                        _st.Save();
                        offer.Install(file,_st.AppDir);
                        Close();
                    } catch (Exception ex) { Toast("Could not start the update. " + ex.Message,"error"); }
                });
            }) { IsBackground = true }.Start();
        }
    }
}
