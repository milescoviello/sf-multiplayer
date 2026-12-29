using System.Reflection;

sealed class Library(Assembly game)
{
    public const BindingFlags All =
        BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;

    public Type Type(string name) => game.GetType("InControl." + name, true);

    public object New(string fullName) => Activator.CreateInstance(game.GetType(fullName, true), true);

    public string[] ProfilesOf(string list) => (string[])Type(list).GetField("Profiles", All).GetValue(null);

    public MethodInfo Method(string type, string name) => Type(type).GetMethod(name, All);

    public object Field(string type, string name, object of) => Type(type).GetField(name, All).GetValue(of);
}

static class Fingerprint
{
    public const ulong Start = 0xcbf29ce484222325UL;

    public static ulong Of(IEnumerable<byte> bytes, ulong from = Start) =>
        bytes.Aggregate(from, (hash, own) => (hash ^ own) * 0x100000001b3UL);
}
