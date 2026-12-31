using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using InControl;
using UnityEngine;

/// The example scripts of the controller library, all at once in front of the same joysticks, keys and mouse.
class ControllerExamples
{
    class Pad : InputDevice
    {
        public readonly bool[] Pressed = new bool[4];

        public Pad() : base("a pad")
        {
            for (int i = 0; i < 4; i++) AddControl(InputControlType.Action1 + i, "button " + i);
        }

        public override void Update(ulong tick, float seconds)
        {
            for (int i = 0; i < 4; i++) UpdateWithState(InputControlType.Action1 + i, Pressed[i], tick, seconds);
            Commit(tick, seconds);
        }
    }

    /// The example for touches needs the touch controls around it.
    public class Cube
    {
        readonly TouchExample.CubeController own = Objects.New<TouchExample.CubeController>("cube");
        readonly Pad pad = new Pad();

        public Cube()
        {
            Dress(own.gameObject);
            Objects.Send(own, "Start");
            InputManager.AttachDevice(pad);
        }

        public void Press()
        {
            for (int i = 0; i < 4; i++) if (Dice.Chance(8)) pad.Pressed[i] = !pad.Pressed[i];
        }

        public void Tell()
        {
            Show(own);
            told.Say(TouchManager.ControlsEnabled);
            Objects.Send(own, "OnGUI");
        }
    }

    static readonly KeyCode[] Keys = { KeyCode.A, KeyCode.S, KeyCode.D, KeyCode.F, KeyCode.Space, KeyCode.UpArrow, KeyCode.DownArrow, KeyCode.LeftArrow, KeyCode.RightArrow, KeyCode.Escape };
    static readonly string[] Sticks = { "Wireless Controller", "Controller (XBOX 360 For Windows)", "nobody's", "" };
    static readonly Dictionary<Material, Color> Colors = new Dictionary<Material, Color>();
    static readonly Dictionary<Renderer, Material> Materials = new Dictionary<Renderer, Material>();
    static readonly List<string> Turned = new List<string>();
    static Answers told;

    readonly BasicExample.BasicExample basic;
    readonly BindingsExample.BindingsExample bindings;
    readonly MultiplayerBasicExample.PlayerManager players;
    readonly MultiplayerWithBindingsExample.PlayerManager bound;
    readonly VirtualDeviceExample.VirtualDeviceExample virtually;
    readonly HashSet<GameObject> begun = new HashSet<GameObject>();
    bool isVirtual = true;

    delegate void Save();
    delegate void TurnAround(IntPtr own, IntPtr axis, float radians);

    public static void Begin()
    {
        Engine.On("Transform::INTERNAL_CALL_RotateAroundInternal", new TurnAround((own, axis, radians) => Turned.Add(Touching.Text(Objects.Read(axis)) + " " + Touching.Text(radians))));
        Engine.On("PlayerPrefs::Save", new Save(() => told.Say("saves")));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Func<string, MethodInfo> ours = name => typeof(ControllerExamples).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic);
        Action[] undo =
        {
            Engine.Instead(typeof(Utility), new Func<string>(GetWindowsVersion).Method), Engine.Instead(typeof(Utility), new Func<int>(Natives.GetSystemBuildNumber).Method),
            Engine.Instead(typeof(Renderer), new Func<Renderer, Material>(get_material).Method), Engine.Instead(typeof(Material), ours("INTERNAL_CALL_SetColorImpl")), Engine.Instead(typeof(Material), ours("INTERNAL_CALL_GetColorImpl")),
            Engine.Instead(typeof(Debug), new Action<object>(Log).Method), Engine.Instead(typeof(Debug), new Action<object>(LogError).Method),
            Engine.Instead(typeof(GUI), new Action<Rect, string>(Label).Method), Engine.Instead(typeof(GUI), new Func<Rect, string, bool>(Button).Method),
        };
        answers.Row("InterfaceMovement", 120, _ => MoveTheFocus());
        answers.Row("InControl.VirtualDevice", 200, _ => Smooth());
        answers.Row("InControl.Examples", 200, _ => new ControllerExamples().Use());
        Touching.RecordTheCube(answers);
        foreach (Action one in undo.Reverse()) one();
        Library.PlugIn(new string[0]);
        PauseMenu.Keys.Clear();
        Answers.Call(typeof(InputManager), "ResetInternal");
    }

    class Stick : InputDevice
    {
        public Vector2 Lean;

        public Stick() : base("a stick")
        {
            for (int i = 0; i < 4; i++) AddControl(InputControlType.LeftStickUp + i, "way " + i);
        }

        public override void Update(ulong tick, float seconds)
        {
            Answers.Call(this, "UpdateLeftStickWithValue", Lean, tick, seconds);
            Commit(tick, seconds);
        }
    }

    static void MoveTheFocus()
    {
        Touching.BeginTheLibrary();
        Levels.Start();
        Objects.Tell = text => { };
        var stick = new Stick();
        InputManager.AttachDevice(stick);
        var manager = Objects.New<InterfaceMovement.ButtonManager>("manager");
        var buttons = Enumerable.Range(0, 4).Select(i => (InterfaceMovement.Button)Objects.Part(Objects.In(manager.gameObject, "button " + i), typeof(InterfaceMovement.Button))).ToArray();
        foreach (InterfaceMovement.Button own in buttons)
        {
            Dress(own.gameObject);
            own.transform.position = Texts.Spot();
            foreach (string way in new[] { "up", "down", "left", "right" }) Answers.Set(own, way, Dice.Of(buttons.Concat(new InterfaceMovement.Button[] { null }).ToArray()));
            Objects.Send(own, "Start");
        }
        var focus = (InterfaceMovement.ButtonFocus)Objects.Part(Objects.In(manager.gameObject, "focus"), typeof(InterfaceMovement.ButtonFocus));
        manager.focusedButton = buttons[0];
        Objects.Send(manager, "Awake");
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(1f / 64f, 0.3f), Dice.Of(1, 8, 30) / 64f);
            if (Dice.Chance(3)) stick.Lean = new Vector2(Dice.Of(0f, 1f, -1f, 0.6f), Dice.Of(0f, 1f, -1f, -0.4f));
            Answers.Call(typeof(InputManager), "UpdateInternal");
            told.Try("the manager", () => Objects.Send(manager, "Update"));
            foreach (InterfaceMovement.Button own in buttons) Objects.Send(own, "Update");
            Objects.Send(focus, "Update");
            told.Say(manager.focusedButton, Touching.Text(buttons.Select(own => Colors[Materials[own.GetComponent<Renderer>()]].a).ToArray()), Touching.Text(focus.transform.position));
        }
    }

    static void Smooth()
    {
        var own = new VirtualDeviceExample.VirtualDevice();
        PauseMenu.Keys.Clear();
        for (int i = 0; i < 6; i++)
        {
            foreach (KeyCode key in Keys) if (Dice.Chance(3) && !PauseMenu.Keys.Remove((int)key)) PauseMenu.Keys.Add((int)key);
            Library.MoveTheMouse(Dice.Of(0f, 3.3f, -20f), Dice.Of(0f, 0.7f, -33f));
            float seconds = Dice.Of(0f, 1 / 64f, 0.0166f, 0.3f);
            bool isSmooth = Dice.Chance();
            told.Say(Touching.Text((Vector2)Answers.Call(own, "GetVectorFromKeyboard", seconds, isSmooth)), Touching.Text((Vector2)Answers.Call(own, "GetVectorFromMouse", seconds, isSmooth)));
            told.Say(Answers.Call(own, "ApplySmoothing", Dice.Roll(9) / 7f, Dice.Roll(9) / 7f, seconds, Dice.Of(0f, 0.3f, 1f, 2f, 0.9999999f)));
        }
    }

    static string GetWindowsVersion() => "Windows 10 Pro 64Bit Build 9200";

    static Material get_material(Renderer own) => Materials[own];

    static void INTERNAL_CALL_GetColorImpl(Material own, int name, out Color value) => value = Colors[own];

    static void INTERNAL_CALL_SetColorImpl(Material own, int name, ref Color value) => Colors[own] = value;

    static void Log(object message) => told.Say("logs", message);

    static void LogError(object message) => told.Say("logs", message);

    static void Label(Rect at, string text) => told.Say("label", Touching.Text(at), text);

    static bool Button(Rect at, string text)
    {
        bool isPressed = Dice.Chance(25);
        told.Say("button", Touching.Text(at), text, isPressed);
        return isPressed;
    }

    static void Dress(GameObject own)
    {
        var renderer = (Renderer)Objects.Part(own, typeof(MeshRenderer));
        Materials[renderer] = Objects.Bare<Material>("paint of " + own.name);
        Colors[Materials[renderer]] = Color.clear;
    }

    static void Show(MonoBehaviour own)
    {
        Turned.Clear();
        Objects.Send(own, "Update");
        Color color = Colors[Materials[own.GetComponent<Renderer>()]];
        told.Say(own.name, Touching.Text(color.r, color.g, color.b, color.a), Turned);
    }

    static T Make<T>(string name) where T : MonoBehaviour
    {
        T own = Objects.New<T>(name);
        Dress(own.gameObject);
        return own;
    }

    ControllerExamples()
    {
        Touching.BeginTheLibrary();
        Answers.Call(typeof(InputManager), "set_IsSetup", false);
        Answers.Set(typeof(InControl.Logger), "OnLogMessage", null);
        Levels.Start();
        Objects.Tell = text => { };
        PauseMenu.Keys.Clear();
        Colors.Clear();
        Materials.Clear();
        Library.PlugIn(Dice.Some(0, 3, _ => Dice.Of(Sticks)));
        foreach (string way in new[] { "set_EnableXInput", "set_EnableNativeInput" }) Answers.Call(typeof(InputManager), way, false);
        Answers.Call(typeof(InputManager), "SetupInternal");
        Objects.Send(Objects.New<KeyboardAndMouseExample.CubeController>("quiet"), "Start");
        basic = Make<BasicExample.BasicExample>("basic");
        bindings = Make<BindingsExample.BindingsExample>("bindings");
        Objects.Send(bindings, "OnEnable");
        Objects.Send(bindings, "Start");
        players = Objects.New<MultiplayerBasicExample.PlayerManager>("players");
        players.playerPrefab = Objects.New<MultiplayerBasicExample.Player>("player").gameObject;
        Objects.Send(players, "Start");
        bound = Objects.New<MultiplayerWithBindingsExample.PlayerManager>("bound players");
        bound.playerPrefab = Objects.New<MultiplayerWithBindingsExample.Player>("bound player").gameObject;
        Objects.Send(bound, "OnEnable");
        virtually = Objects.New<VirtualDeviceExample.VirtualDeviceExample>("virtual");
        virtually.leftObject = Objects.New("left");
        virtually.rightObject = Objects.New("right");
        Dress(virtually.leftObject);
        Objects.Send(virtually, "OnEnable");
    }

    void Press()
    {
        Library.PressSomething();
        foreach (KeyCode key in Keys) if (Dice.Chance(6) && !PauseMenu.Keys.Remove((int)key)) PauseMenu.Keys.Add((int)key);
        for (int i = 0; i < 2; i++) if (Dice.Chance(6) && !PauseMenu.Keys.Remove(-1 - i)) PauseMenu.Keys.Add(-1 - i);
        Library.MoveTheMouse(Dice.Of(0f, 0f, 3.3f, -20f), Dice.Of(0f, 0f, 0.7f, -33f));
        if (Dice.Chance(12)) Library.PlugIn(Dice.Some(0, 3, _ => Dice.Of(Sticks)));
    }

    void Use()
    {
        for (int i = 0; i < 30; i++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2) / 64f, Dice.Of(1, 2, 20) / 64f);
            Press();
            Answers.Call(typeof(InputManager), "UpdateInternal");
            told.Say("active", InputManager.ActiveDevice.Name);
            if (Dice.Chance(15))
            {
                Objects.Send(virtually, isVirtual ? "OnDisable" : "OnEnable");
                isVirtual = !isVirtual;
            }
            Show(basic);
            Show(bindings);
            Objects.Send(players, "Update");
            Objects.Send(bound, "Update");
            TellThePlayers();
            Turned.Clear();
            Objects.Send(virtually, "Update");
            Color color = Colors[Materials[virtually.leftObject.GetComponent<Renderer>()]];
            told.Say("virtual", Touching.Text(color.r, color.g, color.b, color.a), Turned);
            Objects.Send(players, "OnGUI");
            Objects.Send(bound, "OnGUI");
            if (Dice.Chance(4)) told.Try("the bindings", () => Objects.Send(bindings, "OnGUI"));
            told.Say("kept", Settings.Preference("Bindings"));
            Objects.EndAFrame();
        }
        End();
    }

    void TellThePlayers()
    {
        var all = Answers.Get<System.Collections.IList>(players, "players").Cast<MonoBehaviour>().Concat(Answers.Get<System.Collections.IList>(bound, "players").Cast<MonoBehaviour>());
        foreach (MonoBehaviour own in all)
        {
            if (begun.Add(own.gameObject))
            {
                Dress(own.gameObject);
                Objects.Send(own, "Start");
            }
            told.Say("stands", Touching.Text(own.transform.position));
            Show(own);
        }
    }

    void End()
    {
        PlayerActionSet[] before = Sets();
        foreach (MonoBehaviour own in Answers.Get<System.Collections.IList>(bound, "players")) Objects.Send(own, "OnDisable");
        told.Say(before.Length - Sets().Length);
        Objects.Send(bound, "OnDisable");
        Objects.Send(bindings, "OnDisable");
        told.Say(before.Length - Sets().Length);
        Objects.Send(bindings, "OnApplicationQuit");
        var lonely = Make<MultiplayerBasicExample.Player>("lonely");
        var unbound = Make<MultiplayerWithBindingsExample.Player>("unbound");
        foreach (MonoBehaviour own in new MonoBehaviour[] { lonely, unbound })
        {
            Objects.Send(own, "Start");
            Show(own);
            Objects.Send(own, "OnDisable");
        }
    }

    static PlayerActionSet[] Sets() => Answers.Get<List<PlayerActionSet>>(typeof(InputManager), "playerActionSets").ToArray();
}
