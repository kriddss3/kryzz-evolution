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
    static int Update(string root, string[] args) {
        if (args.Length != 1) {
            Console.WriteLine("Usage: kryzz update   Check stable CLI and desktop together, or select local rollback.");
            return args.Length == 2 && (args[1] == "-h" || args[1] == "--help") ? 0 : 2;
        }
        string stable = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "KryzzStable");
        if (!String.Equals(stable, root, StringComparison.OrdinalIgnoreCase))
            throw new Exception("Use the verified one-line stable installer first. This portable proof cannot update.");
        var assembly = typeof(Launch).Assembly;
        using (var resource = assembly.GetManifestResourceStream("Kryzz.Stable.ps1")) {
            if (resource == null || resource.Length < 1) throw new Exception("Missing embedded stable verifier");
        }
        Console.WriteLine("Kryzz update checks GitHub for a verified CLI and desktop pair. Installation requires YES.");
        Console.Write("Enter to continue or Q to cancel: ");
        string choice = Console.ReadLine();
        if (choice == null || choice.Length != 0) {
            Console.WriteLine("Kryzz update cancelled.");
            return 0;
        }
        const string script =
            "$ErrorActionPreference='Stop';" +
            "$assembly=[Reflection.Assembly]::LoadFile($env:KRYZZ_UPDATE_ASSEMBLY);" +
            "$stream=$assembly.GetManifestResourceStream('Kryzz.Stable.ps1');" +
            "$reader=[IO.StreamReader]::new($stream,[Text.Encoding]::ASCII);" +
            "try{$program=$reader.ReadToEnd()}finally{$reader.Dispose()};" +
            "Remove-Item Env:KRYZZ_UPDATE_ASSEMBLY;" +
            "& ([scriptblock]::Create($program))";
        var psi = new ProcessStartInfo {
            FileName = Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe"),
            UseShellExecute = false,
            Arguments = "-NoProfile -NoLogo -Command " + Quote(script)
        };
        psi.EnvironmentVariables["KRYZZ_UPDATE_ASSEMBLY"] = assembly.Location;
        using (var p = Process.Start(psi)) {
            p.WaitForExit();
            return p.ExitCode;
        }
    }
    static int Main(string[] args) {
        try {
            string root = Path.GetDirectoryName(AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\'));
            if (args.Length > 0 && args[0] == "update") return Update(root, args);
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
