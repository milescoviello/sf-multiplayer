using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

static class Engine
{
    static readonly List<Delegate> Kept = new List<Delegate>();

    [MethodImpl(MethodImplOptions.InternalCall)]
    static extern void Answer(string name, IntPtr call);

    [MethodImpl(MethodImplOptions.InternalCall)]
    static extern void AnswerSteam(string name, IntPtr call);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern IntPtr Address(object own);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern object At(IntPtr address);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern void SetNumber(string name, float value);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern void SetPad(int index, int connected, int buttons, int triggers, int left, int right);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern float Motor(int index, int side);

    public static void On(string name, Delegate call) => Answer("UnityEngine." + name, Pointer(call));

    public static void OnSteam(string name, Delegate call) => AnswerSteam(name, Pointer(call));

    /// Mono compiles a method when its address is asked for and calls it by that address from then on, so a jump written there
    /// sends every call to the stand-in.
    public static Action Instead(Type type, MethodInfo ours)
    {
        const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;
        Type[] taken = ours.GetParameters().Select(own => own.ParameterType).ToArray();
        MethodInfo theirs = type.GetMethods(Any).First(own => own.Name == ours.Name
            && own.GetParameters().Select(given => given.ParameterType).SequenceEqual(taken.Skip(own.IsStatic ? 0 : 1)));
        return Instead(theirs, ours);
    }

    public static Action Instead(MethodInfo theirs, MethodInfo ours)
    {
        IntPtr at = theirs.MethodHandle.GetFunctionPointer();
        var before = new byte[12];
        Marshal.Copy(at, before, 0, before.Length);
        byte[] jump = { 0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0 };
        BitConverter.GetBytes(ours.MethodHandle.GetFunctionPointer().ToInt64()).CopyTo(jump, 2);
        Marshal.Copy(jump, 0, at, jump.Length);
        return () => Marshal.Copy(before, 0, at, before.Length);
    }

    static IntPtr Pointer(Delegate call)
    {
        Kept.Add(call);
        return Marshal.GetFunctionPointerForDelegate(call);
    }
}
