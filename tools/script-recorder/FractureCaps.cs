using System.Collections.Generic;
using System.Linq;
using UltimateFracturing;
using UnityEngine;

/// How the library closes the side of a chunk along which it broke.
static partial class Fractures
{
    static readonly Vector3[] Around =
    {
        new Vector3(1f, 0f, 0f), new Vector3(1f, 0f, 1f), new Vector3(0f, 0f, 1f), new Vector3(-1f, 0f, 1f),
        new Vector3(-1f, 0f, 0f), new Vector3(-1f, 0f, -1f), new Vector3(0f, 0f, -1f), new Vector3(1f, 0f, -1f),
    };

    static void Tell(List<List<Vector3>> loops, List<List<int>> hashes)
    {
        for (int i = 0; i < loops.Count; i++) told.Say(Listed(hashes[i]), Listed(loops[i].Select(In)));
    }

    static void Resolve()
    {
        Levels.Start();
        var fractured = Objects.New<FracturedObject>("fractured");
        var edges = new Dictionary<EdgeKeyByHash, CapEdge>(new EdgeKeyByHash.EqualityComparer());
        Vector3[] spots = Enumerable.Range(0, 9).Select(_ => Spot()).ToArray();
        int count = Dice.Roll(12), corners = Dice.Of(3, 4, 9);
        for (int i = 0; i < count; i++)
        {
            int a = i % 9, group = a / corners * corners, b = Dice.Chance(6) ? Dice.Roll(9) : Mathf.Min(8, group + (a - group + 1) % corners);
            if (Dice.Chance(9)) a = Dice.Roll(9);
            told.Say(Answers.Call(typeof(Fracturer), "AddCapEdge", edges, a, b, spots[a], Dice.Chance(9) ? spots[a] : spots[b]));
        }
        foreach (CapEdge edge in edges.Values) told.Say(edge.nHash1, edge.nHash2, edge.fLength);
        var loops = new List<List<Vector3>>();
        var hashes = new List<List<int>>();
        told.Say(Answers.Call(typeof(Fracturer), "ResolveCap", edges, loops, hashes, fractured));
        Tell(loops, hashes);
    }

    static List<Vector3> Loop(Matrix4x4 plane, Vector3 middle, float size)
    {
        var own = new List<Vector3>();
        foreach (Vector3 way in Around)
        {
            if (own.Count > 2 && Dice.Chance(4)) continue;
            Vector3 reach = way * size;
            own.Add(plane.MultiplyPoint3x4(middle + reach * Dice.Of(1f, 1.25f, 0.7f)));
        }
        if (Dice.Chance()) own.Reverse();
        if (Dice.Chance(6)) own.Add(own[Dice.Roll(own.Count)]);
        return own;
    }

    static List<VertexData> Known()
    {
        VertexData[] all = VertexData.BuildVertexDataArray(SomeMesh(Dice.Chance(12) ? 0 : 2), Matrix4x4.identity, false);
        return all.ToList();
    }

    static void Close()
    {
        Levels.Start();
        Shapes.Clear();
        MeshDataConnectivity.s_CurrentSharedFaceHash = Dice.Roll(5);
        var fractured = Objects.New<FracturedObject>("fractured");
        fractured.CapPrecisionFix = Dice.Of(0f, 0.9f);
        fractured.InvertCapNormals = Dice.Chance();
        fractured.GenerateChunkConnectionInfo = Dice.Chance();
        fractured.SplitMappingTileU = Share(3f);
        fractured.SplitMappingTileV = Share(4f);
        Matrix4x4 plane = Place(), one = Place(), other = Place();
        var loops = new List<List<Vector3>> { Loop(plane, Vector3.zero, 4f) };
        int more = Dice.Roll(4);
        for (int i = 0; i < more; i++)
        {
            var middle = new Vector3((Dice.Roll(9) - 4) * 0.75f, 0f, (Dice.Roll(9) - 4) * 0.75f);
            loops.Add(Loop(plane, middle, Dice.Of(0.5f, 1.5f)));
        }
        int next = 0;
        List<List<int>> hashes = loops.Select(loop => loop.Select(_ => next++).ToList()).ToList();
        MeshFaceConnectivity[] faces = { new MeshFaceConnectivity(), new MeshFaceConnectivity() };
        MeshDataConnectivity[] meshes = { new MeshDataConnectivity(), new MeshDataConnectivity() };
        List<VertexData>[] vertices = { Known(), Known() };
        List<int>[][] indices = Enumerable.Range(0, 2).Select(_ => Enumerable.Range(0, 2).Select(__ => Enumerable.Repeat(0, Dice.Roll(2) * 3).ToList()).ToArray()).ToArray();
        bool isSoup = Dice.Chance(4), connects = Dice.Chance();
        int force = Dice.Of(-1, 40), subMesh = Dice.Roll(2);
        Answers.Call(typeof(Fracturer), "TriangulateConstrainedDelaunay", loops, hashes, isSoup, fractured, connects, faces[0], faces[1], meshes[0], meshes[1], force, subMesh,
            plane, one, other, Vector3.zero, Vector3.zero, indices[0], vertices[0], indices[1], vertices[1]);
        for (int side = 0; side < 2; side++)
        {
            foreach (List<int> all in indices[side]) told.Say("indices", Listed(all));
            foreach (VertexData vertex in vertices[side]) Tell(vertex);
            Tell(faces[side]);
            Tell(meshes[side]);
        }
        told.Say(MeshDataConnectivity.s_CurrentSharedFaceHash);
    }

    static void Index()
    {
        Dice.Roll(1000000);
        List<Vector3> loop = Loop(Matrix4x4.identity, Vector3.zero, 2f);
        var polygon = new Poly2Tri.Polygon(loop.Select(one => new Poly2Tri.PolygonPoint(one.x, one.z)).ToArray());
        Poly2Tri.P2T.Triangulate(polygon);
        var vertices = new List<Vector3>();
        var indices = new List<int>();
        Answers.Call(typeof(Fracturer), "CreateIndexedMesh", polygon.Triangles, vertices, indices, Place(), Dice.Chance());
        told.Say(Listed(indices), Listed(vertices.Select(In)));
    }
}
