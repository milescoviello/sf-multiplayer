using System;
using System.Collections.Generic;
using System.Linq;
using InControl;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.PostProcessing;
using UnityEngine.UI;

/// `PauseManager` with everything in its menu: options with their arrows, keys that are bound anew, and what is selected.
class PauseMenu
{
    static readonly string[] Calls =
    {
        "Options", "GameSettings", "Keybindings", "BackToPause", "Resume", "Pause", "OpenMapSelect", "CloseMapSelect", "OpenWeaponSelect",
        "CloseWeaponSelect", "Restart", "Quit",
    };

    static readonly InputControlType[] Buttons = { InputControlType.Command, InputControlType.Action1, InputControlType.Action2 };

    static Answers told;
    static bool mouse;
    public static readonly HashSet<int> Keys = new HashSet<int>();

    readonly List<GameObject> all = new List<GameObject>();
    readonly List<MonoBehaviour> scripts = new List<MonoBehaviour>();
    readonly GameObject root;
    readonly PauseManager own;
    readonly KeybindingButtonHandler keys;
    readonly List<OptionsButton> options = new List<OptionsButton>();
    readonly InputDevice[] pads;
    ulong tick;

    delegate byte Ask(int code);
    delegate IntPtr Give();
    delegate void Leave();

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("Input::GetKeyInt", new Ask(code => (byte)((mouse && code == (int)KeyCode.Mouse0) || Keys.Contains(code) ? 1 : 0)));
        Engine.On("Input::GetMouseButton", new Ask(button => (byte)(Keys.Contains(-1 - button) ? 1 : 0)));
        Engine.On("Camera::get_main", new Give(() => Engine.Address(UnityEngine.Object.FindObjectOfType<Camera>())));
        Engine.On("Application::Quit", new Leave(() => told.Say("quits")));
        Engine.Instead(typeof(GameManager), new Action<GameManager>(RestartGame).Method);
        Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(Play).Method);
        Engine.Instead(typeof(AudioManager), new Action<AudioManager>(SetMixers).Method);
        answers.Row("PauseManager", 80, _ => new PauseMenu().Use());
        answers.Row("ResolutionSetting", 200, _ => ChooseFromTheScreens());
        answers.Row("PauseManager.Waits", 30, _ => WaitForNothing());
    }

    static void ChooseFromTheScreens()
    {
        Levels.Start();
        Options.TakeTheScreens();
        var own = Objects.New<ResolutionSetting>("resolution");
        own.ResolutionOptionsButton = (OptionsButton)Objects.Part(own.gameObject, typeof(OptionsButton));
        Run(own, "Awake");
        told.Say(string.Join(" ", own.ResolutionOptionsButton.values));
    }

    static void WaitForNothing()
    {
        Levels.Start();
        var own = Objects.New<PauseManager>("pause");
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(0f, Dice.Of(1, 3, 9) / 64f);
            if (Dice.Chance(6)) own.StartCoroutine((System.Collections.IEnumerator)Answers.Call(own, Dice.Of("StartPause", "ToOptions", "ToPause")));
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(Objects.HowManyWait);
        }
    }

    static void RestartGame(GameManager own) => told.Say("restarts");

    static void Play(CodeAnimation own) => Answers.Set(own, "m_IsPlaying", true);

    static void SetMixers(AudioManager own) { }

    PauseMenu()
    {
        Levels.Start();
        Steam.Tell = text => { };
        PauseManager.isPaused = false;
        PauseManager.usedKeyboard = false;
        TimeHandler.pauseTime = 1f;
        ChatManager.isTyping = false;
        bool online = Dice.Chance(3), hosts = Dice.Chance();
        MultiplayerManager manager = Options.Network(online, hosts, isPublic: Dice.Chance());
        root = Add(null, "GameManagement");
        Options.On(root);
        Objects.Part(root, typeof(AudioManager));
        Objects.Part(root, typeof(ControllerHandler));
        Answers.Set(root.GetComponent<ControllerHandler>(), "mNetworkManager", manager);
        Answers.Set(typeof(ControllerHandler), "_instance", root.GetComponent<ControllerHandler>());
        Answers.Set(typeof(GameManager), "_instance", Objects.Part(root, typeof(GameManager)));
        var maps = (MapSelectionHandler)Objects.Part(root, typeof(MapSelectionHandler));
        var camera = Objects.New<Camera>("camera");
        Objects.Part(camera.gameObject, typeof(PostProcessingBehaviour));
        own = (PauseManager)Objects.Part(root, typeof(PauseManager));
        scripts.Add(own);
        own.AddOnMapSelectOpenAction(() => Answers.Call(maps, "Activate"));
        own.AddOnMapSelectCloseAction(() => Answers.Call(maps, "DeActivate"));
        GameObject menu = Add(root, "Menu");
        own.pauseMenu = Panel(menu, "Buttons", panel => own.pauseAnim = panel);
        Button(own.pauseMenu, "Play", true);
        own.HideOnUnpause = Button(own.pauseMenu, "EditorConfirmation", false);
        Button(own.pauseMenu, "Quit", false);
        own.optionsMenu = Panel(menu, "Options", panel => own.optionsAnim = panel);
        Rows(own.optionsMenu, "Master", "Fullscreen", "Shake");
        own.gameOptionsMenu = Panel(menu, "GameSettings", panel => own.gameSettingsAnim = panel);
        Rows(own.gameOptionsMenu, "Maps", "weaponSpawns", "HP");
        own.keybindingMenu = Panel(menu, "Keybindings", panel => own.keybindingAnim = panel);
        keys = (KeybindingButtonHandler)Objects.Part(own.keybindingMenu, typeof(KeybindingButtonHandler));
        scripts.Add(keys);
        keys.KeybindHud = Add(own.keybindingMenu, "KeysHud");
        Bound("Key:Up");
        Bound("Key:PunchOrFire_Alt");
        Button(keys.KeybindHud, "UpButton", true);
        keys.WaitingHud = Add(own.keybindingMenu, "WaitingHud");
        own.weaponSelection = Panel(menu, "Weapons", _ => { });
        Button(own.weaponSelection, "Toggle", false);
        own.mapSelection = Panel(menu, "Maps", _ => { });
        Button(own.mapSelection, "BackButtonMap", true);
        EventSystem.current = Objects.New<EventSystem>("events");
        pads = Enumerable.Range(0, 2).Select(Pad).ToArray();
        Answers.Set(typeof(InputManager), "devices", pads.ToList());
        InputManager.Devices = pads.ToList().AsReadOnly();
    }

    GameObject Add(GameObject under, string name)
    {
        GameObject own = under == null ? Objects.New(name) : Objects.In(under, name);
        all.Add(own);
        return own;
    }

    GameObject Panel(GameObject under, string name, Action<CodeStateAnimation> use)
    {
        GameObject panel = Add(under, name);
        use((CodeStateAnimation)Objects.Part(panel, typeof(CodeStateAnimation)));
        return panel;
    }

    Button Button(GameObject under, string name, bool selectsItself)
    {
        GameObject own = Add(under, name);
        if (selectsItself) scripts.Add((SelectMe)Objects.Part(own, typeof(SelectMe)));
        return (Button)Objects.Part(own, typeof(Button));
    }

    void Rows(GameObject menu, params string[] rows)
    {
        for (int i = 0; i < rows.Length; i++)
        {
            GameObject row = Add(menu, rows[i]);
            Button button = Button(row, "OptionsButton", i == 0);
            var option = (OptionsButton)Objects.Part(button.gameObject, typeof(OptionsButton));
            option.values = Dice.Some(1, 5, value => rows[i] + value);
            options.Add(option);
            GameObject text = Add(button.gameObject, "Text");
            Objects.Part(text, typeof(TextMeshProUGUI));
            Objects.Put(text, new Vector3(1f, 100f * all.Count, 0f), Vector2.zero);
            if (!Dice.Chance(3)) Objects.Part(Add(button.gameObject, Dice.Of("Lock", "lock")), typeof(Image));
        }
        GameObject arrows = Add(menu, "Arrows");
        foreach (string side in new[] { "Right", "Left" })
        {
            Button arrow = Button(arrows, side, false);
            ((CodeAnimation)Objects.Part(arrow.gameObject, typeof(CodeAnimation))).playOnAwake = false;
            var handler = (ArrowHandler)Objects.Part(arrow.gameObject, typeof(ArrowHandler));
            handler.right = side == "Right";
            scripts.Add(handler);
        }
    }

    void Bound(string pref)
    {
        GameObject text = Add(keys.KeybindHud, pref);
        Objects.Part(text, typeof(TextMeshProUGUI));
        ((KeybindingText)Objects.Part(text, typeof(KeybindingText))).Keybinding = pref;
    }

    static InputDevice Pad(int index)
    {
        var pad = new InputDevice("pad" + index);
        foreach (InputControlType button in Buttons) pad.AddControl(button, button.ToString());
        Answers.Set(pad, "<LeftStick>k__BackingField", new TwoAxisInputControl());
        return pad;
    }

    void Use()
    {
        foreach (GameObject on in all)
            foreach (MonoBehaviour script in on.GetComponents<MonoBehaviour>())
                if (script is SelectMe || script is ArrowHandler) Run(script, "Awake");
        foreach (GameObject on in all)
            foreach (MonoBehaviour script in on.GetComponents<MonoBehaviour>())
                if (script is SelectMe || script is OptionsButton || script is PauseManager) Run(script, "Start");
        foreach (KeybindingText text in root.GetComponentsInChildren<KeybindingText>()) Run(text, "OnEnable");
        Tell();
        for (int i = 0; i < 40; i++) Step();
    }

    static void Run(object script, string message) => told.Try(message, () => Answers.Call(script, message));

    void Step()
    {
        Objects.BeginAFrame(Dice.Of(1, 2) / 64f, Dice.Of(1, 2, 20, 40) / 64f);
        Settings.WentDown.Clear();
        if (Dice.Chance(6)) Settings.WentDown.Add(KeyCode.Escape);
        mouse = Dice.Chance(12);
        ChatManager.isTyping = Dice.Chance(10);
        Keys.Clear();
        if (Dice.Chance(4)) Keys.Add(Dice.Of((int)KeyCode.W, (int)KeyCode.LeftShift, (int)KeyCode.Return, -1, -2, -4));
        tick++;
        foreach (InputDevice pad in pads)
        {
            foreach (InputControlType button in Buttons) pad.GetControl(button).UpdateWithState(Dice.Chance(9), tick, 1f / 64f);
            float tilt = Dice.Of(0f, 0f, 0f, 0.05f, 0.4f);
            Answers.Call(pad.LeftStick, "UpdateWithAxes", tilt, 0f, tick, 1f / 64f);
            foreach (InputControlType button in Buttons) pad.GetControl(button).Commit();
        }
        Act();
        foreach (MonoBehaviour script in scripts.ToArray())
            if (script.gameObject.activeInHierarchy) Run(script, "Update");
        Objects.GoOnWithTheRoutines();
        Objects.EndAFrame();
        Tell();
    }

    void Act()
    {
        switch (Dice.Roll(5))
        {
            case 0:
                GameObject[] there = all.Where(on => on.activeInHierarchy && on.GetComponent<Button>() != null).ToArray();
                if (there.Length > 0) EventSystem.current.SetSelectedGameObject(there[Dice.Roll(there.Length)]);
                break;
            case 1: told.Ask(own, Dice.Of(Calls)); break;
            case 2:
                if (own.keybindingMenu.activeInHierarchy) told.Try("binds", () => Bind(Dice.Roll(9), Dice.Chance()));
                break;
            case 3:
                if (Dice.Chance(6)) told.Ask(keys, "ResetBindings");
                break;
            default:
                if (Dice.Chance(3)) told.Ask(Dice.Of(options.ToArray()), "OpenWeaponScreen");
                break;
        }
    }

    void Bind(int action, bool alt)
    {
        if (alt) keys.SetupActionAlt(action);
        else keys.SetupAction(action);
    }

    void Tell()
    {
        told.Say(PauseManager.isPaused, own.isInOptionsMenu, own.isInKeybindingMenu, PauseManager.usedKeyboard, own.sinceTransition, TimeHandler.pauseTime,
            own.GetComponent<MapSelectionHandler>().Active, keys.WaitingForInput);
        told.Say(root.GetComponentsInChildren<CodeStateAnimation>(true).Select(panel => panel.state1));
        told.Say(all.Select(on => on.activeSelf));
        GameObject selected = EventSystem.current.currentSelectedGameObject;
        told.Say("selected", selected == null ? -1 : all.IndexOf(selected));
        foreach (OptionsButton option in options) told.Say(option.Locked, option.GetComponentInChildren<TextMeshProUGUI>(true).text, Settings.Preference(option.transform.parent.name));
        foreach (GameObject arrows in all.Where(on => on.name == "Arrows")) told.Say(arrows.transform.position.y, arrows.GetComponentsInChildren<CodeAnimation>(true).Select(arrow => arrow.IsPlaying));
        foreach (KeybindingText text in root.GetComponentsInChildren<KeybindingText>(true)) told.Say(text.GetComponent<TextMeshProUGUI>().text, text.GetComponent<TextMeshProUGUI>().fontSize, Settings.Preference(text.Keybinding));
    }
}
