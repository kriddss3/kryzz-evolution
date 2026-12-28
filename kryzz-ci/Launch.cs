using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

class Launch {
    // Inverse of CommandLineToArgvW for all non-argv[0] parameters.
    static string Quote(string arg) {
        var b = new StringBuilder("\"");
        int slashes = 0;
        foreach (char c in arg) {
            if (c == '\\') { slashes++; continue; }
            if (c == '"') b.Append('\\', slashes + 1);
            b.Append('\\', slashes).Append(c);
            slashes = 0;
        }
        return b.Append('\\', slashes * 2).Append('"').ToString();
    }
    static int Main(string[] args) {
        try {
            string root = Path.GetDirectoryName(AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\'));
            string id = File.ReadAllText(Path.Combine(root,"active")).Trim();
            if (!Regex.IsMatch(id, @"\A[0-9]{1,12}-[0-9a-f]{64}\z")) throw new Exception("Invalid Kryzz activation record");
            bool desktop = args.Length > 0 && args[0] == "desktop";
            var psi = new ProcessStartInfo {
                FileName = Path.Combine(root, "versions", id, desktop ? "opencode-desktop.exe" : "opencode-cli.exe"),
                UseShellExecute = false,
                Arguments = String.Join(" ", args.Skip(desktop ? 1 : 0).Select(Quote))
            };
            psi.EnvironmentVariables["OPENCODE_DISABLE_AUTOUPDATE"] = "1";
            Console.CancelKeyPress += (s,e) => { e.Cancel=true; };
            using (Process p = Process.Start(psi)) {
                if (desktop && args.Length == 1) return 0;
                p.WaitForExit();
                return p.ExitCode;
            }
        } catch (Exception e) {
            Console.Error.WriteLine("Kryzz: " + e.Message);
            return 1;
        }
    }
}
