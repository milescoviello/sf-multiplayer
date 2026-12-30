using System;
using System.Collections.Generic;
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

    public static void On(string name, Delegate call) => Answer("UnityEngine." + name, Pointer(call));

    public static void OnSteam(string name, Delegate call) => AnswerSteam(name, Pointer(call));

    static IntPtr Pointer(Delegate call)
    {
        Kept.Add(call);
        return Marshal.GetFunctionPointerForDelegate(call);
    }
}
