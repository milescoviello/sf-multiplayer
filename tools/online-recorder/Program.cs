using System;
using System.IO;
using System.Linq;

static class Program
{
    static int Main(string[] arguments)
    {
        if (arguments.Length == 0)
        {
            Console.Error.WriteLine("usage: OnlineRecorder FILE.tsv...\nRuns the steps in the second column of each row in the game's own code and writes the answers into the third.");
            return 2;
        }
        Objects.InWords = Match.Text;
        Objects.Begin();
        Objects.BeginTheFigures();
        Objects.BeginTheThings();
        Steam.Begin();
        Others.Begin();
        Network.Begin();
        foreach (string file in arguments)
        {
            bool isOnSockets = Path.GetFileName(file).StartsWith("sockets");
            string[] rows = File.ReadAllLines(file).Select(row => Record(row, isOnSockets)).ToArray();
            File.WriteAllText(file, string.Join("\n", rows) + "\n");
        }
        Environment.Exit(0);
        return 0;
    }

    public static void Explain(string where, Exception failed)
    {
        if (Environment.GetEnvironmentVariable("SF_WHY") != null) Console.Error.WriteLine(where + ": " + failed);
    }

    static string Record(string row, bool isOnSockets)
    {
        string[] cells = row.Split('\t');
        return string.Join("\t", new[] { cells[0], cells[1], new Match(isOnSockets).Play(cells[1]) });
    }
}
