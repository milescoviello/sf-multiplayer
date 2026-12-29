using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using InControl;

static class Profiles
{
    public static void Record(Recording recording)
    {
        var values = Enumerable.Range(-40, 81).Select(step => step / 32f).ToList();
        values.AddRange(new[] { 0.1f, -0.1f, 1e-8f, -1e-8f, 0.333333f, -0.777777f });
        foreach (string name in UnityInputDeviceProfileList.Profiles.Concat(NativeInputDeviceProfileList.Profiles))
        {
            var profile = (InputDeviceProfile)New(name);
            string fields = recording.Add(Text(profile)).End();
            foreach (InputControlMapping mapping in profile.AnalogMappings.Concat(profile.ButtonMappings))
                values.ForEach(value => recording.Add(mapping.MapValue(value)));
            recording.Row(name, fields, recording.End());
        }
    }

    public static object New(string name) => Activator.CreateInstance(typeof(InputManager).Assembly.GetType(name));

    static string Text(object value)
    {
        if (value == null)
            return "null";
        if (value is string text)
            return "\"" + text.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\t", "\\t") + "\"";
        if (value is bool on)
            return on ? "true" : "false";
        if (value is float number)
            return "f" + Recording.Bits(number);
        if (value is Array list)
            return "[" + string.Join(",", list.Cast<object>().Select(Text).ToArray()) + "]";
        if (value is Enum || value.GetType().IsPrimitive)
            return value.ToString();
        return value.GetType().Name + "{" + string.Join(",", Fields(value).OrderBy(field => field, StringComparer.Ordinal).ToArray()) + "}";
    }

    static IEnumerable<string> Fields(object value)
    {
        const BindingFlags Own = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.DeclaredOnly;
        for (Type type = value.GetType(); type != null && type != typeof(object); type = type.BaseType)
            foreach (FieldInfo field in type.GetFields(Own))
                yield return field.Name.Replace("<", "").Replace(">k__BackingField", "") + ":" + Text(field.GetValue(value));
    }
}
