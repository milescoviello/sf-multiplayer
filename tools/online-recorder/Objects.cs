using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using UnityEngine;

static partial class Objects
{
    const int IdAt = 8;
    static readonly FieldInfo Native = typeof(UnityEngine.Object).GetField("m_CachedPtr", BindingFlags.Instance | BindingFlags.NonPublic);
    static readonly Dictionary<IntPtr, GameObject> Holders = new Dictionary<IntPtr, GameObject>();
    static readonly Dictionary<IntPtr, List<Component>> Parts = new Dictionary<IntPtr, List<Component>>();
    static readonly Dictionary<IntPtr, string> Names = new Dictionary<IntPtr, string>();
    static readonly List<UnityEngine.Object> All = new List<UnityEngine.Object>();
    static readonly List<KeyValuePair<IEnumerator, float>> Routines = new List<KeyValuePair<IEnumerator, float>>();
    static readonly List<UnityEngine.Object> Doomed = new List<UnityEngine.Object>();
    static readonly HashSet<IntPtr> Tags = new HashSet<IntPtr>();
    static int ids;
    static Func<GameObject, GameObject[]> TakeOut = own => new[] { own };

    public static Action<string> Tell = text => { };
    public static Func<Component, Component> Added = own => own;
    public static Func<object, string> InWords = Convert.ToString;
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
    delegate IntPtr Copy(IntPtr own, IntPtr position, IntPtr rotation);
    delegate void Look(IntPtr forward, IntPtr up, IntPtr rotation);
    delegate IntPtr Collect(IntPtr own, IntPtr type, byte asArray, byte recursive, byte inactive, byte reverse, IntPtr list);
    delegate IntPtr Seek(IntPtr own, IntPtr type, byte inactive);
    delegate void Message(IntPtr own, IntPtr name, IntPtr value, int options);
    delegate void Give(IntPtr own, IntPtr what);
    delegate void AskColor(IntPtr material, int id, IntPtr color);
    delegate void GiveColor(IntPtr own, IntPtr color);
    delegate int Number(IntPtr name);
    delegate void Limit(IntPtr own, float most);
    delegate void Push(IntPtr own, IntPtr vector, int mode);
    delegate void Note(int level, IntPtr text, IntPtr about);
    delegate void Turn(IntPtr rotation, IntPtr angles);

    public static void Begin()
    {
        Engine.On("MonoBehaviour::.ctor", new Do(own => { }));
        Engine.On("Object::GetOffsetOfInstanceIDInCPlusPlusObject", new GetNumber(() => IdAt));
        Engine.On("Object::EnsureRunningOnMainThread", new Do(own => { }));
        Engine.On("Object::FindObjectsOfType", new Get(FindAll));
        Engine.On("Object::Destroy", new Destroy((own, seconds) => Remove((UnityEngine.Object)Engine.At(own))));
        Engine.On("Object::get_name", new Get(own => Engine.Address(NameOf(Engine.At(own)))));
        Engine.On("Component::SendMessage", new Message((own, name, value, options) => Sends((string)Engine.At(name), Engine.At(value))));
        Engine.On("Component::get_gameObject", new Get(own => Engine.Address(Holders[own])));
        Engine.On("Component::GetComponentFastPath", new Find((own, type, result) => FindPart(Holders[own], type, result)));
        Engine.On("GameObject::GetComponentFastPath", new Find((own, type, result) => FindPart((GameObject)Engine.At(own), type, result)));
        Engine.On("GameObject::Internal_AddComponentWithType", new Add((own, type) => Engine.Address(Added(Part((GameObject)Engine.At(own), (Type)Engine.At(type))))));
        Engine.On("GameObject::Internal_CreateGameObject", new Make((own, name) => Enter((GameObject)Engine.At(own), (string)Engine.At(name) ?? "New Game Object")));
        Engine.On("Object::INTERNAL_CALL_Internal_InstantiateSingle", new Copy((own, position, rotation) => Engine.Address(Instantiate((UnityEngine.Object)Engine.At(own), position, rotation))));
        Engine.On("Quaternion::INTERNAL_CALL_Internal_FromEulerRad", new Turn((angles, rotation) => WriteTurn(rotation, Numbers(angles, 3), 0f)));
        Engine.On("Quaternion::INTERNAL_CALL_LookRotation", new Look((forward, up, rotation) => LooksAlong(forward, up, rotation)));
        Engine.On("GameObject::GetComponentInChildren", new Seek((own, type, inactive) => Engine.Address(Parts[own].FirstOrDefault(part => ((Type)Engine.At(type)).IsInstanceOfType(part)))));
        Engine.On("GameObject::GetComponentsInternal", new Collect((own, type, asArray, recursive, inactive, reverse, list) => Engine.Address(AllParts((GameObject)Engine.At(own), (Type)Engine.At(type)))));
        Engine.On("Component::get_transform", new Get(own => own));
        Engine.On("GameObject::get_tag", new Get(own => Engine.Address(Tags.Contains(own) ? "DontChangeColor" : "Untagged")));
        Engine.On("Renderer::set_sharedMaterial", new Give((own, material) => Tell("colors a line of " + NameOf(Engine.At(own)) + " " + NameOf(Engine.At(material)))));
        Engine.On("Material::INTERNAL_CALL_GetColorImpl", new AskColor((material, id, color) => Marshal.WriteInt32(color, NameOf(Engine.At(material))[1] - '0')));
        Engine.On("SpriteRenderer::INTERNAL_set_color", new GiveColor((own, color) => Tell("colors a sprite of " + NameOf(Engine.At(own)) + " c" + Marshal.ReadInt32(color))));
        Engine.On("Shader::PropertyToID", new Number(name => 1));
        Engine.On("Rigidbody::set_useGravity", new Switch((own, on) => LetsFall(Engine.At(own), on != 0)));
        Engine.On("Rigidbody::set_maxAngularVelocity", new Limit((own, most) => LetsSpin(Engine.At(own), most)));
        Engine.On("Rigidbody::INTERNAL_CALL_AddForce", new Push((own, force, mode) => Tell("pushes " + NameOf(Engine.At(own)) + " " + Text(Numbers(force, 3)) + " " + (ForceMode)mode)));
        Engine.On("Rigidbody::INTERNAL_CALL_AddTorque", new Push((own, turn, mode) => Tell("turns " + NameOf(Engine.At(own)) + " " + Text(Numbers(turn, 3)) + " " + (ForceMode)mode)));
        Engine.On("Behaviour::set_enabled", new Switch((own, on) => { if (Engine.At(own) is ChatManager) Tell("switches " + NameOf(Engine.At(own)) + (on != 0 ? " on" : " off")); if (Engine.At(own) is ConstantForce) Tell("switches the force of " + NameOf(Engine.At(own)) + (on != 0 ? " on" : " off")); }));
        Engine.On("MonoBehaviour::StartCoroutine_Auto_Internal", new Add((own, routine) => { GoOn((IEnumerator)Engine.At(routine)); return IntPtr.Zero; }));
        Engine.On("Random::RandomRangeInt", new Roll((from, to) => NextRoll++));
        Engine.On("Quaternion::INTERNAL_CALL_Internal_ToEulerRad", new Turn(TurnOfNothing));
        Engine.On("Time::get_time", new GetShare(() => Time));
        Engine.On("Time::get_unscaledTime", new GetShare(() => Time));
        Engine.On("Time::get_deltaTime", new GetShare(() => Step));
        Engine.On("Application::get_isEditor", new GetFlag(() => (byte)(IsEditor ? 1 : 0)));
        Engine.On("DebugLogHandler::Internal_Log", new Note((level, text, about) => { if (Logs) Tell("logs " + Engine.At(text)); }));
    }

    public static float Step { get; set; }
    public static bool Logs, IsEditor = false;
    public static Action<string, object> Sends = (name, value) => Tell(name + " " + InWords(value));
    public static Action<object, bool> LetsFall = (own, falls) => Tell("lets " + NameOf(own) + (falls ? " fall" : " float"));

    public static Action<object, float> LetsSpin = (own, most) => Tell("lets " + NameOf(own) + " spin " + most);

    public static Action<IntPtr, IntPtr, IntPtr> LooksAlong = (forward, up, rotation) => WriteTurn(rotation, Numbers(forward, 3), 2f);

    public static void Clear()
    {
        Holders.Clear();
        Parts.Clear();
        Names.Clear();
        All.Clear();
        Routines.Clear();
        Tags.Clear();
        Doomed.Clear();
        Time = Step = 0f;
        NextRoll = 1000;
        Logs = false;
    }

    public static GameObject New(string name) => Bare<GameObject>(name);

    public static T New<T>(string name) where T : Component => (T)Part(New(name), typeof(T));

    public static IEnumerable<T> Every<T>() where T : UnityEngine.Object => All.OfType<T>();

    public static T FirstOf<T>() where T : UnityEngine.Object => All.OfType<T>().First();

    public static T Bare<T>(string name) where T : UnityEngine.Object
    {
        var own = (T)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(T));
        Enter(own, name);
        return own;
    }

    public static void Alive(UnityEngine.Object own, string name)
    {
        IntPtr native = Marshal.AllocHGlobal(64);
        Marshal.WriteInt32(native, IdAt, ++ids);
        Native.SetValue(own, native);
        Names[Engine.Address(own)] = name;
    }

    static void Enter(UnityEngine.Object own, string name)
    {
        Alive(own, name);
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
        if (ReferenceEquals(own, null)) return;
        Tell("destroys " + NameOf(own) + (own is GameObject ? "" : "." + own.GetType().Name));
        Doomed.Add(own);
    }

    public static bool IsDoomed(UnityEngine.Object own) => Doomed.Contains(own);

    public static void EndTheFrame()
    {
        foreach (UnityEngine.Object own in Doomed.Where(own => own != null).ToArray())
        {
            GameObject on = own as GameObject;
            foreach (GameObject gone in ReferenceEquals(on, null) ? new GameObject[0] : TakeOut(on))
            {
                foreach (Component part in Parts[Engine.Address(gone)]) Forget(part);
                Forget(gone);
            }
            Forget(own);
            if (own is Component && Holders.TryGetValue(Engine.Address(own), out GameObject holder)) Parts[Engine.Address(holder)].RemoveAll(part => ReferenceEquals(part, own));
        }
        Doomed.Clear();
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

    static UnityEngine.Object CopyOf(UnityEngine.Object own)
    {
        GameObject copy = New(NameOf(own));
        foreach (Component part in Parts[Engine.Address(own)]) Part(copy, part.GetType());
        return copy;
    }

    static UnityEngine.Object Instantiate(UnityEngine.Object own, IntPtr position, IntPtr rotation)
    {
        float[] turn = Numbers(rotation, 4);
        string how = turn[3] == 1f ? "" : turn[3] == 0f ? " turned " + Text(turn.Take(3).ToArray()) : " facing " + Text(turn.Take(3).ToArray());
        Tell("makes " + NameOf(own) + " at " + Text(Numbers(position, 3)) + how);
        return NameOf(own) == "player" ? Body("player") : CopyOf(own);
    }

    static float[] Numbers(IntPtr at, int count)
    {
        var all = new float[count];
        Marshal.Copy(at, all, 0, count);
        return all;
    }

    static string Text(float[] all) => string.Join(",", all.Select(own => own.ToString("0.####", System.Globalization.CultureInfo.InvariantCulture)).ToArray());

    static void WriteTurn(IntPtr rotation, float[] around, float kind) =>
        Marshal.Copy(new[] { around[0], around[1], around[2], kind }, 0, rotation, 4);

    static Array AllParts(GameObject on, Type type)
    {
        Component[] found = Parts[Engine.Address(on)].Where(part => type.IsInstanceOfType(part)).ToArray();
        Array all = Array.CreateInstance(type, found.Length);
        found.CopyTo(all, 0);
        return all;
    }

    static partial void GiveLimbs(GameObject body);

    public static GameObject Body(string name)
    {
        GameObject own = New(name);
        foreach (Type part in new[] { typeof(Controller), typeof(CharacterStats), typeof(NetworkPlayer), typeof(CharacterInformation), typeof(HealthHandler), typeof(Fighting), typeof(LineRenderer), typeof(SpriteRenderer) })
            Part(own, part);
        GameObject child = New(name);
        Holders[Engine.Address(Part(own, typeof(SpriteRenderer)))] = child;
        Tags.Add(Engine.Address(child));
        GiveLimbs(own);
        return own;
    }

    public static Material Paint(int number)
    {
        var own = (Material)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(Material));
        Enter(own, "c" + number);
        return own;
    }

    static void Start(IEnumerator routine)
    {
        if (!routine.MoveNext()) return;
        FieldInfo seconds = typeof(WaitForSeconds).GetField("m_Seconds", BindingFlags.Instance | BindingFlags.NonPublic);
        float wait = routine.Current is WaitForSeconds ? (float)seconds.GetValue(routine.Current) : 0f;
        Routines.Add(new KeyValuePair<IEnumerator, float>(routine, Time + wait));
    }

    public static void Frame(float seconds)
    {
        EndTheFrame();
        Step = seconds;
        Time += seconds;
        KeyValuePair<IEnumerator, float>[] all = Routines.ToArray();
        Routines.Clear();
        foreach (KeyValuePair<IEnumerator, float> own in all)
            if (own.Value > Time) Routines.Add(own);
            else GoOn(own.Key);
    }

    public static void Explain(string where, Exception failed)
    {
        if (Environment.GetEnvironmentVariable("SF_WHY") != null) Console.Error.WriteLine(where + ": " + failed);
    }

    /// The engine writes what went wrong into its log and forgets the coroutine.
    static void GoOn(IEnumerator routine)
    {
        try { Start(routine); }
        catch (Exception failed) { Explain("a coroutine", failed); }
    }
}
