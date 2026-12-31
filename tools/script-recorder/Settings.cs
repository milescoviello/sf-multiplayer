using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using UnityEngine;

/// What the engine keeps, writes and draws for the scripts.
static class Settings
{
    static readonly Dictionary<string, object> Preferences = new Dictionary<string, object>();
    static readonly Dictionary<string, object> Written = new Dictionary<string, object>();
    static readonly uint[] Generator = new uint[4];

    public static readonly HashSet<KeyCode> WentDown = new HashSet<KeyCode>();

    delegate byte AskKey(int code);
    delegate byte Keep(IntPtr name, int value);
    delegate byte KeepText(IntPtr name, IntPtr value);
    delegate int Kept(IntPtr name, int otherwise);
    delegate IntPtr KeptText(IntPtr name, IntPtr otherwise);
    delegate byte Knows(IntPtr name);
    delegate void Forget(IntPtr name);
    delegate void ForgetAll();
    delegate IntPtr WriteDown(IntPtr own, byte pretty);
    delegate IntPtr ReadBack(IntPtr text, IntPtr type);
    delegate int Range(int from, int to);
    delegate float Between(float from, float to);
    delegate int Number();
    delegate byte Flag();
    delegate float Share();
    delegate void Line(IntPtr from, IntPtr to, IntPtr color, float seconds, byte tested);

    public static int Frame = 1;

    public static bool IsPlaying = true;

    public static void Begin()
    {
        Engine.On("Input::GetKeyDownInt", new AskKey(code => (byte)(WentDown.Contains((KeyCode)code) ? 1 : 0)));
        Engine.On("PlayerPrefs::TrySetInt", new Keep((name, value) => Set(name, value)));
        Engine.On("PlayerPrefs::TrySetSetString", new KeepText((name, value) => Set(name, Engine.At(value))));
        Engine.On("PlayerPrefs::GetInt", new Kept((name, otherwise) => Preferences.TryGetValue(Text(name), out object kept) ? (int)kept : otherwise));
        Engine.On("PlayerPrefs::GetString", new KeptText((name, otherwise) => Preferences.TryGetValue(Text(name), out object kept) ? Engine.Address(kept) : otherwise));
        Engine.On("PlayerPrefs::HasKey", new Knows(name => (byte)(Preferences.ContainsKey(Text(name)) ? 1 : 0)));
        Engine.On("PlayerPrefs::DeleteAll", new ForgetAll(() => Preferences.Clear()));
        Engine.On("PlayerPrefs::DeleteKey", new Forget(name => Preferences.Remove(Text(name))));
        Engine.On("JsonUtility::ToJson", new WriteDown((own, pretty) => Engine.Address(Write(Engine.At(own)))));
        Engine.On("JsonUtility::FromJson", new ReadBack((text, type) => Engine.Address(Copy(Written[Text(text)]))));
        Engine.On("Random::RandomRangeInt", new Range(Draw));
        Engine.On("Random::Range", new Between(Draw));
        Engine.On("Time::get_frameCount", new Number(() => Frame));
        Engine.On("Random::get_value", new Share(() => (Next() & 0x7fffff) * 1.1920930376163597e-07f));
        Engine.On("Application::get_isPlaying", new Flag(() => (byte)(IsPlaying ? 1 : 0)));
        Engine.On("Debug::INTERNAL_CALL_DrawLine", new Line((from, to, color, seconds, tested) => { }));
    }

    public static void Clear(int seed)
    {
        WentDown.Clear();
        Frame = 1;
        Preferences.Clear();
        Written.Clear();
        Sow(seed);
    }

    public static void Sow(int seed)
    {
        Generator[0] = (uint)seed;
        for (int i = 1; i < 4; i++) Generator[i] = unchecked(Generator[i - 1] * 1812433253u + 1);
    }

    public static object Preference(string name) => Preferences.TryGetValue(name, out object kept) ? kept : null;

    static string Text(IntPtr own) => (string)Engine.At(own);

    static byte Set(IntPtr name, object value)
    {
        Preferences[Text(name)] = value;
        return 1;
    }

    static uint Next()
    {
        uint t = Generator[0] ^ Generator[0] << 11;
        for (int i = 0; i < 3; i++) Generator[i] = Generator[i + 1];
        return Generator[3] = Generator[3] ^ Generator[3] >> 19 ^ t ^ t >> 8;
    }

    static int Draw(int from, int to)
    {
        uint drawn = Next();
        return from == to ? from : from + (int)(drawn % (uint)(to - from));
    }

    /// The engine calculates in 32 bits, the runtime of the scripts in 64, and only what it stores is rounded.
    static float Draw(float from, float to)
    {
        const float OneOverAllOfThem = 1.1920930376163597e-07f;
        var rounded = new float[4];
        rounded[0] = (Next() & 0x7fffff) * OneOverAllOfThem;
        rounded[1] = 1f - rounded[0];
        rounded[2] = rounded[1] * to;
        rounded[3] = rounded[0] * from;
        return rounded[2] + rounded[3];
    }

    static string Write(object own)
    {
        string text = Json(own, own.GetType());
        Written[text] = Copy(own);
        return text;
    }

    static object Copy(object own)
    {
        if (own == null || own is string || own.GetType().IsPrimitive) return own;
        if (own is Array list)
        {
            Array copies = Array.CreateInstance(own.GetType().GetElementType(), list.Length);
            for (int i = 0; i < list.Length; i++) copies.SetValue(Copy(list.GetValue(i)), i);
            return copies;
        }
        object copy = Activator.CreateInstance(own.GetType());
        foreach (FieldInfo field in own.GetType().GetFields()) field.SetValue(copy, Copy(field.GetValue(own)));
        return copy;
    }

    static string Json(object value, Type type)
    {
        if (type == typeof(bool)) return (bool)value ? "true" : "false";
        if (type == typeof(string)) return "\"" + ((string)value ?? "").Replace("\\", "\\\\").Replace("\"", "\\\"") + "\"";
        if (type.IsArray) return "[" + string.Join(",", ((IEnumerable)value ?? new object[0]).Cast<object>().Select(item => Json(item, type.GetElementType())).ToArray()) + "]";
        if (type.IsPrimitive) return Convert.ToString(value);
        value = value ?? Activator.CreateInstance(type);
        return "{" + string.Join(",", type.GetFields().Select(field => "\"" + field.Name + "\":" + Json(field.GetValue(value), field.FieldType)).ToArray()) + "}";
    }
}
