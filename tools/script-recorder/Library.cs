#pragma warning disable 618
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using InControl;
using Microsoft.Win32;
using UnityEngine;

/// The small parts of the controller library: helpers, texts, sources of input, singletons and consoles that are never there.
static class Library
{
    class Lonely : SingletonMonoBehavior<Lonely, MonoBehaviour> { }

    class Needy : SingletonMonoBehavior<Needy, InControlManager> { }

    [SingletonPrefab("a prefab")]
    class Ready : SingletonMonoBehavior<Ready, MonoBehaviour> { }

    static readonly InputControlType[] Controls = ((InputControlType[])Enum.GetValues(typeof(InputControlType))).Where(own => own != InputControlType.Count).ToArray();
    static readonly HashSet<string> Pressed = new HashSet<string>();
    static readonly Dictionary<string, float> Axes = new Dictionary<string, float>();
    static readonly float[] Turned = { 0f, 0f, 0f, 1f };
    static readonly string[] Windows = new string[3];
    static readonly List<string> Told = new List<string>();
    static string[] joysticks = new string[0];
    static Answers told;
    static bool hasThePrefab, prefabIsWhole;

    delegate byte IsPressed(IntPtr name);
    delegate float GiveAxis(IntPtr name);
    delegate void Turn(int index, IntPtr to);
    delegate int Number();
    delegate IntPtr Give();

    public static bool IsKeyPressed(string name) => Pressed.Contains(name);

    public static float Axis(string name) => Axes.TryGetValue(name, out float value) ? value : 0f;

    public static string[] Joysticks => joysticks;

    public static void PlugIn(string[] names)
    {
        joysticks = names;
        Pressed.Clear();
        Axes.Clear();
    }

    public static void MoveTheMouse(float x, float y)
    {
        Axes["mouse x"] = x;
        Axes["mouse y"] = y;
    }

    public static void PressSomething()
    {
        if (joysticks.Length == 0) return;
        string button = "joystick " + (1 + Dice.Roll(3)) + " button " + Dice.Roll(5);
        if (!Pressed.Remove(button)) Pressed.Add(button);
        Axes["joystick " + (1 + Dice.Roll(3)) + " analog " + Dice.Roll(5)] = Dice.Of(0f, 1f, -1f, 0.6f);
    }

    public static void Begin()
    {
        Engine.On("Gyroscope::INTERNAL_CALL_attitude_Internal", new Turn((index, to) => Marshal.Copy(Turned, 0, to, 4)));
        Engine.On("Input::mainGyroIndex_Internal", new Number(() => 0));
        Engine.On("SystemInfo::get_operatingSystem", new Give(() => Engine.Address("An OS")));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action<string> before = Objects.Tell;
        Objects.Tell = text => Told.Add(text);
        answers.Row("InControl.Numbers", 3000, _ => Write());
        answers.Row("InControl.Utility", 400, _ => Help());
        answers.Row("InControl.Names", 600, _ => Name());
        answers.Row("InControl.Sources", 400, _ => Read());
        answers.Row("InControl.Controls", 200, _ => Hold());
        answers.Row("InControl.CodeWriter", 300, i => { if (i == 0) TellTheSpaces(); WriteCode(); });
        answers.Row("InControl.ThreadSafeQueue", 100, _ => Queue());
        answers.Row("InControl.Consoles", 1, _ => Consoles());
        answers.Row("InControl.Files", 60, _ => Files());
        answers.Row("InControl.Debugger", 60, _ => Debugger());
        Action[] undo = { Engine.Instead(typeof(Utility), new Func<string, string, string>(HKLM_GetString).Method), Engine.Instead(typeof(Utility), new Func<int>(Natives.GetSystemBuildNumber).Method) };
        answers.Row("InControl.WindowsVersion", 40, _ => NameTheSystem());
        foreach (Action one in undo) one();
        bool wasLogging = UnityEngine.Debug.logger.logEnabled;
        UnityEngine.Debug.logger.logEnabled = true;
        answers.Row("InControl.Singletons", 400, _ => BeAlone());
        UnityEngine.Debug.logger.logEnabled = wasLogging;
        Objects.Tell = before;
    }

    static void NameTheSystem()
    {
        Windows[0] = Dice.Of(null, "", "Windows 10 Pro", "Windows 7");
        Windows[1] = Dice.Of(null, "", "Service Pack 1");
        told.Say(Utility.GetWindowsVersion());
    }

    public static GameObject Prefab()
    {
        if (!hasThePrefab) return null;
        GameObject own = Objects.New("in the file");
        if (prefabIsWhole) Objects.Part(own, typeof(Ready));
        Objects.Shelve(own);
        return own;
    }

    static string HKLM_GetString(string path, string key) => Windows[key == "ProductName" ? 0 : 1];

    static float Any()
    {
        switch (Dice.Roll(6))
        {
            case 0: return Dice.Of(0f, -0f, 1f, -1f, float.NaN, float.PositiveInfinity, float.NegativeInfinity, 0.05f, 0.95f, 1.25f, 2.675f, 999999.9f, 9999999f, 1e-5f);
            case 1: return (Dice.Roll(4001) - 2000) / 100f;
            case 2: return (Dice.Roll(2001) - 1000) / 1000f;
            case 3: return Dice.Roll(2000000) / 7f;
            case 4: return (Dice.Roll(2001) - 1000) / 7e6f;
            default: return BitConverter.ToSingle(BitConverter.GetBytes(Dice.Roll(int.MaxValue) ^ (Dice.Chance() ? int.MinValue : 0)), 0);
        }
    }

    static void Write()
    {
        float own = Any();
        told.Say(Touching.Text(own), own.ToString(), own.ToString("F1"), own.ToString("0.00"));
    }

    static void Help()
    {
        float a = Any(), b = Any(), c = Any(), d = Dice.Of(1f, 0f, 0.5f, 0.05f, 1f / 60f), e = Dice.Of(1f, 0.99999999f, 0f, 0.3f);
        told.Say(Touching.Text(Utility.ApplySmoothing(a, b, d, e), Utility.Min(a, b), Utility.Max(a, b), Utility.Min(a, b, c, d), Utility.Max(a, b, c, d)));
        var one = new Vector2(Dice.Of(0f, 1e-8f, 2e-7f), 1f);
        told.Say(Utility.Approximately(one, new Vector2(0f, Dice.Of(1f, 0.99999994f, 1.1f))));
        int size = Dice.Of(Dice.Roll(5), Dice.Roll(3000), 1 << Dice.Roll(31), -Dice.Roll(9), int.MaxValue);
        told.Say(Utility.NextPowerOfTwo(size), Answers.Call(new NativeInputDeviceManagerOnly().Own, "NextPowerOfTwo", unchecked((uint)size)));
        int[] all = Dice.Some(1, 5, i => 1 + i), other = (int[])all.Clone();
        int room = Dice.Roll(12);
        Utility.ArrayResize(ref all, room);
        Utility.ArrayExpand(ref other, room);
        told.Say(all, other);
        IntPtr numbers = Marshal.AllocHGlobal(64);
        Marshal.Copy(new[] { size, room, -1, 7 }, 0, numbers, 4);
        var into = new uint[6];
        Answers.Call(typeof(MarshalUtility), "Copy", numbers, into, 1 + Dice.Roll(4));
        Marshal.FreeHGlobal(numbers);
        told.Say(into);
        told.Say(Answers.Call(typeof(Utility), "PluginFileExtension"), Answers.Call(typeof(Utility), "get_Is32Bit"), Answers.Call(typeof(Utility), "get_Is64Bit"));
    }

    class NativeInputDeviceManagerOnly
    {
        public readonly object Own = System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(NativeInputDeviceManager));
    }

    static KeyCombo ACombo()
    {
        var own = new KeyCombo(Dice.Some(0, 8, _ => (Key)(1 + Dice.Roll(110))));
        for (int i = Dice.Roll(4); i > 0; i--) own.AddExclude((Key)(1 + Dice.Roll(12)));
        return own;
    }

    static void Name()
    {
        KeyCombo combo = ACombo();
        told.Say(combo.GetHashCode(), combo.IncludeCount, combo.ExcludeCount, Enumerable.Range(0, combo.IncludeCount).Select(i => (int)combo.GetInclude(i)).ToArray(), Enumerable.Range(0, combo.ExcludeCount).Select(i => (int)combo.GetExclude(i)).ToArray());
        var unknown = new UnknownDeviceControl((InputControlType)((Dice.Chance() ? 400 : 500) + Dice.Roll(20)), (InputRangeType)Dice.Roll(10));
        told.Say(unknown.GetHashCode(), unknown.Index, unknown.ToString());
        InputControlType control = Dice.Of(Controls);
        var mouse = (Mouse)Dice.Roll(16);
        told.Say(new DeviceBindingSource(control).GetHashCode(), new KeyBindingSource(combo).GetHashCode(), new MouseBindingSource(mouse).GetHashCode(), new UnknownDeviceBindingSource(unknown).GetHashCode());
        var version = new VersionInfo(Dice.Roll(9), Dice.Roll(20), Dice.Roll(40), Dice.Of(0, 0, 8995, Dice.Roll(100)));
        told.Say(version.GetHashCode(), version.ToString(), version.ToShortString());
        told.Say(VersionInfo.InControlVersion(), Answers.Call(typeof(VersionInfo), "UnityVersion"));
        string name = Dice.Of(control.ToString(), " " + control + " ", ((int)control).ToString(), control + ", " + Dice.Of(Controls), "leftstickup", "", "Nothing", control + "x", " 7 ", "7,8", "+7", "-7", "0x7");
        told.Try("the control of " + name, () => told.Say(InputDevice.GetInputControlTypeByName(name)));
        var guid = new Guid(Dice.Roll(int.MaxValue), (short)Dice.Roll(30000), (short)Dice.Roll(30000), 1, 2, 3, 4, 5, 6, 7, (byte)Dice.Roll(256));
        told.Say(guid);
        var range = new InputRange((InputRangeType)Dice.Roll(10));
        float value = Any();
        told.Say(range.Includes(value), range.Excludes(value));
    }

    static void Read()
    {
        Pressed.Clear();
        Axes.Clear();
        PauseMenu.Keys.Clear();
        KeyCode[] keys = { KeyCode.W, KeyCode.LeftShift, KeyCode.Return };
        foreach (KeyCode key in keys) if (Dice.Chance()) PauseMenu.Keys.Add((int)key);
        int button = Dice.Roll(3);
        for (int i = 0; i < 3; i++) if (Dice.Chance()) PauseMenu.Keys.Add(-1 - i);
        string axis = Dice.Of("x", "y", "z");
        Axes["mouse " + axis] = Dice.Of(0f, 1e-8f, 0.3f, -2f);
        Type custom = typeof(CustomInputDeviceProfile);
        var sources = new InputControlSource[]
        {
            new UnityKeyCodeAxisSource(keys[0], keys[1]), new UnityKeyCodeComboSource(keys[0], keys[1]), new UnityKeyCodeSource(keys[1], keys[2]),
            new UnityMouseButtonSource(button), new UnityMouseAxisSource(axis),
            (InputControlSource)Answers.Call(custom, "KeyCodeButton", new object[] { keys }), (InputControlSource)Answers.Call(custom, "KeyCodeComboButton", new object[] { keys }),
            Answers.Get<InputControlSource>(custom, "MouseButton1"), Answers.Get<InputControlSource>(custom, "MouseYAxis"),
        };
        told.Say((object)sources.Select(own => Touching.Text(own.GetValue(null)) + (own.GetState(null) ? " yes" : " no")).ToArray());
        TurnTheGyro();
        var x = new UnityGyroAxisSource(UnityGyroAxisSource.GyroAxis.X);
        if (Dice.Chance()) TurnTheGyro();
        var y = new UnityGyroAxisSource(UnityGyroAxisSource.GyroAxis.Y);
        TurnTheGyro();
        told.Say(Touching.Text(x.GetValue(null), y.GetValue(null)), x.GetState(null), y.GetState(null));
        var profile = new CustomInputDeviceProfile();
        told.Say(profile.Name, profile.Meta, profile.IncludePlatforms, Touching.Text(profile.Sensitivity, profile.LowerDeadZone, profile.UpperDeadZone), profile.IsJoystick, profile.HasJoystickName("a"), profile.HasLastResortRegex("a"), profile.HasJoystickOrRegexName("a"), profile.AnalogCount, profile.ButtonCount, profile.IsNotJoystick);
    }

    static void TurnTheGyro()
    {
        for (int i = 0; i < 4; i++) Turned[i] = (Dice.Roll(201) - 100) / 100f;
    }

    static void Hold()
    {
        var state = new InputControlState();
        state.Set(Dice.Of(0f, 1e-8f, -0.2f, 1f));
        told.Say(state.State, Touching.Text(state.Value, state.RawValue));
        InputControl left = AControl(), right = AControl(), own = new InputControl("both", InputControlType.LeftStickX, Dice.Chance());
        for (ulong tick = 1; tick < 5; tick++)
        {
            foreach (InputControl side in new[] { left, right }) side.CommitWithValue(Dice.Of(0f, 0.1f, 0.4f, -0.7f, 1f), tick, 0f);
            Answers.Call(own, "CommitWithSides", left, right, tick, 0f);
            told.Say(own.Passive, own.Raw, Touching.Text(own.LowerDeadZone, own.UpperDeadZone, own.RawValue, own.Value), own.State, own.HasChanged);
        }
        object about = Dice.Of<object>("something", 7, null);
        var set = new Natives.Own { UserData = about };
        set.Action.UserData = set.Move.UserData = set.Lean.UserData = about;
        foreach (string name in new[] { "submit", "nobody" })
        {
            told.Say(set.GetPlayerActionByName(name) == null);
            told.Try(name, () => told.Say(set[name].Name));
        }
        var failure = new InControlException("outside", new InControlException("inside"));
        told.Say(failure.Message, failure.InnerException.Message, failure.InnerException.InnerException == null);
        told.Say(set.UserData, set.Action.UserData, set.Move.UserData, set.Lean.UserData);
    }

    static InputControl AControl() => new InputControl("side", Dice.Of(InputControlType.LeftStickLeft, InputControlType.Action1), Dice.Chance())
    {
        LowerDeadZone = Dice.Of(0f, 0.2f, 0.3f), UpperDeadZone = Dice.Of(1f, 0.9f, 0.6f), Raw = Dice.Chance(4),
    };

    static void TellTheSpaces()
    {
        char[] all = Enumerable.Range(0, 0x10000).Where(own => own < 0xd800 || own > 0xdfff).Select(own => (char)own).ToArray();
        told.Say(all.Where(char.IsWhiteSpace).Select(own => (int)own));
        told.Say(all.Where(own => own.ToString().Trim() == "").Select(own => (int)own));
    }

    static void WriteCode()
    {
        Type type = typeof(InputManager).Assembly.GetType("InControl.Internal.CodeWriter");
        object own = Activator.CreateInstance(type, true);
        string[] codes = { "", " ", "a", "a\nb", " a \r\n\r\nb \n", "\n", "\r\n", "\r", "a\rb", "\tif (x)\n{\n\n}\n", "\u00a0", "\u200b", " \u2028x\u3000 ", "\u0085y\u180e" };
        int indent = 0;
        for (int i = 0; i < 12; i++)
        {
            string code = Dice.Of(codes);
            switch (Dice.Roll(8))
            {
                case 0: Answers.Call(own, "IncreaseIndent"); indent++; break;
                case 1: if (indent > 0) { Answers.Call(own, "DecreaseIndent"); indent--; } break;
                case 2: Answers.Call(own, "Append", code); break;
                case 3: Answers.Call(own, "Append", Dice.Chance(), code); break;
                case 4: Answers.Call(own, "AppendLine", code); break;
                case 5: Answers.Call(own, "AppendLine", Dice.Roll(3)); break;
                case 6: Answers.Call(own, "AppendFormat", "{0} = {1};\n", new object[] { "a", i }); break;
                default: Answers.Call(own, "AppendLineFormat", "{0} = {1};", new object[] { "b", i }); break;
            }
        }
        told.Say(own.ToString());
    }

    static void Queue()
    {
        Type type = typeof(InputManager).Assembly.GetType("InControl.ThreadSafeQueue`1").MakeGenericType(typeof(int));
        object own = Dice.Chance() ? Activator.CreateInstance(type) : Activator.CreateInstance(type, 1 + Dice.Roll(4));
        MethodInfo tries = type.GetMethods().First(method => method.Name == "Dequeue" && method.GetParameters().Length == 1 && method.GetParameters()[0].IsOut);
        MethodInfo takesAll = type.GetMethods().First(method => method.Name == "Dequeue" && method.GetParameters().Length == 1 && !method.GetParameters()[0].IsOut);
        for (int i = 0; i < 30; i++)
        {
            switch (Dice.Roll(6))
            {
                case 0:
                    object[] found = { 0 };
                    told.Say(tries.Invoke(own, found), found[0]);
                    break;
                case 1: told.Say(Answers.Call(own, "Dequeue")); break;
                case 2:
                    if (!Dice.Chance(3)) break;
                    IList<int> all = new List<int> { -1 };
                    told.Say(takesAll.Invoke(own, new object[] { all }), all);
                    break;
                default: Answers.Call(own, "Enqueue", i); break;
            }
        }
    }

    static void Consoles()
    {
        Touching.BeginTheLibrary();
        var xbox = new XboxOneInputDeviceManager();
        var ouya = new OuyaEverywhereDeviceManager();
        xbox.Update(1UL, 0f);
        ouya.Update(1UL, 0f);
        foreach (InputDevice own in Answers.Get<List<InputDevice>>(xbox, "devices").Concat(Answers.Get<List<InputDevice>>(ouya, "devices")))
        {
            told.Say(own.Name, own.Meta, own.SortOrder, own.DeviceClass, own.DeviceStyle, own.IsAttached);
            foreach (InputControl control in own.Controls) told.Say(control.Target, own.GetControlByName(control.Target.ToString()).Handle, Touching.Text(control.LowerDeadZone, control.UpperDeadZone));
            if (own is XboxOneInputDevice one)
                told.Say(one.IsConnected, one.ControllerId, Answers.Call(one, "get_JoystickId"), Enumerable.Range(0, 16).Select(i => Answers.Call(one, "AnalogAxisNameForId", (uint)i) ?? "nothing").ToArray());
            if (own is OuyaEverywhereDevice other) told.Say(other.IsConnected, other.DeviceIndex);
        }
        told.Say(Answers.Call(typeof(XboxOneInputDeviceManager), "Enable"), InputManager.Devices.Count);
    }

    static void Files()
    {
        string path = Path.GetTempFileName();
        string text = string.Join(Dice.Of("", "\n", "\r\n"), Dice.Some(0, 4, _ => Dice.Of("a line", "", "å 画", "\ud83d\ude00")));
        Utility.WriteToFile(path, text);
        told.Say(File.ReadAllBytes(path));
        byte[][] others = { new byte[] { 0xef, 0xbb, 0xbf, 65 }, new byte[] { 0xff, 0xfe, 65, 0, 0x3b, 0x75 }, new byte[] { 0xfe, 0xff, 0, 65, 0x75, 0x3b }, new byte[] { 65, 0xff, 66 }, new byte[0], File.ReadAllBytes(path) };
        File.WriteAllBytes(path, Dice.Of(others));
        told.Say(System.Text.Encoding.UTF8.GetBytes(Utility.ReadFromFile(path)));
        File.Delete(path);
        const string Version = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
        told.Say(Answers.Call(typeof(Utility), "HKLM_GetString", "SOFTWARE\\There is no such key", "ProductName") == (object)"", Answers.Call(typeof(Utility), "HKLM_GetString", Version, "There is no such value") == null, Registry.LocalMachine.OpenSubKey(Version).GetValue("ProductName").Equals(Answers.Call(typeof(Utility), "HKLM_GetString", Version, "ProductName")));
    }

    static void Debugger()
    {
        joysticks = Dice.Some(0, 3, _ => Dice.Of("Pad", "", "Stick \"7\""));
        Pressed.Clear();
        Axes.Clear();
        for (int i = 0; i < 12; i++) Pressed.Add("joystick " + (1 + Dice.Roll(3)) + " button " + Dice.Roll(20));
        for (int i = 0; i < 12; i++) Axes["joystick " + (1 + Dice.Roll(3)) + " analog " + Dice.Roll(20)] = Any();
        Drawing.ScreenWidth = Dice.Of(640, 1281);
        Answers.Call(Objects.New<TestInputManager>("screen"), "DrawUnityInputDebugger");
        joysticks = new string[0];
        Pressed.Clear();
        Axes.Clear();
    }

    static void BeAlone()
    {
        Levels.Start();
        Objects.Logs = true;
        Told.Clear();
        switch (Dice.Roll(3))
        {
            case 0: BeAlone<Lonely, MonoBehaviour>(); break;
            case 1: BeAlone<Needy, InControlManager>(); break;
            default: BeAlone<Ready, MonoBehaviour>(); break;
        }
    }

    static void BeAlone<T, P>() where T : SingletonMonoBehavior<T, P> where P : MonoBehaviour
    {
        Type one = typeof(SingletonMonoBehavior<T, P>);
        Answers.Set(one, "hasInstance", false);
        Answers.Set(one, "instance", null);
        hasThePrefab = !Dice.Chance(3);
        prefabIsWhole = Dice.Chance();
        var all = new List<T>();
        for (int i = 0; i < 10; i++)
        {
            Told.Clear();
            switch (Dice.Roll(7))
            {
                case 0: all.Add(Objects.New<T>("own " + i)); break;
                case 1:
                    if (Dice.Chance()) Objects.New<InControlManager>("the manager");
                    break;
                case 2: told.Try("one", () => told.Say("one", NameOf(SingletonMonoBehavior<T, P>.Instance))); break;
                case 3:
                    if (all.Count > 0) told.Ask(all[Dice.Roll(all.Count)], "EnforceSingleton");
                    break;
                case 4:
                    if (all.Count > 0) told.Ask(all[Dice.Roll(all.Count)], "EnforceSingletonComponent");
                    break;
                case 5:
                    if (all.Count > 0) Objects.Send(all[Dice.Roll(all.Count)], "OnDestroy");
                    break;
            }
            all.RemoveAll(own => own == null);
            told.Say(Told, Objects.Every<T>().Select(own => own.gameObject.name).ToArray());
        }
    }

    static string NameOf(MonoBehaviour own) => own == null ? "nothing" : own.gameObject.name;
}
