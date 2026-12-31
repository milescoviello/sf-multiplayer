using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using UltimateFracturing;
using UnityEngine;

/// The game asks a library for the hulls of a chunk that is not among its files, so one that throws dice answers here.
static partial class Fractures
{
    static IntPtr log;

    static void DllInit(bool usesManyThreads) => told.Say("begins", usesManyThreads);
    static void DllClose() => told.Say("ends");
    static void SetLogFunctionPointer(IntPtr function) => log = function;
    static void Log(object message) => told.Say("log", message);
    static void RecalculateNormals(Mesh own) { }
    static int[] get_triangles(Mesh own) => Of(own).Triangles.SelectMany(one => one).ToArray();

    static bool DoConvexDecomposition(IntPtr info, Vector3[] vertices, int[] indices)
    {
        Func<int, int> number = place => Marshal.ReadInt32(info, place * 4);
        Func<int, float> share = place => BitConverter.ToSingle(BitConverter.GetBytes(number(place)), 0);
        told.Say(number(0), number(1), share(2), share(3), number(4), number(5), number(6), number(7), number(8), vertices.Length, indices.Length);
        if (Dice.Chance()) ((ConcaveColliderInterface.LogDelegate)Marshal.GetDelegateForFunctionPointer(log, typeof(ConcaveColliderInterface.LogDelegate)))("thinks");
        Marshal.WriteInt32(info, 36, Dice.Roll(5) - 1);
        return !Dice.Chance(3);
    }

    static bool GetHullInfo(uint hull, IntPtr info)
    {
        Marshal.WriteInt32(info, 0, 3 + Dice.Roll(2));
        Marshal.WriteInt32(info, 4, Dice.Roll(3));
        return true;
    }

    static bool FillHullMeshData(uint hull, IntPtr volume, int[] indices, Vector3[] vertices)
    {
        for (int i = 0; i < vertices.Length; i++) vertices[i] = Spot();
        for (int i = 0; i < indices.Length; i++) indices[i] = Dice.Roll(vertices.Length);
        return true;
    }

    delegate bool Decomposes(IntPtr info, Vector3[] vertices, int[] indices);
    delegate bool Fills(uint hull, IntPtr volume, int[] indices, Vector3[] vertices);

    static void RecordTheHulls(Answers answers)
    {
        MethodInfo[] ours =
        {
            new Action<bool>(DllInit).Method, new Action(DllClose).Method, new Action<IntPtr>(SetLogFunctionPointer).Method,
            new Decomposes(DoConvexDecomposition).Method, new Func<uint, IntPtr, bool>(GetHullInfo).Method, new Fills(FillHullMeshData).Method,
        };
        List<Action> undo = ours.Select(one => Engine.Instead(typeof(ConcaveColliderInterface).GetMethod(one.Name, BindingFlags.Static | BindingFlags.NonPublic), one)).ToList();
        undo.Add(Engine.Instead(typeof(Debug), new Action<object>(Log).Method));
        undo.Add(Engine.Instead(typeof(Mesh), new Action<Mesh>(RecalculateNormals).Method));
        undo.Add(Engine.Instead(typeof(Mesh), new Func<Mesh, int[]>(get_triangles).Method));
        answers.Row("UltimateFracturing.ConcaveColliderInterface", 200, _ => Decompose());
        foreach (Action one in undo) one();
    }

    static void Decompose()
    {
        Begin();
        var own = Objects.New<FracturedObject>("made");
        own.ConcaveColliderAlgorithm = Dice.Of(FracturedObject.ECCAlgorithm.Fast, FracturedObject.ECCAlgorithm.Normal, FracturedObject.ECCAlgorithm.Legacy);
        own.ConcaveColliderMaxHulls = 1 + Dice.Roll(4);
        own.ConcaveColliderMaxHullVertices = Dice.Roll(8);
        own.ConcaveColliderLegacySteps = Dice.Roll(4);
        own.IntegrateWithConcaveCollider = true;
        own.AlwaysComputeColliders = true;
        int count = 1 + Dice.Roll(2);
        for (int i = 0; i < count; i++)
        {
            GameObject on = Objects.In(own.gameObject, "chunk" + i);
            Mesh mesh = SomeMesh(4 + Dice.Roll(3));
            Shapes[mesh].Triangles = Dice.Some(1, 2, _ => Triangles(1 + Dice.Roll(3), 4));
            On<MeshFilter>(on).sharedMesh = mesh;
            On<MeshRenderer>(on).sharedMaterials = Shapes[mesh].Triangles.Select(_ => Objects.Bare<Material>("wood")).ToArray();
            var chunk = On<FracturedChunk>(on);
            chunk.FracturedObjectSource = own;
            chunk.Volume = Dice.Of(0f, 1f);
            own.ListFracturedChunks.Add(chunk);
        }
        Fracturer.ComputeChunkColliders(own, null);
        foreach (FracturedChunk chunk in own.ListFracturedChunks)
        {
            told.Say(chunk.HasConcaveCollider, chunk.GetComponent<Collider>() == null ? "none" : chunk.GetComponent<Collider>().GetType().Name, chunk.GetComponent<Rigidbody>().mass, chunk.transform.childCount);
            foreach (MeshCollider hull in chunk.GetComponentsInChildren<MeshCollider>())
            {
                Shape shape = Shapes[hull.sharedMesh];
                told.Say(Listed(shape.Vertices.Select(In)), Listed(shape.Triangles[0]), shape.Uv.Length, hull.isTrigger, Held(hull, "convex", false));
            }
        }
    }
}
