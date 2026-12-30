using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using UnityEngine;

/// The objects a host moves for everyone: some bodies below one object, which can also be a snake or follow a path.
static partial class Objects
{
    static readonly Dictionary<IntPtr, float[]> Turns = new Dictionary<IntPtr, float[]>();
    static readonly HashSet<IntPtr> Held = new HashSet<IntPtr>();
    static readonly HashSet<IntPtr> Off = new HashSet<IntPtr>();

    delegate void Toward(IntPtr from, IntPtr to, float radians, float length, IntPtr result);

    public static void BeginTheThings()
    {
        Engine.On("Transform::INTERNAL_get_rotation", new Vector((own, turn) => Marshal.Copy(TurnOf(Holders[own]), 0, turn, 4)));
        Engine.On("Vector3::INTERNAL_CALL_RotateTowards", new Toward(TellTheTurn));
        Engine.On("Rigidbody::get_isKinematic", new Asked(own => (byte)(Held.Contains(Engine.Address(Holders[own])) ? 1 : 0)));
        Engine.On("Behaviour::get_isActiveAndEnabled", new Asked(own => (byte)(Off.Contains(Engine.Address(Holders[own])) ? 0 : 1)));
        Engine.On("Application::get_isPlaying", new GetFlag(() => 1));
        Engine.Instead(typeof(DestructiblePiece), typeof(Objects).GetMethod("Collide", BindingFlags.Static | BindingFlags.NonPublic));
    }

    public static void ClearTheThings()
    {
        Turns.Clear();
        Held.Clear();
        Off.Clear();
    }

    public static NetworkSyncableObject Synced(string name, ushort index, int bodies, string[] kinds)
    {
        GameObject own = New(name);
        GameObject[] below = Enumerable.Range(0, bodies).Select(number => New(name + number)).ToArray();
        foreach (GameObject body in below) Part(body, typeof(Rigidbody));
        Below[Engine.Address(own)] = below.ToList();
        if (kinds.Contains("body")) Part(own, typeof(Rigidbody));
        if (kinds.Contains("snake")) Part(own, typeof(SnakeAI));
        if (kinds.Contains("weapon")) Part(own, typeof(WeaponPickUp));
        if (kinds.Contains("path")) Part(own, typeof(MoveAlongPathUsingForce));
        Type component = kinds.Contains("piece") ? typeof(DestructiblePiece) : typeof(NetworkSyncableObject);
        var synced = (NetworkSyncableObject)Part(own, component);
        Match.Set(synced, "m_Index", index);
        component.GetMethod("Awake", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(synced, null);
        return synced;
    }

    static void Collide(DestructiblePiece own, Vector3 force, float multiplier, bool networkForce) =>
        Tell("breaks " + own.name + Bits(force) + " " + Bits(multiplier));

    public static void TurnTo(GameObject own, float[] turn) => Turns[Engine.Address(own)] = turn;

    public static void Hold(GameObject own) => Held.Add(Engine.Address(own));

    public static void SwitchOff(GameObject own) => Off.Add(Engine.Address(own));

    static float[] TurnOf(GameObject own)
    {
        float[] turn;
        return Turns.TryGetValue(Engine.Address(own), out turn) ? turn : new[] { 0f, 0f, 0f, 1f };
    }

    static void TellTheTurn(IntPtr from, IntPtr to, float radians, float length, IntPtr result)
    {
        Tell("turns from " + Bits(from, 3) + " toward " + Bits(to, 3) + " by " + Bits(radians));
        Write(result, Read(to));
    }
}
