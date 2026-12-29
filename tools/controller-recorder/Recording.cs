using System;
using System.IO;
using System.Reflection;
using System.Text;

/// Writes a fingerprint for each part of a recording, and with SF_TEXTS=FOLDER the text it is of.
class Recording : IDisposable
{
    public const BindingFlags All =
        BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;

    readonly StreamWriter rows;
    readonly StreamWriter texts;
    readonly StringBuilder part = new StringBuilder();

    public Recording(string folder, string name)
    {
        rows = new StreamWriter(Path.Combine(folder, name));
        string textFolder = Environment.GetEnvironmentVariable("SF_TEXTS");
        if (!string.IsNullOrEmpty(textFolder))
            texts = new StreamWriter(Path.Combine(textFolder, name));
        rows.NewLine = "\n";
    }

    public Recording Add(string text)
    {
        part.Append(text);
        return this;
    }

    public Recording Add(float value) => Add(Bits(value));

    public string End()
    {
        string text = part.ToString();
        part.Length = 0;
        texts?.WriteLine(text);
        ulong hash = 0xcbf29ce484222325UL;
        foreach (byte own in Encoding.UTF8.GetBytes(text))
            hash = unchecked((hash ^ own) * 0x100000001b3UL);
        return hash.ToString("x16");
    }

    public void Row(params object[] cells) =>
        rows.WriteLine(string.Join("\t", Array.ConvertAll(cells, cell => cell.ToString())));

    public static string Bits(float value) => BitConverter.ToUInt32(BitConverter.GetBytes(value), 0).ToString("x8");

    public void Dispose()
    {
        rows.Dispose();
        texts?.Dispose();
    }
}
