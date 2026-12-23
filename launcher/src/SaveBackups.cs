// Copies of the player's saves, made and put back from the Mods page. A copy is
// save-backups\<date and time>\ with what data\7952987A\saves held. KXR never deletes one.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;

namespace KestrelLauncher
{
    internal static class SaveBackups
    {
        private const string Stamp = "yyyy-MM-dd HH-mm-ss";
        internal static string Dir(string app) { return Path.Combine(app, "save-backups"); }

        private static DateTime When(string path)
        {
            DateTime at;
            return DateTime.TryParseExact(Path.GetFileName(path), Stamp, CultureInfo.InvariantCulture, DateTimeStyles.None, out at) ? at : DateTime.MinValue;
        }

        // Newest first; folders of any other name are not ours.
        internal static List<string> List(string app)
        {
            if (!Directory.Exists(Dir(app))) return new List<string>();
            return Directory.GetDirectories(Dir(app)).Where(d => When(d) != DateTime.MinValue).OrderByDescending(When).Select(Path.GetFileName).ToList();
        }

        internal static string Show(string name)
        {
            return When(name).ToString("d MMM yyyy, HH:mm:ss", CultureInfo.InvariantCulture);
        }

        private static bool Same(string a, string b)
        {
            byte[] x = File.ReadAllBytes(a), y = File.ReadAllBytes(b);
            return x.Length == y.Length && x.SequenceEqual(y);
        }

        // A checked copy: every file is read back.
        private static void Copy(string from, string to)
        {
            Directory.CreateDirectory(to);
            foreach (string f in Directory.GetFiles(from))
            {
                string t = Path.Combine(to, Path.GetFileName(f));
                File.Copy(f, t, false);
                if (!Same(f, t)) throw new IOException("A save file could not be copied correctly.");
            }
            foreach (string d in Directory.GetDirectories(from)) Copy(d, Path.Combine(to, Path.GetFileName(d)));
        }

        private static bool Any(string dir)
        {
            return Directory.Exists(dir) && Directory.EnumerateFiles(dir, "*", SearchOption.AllDirectories).Any();
        }

        // The new copy's name. A copy that stops half way leaves nothing that looks complete.
        internal static string Make(string app, string saves)
        {
            if (!Any(saves)) throw new IOException("There are no saves to back up yet.");
            Directory.CreateDirectory(Dir(app));
            var at = DateTime.Now;
            while (Directory.Exists(Path.Combine(Dir(app), at.ToString(Stamp, CultureInfo.InvariantCulture)))) at = at.AddSeconds(1);
            string name = at.ToString(Stamp, CultureInfo.InvariantCulture), part = Path.Combine(Dir(app), name + ".part");
            if (Directory.Exists(part)) Directory.Delete(part, true);
            Copy(saves, part);
            Directory.Move(part, Path.Combine(Dir(app), name));
            return name;
        }

        // Puts a copy back. What is there now becomes a copy first; its name, or null if there was nothing.
        internal static string Restore(string app, string saves, string name)
        {
            string from = Path.Combine(Dir(app), name);
            if (!List(app).Contains(name) || !Any(from)) throw new IOException("That save backup is not there any more.");
            string kept = Any(saves) ? Make(app, saves) : null;
            string next = saves + ".restoring", old = saves + ".replaced";
            if (Directory.Exists(next)) Directory.Delete(next, true);
            Copy(from, next);
            if (Directory.Exists(old)) Directory.Delete(old, true);
            if (Directory.Exists(saves)) Directory.Move(saves, old);
            try { Directory.Move(next, saves); }
            catch (Exception)
            {
                if (Directory.Exists(old) && !Directory.Exists(saves)) Directory.Move(old, saves);
                throw;
            }
            if (Directory.Exists(old)) Directory.Delete(old, true);
            return kept;
        }
    }
}