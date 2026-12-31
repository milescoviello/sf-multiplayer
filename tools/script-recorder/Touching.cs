using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using InControl;
using UnityEngine;

/// The controls a finger or a mouse uses on the screen: sticks, buttons, tracks and swipes that come, go and change while they
/// are held.
class Touching
{
    public static UnityEngine.Touch[] OnTheScreen = new UnityEngine.Touch[0];

    static readonly InControl.TouchManager.GizmoShowOption[] Shows = (InControl.TouchManager.GizmoShowOption[])Enum.GetValues(typeof(InControl.TouchManager.GizmoShowOption));
    static readonly Dictionary<IntPtr, float[]> Pictures = new Dictionary<IntPtr, float[]>();
    static readonly Dictionary<IntPtr, IntPtr> Shown = new Dictionary<IntPtr, IntPtr>();
    static readonly Dictionary<IntPtr, float[]> Colors = new Dictionary<IntPtr, float[]>();
    static readonly Dictionary<IntPtr, int> Orders = new Dictionary<IntPtr, int>();
    static Answers told;
    static Camera eye, looksOn;
    static float eyeDepth, reach, across;
    static int seesLayers;
    static Color gizmoColor;
    public static Action<Vector3, Vector3> DrawsLines;

    public static string GizmoColor => Text(gizmoColor);

    readonly List<TouchControl> controls = new List<TouchControl>();
    readonly Dictionary<int, Vector2> fingers = new Dictionary<int, Vector2>();
    readonly GameObject root;
    readonly TouchManager manager;
    readonly Sprite[] sprites;
    ControllerExamples.Cube cube;
    bool isManagerOn, isMouseUsed, isMouseDown, hasACube;

    delegate void Give(IntPtr own, IntPtr value);
    delegate IntPtr Get(IntPtr own);
    delegate void SetNumber(IntPtr own, int value);
    delegate int GetNumber(IntPtr own);
    delegate void GiveTouch(int index, IntPtr touch);
    delegate void Bring(IntPtr eye, IntPtr from, IntPtr to);
    delegate void Turn(float angle, IntPtr axis, IntPtr turn);
    delegate void Line(IntPtr from, IntPtr to);
    delegate IntPtr Nothing();
    delegate void Read(IntPtr value);

    public static void Begin()
    {
        Engine.On("Sprite::INTERNAL_get_rect", new Give((own, value) => Marshal.Copy(Pictures[own], 0, value, 4)));
        Engine.On("Sprite::INTERNAL_get_bounds", new Give((own, value) => Marshal.Copy(Pictures[own], 4, value, 6)));
        Engine.On("SpriteRenderer::GetSprite_INTERNAL", new Get(own => Shown.TryGetValue(own, out IntPtr shown) ? shown : IntPtr.Zero));
        Engine.On("SpriteRenderer::SetSprite_INTERNAL", new Give((own, sprite) => Shown[own] = sprite));
        Engine.On("SpriteRenderer::INTERNAL_get_color", new Give((own, color) => Marshal.Copy(Colors[own], 0, color, 4)));
        Engine.On("SpriteRenderer::INTERNAL_set_color", new Give((own, color) => Colors[own] = Numbers(color, 4)));
        Engine.On("Renderer::set_sortingOrder", new SetNumber((own, order) => Orders[own] = order));
        Engine.On("Renderer::set_sharedMaterial", new Give((own, material) => Menus.Drawn[Engine.At(own)] = (Material)Engine.At(material)));
        Engine.On("Resources::UnloadUnusedAssets", new Nothing(() => IntPtr.Zero));
        Engine.On("Input::INTERNAL_CALL_GetTouch", new GiveTouch((index, touch) => Marshal.StructureToPtr(OnTheScreen[index], touch, false)));
        Engine.On("Quaternion::INTERNAL_CALL_AngleAxis", new Turn(TurnAbout));
        Engine.On("Camera::get_current", new Nothing(() => Engine.Address(looksOn)));
        Engine.On("Camera::get_cullingMask", new GetNumber(own => seesLayers));
        Engine.On("Camera::INTERNAL_CALL_ScreenToWorldPoint", new Bring((own, from, to) => Objects.Write(to, InTheWorld(Objects.Read(from)))));
        Engine.On("Camera::INTERNAL_CALL_ViewportToWorldPoint", new Bring((own, from, to) => Objects.Write(to, SeenAt(Objects.Read(from)))));
        Engine.On("Camera::INTERNAL_CALL_ScreenToViewportPoint", new Bring((own, from, to) => Objects.Write(to, ToTheView(Objects.Read(from)))));
        Engine.On("Gizmos::INTERNAL_set_color", new Read(color => gizmoColor = ColorOf(Numbers(color, 4))));
        Engine.On("Gizmos::INTERNAL_CALL_DrawLine", new Line((from, to) => (DrawsLines ?? TellALine)(Objects.Read(from), Objects.Read(to))));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        answers.Row("TouchPool", 60, _ => Lend());
        answers.Row("TouchUtility", 100, _ => Convert());
        answers.Row("TouchControls", 600, _ => new Touching().Use());
        OnTheScreen = new UnityEngine.Touch[0];
        Pointing.Down[0] = Pointing.Up[0] = false;
        PauseMenu.Keys.Clear();
    }

    public static void RecordTheCube(Answers answers)
    {
        told = answers;
        answers.Row("TouchExample", 80, _ => new Touching { hasACube = true }.Use());
        OnTheScreen = new UnityEngine.Touch[0];
        Pointing.Down[0] = Pointing.Up[0] = false;
    }

    static float[] Numbers(IntPtr at, int count)
    {
        var numbers = new float[count];
        Marshal.Copy(at, numbers, 0, count);
        return numbers;
    }

    static Color ColorOf(float[] parts) => new Color(parts[0], parts[1], parts[2], parts[3]);

    static void TurnAbout(float angle, IntPtr axis, IntPtr turn)
    {
        float[] about = Numbers(axis, 3);
        float share = angle / 90f, rest = 1f - share;
        Marshal.Copy(new[] { about[0] * share, about[1] * share, about[2] * share, rest }, 0, turn, 4);
    }

    public static Func<Vector3, Vector3> InTheWorld = FromTheScreen;

    static Vector3 FromTheScreen(Vector3 at)
    {
        at = new Vector3(at.x * reach, at.y * reach, at.z);
        return new Vector3(at.x - 7.3f, at.y - 4.1f, at.z + eyeDepth);
    }

    public static void LookFrom(float depth, float width)
    {
        eyeDepth = depth;
        across = width;
    }

    static void TellALine(Vector3 from, Vector3 to) => told.Say("line", GizmoColor, Text(from), Text(to));

    public static Func<Vector3, Vector3> SeenAt = FromTheView;

    static Vector3 FromTheView(Vector3 at) => new Vector3(at.x * across, at.y * 9.7f, at.z + eyeDepth);

    static Vector3 ToTheView(Vector3 at) => new Vector3(at.x / 1280f, at.y / 720f, at.z);

    public static string Text(float number) => float.IsNaN(number) ? "NaN" : BitConverter.ToUInt32(BitConverter.GetBytes(number), 0).ToString("x8");

    public static string Text(params float[] numbers) => string.Join(",", numbers.Select(Text).ToArray());

    public static string Text(Vector2 at) => Text(at.x, at.y);

    public static string Text(Vector3 at) => Text(at.x, at.y, at.z);

    public static string Text(Color color) => Text(color.r, color.g, color.b, color.a);

    public static string Text(Rect area) => Text(area.x, area.y, area.width, area.height);

    static float Uneven(int most, float less) => Dice.Roll(most) / 7f - less;

    static Vector2 Point() => new Vector2(Uneven(401, 25f), Uneven(401, 25f));

    static Rect Area() => new Rect(Uneven(200, 0f), Uneven(200, 0f), Uneven(700, 0f), Uneven(700, 0f));

    static Color Paint() => new Color(Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, 1f, Dice.Roll(5) / 4f);

    static TouchUnitType Unit() => Dice.Of(TouchUnitType.Percent, TouchUnitType.Pixels);

    static TouchControlAnchor Anchor() => (TouchControlAnchor)Dice.Roll(9);

    static TouchControl.AnalogTarget Analog() => (TouchControl.AnalogTarget)Dice.Roll(4);

    static TouchControl.SnapAngles Angles() =>
        Dice.Of(TouchControl.SnapAngles.None, TouchControl.SnapAngles.Four, TouchControl.SnapAngles.Eight, TouchControl.SnapAngles.Sixteen);

    static TouchControl.ButtonTarget Button() => Dice.Of(TouchControl.ButtonTarget.None, TouchControl.ButtonTarget.Action1,
        TouchControl.ButtonTarget.Action2, TouchControl.ButtonTarget.DPadUp, TouchControl.ButtonTarget.LeftTrigger,
        TouchControl.ButtonTarget.Menu, TouchControl.ButtonTarget.Button3, TouchControl.ButtonTarget.Action9);

    static void Lend()
    {
        var pool = Dice.Chance() ? new TouchPool() : new TouchPool(Dice.Roll(3));
        for (int i = 0; i < 40; i++)
        {
            int finger = Dice.Roll(5);
            switch (Dice.Roll(4))
            {
                case 0:
                    pool.FindOrCreateTouch(finger).phase = Dice.Of(TouchPhase.Began, TouchPhase.Moved, TouchPhase.Ended);
                    break;
                case 1:
                    InControl.Touch found = pool.FindTouch(finger);
                    told.Say("FindTouch", found == null ? "nothing" : found.phase.ToString());
                    break;
                case 2:
                    pool.FreeEndedTouches();
                    break;
                default:
                    if (pool.FindTouch(finger) is InControl.Touch lent) pool.FreeTouch(lent);
                    break;
            }
            told.Say((object)pool.Touches.Select(own => own.fingerId + " " + own.phase + " " + Text(own.maximumPossiblePressure)).ToArray());
        }
    }

    static void Convert()
    {
        told.Say(Text(TouchUtility.AnchorToViewPoint((TouchControlAnchor)Dice.Roll(10))));
        told.Say(Text(TouchUtility.RoundVector(new Vector2(Dice.Roll(40) / 4f - 5f, Uneven(100, 7f)))));
        told.Say(Text(Utility.MoveColorTowards(Paint(), Paint(), Uneven(5, 0f))));
        TellASprite(Dice.Chance() ? new TouchSprite() : new TouchSprite(Uneven(100, 7f)));
        var on = Objects.Bare<GameObject>("on a layer");
        on.layer = Dice.Roll(40);
        looksOn = Objects.Bare<Camera>("eye");
        seesLayers = Dice.Of(-1, 0, 5, 1 << 31, 0x55555555);
        told.Say(Utility.GameObjectIsCulledOnCurrentCamera(on));
    }

    Touching()
    {
        Levels.Start();
        Objects.Tell = text => { };
        Curves.Clear();
        Drawing.Clear();
        Orders.Clear();
        Pictures.Clear();
        Shown.Clear();
        Colors.Clear();
        Menus.Drawn.Clear();
        BeginTheLibrary();
        sprites = new[] { MakeASprite(64f, 64f, 0.64f), MakeASprite(100f, 37f, 1f) };
        root = Objects.New("InControl");
        Objects.Part(root, typeof(InControlManager));
        manager = (TouchManager)Objects.Part(root, typeof(TouchManager));
        Look();
        ChangeTheScreen();
        int count = 1 + Dice.Roll(4);
        bool isOneLate = Dice.Chance(6);
        for (int i = 0; i < count; i++) controls.Add(MakeAControl(i));
        for (int i = 0; i < count; i++) if (!isOneLate || i + 1 < count) Objects.Send(controls[i], "OnEnable");
        if (isOneLate) controls[count - 1].transform.parent = null;
        Objects.Send(manager, "OnEnable");
        if (isOneLate)
        {
            controls[count - 1].transform.parent = root.transform;
            Objects.Send(controls[count - 1], "OnEnable");
        }
        isManagerOn = true;
        isMouseUsed = Dice.Chance(3);
    }

    public static void BeginTheLibrary()
    {
        Type one = typeof(SingletonMonoBehavior<TouchManager, InControlManager>), all = typeof(InputManager);
        Answers.Set(one, "hasInstance", false);
        Answers.Set(one, "instance", null);
        Answers.Set(typeof(TouchManager), "OnSetup", null);
        Answers.Call(all, "ResetInternal");
        Answers.Set(all, "<IsSetup>k__BackingField", true);
        Answers.Set(all, "enabled", true);
        Answers.Set(all, "applicationIsFocused", true);
        Answers.Set(all, "currentTick", 0UL);
        foreach (string time in new[] { "initialTime", "currentTime", "lastUpdateTime" }) Answers.Set(all, time, 0f);
        InputManager.InvertYAxis = false;
        InputManager.Devices = Answers.Get<List<InputDevice>>(all, "devices").AsReadOnly();
        Pointing.Mouse = Vector2.zero;
    }

    static Sprite MakeASprite(float width, float height, float across)
    {
        var own = Objects.Bare<Sprite>("sprite " + Pictures.Count);
        Pictures[Engine.Address(own)] = new[] { 0f, 0f, width, height, 0f, 0f, 0f, across / 2f, height / width * across / 2f, 0.1f };
        return own;
    }

    void Look()
    {
        Drawing.Sees = new Drawing.Eye { Size = Dice.Chance(10) ? 0f : Dice.Of(5f, 7.3f), Rect = new[] { 0f, 0f, Dice.Chance(10) ? 0f : 1f, 0f }, PixelRect = new[] { 0f, 0f, 0f, Dice.Chance(10) ? 0f : 640f } };
        eyeDepth = Dice.Of(-10f, 0f, -3.3f);
        reach = Dice.Of(0.0141f, 0.02f, 0.0077f);
        across = Dice.Of(10f, 6.7f, 14.9f);
        looksOn = Objects.New<Camera>("eye");
        eye = Dice.Chance(12) ? null : looksOn;
        if (eye != null) eye.transform.position = new Vector3(0f, 0f, eyeDepth);
        manager.touchCamera = eye;
        seesLayers = Dice.Of(-1, 32, 1);
    }

    static void ChangeTheScreen()
    {
        Drawing.ScreenWidth = Dice.Of(640, 1280, 1921);
        Drawing.ScreenHeight = Dice.Of(360, 720, 1081);
    }

    TouchControl MakeAControl(int index)
    {
        GameObject on = Objects.In(root, "control " + index);
        on.layer = Dice.Of(0, 5);
        Type kind = Dice.Of(typeof(TouchStickControl), typeof(TouchButtonControl), typeof(TouchTrackControl), typeof(TouchSwipeControl));
        var own = (TouchControl)Objects.Part(on, kind);
        for (int i = 0; i < 20; i++) Change(own);
        return own;
    }

    void Change(TouchControl control)
    {
        if (control is TouchStickControl stick) ChangeAStick(stick);
        if (control is TouchButtonControl button) ChangeAButton(button);
        if (control is TouchTrackControl track) ChangeATrack(track);
        if (control is TouchSwipeControl swipe) ChangeASwipe(swipe);
    }

    void ChangeAStick(TouchStickControl own)
    {
        switch (Dice.Roll(19))
        {
            case 0: own.Anchor = Anchor(); break;
            case 1: own.Offset = Point(); break;
            case 2: own.OffsetUnitType = Unit(); break;
            case 3: own.ActiveArea = Area(); break;
            case 4: own.AreaUnitType = Unit(); break;
            case 5: own.target = Analog(); break;
            case 6: own.snapAngles = Angles(); break;
            case 7: own.lockToAxis = (LockAxis)Dice.Roll(3); break;
            case 8: own.lowerDeadZone = Dice.Of(0f, 0.1f, 0.3f); break;
            case 9: own.upperDeadZone = Dice.Of(1f, 0.9f, 0.6f); break;
            case 10: own.inputCurve = Curve(); break;
            case 11: own.allowDragging = Dice.Chance(); break;
            case 12: own.allowDraggingAxis = (DragAxis)Dice.Roll(3); break;
            case 13: own.snapToInitialTouch = Dice.Chance(); break;
            case 14: own.resetWhenDone = Dice.Chance(); break;
            case 15: own.resetDuration = Dice.Of(0f, 0.1f, 0.3f); break;
            case 16: own.knobRange = Dice.Of(7.5f, 2.1f, 20f); break;
            case 17: ChangeASprite(own.ring); break;
            default: ChangeASprite(own.knob); break;
        }
    }

    static AnimationCurve Curve()
    {
        var keys = new Keyframe[1 + Dice.Roll(4)];
        for (int i = 0; i < keys.Length; i++) keys[i] = new Keyframe(i / 4f, Dice.Of(0f, 0.3f, 0.7f, 1f, -0.2f));
        return new AnimationCurve(keys);
    }

    void ChangeAButton(TouchButtonControl own)
    {
        switch (Dice.Roll(9))
        {
            case 0: own.Anchor = Anchor(); break;
            case 1: own.Offset = Point(); break;
            case 2: own.OffsetUnitType = Unit(); break;
            case 3: Answers.Set(own, "lockAspectRatio", Dice.Chance()); break;
            case 4: own.target = Button(); break;
            case 5: own.allowSlideToggle = Dice.Chance(); break;
            case 6: own.toggleOnLeave = Dice.Chance(); break;
            case 7: own.pressureSensitive = Dice.Chance(); break;
            default: ChangeASprite(own.button); break;
        }
    }

    static void ChangeATrack(TouchTrackControl own)
    {
        switch (Dice.Roll(7))
        {
            case 0: own.ActiveArea = Area(); break;
            case 1: own.AreaUnitType = Unit(); break;
            case 2: own.target = Analog(); break;
            case 3: own.scale = Dice.Of(1f, 0.31f, -2f); break;
            case 4: own.tapTarget = Button(); break;
            case 5:
                own.maxTapDuration = Dice.Of(0.5f, 0.05f, -1f);
                Objects.Send(own, "OnValidate");
                break;
            default: own.maxTapMovement = Dice.Of(1f, 0.1f, 30f); break;
        }
    }

    static void ChangeASwipe(TouchSwipeControl own)
    {
        switch (Dice.Roll(11))
        {
            case 0: own.ActiveArea = Area(); break;
            case 1: own.AreaUnitType = Unit(); break;
            case 2: own.sensitivity = Dice.Of(0.1f, 0f, 1f); break;
            case 3: own.target = Analog(); break;
            case 4: own.snapAngles = Angles(); break;
            case 5: own.upTarget = Button(); break;
            case 6: own.downTarget = Button(); break;
            case 7: own.leftTarget = Button(); break;
            case 8: own.rightTarget = Button(); break;
            case 9: own.tapTarget = Button(); break;
            default: own.oneSwipePerTouch = Dice.Chance(); break;
        }
    }

    void ChangeASprite(TouchSprite own)
    {
        switch (Dice.Roll(9))
        {
            case 0: own.BusySprite = Dice.Of(null, sprites[0], sprites[1]); break;
            case 1: own.IdleSprite = Dice.Of(null, sprites[0], sprites[1]); break;
            case 2: own.Sprite = Dice.Of(null, sprites[0], sprites[1]); break;
            case 3: own.BusyColor = Paint(); break;
            case 4: own.IdleColor = Paint(); break;
            case 5: own.Shape = Dice.Of(TouchSpriteShape.Oval, TouchSpriteShape.Rectangle); break;
            case 6: own.SizeUnitType = Unit(); break;
            case 7: own.Size = new Vector2(Uneven(300, 0f), Uneven(300, 0f)); break;
            default: Answers.Set(own, "lockAspectRatio", Dice.Chance()); break;
        }
    }

    void Use()
    {
        if (hasACube) cube = new ControllerExamples.Cube();
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(0.01f, 0.0166f, 0.05f), Dice.Of(0.01f, 0.0166f, 0.3f));
            Act();
            PutFingers();
            cube?.Press();
            Answers.Call(typeof(InputManager), "UpdateInternal");
            if (isManagerOn) Objects.Send(manager, "Update");
            foreach (TouchControl own in controls.Where(own => own.enabled && own.gameObject.activeInHierarchy)) Objects.Send(own, "Update");
            Objects.EndAFrame();
            TellAll();
            if (isManagerOn) cube?.Tell();
        }
    }

    void Act()
    {
        TouchControl own = controls[Dice.Roll(controls.Count)];
        switch (Dice.Roll(24))
        {
            case 0: own.enabled = !Dice.Chance(4); break;
            case 1: own.gameObject.SetActive(!Dice.Chance(4)); break;
            case 2:
                if (isManagerOn) TouchManager.ControlsEnabled = !Dice.Chance(4);
                break;
            case 3: ChangeTheScreen(); break;
            case 4: Look(); break;
            case 5: case 6: case 7: Change(own); break;
            case 8: SwitchTheManager(); break;
            case 9: manager.enableControlsOnTouch = Dice.Chance(); break;
            case 10: case 11: DrawAll(); break;
            case 12: InputManager.InvertYAxis = Dice.Chance(); break;
            case 13: TakeByHand(own); break;
        }
    }

    void SwitchTheManager()
    {
        isManagerOn = !isManagerOn;
        manager.enabled = isManagerOn;
    }

    void DrawAll()
    {
        Settings.IsPlaying = Dice.Chance();
        manager.controlsShowGizmos = Dice.Of(Shows);
        foreach (TouchControl own in controls)
        {
            Objects.Send(own, "OnDrawGizmos");
            Objects.Send(own, "OnDrawGizmosSelected");
        }
        Settings.IsPlaying = true;
    }

    static void TakeByHand(TouchControl own)
    {
        Vector3 at = Point();
        if (own is TouchStickControl stick && Dice.Chance()) stick.RingPosition = at;
        else if (own is TouchStickControl other) other.KnobPosition = at;
        if (own is TouchButtonControl button) button.ButtonPosition = at;
    }

    static float Way() => Dice.Of(0f, 1f, 3.5f, 40f, 210f) * Dice.Of(1f, -1f);

    static Vector2 OnScreen() => new Vector2(Drawing.ScreenWidth * Dice.Roll(33) / 32f, Drawing.ScreenHeight * Dice.Roll(33) / 32f);

    void PutFingers()
    {
        var found = new List<UnityEngine.Touch>();
        for (int finger = 0; finger < 3; finger++)
        {
            bool isDown = fingers.TryGetValue(finger, out Vector2 at);
            if (!isDown)
            {
                if (isMouseUsed || !Dice.Chance(5)) continue;
                at = Dice.Chance(20) ? new Vector2(-5.5f, 100f) : OnScreen();
                fingers[finger] = at;
                found.Add(Finger(finger, TouchPhase.Began, at));
                continue;
            }
            if (Dice.Chance(20)) { fingers.Remove(finger); continue; }
            at += new Vector2(Way(), Way());
            fingers[finger] = at;
            TouchPhase phase = Dice.Of(TouchPhase.Moved, TouchPhase.Moved, TouchPhase.Moved, TouchPhase.Stationary, TouchPhase.Moved, TouchPhase.Ended, TouchPhase.Canceled);
            if (phase == TouchPhase.Ended || phase == TouchPhase.Canceled) fingers.Remove(finger);
            found.Add(Finger(finger, phase, at));
        }
        OnTheScreen = found.ToArray();
        MoveTheMouse();
    }

    void MoveTheMouse()
    {
        bool wasDown = isMouseDown;
        if (isMouseUsed) isMouseDown = Dice.Chance(6) ? !isMouseDown : isMouseDown;
        Pointing.Down[0] = isMouseDown && !wasDown;
        Pointing.Up[0] = wasDown && !isMouseDown;
        PauseMenu.Keys.Clear();
        if (isMouseDown) PauseMenu.Keys.Add(-1);
        Pointing.Mouse = Pointing.Down[0] ? OnScreen() : Pointing.Mouse + new Vector2(Way(), Way());
    }

    static UnityEngine.Touch Finger(int finger, TouchPhase phase, Vector2 at)
    {
        object own = new UnityEngine.Touch();
        Action<string, object> put = (name, value) => typeof(UnityEngine.Touch).GetField("m_" + name, BindingFlags.Instance | BindingFlags.NonPublic).SetValue(own, value);
        put("FingerId", finger);
        put("Phase", phase);
        put("Position", at);
        put("TapCount", 1 + Dice.Roll(2));
        put("Pressure", Dice.Of(0f, 0.4f, 1f));
        put("maximumPossiblePressure", Dice.Of(1f, 6.7f, 0f));
        put("Radius", Dice.Of(0f, 3f));
        put("RadiusVariance", Dice.Of(0f, 0.5f));
        put("AltitudeAngle", Dice.Of(0f, 0.7f));
        put("AzimuthAngle", Dice.Of(0f, 0.9f));
        return (UnityEngine.Touch)own;
    }

    void TellAll()
    {
        told.Say("devices", InputManager.Devices.Count, InputManager.ActiveDevice.Name, InputManager.ActiveDevice.LastChangeTick);
        if (isManagerOn) TellTheManager();
        for (int i = 0; i < controls.Count; i++)
        {
            TouchControl own = controls[i];
            told.Say("control", i, own.enabled, own.gameObject.activeInHierarchy, Text(own.transform.position));
            if (own is TouchStickControl stick)
            {
                told.Say("stick", stick.IsActive, stick.IsNotActive, Text(stick.RingPosition), Text(stick.KnobPosition), stick.Anchor, Text(stick.Offset), stick.OffsetUnitType, Text(stick.ActiveArea), stick.AreaUnitType);
                TellASprite(stick.ring);
                TellASprite(stick.knob);
            }
            if (own is TouchButtonControl button)
            {
                told.Say("button", Text(button.ButtonPosition), button.Anchor, Text(button.Offset), button.OffsetUnitType);
                TellASprite(button.button);
            }
            if (own is TouchTrackControl track) told.Say("track", Text(track.ActiveArea), track.AreaUnitType, Text(track.maxTapDuration));
            if (own is TouchSwipeControl swipe) told.Say("swipe", Text(swipe.ActiveArea), swipe.AreaUnitType);
        }
        foreach (SpriteRenderer own in controls.SelectMany(own => own.GetComponentsInChildren<SpriteRenderer>(true).OrderBy(sprite => sprite.name, StringComparer.Ordinal))) TellAnObject(own);
    }

    void TellTheManager()
    {
        told.Say("screen", Text(TouchManager.ScreenSize), Text(TouchManager.HalfScreenSize), Text(TouchManager.ViewSize), Text(TouchManager.PercentToWorld, TouchManager.HalfPercentToWorld, TouchManager.PixelToWorld, TouchManager.HalfPixelToWorld));
        told.Say("points", Text(TouchManager.ScreenToWorldPoint(new Vector2(3f, 5f))), Text(TouchManager.ViewToWorldPoint(new Vector2(0.3f, 0.7f))), Text(TouchManager.ScreenToViewPoint(new Vector2(31f, 7f))));
        told.Say("touches", TouchManager.ControlsEnabled, TouchManager.ControlsShowGizmos, TouchManager.TouchCount, TouchManager.GetTouchByFingerId(1) == null ? "nothing" : TouchManager.GetTouchByFingerId(1).phase.ToString());
        for (int i = 0; i < TouchManager.TouchCount; i++) TellATouch(TouchManager.GetTouch(i));
        InputDevice device = TouchManager.Device;
        told.Say("device", device.Name, device.LastChangeTick, device.IsAttached, device.Controls.Count);
        foreach (InputControl own in device.Controls.Where(own => own.RawValue != 0f || own.LastValue != 0f || own.IsPressed)) told.Say(own.Handle, Text(own.RawValue, own.Value, own.LastValue), own.IsPressed, own.WasPressed, own.WasRepeated, own.UpdateTick);
    }

    static void TellATouch(InControl.Touch own) => told.Say("touch", own.fingerId, own.phase, own.tapCount, Text(own.position), Text(own.deltaPosition), Text(own.lastPosition),
        Text(own.deltaTime), own.updateTick, own.type, Text(own.altitudeAngle, own.azimuthAngle, own.maximumPossiblePressure, own.pressure, own.radius, own.radiusVariance, own.normalizedPressure));

    static void TellASprite(TouchSprite own) => told.Say("sprite", own.Dirty, own.Ready, own.State, own.BusySprite, own.IdleSprite, Text(own.BusyColor), Text(own.IdleColor),
        own.Shape, own.SizeUnitType, Text(own.Size), Text(own.WorldSize), Text(own.Position));

    static void TellAnObject(SpriteRenderer own) => told.Say("object", own.name, own.sprite, Text(own.color), Orders[Engine.Address(own)], own.gameObject.layer, Text(own.transform.localPosition), Text(own.transform.localScale));
}
