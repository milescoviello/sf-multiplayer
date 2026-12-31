using System;
using System.Collections.Generic;
using System.Linq;
using UltimateFracturing;
using UnityEngine;

/// The library cuts a mesh in two along a plane and finds out which pieces still touch.
static partial class Fractures
{
    static void Touch()
    {
        Levels.Start();
        MeshDataConnectivity.s_CurrentSharedFaceHash = Dice.Roll(5);
        var fractured = Objects.New<FracturedObject>("fractured");
        fractured.ChunkIslandConnectionMaxDistance = Dice.Of(0.02f, 0.3f);
        MeshData one = Flat(0.5f), other = Flat(Dice.Of(0.5f, 0.51f, 0.75f));
        one.v3Scale = Vector3.one + Corner();
        other.v3Scale = one.v3Scale;
        told.Say(Answers.Call(typeof(Fracturer), "ComputeIslandsMeshDataConnectivity", fractured, Dice.Chance(), one, other));
        Tell(one.meshDataConnectivity);
        Tell(other.meshDataConnectivity);
        told.Say(MeshDataConnectivity.s_CurrentSharedFaceHash);
    }

    static Vector3 Grid(int sides) => new Vector3((Dice.Roll(sides) - 2) * 0.75f, (Dice.Roll(sides) - 2) * 0.75f, (Dice.Roll(sides) - 2) * 0.75f);

    static MeshData Body(int boxes)
    {
        var vertices = new List<VertexData>();
        List<int>[] indices = { new List<int>(), new List<int>() };
        for (int i = 0; i < boxes; i++)
        {
            Vector3 low = Grid(5), size = Corner() + Vector3.one * 0.5f;
            MeshData box = MeshData.CreateBoxMeshData(Vector3.zero, Quaternion.identity, Vector3.one, low, low + size);
            int first = vertices.Count;
            indices[Dice.Roll(2)].AddRange(box.aaIndices[0].Select(index => first + index));
            vertices.AddRange(box.aVertexData);
        }
        if (Dice.Chance(3)) indices[0].AddRange(Triangles(3, vertices.Count));
        bool hasNormals = Dice.Chance(), hasMapping = Dice.Chance();
        foreach (VertexData own in vertices)
        {
            own.bHasNormal = hasNormals;
            own.v3Normal = Spot();
            own.bHasMapping1 = hasMapping;
            own.v2Mapping1 = Mapping();
        }
        int close = Dice.Of(-1, 0, 1);
        return new MeshData(null, indices, vertices, close, Spot(), Turn(), Vector3.one + Corner(), Matrix4x4.identity, false, true);
    }

    static Vector3[] Cut()
    {
        Func<float> degrees = Dice.Chance() ? (Func<float>)(() => Dice.Roll(360)) : () => Dice.Roll(8) * 45f;
        Quaternion turn = Quaternion.Euler(degrees(), degrees(), degrees());
        return new[] { turn * Vector3.up, turn * Vector3.right, Grid(6) };
    }

    static Fracturer.SplitOptions Options() => new Fracturer.SplitOptions
    {
        bForceNoProgressInfo = Dice.Chance(4),
        bForceNoIslandGeneration = Dice.Chance(4),
        bForceNoChunkConnectionInfo = Dice.Chance(4),
        bForceNoIslandConnectionInfo = Dice.Chance(4),
        bForceNoCap = Dice.Chance(4),
        bForceCapVertexSoup = Dice.Chance(4),
        bIgnoreNegativeSide = Dice.Chance(4),
        bVerticesAreLocal = Dice.Chance(),
        nForceMeshConnectivityHash = Dice.Of(-1, -1, 40),
    };

    static void GoOn() => Answers.Set(Answers.Get<object>(typeof(Fracturer), "s_FracturingStats"), "bCancelFracturing", false);

    static Fracturer.ProgressDelegate Listener(bool cancels) => (title, message, share) =>
    {
        told.Say(title, message, share);
        if (cancels) Fracturer.CancelFracturing();
    };

    static List<MeshData>[] Halves(MeshData own, FracturedObject fractured, Fracturer.SplitOptions options, bool cancels)
    {
        Vector3[] cut = Cut();
        var with = new object[] { own, fractured, options, cut[0], cut[1], cut[2], null, null, Dice.Chance(3) ? null : Listener(cancels) };
        bool isSplit = (bool)Answers.Call(typeof(Fracturer), "SplitMeshUsingPlane", with);
        told.Say(isSplit, Fracturer.IsFracturingCancelled());
        List<MeshData>[] halves = isSplit ? new[] { (List<MeshData>)with[6], (List<MeshData>)with[7] } : new[] { new List<MeshData>(), new List<MeshData>() };
        foreach (List<MeshData> half in halves)
        {
            told.Say(half.Count);
            foreach (MeshData one in half) Tell(one);
        }
        return halves;
    }

    static void Split()
    {
        Levels.Start();
        GoOn();
        MeshDataConnectivity.s_CurrentSharedFaceHash = Dice.Roll(5);
        var fractured = Objects.New<FracturedObject>("fractured");
        fractured.GenerateIslands = !Dice.Chance(4);
        fractured.GenerateChunkConnectionInfo = !Dice.Chance(4);
        MeshData own = Body(Dice.Of(1, 2, 3, 12));
        Fracturer.SplitOptions options = Options();
        bool cancels = Dice.Chance(3);
        foreach (List<MeshData> half in Halves(own, fractured, options, cancels))
            if (half.Count > 0) Halves(half[Dice.Roll(half.Count)], fractured, options, cancels);
        told.Say(MeshDataConnectivity.s_CurrentSharedFaceHash);
        GoOn();
    }

    static void Separate()
    {
        Levels.Start();
        GoOn();
        MeshDataConnectivity.s_CurrentSharedFaceHash = Dice.Roll(5);
        var fractured = Objects.New<FracturedObject>("fractured");
        fractured.GenerateChunkConnectionInfo = !Dice.Chance(4);
        MeshData own = Body(Dice.Of(1, 2, 3, 5));
        if (Dice.Chance()) for (int i = 0; i < 4; i++) own.meshDataConnectivity.NotifyNewCapFace(Dice.Roll(3), 0, i);
        List<MeshData> islands = Fracturer.ComputeMeshDataIslands(own, Dice.Chance(), fractured, Dice.Chance(3) ? null : Listener(Dice.Chance(3)));
        told.Say(islands.Count);
        foreach (MeshData one in islands) Tell(one);
        Tell(own.meshDataConnectivity);
        told.Say(MeshDataConnectivity.s_CurrentSharedFaceHash);
        GoOn();
    }

    static void Choose()
    {
        Levels.Start();
        var fractured = Objects.New<FracturedObject>("fractured");
        fractured.SourceObject = Objects.New("source");
        Objects.Stand(fractured.SourceObject, Spot(), Dice.Roll(8) * 45f, Vector3.one);
        fractured.SplitsWorldSpace = Dice.Chance();
        fractured.SplitRegularly = Dice.Chance(3);
        fractured.SplitXProbability = Dice.Of(0f, 0.3333f, 0.7f);
        fractured.SplitYProbability = Dice.Of(0f, 0.3333f, 0.7f);
        fractured.SplitZProbability = Dice.Of(0f, 0.3333f);
        fractured.SplitSizeVariation = Share(16f);
        fractured.SplitXVariation = Share(16f);
        fractured.SplitYVariation = Share(16f);
        fractured.SplitZVariation = Share(16f);
        var with = new object[] { Body(1), fractured, 0 };
        var place = (Matrix4x4)Answers.Call(typeof(Fracturer), "GetRandomPlaneSplitMatrix", with);
        told.Say(with[2], In(place.MultiplyPoint3x4(Vector3.zero)), In(place.MultiplyVector(Vector3.up)), In(place.MultiplyVector(Vector3.right)));
    }

    static void Tidy()
    {
        Levels.Start();
        Shapes.Clear();
        Filled.Clear();
        var chunk = Objects.New<FracturedChunk>("chunk");
        chunk.SplitSubMeshIndex = Dice.Roll(4) - 1;
        Mesh mesh = SomeMesh(4);
        Shapes[mesh].Triangles = Dice.Some(1, 4, _ => Triangles(Dice.Roll(3), 4));
        Material[] materials = Shapes[mesh].Triangles.Select((_, i) => Objects.Bare<Material>("material" + i)).ToArray();
        var renderer = On<MeshRenderer>(chunk.gameObject);
        renderer.sharedMaterials = materials;
        On<MeshFilter>(chunk.gameObject).sharedMesh = mesh;
        Answers.Call(typeof(Fracturer), "RemoveEmptySubmeshes", chunk);
        told.Say(chunk.SplitSubMeshIndex, Listed(renderer.sharedMaterials.Select(one => one.name)));
        foreach (int[] all in Shapes[mesh].Triangles) told.Say(Listed(all));
    }
}
