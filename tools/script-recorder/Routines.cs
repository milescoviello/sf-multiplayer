using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using UnityEngine;

/// The frames of the engine: what a script waits for goes on after all updates, or at the end of the frame.
static partial class Objects
{
    class Waiting
    {
        public GameObject On;
        public IEnumerator Routine;
        public int Since;
        public float Due;
        public bool ForTheEnd;
        public CustomYieldInstruction Own;
    }

    static readonly FieldInfo Seconds = typeof(WaitForSeconds).GetField("m_Seconds", BindingFlags.Instance | BindingFlags.NonPublic);
    static readonly HashSet<object> SwitchedOff = new HashSet<object>();
    static readonly List<Waiting> AllWaiting = new List<Waiting>();
    static int frame;
    static float scaleOfTime = 1f;

    public static float Real;

    public static int HowManyWait => AllWaiting.Count;

    delegate void SetNumber(float value);

    public static void BeginTheRoutines()
    {
        Engine.On("MonoBehaviour::StartCoroutine_Auto_Internal", new Add((own, routine) => { Begin(Holders[own], (IEnumerator)Engine.At(routine)); return IntPtr.Zero; }));
        Engine.On("MonoBehaviour::StopAllCoroutines", new Do(own => AllWaiting.RemoveAll(waiting => ReferenceEquals(waiting.On, Holders[own]))));
        Engine.On("MonoBehaviour::StopCoroutineViaEnumerator_Auto", new Give((own, routine) => AllWaiting.RemoveAll(waiting => ReferenceEquals(waiting.Routine, Engine.At(routine)))));
        Engine.On("GameObject::SetActive", new Switch((own, on) => SwitchWithScripts(PlaceOf(own), on != 0)));
        Engine.On("Behaviour::get_enabled", new Asked(own => Flag(!SwitchedOff.Contains(Engine.At(own)))));
        Engine.On("Behaviour::set_enabled", new Switch((own, on) => SwitchAScript(Engine.At(own), on != 0)));
        Engine.On("Time::get_realtimeSinceStartup", new GetShare(() => Real));
        Engine.On("Time::get_unscaledTime", new GetShare(() => Real));
        Engine.On("Time::get_unscaledDeltaTime", new GetShare(() => Unscaled));
        Engine.On("Time::set_timeScale", new SetNumber(scale => scaleOfTime = scale));
        Engine.On("Time::get_timeScale", new GetShare(() => scaleOfTime));
    }

    public static Action<IEnumerator> Take;

    public static void ForgetRoutines(Func<IEnumerator, bool> which) => AllWaiting.RemoveAll(waiting => which(waiting.Routine));

    static void Begin(GameObject on, IEnumerator routine)
    {
        if (Take == null) GoOn(on, routine);
        else Take(routine);
    }

    static void SwitchWithScripts(Place own, bool on)
    {
        Place[] before = own.All.Where(place => place.IsActive).ToArray();
        own.IsOn = on;
        Place[] after = own.All.Where(place => place.IsActive).ToArray();
        AllWaiting.RemoveAll(waiting => !PlaceOf(waiting.On).IsActive);
        foreach (Place place in before.Except(after)) TellTheScripts(place, "OnDisable");
        foreach (Place place in after.Except(before)) TellTheScripts(place, "OnEnable");
    }

    static void SwitchAScript(object own, bool on)
    {
        if (own is ChatManager) Tell("switches " + NameOf(own) + (on ? " on" : " off"));
        if (!(on ? SwitchedOff.Remove(own) : SwitchedOff.Add(own))) return;
        if (own is MonoBehaviour script && IsOfTheGame(script) && PlaceOf(Holders[Engine.Address(own)]).IsActive) Send(script, on ? "OnEnable" : "OnDisable");
    }

    static void TellTheScripts(Place on, string message)
    {
        foreach (MonoBehaviour script in Parts[Engine.Address(on.Of)].OfType<MonoBehaviour>().Where(IsOfTheGame).Where(own => !SwitchedOff.Contains(own)).ToArray())
            Send(script, message);
    }

    public static void Send(MonoBehaviour script, string message)
    {
        for (Type type = script.GetType(); type != typeof(MonoBehaviour); type = type.BaseType)
        {
            MethodInfo method = type.GetMethod(message, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly, null, Type.EmptyTypes, null);
            if (method == null) continue;
            method.Invoke(script, null);
            return;
        }
    }

    static bool IsOfTheGame(MonoBehaviour script) =>
        script.GetType().Assembly == typeof(PauseManager).Assembly || script is UnityEngine.UI.Selectable && SelectablesAreAlive;

    static float Unscaled { get; set; }

    static void ClearTheRoutines()
    {
        AllWaiting.Clear();
        SwitchedOff.Clear();
        scaleOfTime = 1f;
        Real = Unscaled = 0f;
    }

    public static void BeginAFrame(float seconds, float unscaled)
    {
        frame++;
        Step = seconds;
        Time += seconds;
        Unscaled = unscaled;
        Real += unscaled;
    }

    /// The engine keeps what waits in the order of the time it is due, and what only waits for a frame is due at once. What it
    /// has to ask in every frame goes to the end of the line each time.
    public static void GoOnWithTheRoutines() =>
        Resume(AllWaiting.Where(waiting => !waiting.ForTheEnd && waiting.Since < frame && Time >= waiting.Due)
            .OrderBy(waiting => waiting.Due));

    public static void BeginAFrameWithTheRoutines(float seconds)
    {
        EndAFrame();
        BeginAFrame(seconds, seconds);
        GoOnWithTheRoutines();
    }

    public static void EndAFrame()
    {
        Resume(AllWaiting.Where(waiting => waiting.ForTheEnd));
        EndTheFrame();
        AllWaiting.RemoveAll(waiting => waiting.On == null);
    }

    static void Resume(IEnumerable<Waiting> due)
    {
        foreach (Waiting waiting in due.ToArray())
        {
            if (!AllWaiting.Remove(waiting)) continue;
            if (waiting.Own == null || !waiting.Own.keepWaiting) GoOn(waiting.On, waiting.Routine);
            else AllWaiting.Add(new Waiting { On = waiting.On, Routine = waiting.Routine, Since = frame, Due = Time, Own = waiting.Own });
        }
    }

    /// The engine writes what went wrong into its log and forgets the coroutine.
    static bool MovesOn(IEnumerator routine)
    {
        try { return routine.MoveNext(); }
        catch (Exception failed)
        {
            if (Environment.GetEnvironmentVariable("SF_WHY") != null) Console.Error.WriteLine(failed);
            return false;
        }
    }

    static void GoOn(GameObject on, IEnumerator routine)
    {
        if (!PlaceOf(on).IsActive || !MovesOn(routine)) return;
        AllWaiting.Add(new Waiting
        {
            On = on,
            Routine = routine,
            Since = frame,
            Due = routine.Current is WaitForSeconds ? Time + (float)Seconds.GetValue(routine.Current) : Time,
            ForTheEnd = routine.Current is WaitForEndOfFrame,
            Own = routine.Current as CustomYieldInstruction,
        });
    }
}
