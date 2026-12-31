using System;
using System.Collections;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;

/// A row for each script: how many steps it took and a fingerprint of all it answered. SF_TEXTS=FOLDER keeps the answers.
class Answers : IDisposable
{
    const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static | BindingFlags.FlattenHierarchy;

    readonly StreamWriter rows;
    readonly StringBuilder text = new StringBuilder();

    public Answers(string file)
    {
        rows = new StreamWriter(file) { NewLine = "\n" };
    }

    public void Row(string script, int steps, Action<int> step)
    {
        if (!(Environment.GetEnvironmentVariable("SF_ONLY") ?? "").Split(',').Any(script.StartsWith)) return;
        text.Length = 0;
        Dice.Begin(script);
        for (int i = 0; i < steps; i++)
        {
            text.Append("step ").Append(i).Append('\n');
            step(i);
        }
        string folder = Environment.GetEnvironmentVariable("SF_TEXTS");
        if (!string.IsNullOrEmpty(folder)) File.WriteAllText(Path.Combine(folder, script + ".txt"), text.ToString());
        rows.WriteLine(script + "\t" + steps + "\t" + Fingerprint(text.ToString()).ToString("x16"));
    }

    public void Say(params object[] words) => text.Append(string.Join(" ", words.Select(Text).ToArray())).Append('\n');

    /// What a function gives back, or that it failed.
    public void Ask(object own, string function, params object[] with) => Try(function, () => Say(function, Call(own, function, with)));

    public void Try(string what, Action act)
    {
        try { act(); }
        catch (Exception failed)
        {
            if (Environment.GetEnvironmentVariable("SF_WHY") != null) Console.Error.WriteLine(what + ": " + (failed.InnerException ?? failed));
            Say(what, "fails");
        }
    }

    public static object Call(object own, string function, params object[] with)
    {
        MethodInfo method = ((own as Type) ?? own.GetType()).GetMethods(Any).First(known => known.Name == function && Takes(known, with));
        return method.Invoke(own is Type ? null : own, with);
    }

    static bool Takes(MethodInfo method, object[] with)
    {
        ParameterInfo[] parameters = method.GetParameters();
        return parameters.Length == with.Length && !with.Where((value, i) => value != null && !parameters[i].ParameterType.IsInstanceOfType(value)).Any();
    }

    static FieldInfo Field(object own, string name)
    {
        for (Type type = (own as Type) ?? own.GetType(); type != null; type = type.BaseType)
            if (type.GetField(name, Any | BindingFlags.DeclaredOnly) is FieldInfo field) return field;
        throw new MissingFieldException(name);
    }

    public static T Get<T>(object own, string field) => (T)Field(own, field).GetValue(own is Type ? null : own);

    public static void Set(object own, string field, object value) => Field(own, field).SetValue(own is Type ? null : own, value);

    public static string Text(object value)
    {
        if (value == null) return "nothing";
        if (value is float number) return BitConverter.ToUInt32(BitConverter.GetBytes(number), 0).ToString("x8");
        if (value is bool yes) return yes ? "yes" : "no";
        if (value is byte[] bytes) return "x" + BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant();
        if (value is MapWrapper map) return map.MapType + ":" + Text(map.MapData);
        if (value is SelectableWeapon weapon) return Text(weapon.Index) + " " + weapon.WeaponName + " " + Text(weapon.WeaponObject);
        if (value is UnityEngine.Object thing) return thing.name;
        if (value is IEnumerable list && !(value is string)) return "[" + string.Join(" ", list.Cast<object>().Select(Text).ToArray()) + "]";
        return Convert.ToString(value, CultureInfo.InvariantCulture);
    }

    public static ulong Fingerprint(string text)
    {
        ulong hash = 0xcbf29ce484222325UL;
        foreach (byte own in Encoding.UTF8.GetBytes(text)) hash = unchecked((hash ^ own) * 0x100000001b3UL);
        return hash;
    }

    public void Dispose() => rows.Dispose();
}
