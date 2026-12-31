using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using UnityEngine;

/// Curves that go in steps: the curves of the engine itself have tests of their own.
static class Curves
{
    static readonly Dictionary<AnimationCurve, List<Keyframe>> All = new Dictionary<AnimationCurve, List<Keyframe>>();

    delegate int Count(IntPtr own);
    delegate int Add(IntPtr own, IntPtr key);
    delegate void Give(IntPtr own, int index, IntPtr key);

    public static void Begin()
    {
        Engine.Instead(typeof(AnimationCurve), new Action<AnimationCurve, Keyframe[]>(Init).Method);
        Engine.Instead(typeof(AnimationCurve), new Action<AnimationCurve>(Cleanup).Method);
        Engine.Instead(typeof(AnimationCurve), new Func<AnimationCurve, float, float>(Evaluate).Method);
        Engine.Instead(typeof(AnimationCurve), new Action<AnimationCurve, Keyframe[]>(SetKeys).Method);
        Engine.Instead(typeof(AnimationCurve), new Func<AnimationCurve, Keyframe[]>(GetKeys).Method);
        Engine.On("AnimationCurve::get_length", new Count(own => Of(own).Count));
        Engine.On("AnimationCurve::INTERNAL_CALL_AddKey_Internal", new Add((own, key) => AddKey(Of(own), (Keyframe)Marshal.PtrToStructure(key, typeof(Keyframe)))));
        Engine.On("AnimationCurve::INTERNAL_CALL_GetKey_Internal", new Give((own, index, key) => Marshal.StructureToPtr(Of(own)[index], key, false)));
    }

    public static void Clear() => All.Clear();

    static List<Keyframe> Of(IntPtr own) => All[(AnimationCurve)Engine.At(own)];

    static void Init(AnimationCurve own, Keyframe[] keys) => SetKeys(own, keys ?? new Keyframe[0]);

    static void SetKeys(AnimationCurve own, Keyframe[] keys) => All[own] = keys.ToList();

    static Keyframe[] GetKeys(AnimationCurve own) => All[own].ToArray();

    static void Cleanup(AnimationCurve own) { }

    static int AddKey(List<Keyframe> keys, Keyframe key)
    {
        int place = keys.TakeWhile(own => own.time < key.time).Count();
        if (place < keys.Count && keys[place].time == key.time) return -1;
        keys.Insert(place, key);
        return place;
    }

    static float Evaluate(AnimationCurve own, float time)
    {
        List<Keyframe> keys = All[own];
        if (keys.Count == 0) return 0f;
        return keys[Math.Max(keys.TakeWhile(key => key.time <= time).Count() - 1, 0)].value;
    }
}
