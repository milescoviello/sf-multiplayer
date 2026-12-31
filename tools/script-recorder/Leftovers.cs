using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using SteamDataSuite;
using UnityEngine;
using UnityEngine.Networking;

/// Small classes of libraries that nothing in the game uses.
static class Leftovers
{
    static readonly string[] Milestones = { "a", "ab", "b", "firstrun", "" };
    static readonly List<IEnumerator> Going = new List<IEnumerator>();
    static Answers told;
    static float across, amount;
    static long code;
    static bool isError, isDone;

    delegate void Push(IntPtr own, IntPtr torque, int mode);
    delegate void Give(IntPtr own, IntPtr value);

    public static void Begin()
    {
        Engine.On("Rigidbody::INTERNAL_CALL_AddRelativeTorque", new Push((own, torque, mode) => told.Say("turns", Touching.Text(Objects.Read(torque)), mode)));
        Engine.On("Rigidbody::INTERNAL_get_angularVelocity", new Give((own, value) => Objects.Write(value, new Vector3(across, 1f, 2f))));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Func<string, MethodInfo> ours = name => typeof(Leftovers).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic);
        Action[] undo =
        {
            Engine.Instead(typeof(Debug), ours("INTERNAL_CALL_DrawLine")), Engine.Instead(typeof(Debug), new Action<object>(Log).Method),
            Engine.Instead(typeof(Debug), new Action<object>(LogError).Method),
            Engine.Instead(typeof(Renderer), new Func<Renderer, Material>(get_material).Method),
            Engine.Instead(typeof(Material), new Action<Material, int, float>(SetFloatImpl).Method),
            Engine.Instead(typeof(UnityWebRequest), new Func<string, List<IMultipartFormSection>, UnityWebRequest>(Post).Method),
            Engine.Instead(typeof(UnityWebRequest), new Action<UnityWebRequest, string, string>(SetRequestHeader).Method),
            Engine.Instead(typeof(UnityWebRequest), new Func<UnityWebRequest, AsyncOperation>(Send).Method),
            Engine.Instead(typeof(UnityWebRequest), new Func<UnityWebRequest, long>(get_responseCode).Method),
            Engine.Instead(typeof(UnityWebRequest), new Func<UnityWebRequest, bool>(get_isError).Method),
            Engine.Instead(typeof(UnityWebRequest), new Func<UnityWebRequest, bool>(get_isDone).Method),
            Engine.Instead(typeof(UnityWebRequest), new Func<UnityWebRequest, string>(get_error).Method),
            Engine.Instead(typeof(UnityWebRequest), new Action<UnityWebRequest>(Dispose).Method),
        };
        answers.Row("DebugExtensions", 100, _ => Draw());
        answers.Row("SelectableGunUI", 5, _ => Select());
        answers.Row("ExampleWheelController", 60, _ => Turn());
        Objects.Take = routine => { Going.Add(routine); GoOn(routine); };
        answers.Row("SteamDataAttribution", 150, _ => Count());
        Objects.Take = null;
        foreach (Action one in undo.Reverse()) one();
        PauseMenu.Keys.Clear();
    }

    static void Select()
    {
        var own = Objects.New<SelectableGunUI>("gun");
        told.Say(own.CurrentIndex);
        typeof(SelectableGunUI).GetProperty("CurrentIndex").GetSetMethod(true).Invoke(own, new object[] { Dice.Roll(90) });
        told.Say(own.CurrentIndex);
    }

    static void INTERNAL_CALL_DrawLine(ref Vector3 start, ref Vector3 end, ref Color color, float duration, bool depthTest) =>
        told.Say(Touching.Text(start), Touching.Text(end), Touching.Text(color.r, color.g, color.b, color.a));

    static void Log(object message) => told.Say("logs", message);

    static void LogError(object message) => told.Say("logs", message);

    static Material get_material(Renderer own) => Objects.Bare<Material>("rubber");

    static void SetFloatImpl(Material own, int name, float value) => amount = value;

    static UnityWebRequest Post(string url, List<IMultipartFormSection> sections)
    {
        var own = (UnityWebRequest)FormatterServices.GetUninitializedObject(typeof(UnityWebRequest));
        GC.SuppressFinalize(own);
        told.Say("posts", url, sections.Count);
        return own;
    }

    static void SetRequestHeader(UnityWebRequest own, string name, string value) => told.Say("asks for", name, value);

    static AsyncOperation Send(UnityWebRequest own)
    {
        told.Say("sends");
        return null;
    }

    static long get_responseCode(UnityWebRequest own) => code;

    static bool get_isError(UnityWebRequest own) => isError;

    static bool get_isDone(UnityWebRequest own) => isDone;

    static string get_error(UnityWebRequest own) => "no way there";

    static void Dispose(UnityWebRequest own) { }

    static Quaternion Any() => new Quaternion(Dice.Roll(9) / 9f, Dice.Roll(9) / 7f - 0.5f, Dice.Roll(9) / 9f, Dice.Roll(9) / 7f);

    static void Draw()
    {
        Vector3 origin = Texts.Spot(), extents = Texts.Spot(), way = Dice.Chance(5) ? Vector3.zero : Texts.Spot();
        Quaternion turn = Any();
        float distance = Dice.Roll(99) / 7f;
        var color = new Color(Dice.Roll(5) / 4f, 0.5f, 1f, 1f);
        switch (Dice.Roll(4))
        {
            case 0: DebugExtensions.DrawBoxCastOnHit(origin, extents, turn, way, distance, color); break;
            case 1: DebugExtensions.DrawBoxCastBox(origin, extents, turn, way, distance, color); break;
            case 2: DebugExtensions.DrawBox(origin, extents, turn, color); break;
            default: DebugExtensions.DrawBox(new DebugExtensions.Box(origin, extents), color); break;
        }
    }

    static void Turn()
    {
        Levels.Start();
        PauseMenu.Keys.Clear();
        Objects.Tell = text => told.Say(text);
        var own = Objects.New<ExampleWheelController>("wheel");
        Objects.Part(own.gameObject, typeof(Rigidbody));
        bool isShown = Dice.Chance();
        if (isShown) own.motionVectorRenderer = (Renderer)Objects.Part(Objects.New("tire"), typeof(MeshRenderer));
        own.acceleration = Dice.Roll(99) / 7f;
        Objects.Send(own, "Start");
        for (int i = 0; i < 8; i++)
        {
            foreach (KeyCode key in new[] { KeyCode.UpArrow, KeyCode.DownArrow }) if (Dice.Chance(3) && !PauseMenu.Keys.Remove((int)key)) PauseMenu.Keys.Add((int)key);
            across = Dice.Roll(99) - 49.3f;
            amount = 0f;
            told.Try("the wheel", () => Objects.Send(own, "Update"));
            if (isShown) told.Say("moves", amount);
        }
        Objects.Tell = text => { };
    }

    static void GoOn(IEnumerator routine)
    {
        if (!routine.MoveNext()) Going.Remove(routine);
    }

    static void Count()
    {
        Levels.Start();
        Going.Clear();
        Answers.Set(typeof(SteamDataAttribution), "_instance", null);
        Answers.Set(typeof(SteamDataAttribution), "singletonErrorWasThrown", false);
        string known = Dice.Of("", "", "a", "b,a", "ab,,b", "firstrun");
        if (known != "") PlayerPrefs.SetString("milestones", known);
        foreach (string milestone in Milestones) if (Dice.Chance(3)) PlayerPrefs.SetInt(milestone, Dice.Roll(3));
        if (Dice.Chance()) SteamDataAttribution.PostMilestone("a");
        if (Dice.Chance(4)) SteamDataAttribution.PostMilestone("b");
        bool sendsTheFirstRun = Dice.Chance(), logs = Dice.Chance();
        SteamDataAttribution own = Make("counts", sendsTheFirstRun, logs);
        Objects.Tell = text => told.Say(text);
        Objects.Send(own, "Awake");
        Tell();
        for (int i = 0; i < 12; i++)
        {
            switch (Dice.Roll(12))
            {
                case 0: Answers.Call(own, "ResetMilestones"); break;
                case 1: Answers.Call(own, "ClearAllPlayerprefs"); break;
                case 2: Objects.Send(Make("another", sendsTheFirstRun, logs), "Awake"); break;
                case 3: case 4: case 5: SteamDataAttribution.PostMilestone(Dice.Of(Milestones)); break;
                default:
                    if (Going.Count == 0) break;
                    code = Dice.Of(200, 200, 400, 500);
                    isError = Dice.Chance(4);
                    isDone = !Dice.Chance(4);
                    GoOn(Going[Dice.Roll(Going.Count)]);
                    break;
            }
            Tell();
        }
        Objects.Tell = text => { };
    }

    static SteamDataAttribution Make(string name, bool sendsTheFirstRun, bool logs)
    {
        var own = Objects.New<SteamDataAttribution>(name);
        Answers.Set(own, "licenseKey", "KEY");
        Answers.Set(own, "sendFirstRunEvent", sendsTheFirstRun);
        Answers.Set(own, "debugMode", logs);
        return own;
    }

    static void Tell() => told.Say(new[] { Settings.Preference("milestones") }.Concat(Milestones.Select(Settings.Preference)).ToArray());
}
