using System;
using System.Collections.Generic;
using System.Linq;
using UltimateFracturing;
using UnityEngine;
using UnityEngine.Rendering;

/// A mesh becomes an object made of chunks, cut by random planes or into the cells around random points.
static partial class Fractures
{
    static ShadowCastingMode get_shadowCastingMode(Renderer own) => Held(own, "casts", ShadowCastingMode.Off);
    static void set_shadowCastingMode(Renderer own, ShadowCastingMode mode) => Hold(own, "casts", mode);
    static bool get_receiveShadows(Renderer own) => Held(own, "receives", false);
    static void set_receiveShadows(Renderer own, bool on) => Hold(own, "receives", on);
    static int get_lightmapIndex(Renderer own) => Held(own, "map", 0);
    static void set_lightmapIndex(Renderer own, int index) => Hold(own, "map", index);
    static Vector4 get_lightmapScaleOffset(Renderer own) => Held(own, "offset", Vector4.zero);
    static void set_lightmapScaleOffset(Renderer own, Vector4 offset) => Hold(own, "offset", offset);
    static LightProbeUsage get_lightProbeUsage(Renderer own) => Held(own, "probes", LightProbeUsage.Off);
    static void set_lightProbeUsage(Renderer own, LightProbeUsage usage) => Hold(own, "probes", usage);
    static Material get_sharedMaterial(Renderer own) => get_sharedMaterials(own).FirstOrDefault();
    static void set_convex(MeshCollider own, bool on) => Hold(own, "convex", on);
    static Mesh get_sharedMesh(MeshCollider own) => Held<Mesh>(own, "mesh");
    static void set_sharedMesh(MeshCollider own, Mesh mesh) => Hold(own, "mesh", mesh);
    static void set_colors(Mesh own, Color[] all) => Of(own).Colors = all.Select(one => (Color32)one).ToArray();

    static IEnumerable<Action> StandInForLooks()
    {
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, ShadowCastingMode>(get_shadowCastingMode).Method);
        yield return Engine.Instead(typeof(Renderer), new Action<Renderer, ShadowCastingMode>(set_shadowCastingMode).Method);
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, bool>(get_receiveShadows).Method);
        yield return Engine.Instead(typeof(Renderer), new Action<Renderer, bool>(set_receiveShadows).Method);
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, int>(get_lightmapIndex).Method);
        yield return Engine.Instead(typeof(Renderer), new Action<Renderer, int>(set_lightmapIndex).Method);
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, Vector4>(get_lightmapScaleOffset).Method);
        yield return Engine.Instead(typeof(Renderer), new Action<Renderer, Vector4>(set_lightmapScaleOffset).Method);
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, LightProbeUsage>(get_lightProbeUsage).Method);
        yield return Engine.Instead(typeof(Renderer), new Action<Renderer, LightProbeUsage>(set_lightProbeUsage).Method);
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, Material>(get_sharedMaterial).Method);
        yield return Engine.Instead(typeof(MeshCollider), new Action<MeshCollider, bool>(set_convex).Method);
        yield return Engine.Instead(typeof(MeshCollider), new Func<MeshCollider, Mesh>(get_sharedMesh).Method);
        yield return Engine.Instead(typeof(MeshCollider), new Action<MeshCollider, Mesh>(set_sharedMesh).Method);
        yield return Engine.Instead(typeof(Mesh), new Action<Mesh, Color[]>(set_colors).Method);
    }

    static void RecordTheMade(Answers answers)
    {
        Action[] undo = StandInForLooks().ToArray();
        bool turnsAlong = Objects.ChildrenTurnAlong;
        Objects.ChildrenTurnAlong = Objects.ParentsTurn = true;
        answers.Row("UltimateFracturing.Fracturer.FractureToChunks", 80, _ => Make());
        answers.Row("UltimateFracturing.Fracturer.SplitMeshUsingPlane.OfAnObject", 200, _ => Halve());
        answers.Row("UltimateFracturing.Fracturer.VoronoiCellKey", 100, _ => Know());
        RecordTheCombined(answers);
        RecordTheHulls(answers);
        Objects.ParentsTurn = false;
        Objects.ChildrenTurnAlong = turnsAlong;
        foreach (Action one in undo) one();
    }

    static void Know()
    {
        Func<Fracturer.VoronoiCellKey> key = () => new Fracturer.VoronoiCellKey(Dice.Roll(2) - 1, Dice.Roll(2), Dice.Roll(2));
        Fracturer.VoronoiCellKey one = key(), other = key();
        var comparer = new Fracturer.VoronoiCellKey.EqualityComparer();
        told.Say(comparer.Equals(one, other), comparer.GetHashCode(one), comparer.GetHashCode(other));
    }

    static GameObject Solid(string name)
    {
        GameObject own = Objects.New(name);
        own.layer = 1 + Dice.Roll(4);
        Objects.Stand(own, Grid(5), Dice.Roll(8) * 45f, new Vector3(Dice.Of(1f, 2f), Dice.Of(1f, 0.5f), Dice.Of(1f, 4f)));
        int boxes = 1 + Dice.Roll(2), subMeshes = 1 + Dice.Roll(2);
        var vertices = new List<Vector3>();
        List<int>[] indices = Enumerable.Range(0, subMeshes).Select(_ => new List<int>()).ToArray();
        for (int i = 0; i < boxes; i++)
        {
            Vector3 low = Grid(5), size = Corner() + Vector3.one * 0.5f;
            MeshData box = MeshData.CreateBoxMeshData(Vector3.zero, Quaternion.identity, Vector3.one, low, low + size);
            int first = vertices.Count;
            indices[Dice.Roll(subMeshes)].AddRange(box.aaIndices[0].Select(index => first + index));
            vertices.AddRange(box.aVertexData.Select(one => one.v3Vertex));
        }
        Mesh mesh = Objects.Bare<Mesh>("mesh");
        Shapes[mesh] = new Shape
        {
            Vertices = vertices.ToArray(),
            Normals = Maybe(vertices.Count, Spot),
            Uv = Maybe(vertices.Count, Mapping),
            Triangles = indices.Select(one => one.ToArray()).ToArray(),
        };
        mesh.RecalculateBounds();
        On<MeshFilter>(own).sharedMesh = mesh;
        var renderer = On<MeshRenderer>(own);
        renderer.sharedMaterials = Enumerable.Range(0, subMeshes).Select(i => Objects.Bare<Material>("outside" + i)).ToArray();
        renderer.shadowCastingMode = Dice.Of(ShadowCastingMode.On, ShadowCastingMode.TwoSided);
        renderer.receiveShadows = Dice.Chance();
        renderer.lightmapIndex = Dice.Roll(3);
        renderer.lightmapScaleOffset = new Vector4(Share(4f), Share(3f), 0f, 1f);
        renderer.lightProbeUsage = Dice.Of(LightProbeUsage.Off, LightProbeUsage.BlendProbes);
        return own;
    }

    static FracturedObject Whole(GameObject source)
    {
        var own = Objects.New<FracturedObject>("made");
        own.gameObject.layer = 6;
        Objects.Stand(own.gameObject, Grid(5), Dice.Roll(8) * 45f, Vector3.one);
        own.SourceObject = source;
        own.SplitMaterial = Dice.Of(null, source.GetComponent<Renderer>().sharedMaterial, Objects.Bare<Material>("inside"));
        own.GenerateIslands = Dice.Chance();
        own.GenerateChunkConnectionInfo = !Dice.Chance(4);
        own.RandomSeed = Dice.Roll(1000);
        if (Dice.Chance(4)) On<FracturedChunk>(own.gameObject).SplitSubMeshIndex = Dice.Roll(2) - 1;
        return own;
    }

    static void Make()
    {
        Begin();
        GoOn();
        MeshDataConnectivity.s_CurrentSharedFaceHash = 0;
        GameObject source = Solid("source");
        FracturedObject own = Whole(source);
        own.FracturePattern = Dice.Of(FracturedObject.EFracturePattern.BSP, FracturedObject.EFracturePattern.Voronoi);
        bool isCutByPlanes = own.FracturePattern == FracturedObject.EFracturePattern.BSP;
        own.GenerateNumChunks = 1 + Dice.Roll(6);
        own.SplitRegularly = Dice.Chance();
        own.SplitsWorldSpace = Dice.Chance();
        own.SplitSizeVariation = Share(32f);
        own.VoronoiMultithreading = false;
        own.VoronoiVolumeOptimization = Dice.Chance(4);
        own.VoronoiProximityOptimization = Dice.Chance();
        own.VoronoiCellsXCount = Dice.Roll(3);
        own.VoronoiCellsYCount = 1 + Dice.Roll(2);
        own.VoronoiCellsZCount = 1 + Dice.Roll(2);
        own.VoronoiCellsYSizeVariation = Share(16f);
        own.AlwaysComputeColliders = !Dice.Chance(3);
        own.MinColliderVolumeForBox = Dice.Of(1e-5f, 0.3f);
        own.ChunkPhysicMaterial = Dice.Chance() ? Objects.Bare<PhysicMaterial>("rubber") : null;
        own.TotalMass = Share(4f);
        own.StartStatic = !own.AlwaysComputeColliders || Dice.Chance();
        drawn = new Bounds(Grid(5), Corner() * 2f);
        if (Dice.Chance()) own.AddSupportPlane();
        bool standsOnSource = Dice.Chance(), cancels = Dice.Chance(6);
        bool isMade = Fracturer.FractureToChunks(own, standsOnSource, out List<GameObject> made, isCutByPlanes ? Listener(cancels) : null);
        LetTheThreadEnd();
        told.Say(isMade, Fracturer.IsFracturingCancelled(), made.Count, source.activeSelf, own.DecomposeRadius, In(source.transform.position), In(own.transform.position), MapScripts.In(own.transform.rotation));
        TellTheMade(own);
        if (own.SingleMeshObject != null)
        {
            Mesh whole = own.SingleMeshObject.GetComponent<MeshFilter>().sharedMesh;
            told.Say(own.SingleMeshObject.name, Shapes[whole].Vertices.Length, own.IsUsingSingleMeshObjectDraw);
        }
        Fracturer.DeleteChunkColliders(own);
        told.Say(own.ListFracturedChunks.Count(chunk => chunk.GetComponent<Collider>() != null || chunk.GetComponent<Rigidbody>() != null));
        GoOn();
    }

    /// The game does not wait for the thread of its last cell, which would go on with the cells of the next object.
    static void LetTheThreadEnd() => System.Threading.Thread.Sleep(5);

    static void TellTheMade(FracturedObject own)
    {
        foreach (FracturedChunk chunk in own.ListFracturedChunks)
        {
            Transform at = chunk.transform;
            told.Say(chunk.name, chunk.gameObject.layer, at.parent != null, In(at.localPosition), MapScripts.In(at.localRotation), at.parent == null ? "free" : In(at.localScale), chunk.SplitSubMeshIndex, chunk.IsSupportChunk, chunk.IsDetachedChunk, chunk.Volume, chunk.RelativeVolume);
            Shape shape = Shapes[chunk.GetComponent<MeshFilter>().sharedMesh];
            told.Say(Listed(shape.Vertices.Select(In)), Listed(shape.Normals.Select(In)), shape.Uv.Length, Listed(shape.Triangles.Select(all => string.Join("-", all.Select(one => one.ToString()).ToArray()))));
            Renderer renderer = chunk.GetComponent<Renderer>();
            told.Say(renderer.enabled, Listed(renderer.sharedMaterials.Select(one => one == null ? "none" : one.name)), (int)renderer.shadowCastingMode, renderer.receiveShadows, renderer.lightmapIndex, renderer.lightmapScaleOffset.x, renderer.lightmapScaleOffset.y, (int)renderer.lightProbeUsage);
            var rig = chunk.GetComponent<Rigidbody>();
            var collider = chunk.GetComponent<Collider>();
            PhysicMaterial material = collider == null ? null : Held<PhysicMaterial>(collider, "material");
            told.Say(rig == null ? "no body" : Answers.Text(rig.isKinematic) + " " + Answers.Text(rig.mass), collider == null ? "no collider" : collider.GetType().Name + " " + Answers.Text(collider.isTrigger), material == null ? "none" : material.name);
            told.Say(Listed(chunk.ListAdjacentChunks.Select(one => own.ListFracturedChunks.IndexOf(one.chunk) + ":" + Answers.Text(one.fArea))), chunk.RandomMaterialColor.r, chunk.RandomMaterialColor.g, chunk.RandomMaterialColor.b);
        }
    }

    static void Halve()
    {
        Begin();
        GoOn();
        MeshDataConnectivity.s_CurrentSharedFaceHash = 0;
        GameObject solid = Solid("solid");
        FracturedObject own = Whole(solid);
        if (Dice.Chance()) own.SourceObject = null;
        if (Dice.Chance()) On<FracturedChunk>(solid).SplitSubMeshIndex = Dice.Roll(2) - 1;
        if (Dice.Chance()) On<MeshRenderer>(own.gameObject).sharedMaterials = solid.GetComponent<Renderer>().sharedMaterials.Take(1).ToArray();
        GameObject plane = Objects.New("plane");
        Objects.Stand(plane, solid.transform.position + Corner(), Dice.Roll(360), Vector3.one);
        var options = new Fracturer.SplitOptions { bVerticesAreLocal = Dice.Chance() };
        bool isSplit = Fracturer.SplitMeshUsingPlane(solid, own, options, plane.transform, out List<GameObject> positive, out List<GameObject> negative);
        told.Say(isSplit, positive.Count, negative.Count, own.DecomposeRadius);
        TellTheMade(own);
    }
}
