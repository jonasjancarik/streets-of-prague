// Local Windows preview supervisor. Build x64 with the .NET Framework compiler.
// Only inspect the process we started. No global crash settings or network access.
using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

class MonitorGame
{
    const string Current = @"profile\last-run.log";
    const string History = @"profile\diagnostics";
    const int Segment = 4 * 1024 * 1024;
    static readonly object Gate = new object();
    static readonly string Session = DateTime.UtcNow.ToString("yyyyMMdd-HHmmss-fffffff");
    static FileStream log;
    static bool warned;

    [DllImport("user32.dll", SetLastError = true)]
    static extern IntPtr SendMessageTimeout(IntPtr window, uint message, UIntPtr w, IntPtr l,
        uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("dbghelp.dll", SetLastError = true)]
    [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
    static extern bool MiniDumpWriteDump(IntPtr process, uint pid, Microsoft.Win32.SafeHandles.SafeFileHandle file,
        uint options, IntPtr exception, IntPtr streams, IntPtr callback);

    // Restrict retention to our own file names. Never traverse the save directory.
    static void Prune(string suffix, int keep)
    {
        var pattern = new Regex(@"^sop-\d{8}-\d{6}-\d{7}\." + suffix + "$");
        foreach (var f in new DirectoryInfo(History).GetFiles()
                 .Where(f => pattern.IsMatch(f.Name)).OrderByDescending(f => f.Name).Skip(keep))
        {
            try { f.Delete(); }
            catch (Exception e) { Console.Error.WriteLine(e.Message); }
        }
    }

    static void Rotate()
    {
        if (File.Exists(Current))
        {
            string path = Path.Combine(History, "sop-" + DateTime.UtcNow.ToString("yyyyMMdd-HHmmss-fffffff") + ".log");
            // A log viewer or the indexer may still have the previous file
            // open. Never truncate it just to make the restart work.
            for (int attempt = 0; ; ++attempt)
            {
                try { File.Move(Current, path); break; }
                catch (IOException)
                {
                    if (attempt == 10)
                    {
                        Console.Error.WriteLine("Previous log busy. Writing to " + path);
                        log = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.Read);
                        break;
                    }
                    Thread.Sleep(100);
                }
            }
            Prune("log", 16);
        }
        if (log == null)
            log = new FileStream(Current, FileMode.CreateNew, FileAccess.Write, FileShare.Read);
        byte[] header = Encoding.UTF8.GetBytes("# sop session UTC " + Session + "\r\n");
        log.Write(header, 0, header.Length);
        log.Flush();
    }

    static void Write(byte[] bytes, int count)
    {
        lock (Gate)
        {
            try
            {
                if (log.Length + count > Segment)
                {
                    log.Dispose();
                    log = null;
                    Rotate();
                }
                log.Write(bytes, 0, count);
                log.Flush();
            }
            catch (Exception e)
            {
                // Keep draining both pipes even if the disk fills up.
                if (!warned) Console.Error.WriteLine(e.Message);
                warned = true;
            }
        }
    }

    static void Note(string message)
    {
        var bytes = Encoding.UTF8.GetBytes("# " + DateTime.UtcNow.ToString("o") + " " + message + "\r\n");
        Write(bytes, bytes.Length);
    }

    static Thread Drain(Stream input)
    {
        var reader = new Thread(() => {
            var buffer = new byte[16384];
            try
            {
                int n;
                while ((n = input.Read(buffer, 0, buffer.Length)) > 0) Write(buffer, n);
            }
            catch (IOException e) { Note(e.Message); }
        });
        reader.IsBackground = true;
        reader.Start();
        return reader;
    }

    static void Snapshot(Process game)
    {
        // A normal minidump plus thread timing, not the entire city in memory.
        // It can still contain private stack data. Keep it on this machine.
        string path = Path.Combine(History, "sop-" + Session + ".dmp");
        try
        {
            if (new DriveInfo(Path.GetPathRoot(Path.GetFullPath(History))).AvailableFreeSpace < 512L * 1024 * 1024)
            {
                Note("Skipping snapshot due to low disk space");
                return;
            }
            using (var file = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                if (!MiniDumpWriteDump(game.Handle, (uint)game.Id, file.SafeFileHandle, 0x1000,
                        IntPtr.Zero, IntPtr.Zero, IntPtr.Zero))
                {
                    Note("Snapshot failed, Win32 error " + Marshal.GetLastWin32Error());
                }
                else Note("Thread snapshot " + path + " bytes=" + file.Length);
            }
            Prune("dmp", 3);
        }
        catch (Exception e) { Note("Snapshot failed " + e.Message); }
    }

    static void Watch(Process game)
    {
        var clock = Stopwatch.StartNew();
        long next = 0, stalled = -1;
        bool seen = false, captured = false;
        while (!game.WaitForExit(2000))
        {
            try
            {
                game.Refresh();
                IntPtr hwnd = game.MainWindowHandle;
                uint owner;
                bool visible = hwnd != IntPtr.Zero && GetWindowThreadProcessId(hwnd, out owner) != 0 && owner == game.Id;
                seen |= visible;
                UIntPtr ignored;
                bool responsive = visible && SendMessageTimeout(hwnd, 0, UIntPtr.Zero, IntPtr.Zero,
                    2, 1000, out ignored) != IntPtr.Zero;
                long now = clock.ElapsedMilliseconds;
                string state = !visible ? "no-window" : responsive ? "responsive" : "unresponsive";
                if (now >= next || (responsive && stalled >= 0) || (!responsive && stalled < 0))
                {
                    Note(state + " elapsed_ms=" + now + " cpu_ms=" + (long)game.TotalProcessorTime.TotalMilliseconds
                        + " rss_mb=" + game.WorkingSet64 / 1048576 + " threads=" + game.Threads.Count);
                    next = now + 15000;
                }
                if (responsive) stalled = -1;
                else if (stalled < 0) stalled = now;
                else if (!captured && now - stalled >= (seen ? 12000 : 90000))
                {
                    captured = true;
                    Note("Suspected hang " + state + " duration_ms=" + (now - stalled));
                    Snapshot(game);
                }
            }
            catch (Exception e) { if (!game.HasExited) Note("Watch error " + e.Message); }
        }
    }

    // Windows command line quoting, including backslashes before quotes.
    static string Quote(string arg)
    {
        return "\"" + Regex.Replace(arg, @"(\\*)(""|$)", m =>
            new string('\\', 2 * m.Groups[1].Length) + (m.Groups[2].Length == 0 ? "" : "\\\"")) + "\"";
    }

    static int Run(string[] args)
    {
        Directory.CreateDirectory(History);
        Rotate();
        var info = new ProcessStartInfo(Path.GetFullPath("sop-native.exe"), string.Join(" ", args.Select(Quote)));
        info.UseShellExecute = false;
        info.RedirectStandardOutput = info.RedirectStandardError = true;
        info.EnvironmentVariables["RUST_BACKTRACE"] = "full";
        using (var game = Process.Start(info))
        {
            Note("Started sop-native.exe pid=" + game.Id + " RUST_BACKTRACE=full");
            var output = Drain(game.StandardOutput.BaseStream);
            var errors = Drain(game.StandardError.BaseStream);
            Watch(game);
            output.Join(2000);
            errors.Join(2000);
            Note("Exit code " + game.ExitCode + " (0x" + game.ExitCode.ToString("X8") + ")");
            return game.ExitCode;
        }
    }

    static int Main(string[] args)
    {
        try
        {
            Directory.SetCurrentDirectory(AppDomain.CurrentDomain.BaseDirectory);
            Directory.CreateDirectory("profile");
            using (new FileStream(@"profile\monitor.lock", FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None))
                return Run(args);
        }
        catch (Exception e)
        {
            Console.Error.WriteLine("Could not run preview. Check for an open game and a writable profile. " + e.Message);
            if (log != null) Note(e.Message);
            return 1;
        }
        finally { if (log != null) log.Dispose(); }
    }
}
