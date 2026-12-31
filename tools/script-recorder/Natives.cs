using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using InControl;
using UnityEngine;
using UnityEngine.SceneManagement;

/// The manager component of the controller library with controllers that its native library finds: they come and go, are known or
/// not, shake and shine, and the screen the library has for tests shows them.
class Natives
{
    class Pad
    {
        public uint Handle;
        public NativeDeviceInfo Info;
        public short[] State;
    }

    class OwnPad : UnityInputDeviceProfile
    {
        public OwnPad()
        {
            Name = "Own stick";
            Meta = "Made for this";
            JoystickNames = new[] { "Own Stick" };
            LastResortRegex = "some pad";
            ButtonMappings = new[] { new InputControlMapping { Handle = "Fire", Target = InputControlType.Action1, Source = Button0 }, new InputControlMapping { Handle = "Pull", Target = InputControlType.Action2, Source = new UnityAnalogSource(3) } };
        }
    }

    class OwnNative : NativeInputDeviceProfile
    {
        public OwnNative()
        {
            Name = "Own native";
            Meta = "Made for this too";
            Matchers = new[] { new NativeInputDeviceMatcher { VendorID = 0x1234, VersionNumber = 0x114 } };
            ButtonMappings = new[] { new InputControlMapping { Handle = "Fire", Target = InputControlType.Action1, Source = Button(0) }, new InputControlMapping { Handle = "Pull", Target = InputControlType.Action2, Source = Analog(1) } };
        }
    }

    public class Own : PlayerActionSet
    {
        public readonly PlayerAction Action, Submit, Cancel;
        public readonly PlayerOneAxisAction Lean;
        public readonly PlayerTwoAxisAction Move;

        public Own()
        {
            Action = CreatePlayerAction("act");
            PlayerAction[] all = new[] { "submit", "cancel", "left", "right", "down", "up" }.Select(name => CreatePlayerAction(name)).ToArray();
            foreach (PlayerAction one in all) one.AddDefaultBinding(Dice.Of(Kinds));
            Submit = all[0];
            Cancel = all[1];
            Lean = CreateOneAxisPlayerAction(all[2], all[3]);
            Move = CreateTwoAxisPlayerAction(all[2], all[3], all[4], all[5]);
            ListenOptions.IncludeUnknownControllers = true;
            Action<string, BindingSourceType> tell = (who, type) => Calls.Add(who + " by " + type);
            OnLastInputTypeChanged += type => tell("set", type);
            Submit.OnLastInputTypeChanged += type => tell("submit", type);
            Lean.OnLastInputTypeChanged += type => tell("lean", type);
            Move.OnLastInputTypeChanged += type => tell("move", type);
            Action<BindingSourceType> gone = type => tell("nobody", type);
            OnLastInputTypeChanged += gone;
            OnLastInputTypeChanged -= gone;
            Submit.OnLastInputTypeChanged += gone;
            Submit.OnLastInputTypeChanged -= gone;
            Lean.OnLastInputTypeChanged += gone;
            Lean.OnLastInputTypeChanged -= gone;
            Move.OnLastInputTypeChanged += gone;
            Move.OnLastInputTypeChanged -= gone;
        }
    }

    static readonly InputControlType[] Kinds = { InputControlType.Action1, InputControlType.Action2, InputControlType.Action4, InputControlType.LeftStickLeft, InputControlType.LeftStickRight, InputControlType.LeftStickUp };
    static readonly string[] Sticks = { "Own Stick", "Some Pad of 2031", "Wireless Controller", "", "My Webcam", "Controller (XBOX 360 For Windows)", "nobody's" };
    static readonly string[] Profiles = { "InControl.Xbox360WinProfile", "InControl.PlayStation4WinProfile", "InControl.NoSuchProfile" };
    static readonly ushort[][] Models = { new ushort[] { 0x045e, 0x028e }, new ushort[] { 0x054c, 0x05c4 }, new ushort[] { 0x046d, 0xc21d }, new ushort[] { 0x1234, 0x5678 } };
    static readonly List<string> Calls = new List<string>(), Logs = new List<string>();
    static readonly IntPtr EventsAt = Marshal.AllocHGlobal(4096), StateAt = Marshal.AllocHGlobal(4096);
    static readonly GUISkin Skin = Objects.Bare<GUISkin>("skin");
    static List<Pad> pads = new List<Pad>();
    static uint[] events = new uint[0];
    static Color ink;
    static bool isThere;
    static Answers told;

    readonly InControlManager manager;
    readonly TestInputManager screen;
    readonly InControlInputModule module;
    readonly bool usesSubmit, usesCancel, usesMove;
    Own set;
    uint nextHandle = 1;

    delegate float GiveNumber();
    delegate void TakeNumber(float value);
    delegate IntPtr Give();
    delegate byte AskText(IntPtr name);
    delegate float GiveAxis(IntPtr name);
    delegate void Leave(IntPtr own);
    delegate void Reach(IntPtr own, int index, IntPtr to);
    delegate IntPtr Get(IntPtr own);
    delegate void Take(IntPtr own, IntPtr value);
    delegate IntPtr Load(IntPtr name, int index, byte adds, byte waits);
    delegate void Ball(IntPtr center, float radius);

    public static Action<Vector3, float> DrawsABall = (center, radius) => told.Say("sphere", Touching.Text(center), Touching.Text(radius));
    public static Action<string> Loads = scene => Calls.Add("loads " + scene);

    public static void Begin()
    {
        Engine.On("Time::get_fixedDeltaTime", new GiveNumber(() => 0.02f));
        Engine.On("Input::GetJoystickNames", new Give(() => Engine.Address(Library.Joysticks)));
        Engine.On("Application::get_unityVersion", new Give(() => Engine.Address("5.6.7f1")));
        Engine.On("Input::GetKeyString", new AskText(name => (byte)(Library.IsKeyPressed((string)Engine.At(name)) ? 1 : 0)));
        Engine.On("Input::GetAxisRaw", new GiveAxis(name => Library.Axis((string)Engine.At(name))));
        Engine.On("Object::DontDestroyOnLoad", new Leave(own => Calls.Add("stays")));
        Engine.On("SceneManagement.SceneManager::LoadSceneAsyncNameIndexInternal", new Load((name, index, adds, waits) => { Loads((string)Engine.At(name)); return IntPtr.Zero; }));
        Engine.On("GUIStyle::Init", new Leave(own => { }));
        Engine.On("GUIStyle::Cleanup", new Leave(own => { }));
        Engine.On("GUIStyleState::Cleanup", new Leave(own => { }));
        Engine.On("GUIStyle::INTERNAL_CALL_GetStyleStatePtr", new Reach((own, index, to) => Marshal.WriteIntPtr(to, IntPtr.Zero)));
        Engine.On("GUIStyleState::GetBackgroundInternal", new Get(own => IntPtr.Zero));
        Engine.On("GUIStyleState::INTERNAL_set_textColor", new Take((own, color) => ink = (Color)Marshal.PtrToStructure(color, typeof(Color))));
        Engine.On("Gizmos::INTERNAL_CALL_DrawSphere", new Ball((center, radius) => DrawsABall(Objects.Read(center), radius)));
        Type native = typeof(InputManager).Assembly.GetType("InControl.Native");
        Engine.Instead(native, new Action<NativeInputOptions>(Init).Method);
        foreach (string name in new[] { "Stop", "GetVersionInfo", "GetDeviceInfo", "GetDeviceState", "GetDeviceEvents", "SetHapticState", "SetLightColor", "SetLightFlash" })
            Engine.Instead(native, typeof(Natives).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic));
        Engine.Instead(typeof(GUI), new Action<Rect, string, GUIStyle>(Label).Method);
        Engine.Instead(typeof(GUI), new Func<GUISkin>(get_skin).Method);
        Engine.Instead(typeof(GUISkin), new Action<GUISkin, Font>(set_font).Method);
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action<string> before = Objects.Tell;
        bool wasLogging = Debug.logger.logEnabled;
        Debug.logger.logEnabled = true;
        Action[] undo = { Engine.Instead(typeof(Utility), new Func<string>(GetWindowsVersion).Method), Engine.Instead(typeof(Utility), new Func<int>(GetSystemBuildNumber).Method) };
        answers.Row("InControlManager", 300, _ => new Natives().Use());
        Library.PlugIn(new string[0]);
        foreach (Action one in undo) one();
        Objects.Tell = before;
        Debug.logger.logEnabled = wasLogging;
        Answers.Call(typeof(InputManager), "ResetInternal");
    }

    static void Init(NativeInputOptions options) => Calls.Add("begins " + options.updateRate + " " + options.enableXInput + " " + options.preventSleep);

    static void Stop() => Calls.Add("stops");

    static void GetVersionInfo(out NativeVersionInfo version)
    {
        if (!isThere) throw new DllNotFoundException("InControlNative");
        version = new NativeVersionInfo { major = 1, minor = 2, patch = 3, build = 4 };
    }

    static bool GetDeviceInfo(uint handle, out NativeDeviceInfo info)
    {
        Pad own = pads.FirstOrDefault(pad => pad.Handle == handle);
        info = own == null ? new NativeDeviceInfo() : own.Info;
        return own != null;
    }

    static bool GetDeviceState(uint handle, out IntPtr state)
    {
        Pad own = pads.FirstOrDefault(pad => pad.Handle == handle);
        state = StateAt;
        if (own != null) Marshal.Copy(own.State, 0, StateAt, own.State.Length);
        return own != null;
    }

    static int GetDeviceEvents(out IntPtr source)
    {
        source = EventsAt;
        Marshal.Copy(events.Select(own => unchecked((int)own)).ToArray(), 0, EventsAt, events.Length);
        return events.Length;
    }

    static void SetHapticState(uint handle, byte left, byte right) => Calls.Add("shakes " + handle + " " + left + " " + right);

    static void SetLightColor(uint handle, byte red, byte green, byte blue) => Calls.Add("shines " + handle + " " + red + " " + green + " " + blue);

    static void SetLightFlash(uint handle, byte on, byte off) => Calls.Add("flashes " + handle + " " + on + " " + off);

    static string GetWindowsVersion() => (Drawing.IsMobile ? "Android" : "Windows") + " 10 Pro 64Bit Build 9200";

    public static int GetSystemBuildNumber() => 9200;

    static void Label(Rect at, string text, GUIStyle style) =>
        told.Say("label", Touching.Text(at), Touching.Text(ink), text.StartsWith("GUID: ") ? "GUID: another one each time" : text);

    static GUISkin get_skin() => Skin;

    static void set_font(GUISkin own, Font font) { }

    Natives()
    {
        Touching.BeginTheLibrary();
        Answers.Call(typeof(InputManager), "ResetInternal");
        Answers.Call(typeof(InputManager), "set_IsSetup", false);
        Answers.Set(typeof(InControl.Logger), "OnLogMessage", null);
        Type one = typeof(SingletonMonoBehavior<InControlManager, MonoBehaviour>);
        Answers.Set(one, "hasInstance", false);
        Answers.Set(one, "instance", null);
        Levels.Start();
        Objects.Logs = true;
        Answers.Set(typeof(SceneManager), "sceneLoaded", null);
        Objects.Tell = text => Logs.Add(text);
        Settings.WentDown.Clear();
        PauseMenu.Keys.Clear();
        pads = new List<Pad>();
        events = new uint[0];
        Calls.Clear();
        Logs.Clear();
        Library.PlugIn(new string[0]);
        isThere = !Dice.Chance(6);
        Drawing.IsMobile = Dice.Chance(10);
        Drawing.ScreenWidth = Dice.Of(640, 1280, 1921);
        Drawing.ScreenHeight = Dice.Of(360, 720, 1081);
        GameObject root = Objects.New("InControl");
        manager = (InControlManager)Objects.Part(root, typeof(InControlManager));
        ChangeTheSettings();
        screen = (TestInputManager)Objects.Part(Objects.New("screen"), typeof(TestInputManager));
        screen.font = null;
        for (int i = Dice.Roll(3); i > 0; i--) AddAPad();
        SendTheEvents(0);
        told.Try("switched on", () => Objects.Send(manager, "OnEnable"));
        if (Dice.Chance()) SwitchTheScreen();
        module = (InControlInputModule)Objects.Part(Objects.New("menu"), typeof(InControlInputModule));
        module.analogMoveThreshold = Dice.Of(0.5f, 0.2f);
        module.submitButton = (InControlInputModule.Button)(19 + Dice.Roll(4));
        module.cancelButton = (InControlInputModule.Button)(19 + Dice.Roll(4));
        usesSubmit = Dice.Chance();
        usesCancel = Dice.Chance();
        usesMove = Dice.Chance();
        MakeASet();
        TellTheRest();
    }

    void MakeASet()
    {
        set = new Own();
        module.SubmitAction = usesSubmit ? set.Submit : null;
        module.CancelAction = usesCancel ? set.Cancel : null;
        module.MoveAction = usesMove ? set.Move : null;
    }

    void WorkTheMenu()
    {
        ReadABinding(module.Device);
        module.Device = InputManager.Devices.Count > 0 && Dice.Chance(3) ? InputManager.Devices[Dice.Roll(InputManager.Devices.Count)] : null;
        Answers.Call(module, "UpdateInputState");
        told.Say("menu", new[] { "SubmitWasPressed", "CancelWasPressed", "VectorWasPressed", "VectorHasChanged" }.Select(name => Answers.Call(module, "get_" + name)).ToArray(), Touching.Text(Answers.Get<Vector2>(module, "thisVectorState")), module.Device.Name, Touching.Text(set.Lean.Value), Touching.Text((Vector3)module.Device.Direction));
        told.Try("the menu", () => Objects.Send(module, "Update"));
    }

    static void ReadABinding(InputDevice device)
    {
        BindingSource own;
        switch (Dice.Roll(4))
        {
            case 0: own = new DeviceBindingSource(Dice.Of(Kinds)); break;
            case 1: own = new KeyBindingSource(Key.W); break;
            case 2: own = new MouseBindingSource(InControl.Mouse.LeftButton); break;
            default: own = new UnknownDeviceBindingSource(new UnknownDeviceControl((InputControlType)((Dice.Chance() ? 400 : 500) + Dice.Roll(4)), Dice.Of(InputRangeType.ZeroToOne, InputRangeType.ZeroToMinusOne, InputRangeType.MinusOneToOne))); break;
        }
        told.Say("reads", own.GetState(device), Touching.Text(own.GetValue(device)));
    }

    static void AddOwnProfiles()
    {
        InputDeviceManager unity = InputManager.GetDeviceManager<UnityInputDeviceManager>(), native = InputManager.GetDeviceManager<NativeInputDeviceManager>();
        if (unity != null) Answers.Get<List<UnityInputDeviceProfileBase>>(unity, "customDeviceProfiles").Add(new OwnPad());
        if (native != null) Answers.Get<List<NativeInputDeviceProfile>>(native, "customDeviceProfiles").Add(new OwnNative());
    }

    void BeginAgain()
    {
        if (pads.Count == 0) return;
        Pad own = pads[Dice.Roll(pads.Count)];
        InputDevice device = InputManager.Devices.OfType<NativeInputDevice>().FirstOrDefault(known => (uint)Answers.Call(known, "get_Handle") == own.Handle);
        if (device != null) told.Try("begins again", () => Answers.Call(device, "Initialize", own.Handle, own.Info));
    }

    void ChangeTheSettings()
    {
        manager.logDebugInfo = Dice.Chance();
        manager.invertYAxis = Dice.Chance(4);
        manager.useFixedUpdate = Dice.Chance(4);
        manager.dontDestroyOnLoad = Dice.Chance();
        manager.suspendInBackground = Dice.Chance();
        manager.enableICade = Dice.Chance();
        manager.enableNativeInput = !Dice.Chance(3);
        manager.nativeInputEnableXInput = Dice.Chance();
        manager.nativeInputPreventSleep = Dice.Chance();
        manager.nativeInputUpdateRate = Dice.Of(0, -5, 60, 70000);
        manager.customProfiles = Dice.Some(0, 2, _ => Dice.Of(Profiles)).ToList();
    }

    void SwitchTheScreen()
    {
        Objects.Send(screen, "OnEnable");
        told.Say("time goes", Touching.Text(Time.timeScale));
    }

    Pad AddAPad()
    {
        ushort[] model = Dice.Chance() ? Models[3] : Dice.Of(Models);
        var own = new Pad
        {
            Handle = nextHandle++,
            Info = new NativeDeviceInfo
            {
                name = Dice.Of("Pad", "Controller (XBOX 360 For Windows)", "Stick 7"),
                location = Dice.Of("", "port 1", "port 2"),
                serialNumber = Dice.Of("", "", "A7", "B8"),
                vendorID = model[0],
                productID = model[1],
                versionNumber = (uint)Dice.Of(0, 0x114, 0x0100),
                driverType = (NativeDeviceDriverType)Dice.Roll(7),
                transportType = (NativeDeviceTransportType)Dice.Roll(3),
                numButtons = (uint)Dice.Of(0, 3, 14, 20, 21, 23),
                numAnalogs = (uint)Dice.Of(0, 2, 6, 11, 20, 24),
            },
        };
        own.State = new short[own.Info.numButtons + own.Info.numAnalogs];
        LetGo(own);
        pads.Add(own);
        return own;
    }

    void SendTheEvents(int from)
    {
        uint[] came = pads.Skip(from).Select(own => own.Handle).Concat(Dice.Chance(20) ? new[] { 77u } : new uint[0]).ToArray();
        var gone = new List<uint>();
        if (from > 0 && Dice.Chance(5))
        {
            Pad own = pads[Dice.Roll(from)];
            pads.Remove(own);
            gone.Add(own.Handle);
        }
        if (Dice.Chance(20)) gone.Add(78u);
        bool isSilent = came.Length + gone.Count == 0 && Dice.Chance();
        events = isSilent ? new uint[0] : new[] { (uint)came.Length }.Concat(came).Concat(new[] { (uint)gone.Count }).Concat(gone).ToArray();
    }

    void Use()
    {
        for (int i = 0; i < 40; i++)
        {
            Calls.Clear();
            Logs.Clear();
            Objects.BeginAFrame(1 / 64f, Dice.Of(1, 2, 70) / 64f);
            int known = pads.Count;
            if (Dice.Chance(5)) AddAPad();
            SendTheEvents(known);
            foreach (Pad own in pads) MoveAPad(own);
            Library.PressSomething();
            Settings.WentDown.Clear();
            foreach (KeyCode key in new[] { KeyCode.R, KeyCode.E, KeyCode.P }) if (Dice.Chance(9)) Settings.WentDown.Add(key);
            Act();
            told.Try("updates", () => Objects.Send(manager, "Update"));
            told.Try("updates at the fixed rate", () => Objects.Send(manager, "FixedUpdate"));
            events = new uint[0];
            told.Try("the screen", () => { Objects.Send(screen, "Update"); Objects.Send(screen, "OnGUI"); });
            if (Dice.Chance(4)) Objects.Send(screen, "OnDrawGizmos");
            WorkTheMenu();
            TellTheRest();
        }
    }

    static void LetGo(Pad own)
    {
        for (int i = 0; i < own.State.Length; i++) own.State[i] = i < own.Info.numButtons ? short.MinValue : (short)0;
    }

    static void MoveAPad(Pad own)
    {
        if (Dice.Chance(4)) LetGo(own);
        if (own.State.Length == 0 || !Dice.Chance(3)) return;
        int place = Dice.Roll(own.State.Length);
        own.State[place] = Dice.Of(short.MinValue, (short)-32767, (short)-32766, (short)0, short.MaxValue, (short)(Dice.Roll(65536) - 32768));
    }

    void Act()
    {
        InputDevice device = InputManager.Devices == null || InputManager.Devices.Count == 0 ? null : InputManager.Devices[Dice.Roll(InputManager.Devices.Count)];
        float share = Dice.Roll(9) / 7f - 0.1f;
        switch (Dice.Roll(50))
        {
            case 0: device?.Vibrate(share, 1f - share); break;
            case 1: device?.Vibrate(share); break;
            case 2: device?.StopVibration(); break;
            case 3: device?.SetLightColor(share, 0.5f, 1f); break;
            case 4: device?.SetLightColor(new Color(share, 0.7f, 1f, 0.3f)); break;
            case 5: device?.SetLightFlash(share, 0.6f); break;
            case 6: device?.StopLightFlash(); break;
            case 7: Tell("OnApplicationFocus", Dice.Chance()); break;
            case 8: Tell("OnApplicationPause", Dice.Chance()); break;
            case 9:
                if (Dice.Chance(4)) Objects.Send(manager, "OnApplicationQuit");
                MakeASet();
                break;
            case 10: told.Try("a scene", () => Tell("OnSceneWasLoaded", new Scene(), LoadSceneMode.Single)); break;
            case 11:
                if (Dice.Chance(3)) told.Try("set up again", () => InputManager.Reload());
                MakeASet();
                break;
            case 12: TurnItOff(); break;
            case 13:
                ChangeTheSettings();
                told.Try("switched on", () => Objects.Send(manager, "OnEnable"));
                MakeASet();
                break;
            case 14: SwitchTheScreen(); break;
            case 15: case 16: case 17: case 21: case 22: case 23: case 24: case 25:
                if (!set.Action.IsListeningForBinding) set.Action.ListenForBinding();
                break;
            case 26: AddOwnProfiles(); break;
            case 27: case 28: Library.PlugIn(Dice.Some(0, 3, _ => Dice.Of(Sticks))); break;
            case 29: BeginAgain(); break;
            case 18: InControl.Logger.LogError("one\nand two"); break;
            case 19: Answers.Call(screen, "DrawUnityInputDebugger"); break;
            case 20: told.Say(InputManager.HasDeviceManager<NativeInputDeviceManager>(), InputManager.GetDeviceManager<NativeInputDeviceManager>() == null, InputManager.HasDeviceManager<UnityInputDeviceManager>()); break;
        }
    }

    void Tell(string message, params object[] with) => Answers.Call(manager, message, with);

    void TurnItOff()
    {
        Objects.Send(manager, "OnDisable");
        MakeASet();
    }

    static string NameOf(BindingSource own) => own is UnknownDeviceBindingSource unknown ? unknown.Control.ToString() : own.BindingSourceType + " " + ((DeviceBindingSource)own).Control;

    void TellTheRest()
    {
        told.Say("calls", Calls);
        string[] heard = { "logs Attached: ", "logs Detached: ", "logs Active device changed to: " };
        Logs.Sort(StringComparer.Ordinal);
        told.Say("hears", Logs.Where(text => heard.Any(text.StartsWith)));
        told.Say("logs", Logs.Where(text => !heard.Any(text.StartsWith)));
        told.Say("set up", InputManager.IsSetup, InputManager.Enabled, InputManager.InvertYAxis, InputManager.SuspendInBackground, InputManager.EnableICade, InputManager.EnableXInput, InputManager.XInputUpdateRate, InputManager.XInputBufferSize,
            InputManager.EnableNativeInput, InputManager.NativeInputEnableXInput, InputManager.NativeInputPreventSleep, InputManager.NativeInputUpdateRate, Touching.Text(Time.timeScale));
        told.Say("hears of scenes", Answers.Get<Delegate>(typeof(SceneManager), "sceneLoaded") != null);
        told.Say("listens", set.Action.IsListeningForBinding, set.Action.UnfilteredBindings.Select(NameOf).ToArray());
        foreach (InputDevice own in InputManager.Devices)
            told.Say("device", own.Name, own.Meta, own.SortOrder, own.LastChangeTick, own.Controls.Count, own.Controls.Where(control => control.Value != 0f || control.LastValue != 0f).Select(control => control.Handle + " " + Touching.Text(control.RawValue, control.Value)).ToArray());
    }
}
