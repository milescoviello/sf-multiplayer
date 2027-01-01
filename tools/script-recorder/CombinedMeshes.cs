using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// Several meshes become one, with a part for each material.
static partial class Fractures
{
    static void LogWarning(object message) => told.Say("warns", message);

    static Mesh CopyOf(Mesh own)
    {
        Mesh copy = Objects.Bare<Mesh>("copy");
        Shape from = Of(own);
        Shapes[copy] = new Shape { Vertices = from.Vertices, Normals = from.Normals, Tangents = from.Tangents, Colors = from.Colors, Uv = from.Uv, Uv2 = from.Uv2, Triangles = from.Triangles };
        return copy;
    }

    static void RecordTheCombined(Answers answers)
    {
        Action undo = Engine.Instead(typeof(Debug), new Action<object>(LogWarning).Method);
        Func<IntPtr, Vector3, Vector3> directed = Moving.Directed;
        Moving.Directed = Objects.DirectionInTheWorld;
        Objects.CopiesMesh = CopyOf;
        answers.Row("CombinedMesh", 300, _ => Combine());
        Moving.Directed = directed;
        undo();
    }

    static MeshFilter Piece(string name, Material[] inks)
    {
        GameObject on = Objects.New(name);
        Objects.Stand(on, Grid(5), Dice.Roll(8) * 45f, new Vector3(Dice.Of(1f, 2f), Dice.Of(1f, 0.5f), Dice.Of(1f, 4f)));
        int corners = 3 + Dice.Roll(3);
        Mesh mesh = SomeMesh(corners);
        Of(mesh).Triangles = Dice.Some(1, 3, _ => Triangles(1 + Dice.Roll(2), corners));
        if (!Dice.Chance(8)) On<MeshRenderer>(on).sharedMaterials = Of(mesh).Triangles.Select(_ => Dice.Of(inks)).ToArray();
        var own = On<MeshFilter>(on);
        own.sharedMesh = mesh;
        return own;
    }

    static string In(Vector4 value) => In((Vector3)value) + "," + Answers.Text(value.w);

    static string In(Matrix4x4 value) => Listed(Enumerable.Range(0, 4).Select(column => In(value.GetColumn(column))));

    static void Tell(Mesh own)
    {
        Shape shape = Of(own);
        told.Say(string.Join(" ", shape.Vertices.Select(In).ToArray()), "normals", string.Join(" ", shape.Normals.Select(In).ToArray()), "tangents", string.Join(" ", shape.Tangents.Select(In).ToArray()));
        told.Say("colors", Listed(shape.Colors.Select(one => one.r + ":" + one.g + ":" + one.b + ":" + one.a)), "uv", string.Join(" ", shape.Uv.Concat(shape.Uv2).Select(one => In((Vector3)one)).ToArray()));
        foreach (int[] triangles in shape.Triangles) told.Say("corners", Listed(triangles));
    }

    static void Combine()
    {
        Begin();
        var own = Objects.New<CombinedMesh>("whole");
        Objects.Stand(own.gameObject, Grid(5), Dice.Roll(8) * 45f, new Vector3(Dice.Of(1f, 2f), 1f, Dice.Of(1f, 0.5f)));
        own.KeepPosition = Dice.Chance();
        own.PivotMode = (CombinedMesh.EPivotMode)Dice.Roll(6);
        Material[] inks = Enumerable.Range(0, 3).Select(i => Objects.Bare<Material>("ink" + i)).ToArray();
        own.MeshObjects = Dice.Some(0, 4, i => Dice.Chance(10) ? null : Piece("piece" + i, inks));
        bool isHeard = Dice.Chance(), isCancelled = Dice.Chance(4);
        CombinedMesh.CombineProgressDelegate progress = (message, share) =>
        {
            told.Say(message, share);
            if (isCancelled && Dice.Chance(3)) own.CancelCombining();
        };
        try { own.Combine(isHeard ? progress : null); }
        catch (NullReferenceException) { told.Say("nothing to name"); }
        told.Say(own.CombiningCancelled(), own.GetObjectCount(), In(own.transform.position), MapScripts.In(own.transform.rotation), In(own.transform.localScale));
        var filled = own.GetComponent<MeshFilter>();
        if (filled != null)
        {
            told.Say(Listed(own.GetComponent<Renderer>().sharedMaterials.Select(one => one.name)));
            Tell(filled.sharedMesh);
        }
        GameObject beside = Objects.New("beside");
        Objects.Stand(beside, Vector3.zero, Dice.Roll(360), Vector3.one);
        own.TransformObjInfoMeshVectorsToLocal(beside.transform);
        for (int i = 0; i < own.GetObjectCount(); i++)
        {
            CombinedMesh.ObjectInfo info = own.GetObjectInfo(i);
            told.Say(Listed(info.aMaterials.Select(one => one.name)), In(info.v3LocalPosition), MapScripts.In(info.qLocalRotation), In(info.v3LocalScale));
            told.Say(In(info.mtxLocal), In(info.mtxWorld));
            told.Say("world", string.Join(" ", info.av3NormalsWorld.Select(In).ToArray()), string.Join(" ", info.av4TangentsWorld.Select(In).ToArray()));
            Tell(info.mesh);
        }
    }
}
