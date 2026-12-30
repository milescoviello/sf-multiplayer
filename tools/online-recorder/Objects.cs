using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using UnityEngine;

static class Objects
{
    const int IdAt = 8;
    static readonly FieldInfo Native = typeof(UnityEngine.Object).GetField("m_CachedPtr", BindingFlags.Instance | BindingFlags.NonPublic);
    static readonly Dictionary<IntPtr, GameObject> Holders = new Dictionary<IntPtr, GameObject>();
    static readonly Dictionary<IntPtr, List<Component>> Parts = new Dictionary<IntPtr, List<Component>>();
    static readonly Dictionary<IntPtr, string> Names = new Dictionary<IntPtr, string>();
    static readonly List<UnityEngine.Object> All = new List<UnityEngine.Object>();
    static readonly List<IEnumerator> Routines = new List<IEnumerator>();
    static int ids;

    public static Action<string> Tell = text => { };
    public static float Time;
    public static int NextRoll;

    delegate IntPtr Get(IntPtr own);
    delegate void Do(IntPtr own);
    delegate int GetNumber();
    delegate float GetShare();
    delegate byte GetFlag();
    delegate int Roll(int from, int to);
    delegate void Find(IntPtr own, IntPtr type, IntPtr behindTheResult);
    delegate IntPtr Add(IntPtr own, IntPtr type);
    delegate void Destroy(IntPtr own, float seconds);
    delegate void Switch(IntPtr own, byte on);
    delegate void Make(IntPtr own, IntPtr name);
    delegate void Turn(IntPtr rotation, IntPtr angles);

    public static void Begin()
    {
        Engine.On("MonoBehaviour::.ctor", new Do(own => { }));
        Engine.On("Object::GetOffsetOfInstanceIDInCPlusPlusObject", new GetNumber(() => IdAt));
        Engine.On("Object::EnsureRunningOnMainThread", new Do(own => { }));
        Engine.On("Object::FindObjectsOfType", new Get(FindAll));
        Engine.On("Object::Destroy", new Destroy((own, seconds) => Remove((UnityEngine.Object)Engine.At(own))));
        Engine.On("Object::get_name", new Get(own => Engine.Address(NameOf(Engine.At(own)))));
        Engine.On("Component::get_gameObject", new Get(own => Engine.Address(Holders[own])));
        Engine.On("Component::GetComponentFastPath", new Find((own, type, result) => FindPart(Holders[own], type, result)));
        Engine.On("GameObject::GetComponentFastPath", new Find((own, type, result) => FindPart((GameObject)Engine.At(own), type, result)));
        Engine.On("GameObject::Internal_AddComponentWithType", new Add((own, type) => Engine.Address(Part((GameObject)Engine.At(own), (Type)Engine.At(type)))));
        Engine.On("GameObject::Internal_CreateGameObject", new Make((own, name) => Enter((GameObject)Engine.At(own), (string)Engine.At(name))));
        Engine.On("Behaviour::set_enabled", new Switch((own, on) => { }));
        Engine.On("MonoBehaviour::StartCoroutine_Auto_Internal", new Add((own, routine) => { Start((IEnumerator)Engine.At(routine)); return IntPtr.Zero; }));
        Engine.On("Random::RandomRangeInt", new Roll((from, to) => NextRoll++));
        Engine.On("Quaternion::INTERNAL_CALL_Internal_ToEulerRad", new Turn(TurnOfNothing));
        Engine.On("Time::get_time", new GetShare(() => Time));
        Engine.On("Time::get_unscaledTime", new GetShare(() => Time));
        Engine.On("Time::get_deltaTime", new GetShare(() => Step));
        Engine.On("Application::get_isEditor", new GetFlag(() => 0));
    }

    public static float Step { get; private set; }

    public static void Clear()
    {
        Holders.Clear();
        Parts.Clear();
        Names.Clear();
        All.Clear();
        Routines.Clear();
        Time = Step = 0f;
        NextRoll = 1000;
    }

    public static GameObject New(string name)
    {
        var own = (GameObject)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(GameObject));
        Enter(own, name);
        return own;
    }

    public static T New<T>(string name) where T : Component => (T)Part(New(name), typeof(T));

    static void Enter(UnityEngine.Object own, string name)
    {
        IntPtr native = Marshal.AllocHGlobal(64);
        Marshal.WriteInt32(native, IdAt, ++ids);
        Native.SetValue(own, native);
        Names[Engine.Address(own)] = name;
        All.Add(own);
        if (own is GameObject) Parts[Engine.Address(own)] = new List<Component>();
    }

    public static Component Part(GameObject on, Type type)
    {
        var own = (Component)Activator.CreateInstance(type, true);
        Enter(own, NameOf(on));
        Holders[Engine.Address(own)] = on;
        Parts[Engine.Address(on)].Add(own);
        return own;
    }

    static void Remove(UnityEngine.Object own)
    {
        Tell("destroys " + NameOf(own) + (own is GameObject ? "" : "." + own.GetType().Name));
        List<Component> parts;
        if (own is GameObject && Parts.TryGetValue(Engine.Address(own), out parts))
            foreach (Component part in parts) Forget(part);
        Forget(own);
    }

    static void Forget(UnityEngine.Object own)
    {
        Native.SetValue(own, IntPtr.Zero);
        All.RemoveAll(other => ReferenceEquals(other, own));
    }

    static string NameOf(object own) => Names[Engine.Address(own)];

    static IntPtr FindAll(IntPtr type)
    {
        var kind = (Type)Engine.At(type);
        UnityEngine.Object[] found = All.Where(own => kind.IsInstanceOfType(own)).ToArray();
        return Engine.Address(found);
    }

    static void FindPart(GameObject on, IntPtr type, IntPtr behindTheResult)
    {
        var kind = (Type)Engine.At(type);
        Component found = Parts[Engine.Address(on)].FirstOrDefault(part => kind.IsInstanceOfType(part));
        if (!ReferenceEquals(found, null)) Marshal.WriteIntPtr(behindTheResult, -IntPtr.Size, Engine.Address(found));
    }

    static void TurnOfNothing(IntPtr rotation, IntPtr angles)
    {
        if (Marshal.ReadInt64(rotation) != 0) throw new NotSupportedException("only the turn of identity is known here");
        for (int i = 0; i < 3; i++) Marshal.WriteInt32(angles, 4 * i, 0);
    }

    static void Start(IEnumerator routine)
    {
        if (GoesOn(routine)) Routines.Add(routine);
    }

    static bool GoesOn(IEnumerator routine)
    {
        if (!routine.MoveNext()) return false;
        if (routine.Current != null) Tell("waits for " + routine.Current.GetType().Name);
        return true;
    }

    public static void Frame(float seconds)
    {
        Step = seconds;
        Time += seconds;
        foreach (IEnumerator routine in Routines.ToArray())
            if (!GoesOn(routine)) Routines.Remove(routine);
    }
}
