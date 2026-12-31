using System;
using System.Collections.Generic;
using System.Linq;
using UltimateFracturing;
using UnityEngine;

/// The library that breaks meshes into chunks: its edges, who is whose neighbor, and what a vertex carries.
static partial class Fractures
{
    class Shape
    {
        public Vector3[] Vertices = new Vector3[0], Normals = new Vector3[0];
        public Vector4[] Tangents = new Vector4[0];
        public Color32[] Colors = new Color32[0];
        public Vector2[] Uv = new Vector2[0], Uv2 = new Vector2[0];
        public int[][] Triangles = new int[0][];
        public Bounds Bounds;
    }

    static readonly Dictionary<Mesh, Shape> Shapes = new Dictionary<Mesh, Shape>();
    static readonly Dictionary<MeshFilter, Mesh> Filled = new Dictionary<MeshFilter, Mesh>();
    static readonly Dictionary<Renderer, Material[]> Painted = new Dictionary<Renderer, Material[]>();
    static Bounds drawn;
    static Answers told;

    public static void Record(Answers answers)
    {
        told = answers;
        Action[] undo =
        {
            Engine.Instead(typeof(Mesh), new Func<Mesh, int>(get_vertexCount).Method), Engine.Instead(typeof(Mesh), new Func<Mesh, Vector3[]>(get_vertices).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, Vector3[]>(get_normals).Method), Engine.Instead(typeof(Mesh), new Func<Mesh, Vector4[]>(get_tangents).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, Vector2[]>(get_uv).Method), Engine.Instead(typeof(Mesh), new Func<Mesh, Vector2[]>(get_uv2).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, Color[]>(get_colors).Method), Engine.Instead(typeof(Mesh), new Func<Mesh, Color32[]>(get_colors32).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh, Vector3[]>(set_vertices).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, Vector3[]>(set_normals).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh, Vector4[]>(set_tangents).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, Color32[]>(set_colors32).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh, Vector2[]>(set_uv).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, Vector2[]>(set_uv2).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, int>(get_subMeshCount).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, int>(set_subMeshCount).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, int, int[]>(GetTriangles).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, int[], int>(SetTriangles).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh, int[]>(set_triangles).Method), Engine.Instead(typeof(Mesh), new Action<Mesh>(RecalculateBounds).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, Bounds>(get_bounds).Method), Engine.Instead(typeof(MeshFilter), new Func<MeshFilter, Mesh>(get_sharedMesh).Method),
            Engine.Instead(typeof(MeshFilter), new Action<MeshFilter, Mesh>(set_sharedMesh).Method), Engine.Instead(typeof(Renderer), new Func<Renderer, Bounds>(get_bounds).Method),
            Engine.Instead(typeof(Mesh), new Func<Mesh, int, int[]>(GetIndices).Method), Engine.Instead(typeof(Renderer), new Func<Renderer, Material[]>(get_sharedMaterials).Method),
            Engine.Instead(typeof(Renderer), new Action<Renderer, Material[]>(set_sharedMaterials).Method),
            Engine.Instead(typeof(Transform), new Func<Transform, Matrix4x4>(get_localToWorldMatrix).Method), Engine.Instead(typeof(Transform), new Func<Transform, Matrix4x4>(get_worldToLocalMatrix).Method),
        };
        Objects.TurnsAreReal = true;
        Func<float[], float[]> inverted = Drawing.Inverted;
        Drawing.Inverted = Invert;
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        answers.Row("UltimateFracturing.Edges", 300, _ => Compare());
        answers.Row("UltimateFracturing.DieTimer", 30, _ => Die());
        answers.Row("UltimateFracturing.MeshFaceConnectivity", 200, _ => Connect());
        answers.Row("UltimateFracturing.MeshDataConnectivity", 200, _ => Notify());
        answers.Row("UltimateFracturing.VertexData", 300, _ => Carry());
        answers.Row("UltimateFracturing.MeshData", 200, _ => Gather());
        answers.Row("UltimateFracturing.MeshData.GetSharedFacesArea", 300, _ => Share());
        answers.Row("UltimateFracturing.MeshData.PostProcessConnectivity", 100, _ => Part());
        answers.Row("UltimateFracturing.SupportPlane", 200, _ => Support());
        answers.Row("UltimateFracturing.Fracturer.ResolveCap", 300, _ => Resolve());
        answers.Row("UltimateFracturing.Fracturer.CreateIndexedMesh", 200, _ => Index());
        answers.Row("UltimateFracturing.Fracturer.TriangulateConstrainedDelaunay", 300, _ => Close());
        answers.Row("UltimateFracturing.Fracturer.ComputeIslandsMeshDataConnectivity", 300, _ => Touch());
        answers.Row("UltimateFracturing.Fracturer.SplitMeshUsingPlane", 300, _ => Split());
        answers.Row("UltimateFracturing.Fracturer.ComputeMeshDataIslands", 300, _ => Separate());
        answers.Row("UltimateFracturing.Fracturer.GetRandomPlaneSplitMatrix", 300, _ => Choose());
        answers.Row("UltimateFracturing.Fracturer.RemoveEmptySubmeshes", 200, _ => Tidy());
        RecordChunks(answers);
        Objects.LooksAlong = looks;
        Drawing.Inverted = inverted;
        Objects.TurnsAreReal = false;
        foreach (Action one in undo) one();
    }

    static Shape Of(Mesh own) => Shapes.TryGetValue(own, out Shape known) ? known : Shapes[own] = new Shape();

    static int get_vertexCount(Mesh own) => Of(own).Vertices.Length;
    static Vector3[] get_vertices(Mesh own) => Of(own).Vertices.ToArray();
    static Vector3[] get_normals(Mesh own) => Of(own).Normals.ToArray();
    static Vector4[] get_tangents(Mesh own) => Of(own).Tangents.ToArray();
    static Vector2[] get_uv(Mesh own) => Of(own).Uv.ToArray();
    static Vector2[] get_uv2(Mesh own) => Of(own).Uv2.ToArray();
    static Color[] get_colors(Mesh own) => Of(own).Colors.Select(one => (Color)one).ToArray();
    static Color32[] get_colors32(Mesh own) => Of(own).Colors.ToArray();
    static void set_vertices(Mesh own, Vector3[] all) => Of(own).Vertices = all;
    static void set_normals(Mesh own, Vector3[] all) => Of(own).Normals = all ?? new Vector3[0];
    static void set_tangents(Mesh own, Vector4[] all) => Of(own).Tangents = all ?? new Vector4[0];
    static void set_colors32(Mesh own, Color32[] all) => Of(own).Colors = all ?? new Color32[0];
    static void set_uv(Mesh own, Vector2[] all) => Of(own).Uv = all ?? new Vector2[0];
    static void set_uv2(Mesh own, Vector2[] all) => Of(own).Uv2 = all ?? new Vector2[0];

    static int get_subMeshCount(Mesh own) => Of(own).Triangles.Length;
    static void set_subMeshCount(Mesh own, int count) => Of(own).Triangles = new int[count][];
    static int[] GetTriangles(Mesh own, int subMesh) => Of(own).Triangles[subMesh].ToArray();
    static int[] GetIndices(Mesh own, int subMesh) => GetTriangles(own, subMesh);
    static Material[] get_sharedMaterials(Renderer own) => Painted.TryGetValue(own, out Material[] known) ? known.ToArray() : new Material[0];
    static void set_sharedMaterials(Renderer own, Material[] all) => Painted[own] = all;
    static void SetTriangles(Mesh own, int[] all, int subMesh) => Of(own).Triangles[subMesh] = all;
    static void set_triangles(Mesh own, int[] all) => Of(own).Triangles = new[] { all };
    static void RecalculateBounds(Mesh own)
    {
        Vector3[] all = Of(own).Vertices;
        if (all.Length == 0) return;
        Vector3 low = all.Aggregate(Vector3.Min), high = all.Aggregate(Vector3.Max);
        Of(own).Bounds = new Bounds { center = (high + low) * 0.5f, extents = (high - low) * 0.5f };
    }

    static Bounds get_bounds(Mesh own) => Of(own).Bounds;
    static Bounds get_bounds(Renderer own) => drawn;
    static Mesh get_sharedMesh(MeshFilter own) => Filled[own];
    static void set_sharedMesh(MeshFilter own, Mesh mesh) => Filled[own] = mesh;
    static Matrix4x4 get_localToWorldMatrix(Transform own) => Objects.MatrixOf(own);
    static Matrix4x4 get_worldToLocalMatrix(Transform own) => get_localToWorldMatrix(own).inverse;

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Spot() => new Vector3((Dice.Roll(33) - 16) / 8f, (Dice.Roll(33) - 16) / 7f, (Dice.Roll(33) - 16) / 3f);

    static string In(Vector3 value) => MapScripts.In(value);

    static string Listed<T>(IEnumerable<T> all) => string.Join(",", all.Select(one => one.ToString()).ToArray());

    static void Compare()
    {
        Dice.Roll(1000000);
        Func<int> hash = () => Dice.Roll(4);
        var cap = new CapEdge(hash(), hash(), Spot(), Spot(), Share(4f));
        var other = new CapEdge(hash(), hash(), Spot(), Spot(), Share(4f));
        told.Say(cap.SharesVertex1Of(other), cap.SharesVertex2Of(other), cap.fLength, In(cap.v1), In(cap.v2));
        var clipped = new ClippedEdge(hash(), hash(), hash(), hash(), hash());
        int sought = hash();
        told.Say(clipped.GetFirstIndex(sought), clipped.GetSecondIndex(sought), clipped.nClippedIndex);
        var one = new EdgeKeyByHash(hash(), hash());
        var two = new EdgeKeyByHash(0, 0);
        two.Set(hash(), hash());
        var comparer = new EdgeKeyByHash.EqualityComparer();
        told.Say(comparer.Equals(one, two), comparer.GetHashCode(one), one.CompareTo(two.nHashB, two.nHashA));
        var three = new EdgeKeyByIndex(hash(), hash());
        var four = new EdgeKeyByIndex(0, 0);
        four.Set(hash(), hash());
        var byIndex = new EdgeKeyByIndex.EqualityComparer();
        told.Say(byIndex.Equals(three, four), byIndex.GetHashCode(three), three.CompareTo(four.nIndexB, four.nIndexA));
    }

    static void Die()
    {
        Levels.Start();
        GameObject on = Objects.New("chunk");
        var own = On<DieTimer>(on);
        told.Say(own.SecondsToDie, own.OffscreenLifeTime);
        own.SecondsToDie = Dice.Of(float.PositiveInfinity, Share(16f));
        Objects.Send(own, "Start");
        for (int i = 0; i < 12 && on != null; i++)
        {
            float seconds = Dice.Of(1 / 64f, 1 / 60f, 0.25f);
            Objects.BeginAFrame(seconds, seconds);
            Objects.Send(own, "Update");
            Objects.EndAFrame();
            told.Say(on != null);
        }
    }

    static void Tell(MeshFaceConnectivity own)
    {
        foreach (MeshFaceConnectivity.TriangleData triangle in own.listTriangles)
        {
            told.Say(triangle.nSubMesh, triangle.nTriangle, triangle.bVisited, Listed(triangle.anEdges));
            for (int i = 0; i < 3; i++) told.Say("beside", Listed(triangle.alistNeighborSubMeshes[i]), Listed(triangle.alistNeighborTriangles[i]));
        }
        foreach (MeshFaceConnectivity.EdgeData edge in Answers.Get<List<MeshFaceConnectivity.EdgeData>>(own, "listEdges"))
            told.Say("edge", edge.nEdgeIndex, In(edge.v1), In(edge.v2), edge.HasMoreThanOneSide(), edge.Compare(1, 2), Listed(edge.listSides.Select(side => side.nFace + ":" + side.nSubMesh + ":" + side.nSubMeshFace + ":" + side.nEdgePos + ":" + side.nVertexDataV1 + ":" + side.nVertexDataV2)));
    }

    static void Connect()
    {
        Dice.Roll(1000000);
        var own = new MeshFaceConnectivity();
        for (int round = 0; round < 2; round++)
        {
            int triangles = Dice.Roll(8);
            for (int i = 0; i < triangles; i++)
            {
                int subMesh = Dice.Roll(2);
                int[] corners = { Dice.Roll(5), Dice.Roll(5), Dice.Roll(5) };
                for (int j = 0; j < 3; j++)
                    own.AddEdge(subMesh, Spot(), Spot(), corners[j], corners[(j + 1) % 3], Dice.Roll(9), Dice.Roll(9));
            }
            foreach (MeshFaceConnectivity.TriangleData triangle in own.listTriangles) triangle.bVisited = Dice.Chance();
            Tell(own);
            own.ResetVisited();
            told.Say(own.listTriangles.Count(triangle => triangle.bVisited));
            if (Dice.Chance()) own.Clear();
        }
    }

    static string In(MeshDataConnectivity.Face face) => face.nSubMesh + ":" + face.nFaceIndex;

    static void Tell(MeshDataConnectivity own)
    {
        foreach (KeyValuePair<int, List<MeshDataConnectivity.Face>> one in own.dicHash2FaceList) told.Say(one.Key, Listed(one.Value.Select(In)));
        foreach (KeyValuePair<MeshDataConnectivity.Face, List<int>> one in own.dicFace2HashList) told.Say(In(one.Key), Listed(one.Value));
        foreach (KeyValuePair<MeshDataConnectivity.Face, bool> one in own.dicFace2IsClipped) told.Say(In(one.Key), one.Value);
    }

    static void Notify()
    {
        Dice.Roll(1000000);
        MeshDataConnectivity.s_CurrentSharedFaceHash = Dice.Roll(5);
        var source = new MeshDataConnectivity();
        MeshData mesh = MeshData.CreateBoxMeshData(Vector3.zero, Quaternion.identity, Vector3.one, Vector3.zero, Vector3.one);
        mesh.meshDataConnectivity = source;
        for (int i = 0; i < 6; i++)
        {
            int known = Dice.Roll(4);
            source.NotifyNewCapFace(Dice.Chance() ? MeshDataConnectivity.GetNewHash() : known, Dice.Roll(2), Dice.Roll(4));
        }
        MeshDataConnectivity between = source.GetDeepCopy();
        for (int i = 0; i < 6; i++) between.NotifyNewClippedFace(mesh, Dice.Roll(2), Dice.Roll(4), Dice.Roll(2), Dice.Roll(4));
        var last = new MeshDataConnectivity();
        for (int i = 0; i < 6; i++) last.NotifyRemappedFace(between, Dice.Roll(2), Dice.Roll(4), Dice.Roll(2), Dice.Roll(4));
        foreach (MeshDataConnectivity one in new[] { source, between, last }) Tell(one);
        var comparer = new MeshDataConnectivity.Face.EqualityComparer();
        var face = new MeshDataConnectivity.Face(Dice.Roll(2), Dice.Roll(4));
        told.Say(comparer.Equals(face, new MeshDataConnectivity.Face(Dice.Roll(2), Dice.Roll(4))), comparer.GetHashCode(face), MeshDataConnectivity.s_CurrentSharedFaceHash);
    }

    static Vector2 Mapping() => new Vector2(Share(16f), Share(7f));

    static Color32 Hue() => new Color32((byte)Dice.Roll(256), (byte)Dice.Roll(256), (byte)Dice.Roll(256), (byte)Dice.Roll(256));

    static Vector4 Tangent()
    {
        Vector3 own = Spot();
        return new Vector4(own.x, own.y, own.z, Dice.Of(1f, -1f));
    }

    static T[] Maybe<T>(int count, Func<T> make) => Dice.Chance(3) ? new T[0] : Enumerable.Range(0, count).Select(_ => make()).ToArray();

    static void Tell(VertexData own) => told.Say(own.nVertexHash, In(own.v3Vertex), own.bHasNormal ? In(own.v3Normal) : "none",
        own.bHasTangent ? In((Vector3)own.v4Tangent) + "," + own.v4Tangent.w : "none", own.bHasColor32 ? own.color32.r + "," + own.color32.g + "," + own.color32.b + "," + own.color32.a : "none",
        own.bHasMapping1 ? In((Vector3)own.v2Mapping1) : "none", own.bHasMapping2 ? In((Vector3)own.v2Mapping2) : "none");

    static Mesh SomeMesh(int count)
    {
        Mesh mesh = Objects.Bare<Mesh>("mesh");
        Shapes[mesh] = new Shape
        {
            Vertices = Enumerable.Range(0, count).Select(_ => Spot()).ToArray(),
            Normals = Maybe(count, Spot),
            Tangents = Maybe(count, Tangent),
            Colors = Maybe(count, Hue),
            Uv = Maybe(count, Mapping),
            Uv2 = Maybe(count, Mapping),
        };
        return mesh;
    }

    /// The engine works in 32 bits, the runtime of the scripts would keep 64 until it stores.
    static float Less(float own, float share, float other)
    {
        float part = (float)(share * other);
        return (float)(own - part);
    }

    static float[] Invert(float[] own)
    {
        var rows = new float[4][];
        for (int row = 0; row < 4; row++)
        {
            rows[row] = new float[8];
            for (int column = 0; column < 4; column++) rows[row][column] = own[column * 4 + row];
            rows[row][4 + row] = 1f;
        }
        for (int step = 0; step < 4; step++)
        {
            for (int row = 3; row > step; row--)
            {
                if (Math.Abs(rows[row][step]) <= Math.Abs(rows[row - 1][step])) continue;
                float[] kept = rows[row];
                rows[row] = rows[row - 1];
                rows[row - 1] = kept;
            }
            if (rows[step][step] == 0f) return new float[16];
            for (int row = step + 1; row < 4; row++)
            {
                float share = (float)(rows[row][step] / rows[step][step]);
                for (int column = step + 1; column < 8; column++) rows[row][column] = Less(rows[row][column], share, rows[step][column]);
            }
        }
        for (int step = 3; step >= 0; step--)
        {
            float share = (float)(1f / rows[step][step]);
            for (int column = 4; column < 8; column++) rows[step][column] = (float)(rows[step][column] * share);
            for (int row = 0; row < step; row++)
                for (int column = 4; column < 8; column++) rows[row][column] = Less(rows[row][column], rows[row][step], rows[step][column]);
        }
        return Enumerable.Range(0, 16).Select(place => rows[place % 4][4 + place / 4]).ToArray();
    }

    static Matrix4x4 Place() => Matrix4x4.TRS(Spot(), Quaternion.Euler(Dice.Roll(360), Dice.Roll(4) * 90f, 0f), new Vector3(1f + Share(8f), 1f + Share(8f), 1f + Share(8f)));

    static void Carry()
    {
        Levels.Start();
        Shapes.Clear();
        Mesh mesh = SomeMesh(4);
        VertexData[] all = VertexData.BuildVertexDataArray(mesh, Place(), Dice.Chance());
        foreach (VertexData one in all) Tell(one);
        Tell(VertexData.Lerp(7, all[0], all[1], Dice.Of(0f, 1f, Share(16f))));
        Tell(all[2].Copy());
        Vector3 a = Spot(), b = Spot();
        var clipped = new VertexData(9);
        bool isClipped = VertexData.ClipAgainstPlane(all, 2, 3, a, b, new Plane(Spot(), Spot()), ref clipped);
        told.Say(isClipped);
        Tell(clipped);
    }

    static Vector3 Corner() => new Vector3(Dice.Roll(3) * 0.75f, Dice.Roll(3) * 0.5f, Dice.Roll(3) * 1.25f);

    static Quaternion Turn() => Quaternion.Euler(Dice.Roll(8) * 45f, Dice.Roll(4) * 90f, 0f);

    static int[] Triangles(int count, int corners) => Enumerable.Range(0, count * 3).Select(_ => Dice.Roll(corners)).ToArray();

    static void Tell(MeshData own)
    {
        told.Say(own.nSubMeshCount, own.nSplitCloseSubMesh, In(own.v3Position), MapScripts.In(own.qRotation), In(own.v3Scale), In(own.v3Min), In(own.v3Max), own.nCurrentVertexHash,
            Listed(own.aMaterials.Select(one => one == null ? "none" : one.name)));
        foreach (int[] indices in own.aaIndices) told.Say("indices", Listed(indices));
        foreach (VertexData one in own.aVertexData) Tell(one);
        Tell(own.meshDataConnectivity);
    }

    static void Gather()
    {
        Levels.Start();
        Shapes.Clear();
        Filled.Clear();
        int corners = Dice.Of(4, 24);
        Mesh mesh = SomeMesh(corners);
        Shape shape = Shapes[mesh];
        shape.Vertices = Enumerable.Range(0, corners).Select(_ => Corner()).ToArray();
        shape.Triangles = Dice.Some(1, 2, _ => Triangles(Dice.Roll(4), corners));
        Material[] materials = Dice.Chance() ? null : new[] { Objects.Bare<Material>("wood"), null };
        Transform transform = Objects.New("source").transform;
        transform.position = Spot();
        transform.rotation = Turn();
        var made = new MeshData(transform, mesh, materials, Place(), Dice.Chance(), Dice.Roll(3), Dice.Chance());
        Tell(made);
        var filter = On<MeshFilter>(Objects.New("filled"));
        told.Say(made.GetDeepCopy().FillMeshFilter(filter, Dice.Chance()));
        Shape filled = Shapes[filter.sharedMesh];
        told.Say(filled.Vertices.Select(In).ToArray());
        told.Say(filled.Normals.Length, filled.Tangents.Length, filled.Colors.Length, filled.Uv.Length, filled.Uv2.Length, Listed(filled.Triangles.Select(one => one.Length)));
        Vector3 low = Spot();
        MeshData box = MeshData.CreateBoxMeshData(Spot(), Turn(), Vector3.one, low, low + Corner());
        Tell(box);
        int axis = Dice.Roll(4);
        told.Say(new MeshData.IncreasingSizeComparer(axis).Compare(made, box), new MeshData.DecreasingSizeComparer(axis).Compare(made, box));
    }

    static MeshData Flat(float height)
    {
        var vertices = Enumerable.Range(0, 6).Select(i => new VertexData(i) { v3Vertex = Dice.Chance(3) ? Corner() : new Vector3(Dice.Roll(9) / 4f, height, Dice.Roll(9) / 4f) }).ToList();
        var made = new MeshData(null, new[] { Triangles(3, 6).ToList() }, vertices, 0, Vector3.zero, Quaternion.identity, Vector3.one, Matrix4x4.identity, false, false);
        for (int i = 0; i < 3; i++) made.meshDataConnectivity.NotifyNewCapFace(Dice.Roll(2), 0, i);
        for (int i = 0; i < 3; i++) if (Dice.Chance()) made.meshDataConnectivity.dicFace2IsClipped[new MeshDataConnectivity.Face(0, i)] = true;
        return made;
    }

    static void Share()
    {
        Levels.Start();
        var fractured = Objects.New<FracturedObject>("fractured");
        fractured.FracturePattern = Dice.Of(FracturedObject.EFracturePattern.BSP, FracturedObject.EFracturePattern.Voronoi);
        MeshData one = Flat(0.5f), other = Flat(0.5f);
        bool shares = one.GetSharedFacesArea(fractured, other, out float area);
        told.Say(shares, area);
    }

    static void Part()
    {
        Levels.Start();
        var faces = new MeshFaceConnectivity();
        var known = new MeshDataConnectivity();
        List<VertexData> vertices = Enumerable.Range(0, 9).Select(i => new VertexData(i) { v3Vertex = Spot() }).ToList();
        List<int>[] indices = Dice.Some(1, 2, _ => Triangles(Dice.Roll(5), 9).ToList());
        for (int subMesh = 0; subMesh < indices.Length; subMesh++)
            for (int i = 0; i < indices[subMesh].Count; i++)
            {
                int next = i % 3 == 2 ? i - 2 : i + 1, a = indices[subMesh][i], b = indices[subMesh][next];
                faces.AddEdge(subMesh, vertices[a].v3Vertex, vertices[b].v3Vertex, a, b, a, b);
                if (i % 3 == 0 && Dice.Chance()) known.NotifyNewCapFace(Dice.Roll(3), subMesh, i / 3);
            }
        MeshData source = MeshData.CreateBoxMeshData(Spot(), Turn(), Vector3.one, Vector3.zero, Vector3.one);
        List<MeshData> parts = MeshData.PostProcessConnectivity(source, faces, known, indices, vertices, Dice.Roll(2), Dice.Roll(9), Dice.Chance());
        foreach (MeshData one in parts) Tell(one);
        told.Say(parts.Count);
    }

    static void Support()
    {
        Levels.Start();
        Shapes.Clear();
        Filled.Clear();
        var fractured = Objects.New<FracturedObject>("fractured");
        Objects.Stand(fractured.gameObject, Spot(), Dice.Roll(8) * 45f, Vector3.one);
        drawn = new Bounds(Spot(), Corner() * 2f);
        if (Dice.Chance())
        {
            fractured.SourceObject = Objects.New("source");
            if (Dice.Chance()) On<MeshRenderer>(fractured.SourceObject);
        }
        var own = new SupportPlane(fractured);
        told.Say(own.GUIExpanded, own.GUIName, own.GUIShowInScene, In(own.v3PlanePosition), MapScripts.In(own.qPlaneRotation), In(own.v3PlaneScale));
        Shape shape = Shapes[own.planeMesh];
        told.Say(Listed(shape.Vertices.Select(In)), Listed(shape.Normals.Select(In)), shape.Uv.Length, Listed(shape.Triangles[0]));
        Matrix4x4 place = own.GetLocalMatrix();
        told.Say(In(place.MultiplyPoint3x4(Vector3.one)));
        GameObject chunk = Objects.New("chunk");
        Mesh mesh = Objects.Bare<Mesh>("mesh");
        Shapes[mesh] = new Shape { Bounds = new Bounds(Spot(), Corner() + Vector3.one) };
        On<MeshFilter>(chunk).sharedMesh = mesh;
        for (int i = 0; i < 4; i++)
        {
            Objects.Stand(chunk, fractured.transform.position + new Vector3(Share(8f) - 1f, Share(8f) - 1f, Share(8f) - 1f), Dice.Roll(8) * 45f, Vector3.one);
            told.Say(own.IntersectsWith(chunk, Dice.Chance()));
        }
        told.Say(Listed(own.GetBoundingBoxSegments(mesh.bounds).Select(In)));
    }
}
