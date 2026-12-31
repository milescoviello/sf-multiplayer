using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using TMPro;
using TMPro.Examples;
using UnityEngine;
using UnityEngine.EventSystems;

/// The example scripts of the text library, on texts whose letters lie anywhere.
static class TextExamples
{
    static readonly FieldInfo Seconds = typeof(WaitForSeconds).GetField("m_Seconds", BindingFlags.Instance | BindingFlags.NonPublic);
    static readonly List<string> Logged = new List<string>();
    static Answers told;
    static IEnumerator routine;
    static float glow;
    static Matrix4x4 around;
    static int character, word, line, link, frameRate;
    static Camera seenBy;
    static bool isOver;
    static Vector3 onThePlane;
    static DateTime now;

    public static void Record(Answers answers)
    {
        told = answers;
        Texts.Use();
        Objects.Take = own => { routine = own; Go(); };
        Action[] undo =
        {
            Engine.Instead(typeof(Debug), new Action<object>(Log).Method),
            Engine.Instead(typeof(Material), new Action<Material, int, float>(SetFloatImpl).Method),
            Engine.Instead(typeof(Material), typeof(TextExamples).GetMethod("INTERNAL_CALL_SetMatrixImpl", BindingFlags.Static | BindingFlags.NonPublic)),
            Engine.Instead(typeof(Renderer), new Func<Renderer, Material>(get_material).Method),
            Engine.Instead(typeof(Application), new Action<int>(set_targetFrameRate).Method),
            Engine.Instead(typeof(TMP_TextUtilities), new Func<RectTransform, Vector3, Camera, bool>(IsIntersectingRectTransform).Method),
            Engine.Instead(typeof(TMP_TextUtilities), new Func<TMP_Text, Vector3, Camera, bool, int>(FindIntersectingCharacter).Method),
            Engine.Instead(typeof(TMP_TextUtilities), new Func<TMP_Text, Vector3, Camera, int>(FindIntersectingWord).Method),
            Engine.Instead(typeof(TMP_TextUtilities), new Func<TMP_Text, Vector3, Camera, int>(FindIntersectingLine).Method),
            Engine.Instead(typeof(TMP_TextUtilities), new Func<TMP_Text, Vector3, Camera, int>(FindIntersectingLink).Method),
            Engine.Instead(typeof(RectTransformUtility), typeof(TextExamples).GetMethod("ScreenPointToWorldPointInRectangle", BindingFlags.Static | BindingFlags.NonPublic)),
            Engine.Instead(typeof(DateTime), new Func<DateTime>(get_Now).Method),
            Engine.Instead(typeof(TMP_InputField), new Action<TMP_InputField, string>(set_text).Method),
            Engine.Instead(typeof(TMP_InputField), new Action<TMP_InputField>(ActivateInputField).Method),
            Engine.Instead(typeof(UnityEngine.UI.Scrollbar), new Action<UnityEngine.UI.Scrollbar, float>(set_value).Method),
        };
        answers.Row("TMPro.Examples.VertexJitter", 60, _ => Bend<VertexJitter>(own => { own.AngleMultiplier = Much(); own.SpeedMultiplier = Much(); own.CurveScale = Much(); }));
        answers.Row("TMPro.Examples.VertexZoom", 60, _ => Bend<VertexZoom>(own => { own.AngleMultiplier = Much(); own.SpeedMultiplier = Much(); own.CurveScale = Much(); }));
        answers.Row("TMPro.Examples.VertexShakeA", 60, _ => Bend<VertexShakeA>(own => { own.AngleMultiplier = Much(); own.SpeedMultiplier = Much(); own.ScaleMultiplier = Much(); own.RotationMultiplier = Much(); }));
        answers.Row("TMPro.Examples.VertexShakeB", 60, _ => Bend<VertexShakeB>(own => { own.AngleMultiplier = Much(); own.SpeedMultiplier = Much(); own.CurveScale = Much(); }));
        answers.Row("TMPro.Examples.VertexColorCycler", 60, _ => Bend<VertexColorCycler>(own => { }));
        answers.Row("TMPro.Examples.WarpTextExample", 80, _ => Bow<WarpTextExample>(own => own.CurveScale = Much(), (own, curve) => own.VertexCurve = curve));
        answers.Row("TMPro.Examples.SkewTextExample", 80, _ => Bow<SkewTextExample>(own => { own.CurveScale = Much(); own.ShearAmount = Much(); }, (own, curve) => own.VertexCurve = curve));
        answers.Row("TMPro.Examples.TeleType", 40, _ => Type());
        answers.Row("TMPro.Examples.TextConsoleSimulator", 60, _ => Reveal());
        answers.Row("TMPro.Examples.ObjectSpin", 60, _ => Spin());
        answers.Row("TMPro.Examples.ShaderPropAnimator", 40, _ => Shine());
        answers.Row("TMPro.Examples.SimpleScript", 60, _ => Count());
        answers.Row("TMPro.Examples.Benchmark01", 24, _ => Measure());
        answers.Row("TMPro.Examples.Spawners", 80, _ => Spawn());
        answers.Row("TMPro.Examples.TextMeshProFloatingText", 60, _ => Float());
        answers.Row("TMPro.Examples.TMP_ExampleScript_01", 40, _ => Write());
        answers.Row("TMPro.Examples.TMP_FrameRateCounter", 60, _ => CountTheFrames());
        answers.Row("TMPro.Examples.TMP_TextEventCheck", 60, _ => Hear());
        answers.Row("TMPro.Examples.TMP_TextSelector_A", 80, _ => SelectInTheScene());
        answers.Row("TMPro.Examples.TMP_TextSelector_B", 80, _ => SelectOnTheCanvas());
        answers.Row("TMPro.Examples.CameraController", 120, _ => Follow());
        answers.Row("EnvMapAnimator", 30, _ => TurnTheEnvironment());
        answers.Row("ChatController", 40, _ => Chat());
        answers.Row("TMPro.TMP_TextEventHandler", 100, _ => TellWhatIsUnderThePointer());
        answers.Row("TMPro.TMP_DigitValidator", 100, _ => Validate());
        foreach (Action one in undo.Reverse()) one();
        Objects.Take = null;
        Texts.Leave();
        PauseMenu.Keys.Clear();
        Settings.WentDown.Clear();
        Touching.OnTheScreen = new Touch[0];
    }

    static void Log(object message) => told.Say("logs", message);

    static void SetFloatImpl(Material own, int name, float value) => glow = value;

    static void INTERNAL_CALL_SetMatrixImpl(Material own, int name, ref Matrix4x4 value) => around = value;

    static Material get_material(Renderer own) => Menus.Drawn[own];

    static void set_targetFrameRate(int value) => frameRate = value;

    static bool IsIntersectingRectTransform(RectTransform own, Vector3 at, Camera eye)
    {
        seenBy = eye;
        return isOver;
    }

    static int FindIntersectingLine(TMP_Text own, Vector3 at, Camera eye) => line;

    static int FindIntersectingCharacter(TMP_Text own, Vector3 at, Camera eye, bool visibleOnly) => character;

    static int FindIntersectingWord(TMP_Text own, Vector3 at, Camera eye) => word;

    static int FindIntersectingLink(TMP_Text own, Vector3 at, Camera eye) => link;

    static bool ScreenPointToWorldPointInRectangle(RectTransform own, Vector2 at, Camera eye, out Vector3 found)
    {
        found = onThePlane;
        return true;
    }

    static DateTime get_Now() => now;

    static void set_text(TMP_InputField own, string text) => told.Say("the input says", text);

    static void ActivateInputField(TMP_InputField own) => told.Say("the input is active");

    static void set_value(UnityEngine.UI.Scrollbar own, float value) => told.Say("scrolls to", value);

    static float Much() => Dice.Of(1f, 0f, 2.5f, -0.3f);

    static void Begin()
    {
        Levels.Start();
        Texts.Clear();
        routine = null;
        frameRate = 0;
        Objects.New<Camera>("eye");
    }

    static void Go()
    {
        IEnumerator own = routine;
        bool moves = false;
        try { moves = own.MoveNext(); }
        catch (Exception failed)
        {
            if (Environment.GetEnvironmentVariable("SF_WHY") != null) Console.Error.WriteLine(failed);
        }
        if (!ReferenceEquals(own, routine)) return;
        if (!moves) routine = null;
        if (!moves) told.Say("ends");
        else if (own.Current == null) told.Say("waits for a frame");
        else if (own.Current is WaitForSeconds) told.Say("waits", (float)Seconds.GetValue(own.Current));
        else told.Say("waits for the end");
    }

    static void Bend<T>(Action<T> choose) where T : MonoBehaviour
    {
        Begin();
        var label = Texts.Text<TextMeshPro>("label");
        var other = Texts.Text<TextMeshPro>("other");
        T own = (T)Objects.Part(label.gameObject, typeof(T));
        choose(own);
        Texts.LayOut(label);
        Objects.Send(own, "Awake");
        Objects.Send(own, "OnEnable");
        Objects.Send(own, "Start");
        Texts.TellTheShapes(told, label);
        bool listens = true;
        for (int i = 0; i < 8 && routine != null; i++)
        {
            switch (Dice.Roll(6))
            {
                case 0: Texts.LayOut(label); TMPro_EventManager.ON_TEXT_CHANGED(label); break;
                case 1: TMPro_EventManager.ON_TEXT_CHANGED(other); break;
                case 2: Objects.Send(own, listens ? "OnDisable" : "OnEnable"); listens = !listens; break;
                case 3: choose(own); break;
            }
            Go();
            Texts.TellTheShapes(told, label);
        }
        if (listens) Objects.Send(own, "OnDisable");
    }

    static AnimationCurve Steps()
    {
        float[] pauses = Dice.Some(1, 3, _ => Dice.Of(0.25f, 0.5f));
        var keys = new Keyframe[pauses.Length + 1];
        for (int i = 0; i < pauses.Length; i++) keys[i + 1].time = keys[i].time + pauses[i];
        for (int i = 0; i < keys.Length; i++) keys[i].value = Dice.Of(-2f, -0.5f, 0f, 0.3f, 1f, 1.7f);
        return new AnimationCurve(keys);
    }

    static void Bow<T>(Action<T> choose, Action<T, AnimationCurve> bend) where T : MonoBehaviour
    {
        Begin();
        Curves.Clear();
        var label = Texts.Text<TextMeshPro>("label");
        T own = (T)Objects.Part(label.gameObject, typeof(T));
        if (Dice.Chance()) bend(own, Steps());
        choose(own);
        Texts.LayOut(label);
        Objects.Send(own, "Awake");
        Objects.Send(own, "Start");
        Texts.TellTheShapes(told, label);
        for (int i = 0; i < 6; i++)
        {
            switch (Dice.Roll(5))
            {
                case 0: label.havePropertiesChanged = true; break;
                case 1: bend(own, Steps()); break;
                case 2: choose(own); break;
            }
            Go();
            Texts.TellTheShapes(told, label);
        }
    }

    static void Type()
    {
        Begin();
        var label = Texts.Text<TextMeshPro>("label");
        var own = (TeleType)Objects.Part(label.gameObject, typeof(TeleType));
        Objects.Send(own, "Awake");
        Texts.TellTheText(told, label);
        Objects.Take((IEnumerator)Answers.Call(own, "Start"));
        for (int i = 0; i < 40; i++)
        {
            told.Say(Texts.Shown(label), label.maxVisibleCharacters);
            Go();
        }
    }

    static void Reveal()
    {
        Begin();
        var label = Texts.Text<TextMeshPro>("label");
        var own = (TextConsoleSimulator)Objects.Part(label.gameObject, typeof(TextConsoleSimulator));
        Objects.Send(own, "Awake");
        bool listens = Dice.Chance();
        if (listens) Objects.Send(own, "OnEnable");
        if (Dice.Chance()) Objects.Send(own, "Start");
        else Objects.Take((IEnumerator)Answers.Call(own, "RevealWords", label));
        for (int i = 0; i < 40; i++)
        {
            told.Say(label.maxVisibleCharacters);
            if (Dice.Chance(6))
            {
                Texts.LayOut(label);
                TMPro_EventManager.ON_TEXT_CHANGED(label);
            }
            if (Dice.Chance(9))
            {
                Objects.Send(own, listens ? "OnDisable" : "OnEnable");
                listens = !listens;
            }
            Go();
            if (routine == null) break;
        }
        if (listens) Objects.Send(own, "OnDisable");
    }

    static float[] Turn(Transform own) => new[] { own.rotation.x, own.rotation.y, own.rotation.z, own.rotation.w };

    static float[] At(Transform own) => new[] { own.position.x, own.position.y, own.position.z };

    static float Pace() => Dice.Of(1f / 60f, 0.02f, 0.1f, 0.3f);

    static void Stand(Transform own)
    {
        own.position = Texts.Spot();
        own.rotation = new Quaternion(Dice.Roll(4) / 7f, Dice.Roll(4) / 7f, Dice.Roll(4) / 7f, 1f);
    }

    static void Spin()
    {
        Begin();
        var own = Objects.New<ObjectSpin>("spins");
        own.SpinSpeed = Dice.Of(5f, 0f, -33.3f);
        own.RotationRange = Dice.Of(15, 0, 90);
        own.Motion = Dice.Of(ObjectSpin.MotionType.Rotation, ObjectSpin.MotionType.BackAndForth, ObjectSpin.MotionType.Translation);
        Stand(own.transform);
        if (Dice.Chance())
        {
            Texts.Lamp = new Color(Dice.Roll(300) / 255f, Dice.Roll(256) / 255f, Dice.Roll(256) / 255f, Dice.Roll(256) / 255f);
            Objects.Part(own.gameObject, typeof(Light));
        }
        Objects.Send(own, "Awake");
        Color32 color = Answers.Get<Color32>(own, "m_lightColor");
        told.Say(new[] { color.r, color.g, color.b, color.a });
        for (int i = 0; i < 12; i++)
        {
            Objects.BeginAFrame(Pace(), 0f);
            Objects.Send(own, "Update");
            Vector3 before = Answers.Get<Vector3>(own, "m_prevPOS");
            told.Say(At(own.transform), Turn(own.transform), new[] { before.x, before.y, before.z }, Answers.Get<int>(own, "frames"));
        }
    }

    static void Shine()
    {
        Begin();
        Curves.Clear();
        var own = Objects.New<ShaderPropAnimator>("shines");
        Menus.Drawn[Objects.Part(own.gameObject, typeof(MeshRenderer))] = Objects.Bare<Material>("glow");
        own.GlowCurve = Steps();
        Objects.Send(own, "Awake");
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            told.Say(glow, own.m_frame);
            Objects.BeginAFrame(Pace(), 0f);
            Go();
        }
    }

    static void Count()
    {
        Begin();
        var own = Objects.New<SimpleScript>("counts");
        Objects.Send(own, "Start");
        TMP_Text label = own.GetComponent<TextMeshPro>();
        Texts.TellTheText(told, label);
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(Dice.Of(0f, 1f / 60f, 0.3f, 77.77f, 450f), 0f);
            Objects.Send(own, "Update");
            told.Say(Texts.Shown(label));
        }
    }

    static void Measure()
    {
        Begin();
        GameObject on = Objects.New("measured");
        int kind = Dice.Roll(3);
        TMP_FontAsset font = Dice.Chance() ? Texts.AnAsset("own") : null;
        Font old = Dice.Chance() ? Texts.AFont("old") : null;
        foreach (string path in new[] { "Fonts/ARIAL", "Fonts & Materials/LiberationSans SDF - Drop Shadow", "Fonts & Materials/LiberationSans SDF - BEVEL" })
            if (Dice.Chance(5)) Texts.Missing.Add(path);
        bool isOnACanvas = Dice.Chance();
        MonoBehaviour own;
        if (isOnACanvas) own = Set((Benchmark01_UGUI)Objects.Part(on, typeof(Benchmark01_UGUI)), script => { script.BenchmarkType = kind; script.TMProFont = font; script.TextMeshFont = old; });
        else own = Set((Benchmark01)Objects.Part(on, typeof(Benchmark01)), script => { script.BenchmarkType = kind; script.TMProFont = font; script.TextMeshFont = old; });
        Objects.Take((IEnumerator)Answers.Call(own, "Start"));
        for (int i = 0; i < 1100 && routine != null; i++)
        {
            if (i == 1050) JumpToTheEnd();
            var label = on.GetComponent<TMP_Text>();
            var text = on.GetComponent<TextMesh>();
            var drawn = on.GetComponent<UnityEngine.UI.Text>();
            if (label != null) Texts.TellTheText(told, label);
            if (text != null) Texts.TellTheOldText(told, text);
            if (drawn != null) told.Say(drawn.text, drawn.font, drawn.fontSize, drawn.alignment);
            Go();
        }
    }

    /// The scripts go on for a million frames.
    static void JumpToTheEnd()
    {
        FieldInfo counter = routine.GetType().GetFields(BindingFlags.Instance | BindingFlags.NonPublic).First(field => field.Name.StartsWith("<i>"));
        counter.SetValue(routine, 999990);
    }

    static T Set<T>(T own, Action<T> change)
    {
        change(own);
        return own;
    }

    static void TellTheObject(GameObject own)
    {
        told.Say(own, At(own.transform), new[] { own.transform.localScale.x, own.transform.localScale.y, own.transform.localScale.z }, own.GetComponent<Canvas>() != null);
        var label = own.GetComponentInChildren<TMP_Text>();
        var text = own.GetComponent<TextMesh>();
        var floats = own.GetComponent<TextMeshProFloatingText>();
        if (label != null) Texts.TellTheText(told, label);
        if (text != null) Texts.TellTheOldText(told, text);
        if (floats != null) told.Say(floats.SpawnType, Answers.Get<GameObject>(floats, "m_floatingText"));
    }

    static void Spawn()
    {
        Begin();
        if (Dice.Chance(4)) Texts.Missing.Add("Fonts/ARIAL");
        Font font = Dice.Chance(4) ? null : Texts.AFont("the font");
        GameObject on = Objects.New("spawner");
        on.transform.position = Texts.Spot();
        Drawing.ScreenWidth = Dice.Of(1920, 1366, 333);
        Drawing.ScreenHeight = Dice.Of(1080, 767, 41);
        int kind = Dice.Roll(4), count = Dice.Roll(4);
        MonoBehaviour own;
        switch (Dice.Roll(4))
        {
            case 0: own = Set((Benchmark02)Objects.Part(on, typeof(Benchmark02)), script => { script.SpawnType = kind; script.NumberOfNPC = count; }); break;
            case 1: own = Set((Benchmark03)Objects.Part(on, typeof(Benchmark03)), script => { script.SpawnType = kind; script.NumberOfNPC = count; script.TheFont = font; }); break;
            case 2: own = Set((Benchmark04)Objects.Part(on, typeof(Benchmark04)), script => { script.SpawnType = kind / 2; script.MinPointSize = Dice.Of(12, 7); script.MaxPointSize = Dice.Of(64, 20); script.Steps = Dice.Of(4, 9); }); break;
            default: own = Set((TextMeshSpawner)Objects.Part(on, typeof(TextMeshSpawner)), script => { script.SpawnType = kind; script.NumberOfNPC = count; script.TheFont = font; }); break;
        }
        GameObject[] before = Objects.Every<GameObject>().ToArray();
        Objects.Send(own, "Awake");
        try { Objects.Send(own, "Start"); }
        catch (Exception) { told.Say("fails"); }
        foreach (GameObject made in Objects.Every<GameObject>().Except(before).ToArray().Where(made => made.transform.parent == null && !made.name.EndsWith("floating text")).ToArray()) TellTheObject(made);
        told.Say(Texts.Tall);
    }

    static void Float()
    {
        Begin();
        if (Dice.Chance(6)) Texts.Missing.Add("Fonts/ARIAL");
        Camera eye = Objects.FirstOf<Camera>();
        Stand(eye.transform);
        var own = Objects.New<TextMeshProFloatingText>("npc");
        Stand(own.transform);
        own.SpawnType = Dice.Roll(4) % 3;
        Objects.Send(own, "Awake");
        GameObject floating = Answers.Get<GameObject>(own, "m_floatingText");
        Objects.BeginAFrame(Pace(), 0f);
        try { Objects.Send(own, "Start"); }
        catch (Exception) { told.Say("ends"); }
        for (int i = 0; i < 60; i++)
        {
            var label = floating.GetComponent<TextMeshPro>();
            var text = floating.GetComponent<TextMesh>();
            told.Say(floating, At(floating.transform), Turn(floating.transform), At(own.transform), Turn(own.transform));
            if (label != null) Texts.TellTheText(told, label);
            if (text != null) Texts.TellTheOldText(told, text);
            if (routine == null) break;
            if (Dice.Chance(6)) Stand(eye.transform);
            Objects.BeginAFrame(Pace(), 0f);
            Go();
        }
    }

    static void Write()
    {
        Begin();
        GameObject on = Objects.New("example");
        var own = (TMP_ExampleScript_01)Objects.Part(on, typeof(TMP_ExampleScript_01));
        own.ObjectType = Dice.Of(TMP_ExampleScript_01.objectType.TextMeshPro, TMP_ExampleScript_01.objectType.TextMeshProUGUI);
        own.isStatic = Dice.Chance(3);
        if (Dice.Chance())
        {
            if (own.ObjectType == TMP_ExampleScript_01.objectType.TextMeshPro) on.AddComponent<TextMeshPro>();
            else on.AddComponent<TextMeshProUGUI>();
            on.GetComponent<TMP_Text>().extraPadding = true;
        }
        Objects.Send(own, "Awake");
        Answers.Set(own, "count", Dice.Of(0, 990, 123456, int.MaxValue - 3));
        for (int i = 0; i < 12; i++)
        {
            Texts.TellTheText(told, on.GetComponent<TMP_Text>());
            Objects.Send(own, "Update");
        }
    }

    static void CountTheFrames()
    {
        Begin();
        Touching.LookFrom(Dice.Of(-10f, 0f, -3.3f), Dice.Of(10f, 6.7f, 14.9f));
        GameObject on = Objects.New("counter");
        int kind = Dice.Roll(3), corner = Dice.Roll(4);
        float interval = Dice.Of(5f, 0f, 0.7f);
        MonoBehaviour own;
        if (kind == 0) own = Set((TMP_FrameRateCounter)Objects.Part(on, typeof(TMP_FrameRateCounter)), script => { script.AnchorPosition = (TMP_FrameRateCounter.FpsCounterAnchorPositions)corner; script.UpdateInterval = interval; });
        else if (kind == 1) own = Set((TMP_UiFrameRateCounter)Objects.Part(on, typeof(TMP_UiFrameRateCounter)), script => { script.AnchorPosition = (TMP_UiFrameRateCounter.FpsCounterAnchorPositions)corner; script.UpdateInterval = interval; });
        else own = Set((TMPro_InstructionOverlay)Objects.Part(on, typeof(TMPro_InstructionOverlay)), script => script.AnchorPosition = (TMPro_InstructionOverlay.FpsCounterAnchorPositions)corner);
        Objects.Send(own, "Awake");
        told.Say(frameRate);
        GameObject made = Objects.Every<GameObject>().First(any => any.name == "Frame Counter");
        TMP_Text label = made.GetComponent<TMP_Text>();
        if (kind < 2) Objects.Send(own, "Start");
        for (int i = 0; i < 15; i++)
        {
            Texts.TellTheText(told, label);
            told.Say(At(made.transform), Turn(made.transform), Texts.AnchorsOf(made.transform), made.transform.parent.gameObject);
            if (kind == 2)
            {
                told.Say(made.GetComponent<TextContainer>().anchorPosition);
                break;
            }
            if (Dice.Chance(4))
            {
                corner = Dice.Roll(4);
                if (kind == 0) ((TMP_FrameRateCounter)own).AnchorPosition = (TMP_FrameRateCounter.FpsCounterAnchorPositions)corner;
                else ((TMP_UiFrameRateCounter)own).AnchorPosition = (TMP_UiFrameRateCounter.FpsCounterAnchorPositions)corner;
            }
            Objects.BeginAFrame(0f, Dice.Of(0f, 0.004f, 1f / 60f, 0.02f, 0.3f));
            Objects.Send(own, "Update");
        }
    }

    static void Hear()
    {
        Begin();
        GameObject on = Objects.New("hears");
        var own = (TMP_TextEventCheck)Objects.Part(on, typeof(TMP_TextEventCheck));
        var handler = (TMP_TextEventHandler)Objects.Part(on, typeof(TMP_TextEventHandler));
        for (int i = 0; i < 12; i++)
        {
            own.TextEventHandler = Dice.Chance(4) ? null : handler;
            if (Dice.Chance()) Objects.Send(own, "OnEnable");
            int first = Dice.Roll(9) - 1, length = Dice.Roll(200);
            string text = Dice.Of("", "abc", "a \"b\"");
            switch (Dice.Roll(4))
            {
                case 0: handler.onCharacterSelection.Invoke(Dice.Of('a', '[', '\u00e9'), first); break;
                case 1: handler.onWordSelection.Invoke(text, first, length); break;
                case 2: handler.onLineSelection.Invoke(text, first, length); break;
                default: handler.onLinkSelection.Invoke(Dice.Of("id_01", ""), text, first); break;
            }
            Objects.Send(own, "OnDisable");
        }
    }

    static void Point(TMP_Text label)
    {
        PauseMenu.Keys.Clear();
        if (Dice.Chance()) PauseMenu.Keys.Add((int)Dice.Of(KeyCode.LeftShift, KeyCode.RightShift));
        isOver = !Dice.Chance(5);
        character = Dice.Roll(label.textInfo.characterCount + 1) - 1;
        word = Dice.Roll(label.textInfo.wordCount + 1) - 1;
        link = Dice.Roll(label.textInfo.linkCount + 1) - 1;
        onThePlane = Texts.Spot();
    }

    static void SelectInTheScene()
    {
        Begin();
        var label = Texts.Text<TextMeshPro>("label");
        var own = (TMP_TextSelector_A)Objects.Part(label.gameObject, typeof(TMP_TextSelector_A));
        Objects.Send(own, "Awake");
        for (int i = 0; i < 12; i++)
        {
            Point(label);
            told.Try("picks", () => Objects.Send(own, "LateUpdate"));
            if (Dice.Chance(4)) ((IPointerEnterHandler)own).OnPointerEnter(null);
            if (Dice.Chance(4)) ((IPointerExitHandler)own).OnPointerExit(null);
            told.Say(Answers.Get<bool>(own, "m_isHoveringObject"));
            Texts.TellTheShapes(told, label);
        }
    }

    static void SelectOnTheCanvas()
    {
        Begin();
        Texts.Seen = Dice.Chance() ? Objects.FirstOf<Camera>() : null;
        GameObject canvas = Objects.New<Canvas>("canvas").gameObject;
        var label = Texts.Text<TextMeshProUGUI>("label");
        var other = Texts.Text<TextMeshProUGUI>("other");
        label.transform.SetParent(canvas.transform, false);
        Texts.LayOut(label);
        GameObject prefab = Objects.New("popup");
        Answers.Set(Objects.In<TextMeshProUGUI>(prefab, "text"), "m_text", "");
        var own = (TMP_TextSelector_B)Objects.Part(label.gameObject, typeof(TMP_TextSelector_B));
        own.TextPopup_Prefab_01 = (RectTransform)prefab.transform;
        Objects.Send(own, "Awake");
        Objects.Send(own, "OnEnable");
        TMPro_EventManager.ON_TEXT_CHANGED(label);
        var popup = Answers.Get<RectTransform>(own, "m_TextPopup_RectTransform");
        var says = Answers.Get<TextMeshProUGUI>(own, "m_TextPopup_TMPComponent");
        told.Say(popup.parent.gameObject, popup.gameObject);
        for (int i = 0; i < 14; i++)
        {
            Point(label);
            if (Dice.Chance(6)) TMPro_EventManager.ON_TEXT_CHANGED(Dice.Chance() ? label : other);
            if (!Dice.Chance(3)) ((IPointerEnterHandler)own).OnPointerEnter(null);
            if (Dice.Chance(6)) ((IPointerExitHandler)own).OnPointerExit(null);
            ((IPointerClickHandler)own).OnPointerClick(null);
            ((IPointerUpHandler)own).OnPointerUp(null);
            Objects.Send(own, "LateUpdate");
            told.Say(popup.gameObject.activeSelf, At(popup), says.text);
            Texts.TellTheShapes(told, label);
        }
        Objects.Send(own, "OnDisable");
    }

    static Touch AFinger()
    {
        object own = new Touch();
        Answers.Set(own, "m_Position", new Vector2(Dice.Roll(1920), Dice.Roll(1080)));
        Answers.Set(own, "m_PositionDelta", new Vector2((Dice.Roll(41) - 20) / 3f, (Dice.Roll(41) - 20) / 3f));
        Answers.Set(own, "m_Phase", Dice.Of(TouchPhase.Moved, TouchPhase.Moved, TouchPhase.Stationary));
        return (Touch)own;
    }

    static float Moved() => Dice.Of(0f, 0.005f, 0.3f, -0.7f, 3.3f, 90f, -120f);

    static void Follow()
    {
        Begin();
        var own = Objects.New<CameraController>("camera");
        Stand(own.transform);
        var targets = Enumerable.Range(0, 2).Select(i => Objects.New("target " + i)).ToList();
        foreach (GameObject target in targets)
        {
            Objects.Part(target, typeof(BoxCollider));
            Stand(target.transform);
        }
        if (Dice.Chance()) own.CameraTarget = targets[0].transform;
        own.CameraMode = (CameraController.CameraModes)Dice.Roll(3);
        own.MovementSmoothing = Dice.Chance();
        own.RotationSmoothing = Dice.Chance();
        own.MovementSmoothingValue = Dice.Of(25f, 0f, 3.3f);
        own.MoveSensitivity = Dice.Of(2f, 0.7f);
        IsPhone(Dice.Chance(4));
        Objects.Send(own, "Awake");
        told.Say(frameRate, Texts.TouchesAreTheMouse);
        Objects.Send(own, "Start");
        for (int i = 0; i < 25; i++)
        {
            Objects.BeginAFrame(Dice.Of(1f / 60f, 0.02f, 0.1f), 0f);
            PauseMenu.Keys.Clear();
            Settings.WentDown.Clear();
            if (Dice.Chance()) PauseMenu.Keys.Add((int)Dice.Of(KeyCode.LeftShift, KeyCode.RightShift));
            foreach (KeyCode key in new[] { KeyCode.I, KeyCode.F, KeyCode.S }) if (Dice.Chance(9)) Settings.WentDown.Add(key);
            for (int button = 0; button < 3; button++) if (Dice.Chance(3)) PauseMenu.Keys.Add(-1 - button);
            Texts.Axes["Mouse ScrollWheel"] = Dice.Of(0f, 0f, 0.1f, -0.2f, 0.005f);
            Texts.Axes["Mouse X"] = Moved();
            Texts.Axes["Mouse Y"] = Moved();
            Touching.OnTheScreen = Dice.Some(0, 3, _ => AFinger());
            Texts.UnderTheMouse = Dice.Chance() ? null : Dice.Of(targets.ToArray());
            Objects.Send(own, "LateUpdate");
            told.Say(At(own.transform), Turn(own.transform), own.CameraTarget.gameObject, At(own.CameraTarget), Turn(own.CameraTarget));
            told.Say(own.FollowDistance, own.ElevationAngle, own.OrbitalAngle, own.CameraMode, own.MovementSmoothing);
        }
        IsPhone(false);
    }

    static void IsPhone(bool yes) => Answers.Set(typeof(Drawing), "IsMobile", yes);

    static void TurnTheEnvironment()
    {
        Begin();
        var label = Texts.Text<TextMeshPro>("label");
        var own = (EnvMapAnimator)Objects.Part(label.gameObject, typeof(EnvMapAnimator));
        own.RotationSpeeds = Texts.Spot();
        Objects.Send(own, "Awake");
        Objects.Take((IEnumerator)Answers.Call(own, "Start"));
        for (int i = 0; i < 8; i++)
        {
            told.Say(Enumerable.Range(0, 16).Select(at => around[at]).ToArray());
            Objects.BeginAFrame(Pace(), 0f);
            Go();
        }
    }

    static void TellWhatIsUnderThePointer()
    {
        Begin();
        bool isOnACanvas = Dice.Chance(), hasACanvas = !Dice.Chance(3);
        Texts.Seen = Dice.Chance() ? Objects.New<Camera>("the canvas's eye") : null;
        TMP_Text label = isOnACanvas ? (TMP_Text)Texts.Text<TextMeshProUGUI>("label") : Texts.Text<TextMeshPro>("label");
        if (hasACanvas) label.transform.SetParent(Objects.New<Canvas>("canvas").transform, false);
        Texts.LayOut(label);
        for (int i = 0; i < label.textInfo.lineCount; i++) if (Dice.Chance(6)) label.textInfo.lineInfo[i].characterCount += 4;
        var own = (TMP_TextEventHandler)Objects.Part(label.gameObject, typeof(TMP_TextEventHandler));
        own.onCharacterSelection.AddListener((letter, at) => told.Say("letter", letter, at));
        own.onWordSelection.AddListener((text, at, length) => told.Say("word", text, at, length));
        own.onLineSelection.AddListener((text, at, length) => told.Say("line", text, at, length));
        own.onLinkSelection.AddListener((id, text, at) => told.Say("link", id, text, at));
        Objects.Send(own, "Awake");
        for (int i = 0; i < 12; i++)
        {
            Point(label);
            line = Dice.Roll(label.textInfo.lineCount + 1) - 1;
            told.Try("this", () => Objects.Send(own, "LateUpdate"));
            told.Say("seen by", seenBy == null ? null : seenBy);
            ((IPointerEnterHandler)own).OnPointerEnter(null);
            ((IPointerExitHandler)own).OnPointerExit(null);
        }
    }

    static void Validate()
    {
        string text = "12";
        int at = Dice.Roll(5);
        char letter = Dice.Of('0', '5', '9', '/', ':', 'a', '\u0663');
        char found = Objects.Bare<TMP_DigitValidator>("digits").Validate(ref text, ref at, letter);
        told.Say((int)found, at, text);
    }

    static void Chat()
    {
        Begin();
        var own = Objects.New<ChatController>("chat");
        own.TMP_ChatInput = Objects.New<TMP_InputField>("input");
        own.TMP_ChatOutput = Texts.Text<TextMeshProUGUI>("output");
        own.ChatScrollbar = Objects.New<UnityEngine.UI.Scrollbar>("scrollbar");
        bool isOn = false;
        for (int i = 0; i < 8; i++)
        {
            if (Dice.Chance(3))
            {
                Objects.Send(own, isOn ? "OnDisable" : "OnEnable");
                isOn = !isOn;
            }
            int hour = Dice.Roll(24), minute = Dice.Roll(60);
            now = new DateTime(2020, 1, 2, hour, minute, Dice.Roll(60));
            own.TMP_ChatInput.onSubmit.Invoke(Dice.Of("", "hello", "<b>1\n"));
            told.Say(own.TMP_ChatOutput.text);
        }
    }
}
