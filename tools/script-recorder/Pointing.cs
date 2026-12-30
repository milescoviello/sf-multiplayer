using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using InControl;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// `InControlInputModule` with the engine's own event system, buttons and toggles: a mouse with three buttons and a gamepad work
/// a menu whose parts come and go.
class Pointing
{
    class UnderTheMouse : BaseRaycaster
    {
        public GameObject Hit;

        public override Camera eventCamera => null;

        public override void Raycast(PointerEventData about, List<RaycastResult> found)
        {
            if (Hit != null) found.Add(new RaycastResult { gameObject = Hit, module = this });
        }
    }

    const BindingFlags Hidden = BindingFlags.Static | BindingFlags.NonPublic;

    static readonly Dictionary<IntPtr, Color> Colors = new Dictionary<IntPtr, Color>();
    static readonly bool[] Down = new bool[3], Up = new bool[3];
    static Answers told;
    static Vector2 mouse, wheel;

    readonly List<GameObject> all = new List<GameObject>();
    readonly List<Selectable> selectables = new List<Selectable>();
    readonly EventSystem events;
    readonly InControlInputModule module;
    readonly UnderTheMouse eye;
    readonly InputDevice pad;
    ulong tick;

    delegate void GiveColor(IntPtr own, IntPtr color);
    delegate byte AskButton(int button);
    delegate byte Ask();
    delegate byte AskOne(IntPtr own);
    delegate int Count();
    delegate void Read(IntPtr value);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("CanvasRenderer::INTERNAL_CALL_GetColor", new GiveColor((own, color) => Write(color, Colors.TryGetValue(own, out Color known) ? known : Color.white)));
        Engine.On("CanvasRenderer::INTERNAL_CALL_SetColor", new GiveColor((own, color) => Colors[own] = ReadColor(color)));
        Engine.On("Input::get_mousePresent", new Ask(() => 1));
        Engine.On("Input::get_touchCount", new Count(() => 0));
        Engine.On("Input::GetMouseButtonDown", new AskButton(button => (byte)(Down[button] ? 1 : 0)));
        Engine.On("Input::GetMouseButtonUp", new AskButton(button => (byte)(Up[button] ? 1 : 0)));
        Engine.On("Input::INTERNAL_get_mousePosition", new Read(value => Marshal.Copy(new[] { mouse.x, mouse.y, 0f }, 0, value, 3)));
        Engine.On("Input::INTERNAL_get_mouseScrollDelta", new Read(value => Marshal.Copy(new[] { wheel.x, wheel.y }, 0, value, 2)));
        Engine.On("Cursor::get_lockState", new Count(() => 0));
        Engine.On("Behaviour::get_enabled", new AskOne(own => 1));
        Objects.SelectablesAreAlive = true;
        answers.Row("InControlInputModule", 120, _ => new Pointing().Use());
        Objects.SelectablesAreAlive = false;
    }

    static Color ReadColor(IntPtr at)
    {
        var parts = new float[4];
        Marshal.Copy(at, parts, 0, 4);
        return new Color(parts[0], parts[1], parts[2], parts[3]);
    }

    static void Write(IntPtr to, Color color) => Marshal.Copy(new[] { color.r, color.g, color.b, color.a }, 0, to, 4);

    static void Forget(Type type, string list) => ((System.Collections.IList)type.GetField(list, Hidden).GetValue(null)).Clear();

    Pointing()
    {
        Levels.Start();
        Colors.Clear();
        Forget(typeof(Selectable), "s_List");
        Forget(typeof(EventSystem).Assembly.GetType("UnityEngine.EventSystems.RaycasterManager"), "s_Raycasters");
        EventSystem.current = null;
        mouse = wheel = Vector2.zero;
        GameObject root = Add(null, "GameManagement");
        GameObject about = Add(root, "EventSystem");
        events = (EventSystem)Objects.Part(about, typeof(EventSystem));
        module = (InControlInputModule)Objects.Part(about, typeof(InControlInputModule));
        eye = (UnderTheMouse)Objects.Part(about, typeof(UnderTheMouse));
        foreach (object part in new object[] { events, module, eye }) Answers.Call(part, "OnEnable");
        module.focusOnMouseHover = Dice.Chance(4);
        pad = new InputDevice("pad");
        foreach (InputControlType button in new[] { InputControlType.Action1, InputControlType.Action2 }) pad.AddControl(button, button.ToString());
        Answers.Set(pad, "<LeftStick>k__BackingField", new TwoAxisInputControl());
        Answers.Set(pad, "<DPad>k__BackingField", new TwoAxisInputControl());
        module.Device = pad;
        int count = 5 + Dice.Roll(10);
        for (int i = 0; i < count; i++) Build(all[Dice.Chance() ? 0 : 2 + Dice.Roll(all.Count - 1) - 1]);
        foreach (Selectable own in selectables) Connect(own);
    }

    GameObject Add(GameObject under, string name)
    {
        GameObject own = under == null ? Objects.New(name) : Objects.In(under, name);
        all.Add(own);
        return own;
    }

    void Build(GameObject under)
    {
        GameObject own = Add(under, "part" + all.Count);
        Objects.Put(own, new Vector3(Dice.Roll(40) * 8f, Dice.Roll(40) * 8f, 0f), new Vector2(Dice.Of(8f, 16f, 32f), Dice.Of(8f, 16f)));
        Graphic picture = Picture(own);
        int kind = Dice.Roll(4);
        if (kind == 1) Choose((Button)Objects.Part(own, typeof(Button)), picture);
        if (kind == 2)
        {
            var toggle = (Toggle)Objects.Part(own, typeof(Toggle));
            Answers.Set(toggle, "m_IsOn", Dice.Chance());
            toggle.toggleTransition = Dice.Of(Toggle.ToggleTransition.Fade, Toggle.ToggleTransition.None);
            Choose(toggle, picture);
            toggle.graphic = Picture(Add(own, "mark"));
        }
        if (Dice.Chance(3)) Listen(own, (EventTrigger)Objects.Part(own, typeof(EventTrigger)));
    }

    static Graphic Picture(GameObject own)
    {
        Objects.Part(own, typeof(CanvasRenderer));
        return (Image)Objects.Part(own, typeof(Image));
    }

    void Choose(Selectable own, Graphic picture)
    {
        own.targetGraphic = picture;
        ColorBlock colors = ColorBlock.defaultColorBlock;
        colors.normalColor = Paint();
        colors.highlightedColor = Paint();
        colors.pressedColor = Paint();
        colors.disabledColor = Paint();
        colors.colorMultiplier = 1f;
        colors.fadeDuration = Dice.Of(0f, 0.1f, 0.3f);
        Answers.Set(own, "m_Colors", colors);
        Answers.Set(own, "m_Interactable", !Dice.Chance(8));
        selectables.Add(own);
    }

    static Color Paint() => new Color(Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Of(0.5f, 1f, 1f));

    void Connect(Selectable own)
    {
        int number = all.IndexOf(own.gameObject);
        Navigation way = Navigation.defaultNavigation;
        way.mode = Dice.Of(Navigation.Mode.None, Navigation.Mode.Horizontal, Navigation.Mode.Vertical, Navigation.Mode.Automatic, Navigation.Mode.Automatic, Navigation.Mode.Explicit, Navigation.Mode.Explicit, Navigation.Mode.Explicit);
        way.selectOnUp = Another();
        way.selectOnDown = Another();
        way.selectOnLeft = Another();
        way.selectOnRight = Another();
        Answers.Set(own, "m_Navigation", way);
        GameObject other = all[3 + Dice.Roll(all.Count - 3)];
        bool switches = Dice.Chance(4);
        if (own is Button button) button.onClick.AddListener(() => { told.Say("clicks", number); if (switches) other.SetActive(!other.activeSelf); });
        else ((Toggle)own).onValueChanged.AddListener(on => { told.Say("turns", number, on); if (switches) other.SetActive(on); });
    }

    Selectable Another() => Dice.Chance(4) ? null : selectables[Dice.Roll(selectables.Count)];

    void Listen(GameObject own, EventTrigger trigger)
    {
        int number = all.IndexOf(own);
        trigger.triggers = new List<EventTrigger.Entry>();
        for (int type = 0; type <= (int)EventTriggerType.Cancel; type++)
        {
            string name = ((EventTriggerType)type).ToString();
            var entry = new EventTrigger.Entry { eventID = (EventTriggerType)type };
            entry.callback.AddListener(_ => told.Say(name, number));
            if (Dice.Chance()) trigger.triggers.Add(entry);
        }
    }

    void Use()
    {
        foreach (Selectable own in selectables) Run(own, "Awake");
        foreach (Selectable own in selectables) if (own.gameObject.activeInHierarchy) Run(own, "OnEnable");
        foreach (Selectable own in selectables) if (own is Toggle) Run(own, "Start");
        Tell();
        for (int i = 0; i < 60; i++) Step();
    }

    static void Run(object script, string message) => told.Try(message, () => Answers.Call(script, message));

    void Step()
    {
        float seconds = Dice.Of(1, 2) / 64f;
        Objects.BeginAFrame(seconds, Dice.Of(1, 2, 10, 60) / 64f);
        if (Dice.Chance(3)) mouse += new Vector2(Dice.Of(0f, 1f, 3f, -8f), Dice.Of(0f, 0f, 2f, 9f));
        if (Dice.Chance(3)) eye.Hit = Dice.Chance(4) ? null : all[2 + Dice.Roll(all.Count - 2)];
        if (eye.Hit != null && !eye.Hit.activeInHierarchy) eye.Hit = null;
        wheel = Dice.Chance(8) ? new Vector2(0f, Dice.Of(1f, -1f)) : Vector2.zero;
        for (int button = 0; button < 3; button++)
        {
            Down[button] = Dice.Chance(button == 0 ? 4 : 10);
            Up[button] = Dice.Chance(button == 0 ? 4 : 10);
        }
        Answers.Set(typeof(InputManager), "currentTick", ++tick);
        foreach (InputControl control in pad.Controls.Where(own => own != null))
        {
            control.UpdateWithState(Dice.Chance(3), tick, seconds);
            control.Commit();
        }
        foreach (TwoAxisInputControl stick in new[] { pad.LeftStick, pad.DPad })
            if (Dice.Chance(3)) Answers.Call(stick, "UpdateWithAxes", Dice.Of(0f, 0f, 1f, -1f, 0.3f, 0.6f), Dice.Of(0f, 0f, 1f, -1f, -0.4f, -0.7f), tick, seconds);
        Act();
        Run(events, "Update");
        Run(module, "Update");
        Objects.GoOnWithTheRoutines();
        Objects.EndAFrame();
        Tell();
    }

    void Act()
    {
        GameObject own = all[2 + Dice.Roll(all.Count - 2)];
        switch (Dice.Roll(12))
        {
            case 0: own.SetActive(!own.activeSelf); break;
            case 1: events.SetSelectedGameObject(Dice.Chance(3) ? null : own); break;
        }
    }

    void Tell()
    {
        GameObject selected = events.currentSelectedGameObject;
        PointerEventData pointer = PointerOf(-1);
        told.Say("selected", selected == null ? -1 : all.IndexOf(selected), "over", pointer == null || pointer.pointerEnter == null ? -1 : all.IndexOf(pointer.pointerEnter));
        told.Say(pointer == null ? new List<int>() : pointer.hovered.Select(own => all.IndexOf(own)).ToList());
        told.Say(all.Skip(2).Select(own => own.activeSelf));
        told.Say(selectables.OfType<Toggle>().Select(own => own.isOn));
        foreach (GameObject own in all.Skip(2))
        {
            Color color = own.GetComponent<CanvasRenderer>().GetColor();
            told.Say(color.r, color.g, color.b, color.a);
        }
    }

    PointerEventData PointerOf(int id)
    {
        var known = Answers.Get<Dictionary<int, PointerEventData>>(module, "m_PointerData");
        return known.TryGetValue(id, out PointerEventData own) ? own : null;
    }
}
