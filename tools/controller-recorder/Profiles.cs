using System.Reflection;
using System.Text;

static class Profiles
{
    public static IEnumerable<string> Record(Library library)
    {
        MethodInfo mapValue = library.Method("InputControlMapping", "MapValue");
        float[] values = [.. Enumerable.Range(-40, 81).Select(step => step / 32f), 0.1f, -0.1f, 1e-8f, -1e-8f, 0.333333f, -0.777777f];
        string[] lists = ["UnityInputDeviceProfileList", "NativeInputDeviceProfileList"];
        foreach (string name in lists.SelectMany(library.ProfilesOf))
        {
            object profile = library.New(name);
            string[] kinds = ["AnalogMappings", "ButtonMappings"];
            var mappings = kinds.SelectMany(kind => ((Array)profile.GetType().GetProperty(kind).GetValue(profile)).Cast<object>());
            var mapped = mappings.SelectMany(mapping => values.Select(value => (float)mapValue.Invoke(mapping, [value])));
            ulong text = Fingerprint.Of(Encoding.UTF8.GetBytes(Text(profile)));
            yield return $"{name}\t{text:x16}\t{Fingerprint.Of(mapped.SelectMany(BitConverter.GetBytes)):x16}";
        }
    }

    static string Text(object value) => value switch
    {
        null => "null",
        string text => "\"" + text.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\t", "\\t") + "\"",
        bool on => on ? "true" : "false",
        float number => "f" + BitConverter.SingleToUInt32Bits(number).ToString("x8"),
        Array list => "[" + string.Join(",", list.Cast<object>().Select(Text)) + "]",
        _ when value is Enum || value.GetType().IsPrimitive => value.ToString(),
        _ => value.GetType().Name + "{" + string.Join(",", Fields(value).Order(StringComparer.Ordinal)) + "}",
    };

    static IEnumerable<string> Fields(object value)
    {
        const BindingFlags Own = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.DeclaredOnly;
        for (Type type = value.GetType(); type != null && type != typeof(object); type = type.BaseType)
            foreach (FieldInfo field in type.GetFields(Own))
                yield return field.Name.Replace("<", "").Replace(">k__BackingField", "") + ":" + Text(field.GetValue(value));
    }
}
