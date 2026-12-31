using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using UnityEngine;

/// The limbs of a player: objects below its body, each with a place of its own.
static partial class Objects
{
    const int Limbs = 3;
    static readonly Dictionary<IntPtr, List<GameObject>> Below = new Dictionary<IntPtr, List<GameObject>>();
    static readonly Dictionary<IntPtr, Vector3> Places = new Dictionary<IntPtr, Vector3>();
    static readonly Dictionary<IntPtr, Vector3> Speeds = new Dictionary<IntPtr, Vector3>();

    delegate void Vector(IntPtr own, IntPtr value);
    delegate void Share(IntPtr own, float value);
    delegate void Whole(IntPtr own, int value);
    delegate byte Asked(IntPtr own);
    delegate int Counted(IntPtr own);

    public static void BeginTheFigures()
    {
        TakeOut = WithWhatIsBelow;
        Engine.On("GameObject::GetComponentInChildren", new Seek((own, type, inactive) => Engine.Address(PartsBelow(own).FirstOrDefault(part => ((Type)Engine.At(type)).IsInstanceOfType(part)))));
        Engine.On("GameObject::GetComponent", new Add((own, type) => Engine.Address(Parts[own].FirstOrDefault(part => ((Type)Engine.At(type)).IsInstanceOfType(part)))));
        Engine.On("GameObject::GetComponentsInternal", new Collect((own, type, asArray, recursive, inactive, reverse, list) => Engine.Address(ArrayOf((recursive != 0 ? PartsBelow(own) : Parts[own]), (Type)Engine.At(type)))));
        Engine.On("Transform::get_childCount", new Counted(own => 0));
        Engine.On("Transform::INTERNAL_get_position", new Vector((own, value) => Write(value, PlaceOf(Holders[own]))));
        Engine.On("Transform::INTERNAL_set_position", new Vector((own, value) => MoveTo(Holders[own], Read(value))));
        Engine.On("Transform::INTERNAL_set_rotation", new Vector((own, turn) => Tell("turns " + NameOf(Holders[own]) + " " + Bits(turn, 4))));
        Engine.On("Rigidbody::INTERNAL_get_position", new Vector((own, value) => Write(value, PlaceOf(Holders[own]))));
        Engine.On("Rigidbody::INTERNAL_get_velocity", new Vector((own, value) => Write(value, SpeedOf(Holders[own]))));
        Engine.On("Rigidbody::set_isKinematic", new Switch((own, on) => Tell("holds " + NameOf(Holders[own]) + " " + (on != 0))));
        Engine.On("Rigidbody::INTERNAL_CALL_AddForce", new Push((own, force, mode) => Tell("pushes " + NameOf(Holders[own]) + " " + (IsLimb(own) ? Bits(force, 3) : Text(Numbers(force, 3))) + " " + (ForceMode)mode)));
        Engine.On("ParticleSystem/MainModule::SetStartSpeedMultiplier", new Share((own, speed) => Tell("lets " + NameOf(Engine.At(own)) + " fly at " + speed)));
        Engine.On("ParticleSystem::INTERNAL_CALL_Emit", new Whole((own, count) => Tell("emits " + NameOf(Holders[own]) + " " + count)));
        Engine.On("ParticleSystem::Internal_Play", new Asked(own => { Tell("plays " + NameOf(Holders[own])); return 1; }));
        Engine.On("GameObject::SetActive", new Switch((own, on) => { if (NameOf(Engine.At(own)) != "help") Tell("switches " + NameOf(Engine.At(own)) + (on != 0 ? " on" : " off")); }));
        Engine.On("Time::get_unscaledDeltaTime", new GetShare(() => Step));
    }

    public static void ClearTheFigures()
    {
        Below.Clear();
        Places.Clear();
        Speeds.Clear();
    }

    static partial void GiveLimbs(GameObject body)
    {
        string name = NameOf(body);
        GameObject[] limbs = Enumerable.Range(0, Limbs).Select(number => New(name + number)).ToArray();
        foreach (GameObject limb in limbs) Part(limb, typeof(Rigidbody));
        Part(limbs[0], typeof(Hip));
        Part(limbs[1], typeof(Torso));
        GameObject blood = New(name + "-blood"), fall = New(name + "-fall"), fist = New(name + "-fist"), chat = New(name + "-chat");
        Part(blood, typeof(DamageParticle));
        Part(blood, typeof(ParticleSystem));
        Part(fall, typeof(FallOutPart));
        Part(fall, typeof(ParticleSystem));
        Part(fist, typeof(PunchForce));
        Part(chat, typeof(ChatManager));
        Below[Engine.Address(body)] = limbs.Concat(new[] { blood, fall, fist, chat }).ToList();
        foreach (Type part in new[] { typeof(Movement), typeof(Standing) }) Part(body, part);
        var player = body.GetComponent<NetworkPlayer>();
        Match.Set(player, "mHelpPredictionSphere", Spot("help"));
        Match.Set(body.GetComponent<Controller>(), "aimer", Spot(name + "-aim"));
        Match.Set(body.GetComponent<Fighting>(), "blockHandler", New<BlockHandler>("block"));
        typeof(NetworkPlayer).GetMethod("Awake", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(player, null);
    }

    static Transform Spot(string name)
    {
        var own = (Transform)FormatterServices.GetUninitializedObject(typeof(Transform));
        Enter(own, name);
        Holders[Engine.Address(own)] = New(name);
        return own;
    }

    static GameObject[] WithWhatIsBelow(GameObject own)
    {
        List<GameObject> all;
        return Below.TryGetValue(Engine.Address(own), out all) ? new[] { own }.Concat(all).ToArray() : new[] { own };
    }

    public static GameObject Limb(GameObject body, int number) => Below[Engine.Address(body)][number];

    public static void Put(GameObject own, Vector3 at) => Places[Engine.Address(own)] = at;

    public static void Speed(GameObject own, Vector3 speed) => Speeds[Engine.Address(own)] = speed;

    public static string Bits(Vector3 own) => string.Join(",", new[] { own.x, own.y, own.z }.Select(Bits).ToArray());

    public static string Bits(float own) => BitConverter.ToInt32(BitConverter.GetBytes(own), 0).ToString("x8");

    static string Bits(IntPtr at, int count) => string.Join(",", Numbers(at, count).Select(Bits).ToArray());

    static bool IsLimb(IntPtr rigidbody) => Below.Values.Any(all => all.Contains(Holders[rigidbody]));

    static IEnumerable<Component> PartsBelow(IntPtr own)
    {
        List<GameObject> below;
        IEnumerable<Component> all = Parts[own];
        return Below.TryGetValue(own, out below) ? all.Concat(below.SelectMany(next => PartsBelow(Engine.Address(next)))) : all;
    }

    static Array ArrayOf(IEnumerable<Component> parts, Type type)
    {
        Component[] found = parts.Where(part => type.IsInstanceOfType(part)).ToArray();
        Array all = Array.CreateInstance(type, found.Length);
        found.CopyTo(all, 0);
        return all;
    }

    static Vector3 PlaceOf(GameObject own)
    {
        Vector3 place;
        return Places.TryGetValue(Engine.Address(own), out place) ? place : Vector3.zero;
    }

    static Vector3 SpeedOf(GameObject own)
    {
        Vector3 speed;
        return Speeds.TryGetValue(Engine.Address(own), out speed) ? speed : Vector3.zero;
    }

    static void MoveTo(GameObject own, Vector3 at)
    {
        Put(own, at);
        if (NameOf(own) != "help") Tell("moves " + NameOf(own) + " to " + Bits(at));
    }

    static Vector3 Read(IntPtr at)
    {
        float[] all = Numbers(at, 3);
        return new Vector3(all[0], all[1], all[2]);
    }

    static void Write(IntPtr to, Vector3 own) => Marshal.Copy(new[] { own.x, own.y, own.z }, 0, to, 3);
}
