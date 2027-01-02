using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using UltimateFracturing;
using UnityEngine;
using UnityEngine.Rendering;

/// Objects that are broken into chunks: what holds them together, what breaks them off and what they tell.
static partial class Fractures
{
    static readonly Dictionary<object, Dictionary<string, object>> Values = new Dictionary<object, Dictionary<string, object>>();
    static readonly List<GameObject> Prefabs = new List<GameObject>();
    static Collider met;
    static bool isMet;

    static T Held<T>(object own, string what, T otherwise = default(T)) =>
        Values.TryGetValue(own, out Dictionary<string, object> known) && known.TryGetValue(what, out object value) ? (T)value : otherwise;

    static void Hold(object own, string what, object value)
    {
        if (!Values.TryGetValue(own, out Dictionary<string, object> known)) known = Values[own] = new Dictionary<string, object>();
        known[what] = value;
    }

    static bool get_enabled(Renderer own) => Held(own, "enabled", true);
    static void set_enabled(Renderer own, bool on) => Hold(own, "enabled", on);
    static bool get_isVisible(Renderer own) => Held(own, "visible", false);
    static bool get_enabled(Collider own) => Held(own, "enabled", true);
    static void set_enabled(Collider own, bool on) => Hold(own, "enabled", on);
    static bool get_isTrigger(Collider own) => Held(own, "trigger", false);
    static void set_isTrigger(Collider own, bool on) => Hold(own, "trigger", on);
    static void set_material(Collider own, PhysicMaterial material) => Hold(own, "material", material);
    static Rigidbody get_attachedRigidbody(Collider own) => own.gameObject.GetComponent<Rigidbody>();
    static bool get_isKinematic(Rigidbody own) => Held(own, "kinematic", false);
    static void set_isKinematic(Rigidbody own, bool on) => Hold(own, "kinematic", on);
    static float get_mass(Rigidbody own) => Held(own, "mass", 1f);
    static void set_mass(Rigidbody own, float mass) => Hold(own, "mass", mass);
    static Vector3 get_velocity(Rigidbody own) => Held(own, "velocity", Vector3.zero);
    static void AddExplosionForce(Rigidbody own, float force, Vector3 at, float radius, float upwards) => told.Say("force", own.name, force, In(at), radius, upwards);
    static void PlayClipAtPoint(AudioClip clip, Vector3 at) => told.Say("sound", clip.name, In(at));
    static float get_length(AudioClip own) => Held(own, "length", 0f);
    static void SendMessage(GameObject own, string message) => told.Say("message", own.name, message);

    static void SendMessage(GameObject own, string message, object with)
    {
        var info = (FracturedChunk.CollisionInfo)with;
        told.Say("message", own.name, message, info.chunk.name, info.bIsMain, info.bCancelCollisionEvent, In(info.collisionPoint));
        info.bCancelCollisionEvent = Dice.Chance(4);
    }

    static bool Raycast(Vector3 from, Vector3 way, out RaycastHit hit)
    {
        object found = new RaycastHit();
        Answers.Set(found, "m_Collider", met);
        hit = (RaycastHit)found;
        return isMet;
    }

    delegate void Pushes(Rigidbody own, float force, Vector3 at, float radius, float upwards);
    delegate bool Meets(Vector3 from, Vector3 way, out RaycastHit hit);

    static IEnumerable<Action> StandIn()
    {
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, bool>(get_enabled).Method);
        yield return Engine.Instead(typeof(Renderer), new Action<Renderer, bool>(set_enabled).Method);
        yield return Engine.Instead(typeof(Renderer), new Func<Renderer, bool>(get_isVisible).Method);
        yield return Engine.Instead(typeof(Collider), new Func<Collider, bool>(get_enabled).Method);
        yield return Engine.Instead(typeof(Collider), new Action<Collider, bool>(set_enabled).Method);
        yield return Engine.Instead(typeof(Collider), new Func<Collider, bool>(get_isTrigger).Method);
        yield return Engine.Instead(typeof(Collider), new Action<Collider, bool>(set_isTrigger).Method);
        yield return Engine.Instead(typeof(Collider), new Action<Collider, PhysicMaterial>(set_material).Method);
        yield return Engine.Instead(typeof(Collider), new Func<Collider, Rigidbody>(get_attachedRigidbody).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Func<Rigidbody, bool>(get_isKinematic).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Action<Rigidbody, bool>(set_isKinematic).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Func<Rigidbody, float>(get_mass).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Action<Rigidbody, float>(set_mass).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Func<Rigidbody, Vector3>(get_velocity).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Pushes(AddExplosionForce).Method);
        yield return Engine.Instead(typeof(AudioSource), new Action<AudioClip, Vector3>(PlayClipAtPoint).Method);
        yield return Engine.Instead(typeof(AudioClip), new Func<AudioClip, float>(get_length).Method);
        yield return Engine.Instead(typeof(GameObject), new Action<GameObject, string>(SendMessage).Method);
        yield return Engine.Instead(typeof(GameObject), new Action<GameObject, string, object>(SendMessage).Method);
        yield return Engine.Instead(typeof(Physics), new Meets(Raycast).Method);
        yield return Engine.Instead(typeof(Shader), new Func<string, Shader>(Find).Method);
        yield return Engine.Instead(typeof(Material), new Action<Material, Shader>(Internal_CreateWithShader).Method);
    }

    static void RecordChunks(Answers answers)
    {
        Action[] undo = StandIn().ToArray();
        Action<GameObject> cloned = Objects.Cloned;
        Objects.Cloned = made => Prefabs.Add(made);
        answers.Row("FracturedObject", 400, _ => Break());
        answers.Row("FracturedChunk", 400, _ => Hit());
        answers.Row("CheckDynamicCollision", 200, _ => Fall());
        answers.Row("ExplosionSource", 200, _ => Blast());
        Objects.Cloned = cloned;
        RecordTheMade(answers);
        Objects.Cloned = made => Prefabs.Add(made);
        RecordTheSamples(answers);
        Objects.Cloned = cloned;
        foreach (Action one in undo) one();
    }

    static void Begin()
    {
        Levels.Start();
        Shapes.Clear();
        Filled.Clear();
        Painted.Clear();
        Values.Clear();
        Prefabs.Clear();
    }

    static FracturedObject.PrefabInfo[] SomePrefabs(string name) => Dice.Some(0, 2, i =>
    {
        GameObject on = Objects.New(name + i);
        return new FracturedObject.PrefabInfo { GameObject = on, MinLifeTime = Dice.Of(0f, Share(4f)), MaxLifeTime = Dice.Of(0f, 3f) };
    });

    static AudioClip Clip(string name)
    {
        AudioClip clip = Objects.Bare<AudioClip>(name);
        Hold(clip, "length", 0.25f + Share(16f));
        return clip;
    }

    static AudioClip MaybeAClip(string name) => Dice.Chance() ? Clip(name) : null;

    static GameObject MaybeAListener(string name) => Dice.Chance(3) ? Objects.New(name) : null;

    static FracturedObject Broken()
    {
        var own = Objects.New<FracturedObject>("broken");
        Objects.Stand(own.gameObject, Grid(5), 0f, Vector3.one);
        own.StartStatic = Dice.Chance(4);
        own.GenerateChunkConnectionInfo = !Dice.Chance(6);
        own.ChunkConnectionMinArea = Dice.Of(0f, 0.25f);
        own.ChunkConnectionStrength = Share(16f);
        own.ChunkHorizontalRadiusSupportStrength = Dice.Of(float.PositiveInfinity, 1.5f);
        own.SupportChunksAreIndestructible = !Dice.Chance(4);
        own.EventDetachMinMass = Share(16f);
        own.EventDetachMinVelocity = Share(8f);
        own.EventDetachExitForce = Share(3f);
        own.EventDetachUpwardsModifier = Share(4f);
        own.EventDetachSound = MaybeAClip("detaches");
        own.EventDetachPrefabsArray = SomePrefabs("detaches");
        own.EventDetachCollisionCallGameObject = MaybeAListener("hears of hits");
        own.EventDetachCollisionCallMethod = "OnHit";
        own.EventDetachedMinLifeTime = Share(8f);
        own.EventDetachedMaxLifeTime = 1f + Share(8f);
        own.EventDetachedOffscreenLifeTime = Dice.Of(float.PositiveInfinity, 0.5f);
        own.EventDetachedMinMass = Share(16f);
        own.EventDetachedMinVelocity = Share(8f);
        own.EventDetachedMaxSounds = Dice.Roll(3);
        own.EventDetachedSoundArray = Dice.Some(0, 2, i => Clip("free " + i));
        own.EventDetachedMaxPrefabs = Dice.Roll(3);
        own.EventDetachedPrefabsArray = SomePrefabs("free");
        own.EventDetachedCollisionCallGameObject = MaybeAListener("hears of the free");
        own.EventDetachedCollisionCallMethod = "OnFree";
        own.EventExplosionSound = MaybeAClip("explodes");
        own.EventExplosionPrefabsInstanceCount = Dice.Roll(4);
        own.EventExplosionPrefabsArray = SomePrefabs("explodes");
        own.EventImpactSound = MaybeAClip("impact");
        own.EventImpactPrefabsArray = SomePrefabs("impact");
        own.EventDetachedAnyCallGameObject = MaybeAListener("hears of any");
        own.EventDetachedAnyCallMethod = "OnAny";
        int count = 2 + Dice.Roll(6);
        for (int i = 0; i < count; i++) AddAChunk(own, i);
        for (int i = 0; i < count * 2; i++)
        {
            int one = Dice.Roll(count), other = Dice.Roll(count);
            float area = Share(16f);
            if (one != other) own.ListFracturedChunks[one].ConnectTo(own.ListFracturedChunks[other], area);
        }
        foreach (FracturedChunk chunk in own.ListFracturedChunks) Objects.Send(chunk, "Awake");
        if (Dice.Chance())
        {
            own.SingleMeshObject = Objects.New("whole");
            On<MeshRenderer>(own.SingleMeshObject);
        }
        return own;
    }

    static void AddAChunk(FracturedObject own, int number)
    {
        GameObject on = Objects.In(own.gameObject, "chunk" + number);
        var chunk = On<FracturedChunk>(on);
        On<MeshRenderer>(on);
        Hold(On<BoxCollider>(on), "trigger", true);
        var rig = On<Rigidbody>(on);
        Hold(rig, "kinematic", true);
        Hold(rig, "velocity", Dice.Chance() ? Spot() : Vector3.zero);
        chunk.transform.localPosition = Grid(5);
        chunk.OnCreateFromFracturedObject(own, Dice.Roll(3) - 1);
        chunk.IsSupportChunk = Dice.Chance(4);
        chunk.DontDeleteAfterBroken = Dice.Chance(4);
        own.ListFracturedChunks.Add(chunk);
        told.Say(chunk.SplitSubMeshIndex, chunk.RandomMaterialColor.r, chunk.RandomMaterialColor.g, chunk.RandomMaterialColor.b, chunk.RandomMaterialColor.a);
    }

    static void Tell(FracturedObject own)
    {
        foreach (GameObject made in Prefabs)
        {
            DieTimer timer = made.GetComponent<DieTimer>();
            told.Say("made", made.name, In(made.transform.position), timer == null ? "stays" : (object)timer.SecondsToDie);
        }
        Prefabs.Clear();
        told.Say(own.IsUsingSingleMeshObjectDraw, own.HasDetachedChunks(), own.SingleMeshObject != null && own.SingleMeshObject.GetComponent<Renderer>().enabled, own.ListFracturedChunks.Count);
        foreach (FracturedChunk chunk in own.ListFracturedChunks)
        {
            if (chunk == null)
            {
                told.Say("gone");
                continue;
            }
            var rig = chunk.GetComponent<Rigidbody>();
            var collider = chunk.GetComponent<Collider>();
            told.Say(chunk.transform.parent != null, In(chunk.transform.localPosition), chunk.IsDetachedChunk, chunk.IsNonSupportedChunk, chunk.Visited, rig.isKinematic,
                collider.isTrigger, collider.enabled, chunk.GetComponent<Renderer>().enabled, Listed(chunk.ListAdjacentChunks.Select(one => own.ListFracturedChunks.IndexOf(one.chunk) + ":" + Answers.Text(one.fArea))),
                Listed(chunk.GetComponents<DieTimer>().Select(timer => Answers.Text(timer.SecondsToDie))));
        }
    }

    static FracturedChunk OneOf(FracturedObject own)
    {
        FracturedChunk[] left = own.ListFracturedChunks.Where(chunk => chunk != null).ToArray();
        return left.Length == 0 ? null : left[Dice.Roll(left.Length)];
    }

    static Shader Find(string name)
    {
        told.Say("finds", name);
        return Objects.Bare<Shader>(name);
    }

    static void Internal_CreateWithShader(Material made, Shader shader)
    {
        Objects.Alive(made, "material");
        Hold(made, "shader", shader.name);
    }

    static void TellTheDefaults()
    {
        var own = Objects.New<FracturedObject>("new");
        told.Say(own.GenerateIslands, own.GenerateChunkConnectionInfo, own.StartStatic, own.ChunkConnectionMinArea, own.ChunkConnectionStrength, own.ChunkHorizontalRadiusSupportStrength,
            own.SupportChunksAreIndestructible, own.ChunkIslandConnectionMaxDistance, own.TotalMass, own.MinColliderVolumeForBox, own.CapPrecisionFix, own.InvertCapNormals, (int)own.FracturePattern);
        told.Say(own.VoronoiVolumeOptimization, own.VoronoiProximityOptimization, own.VoronoiMultithreading, own.VoronoiCellsXCount, own.VoronoiCellsYCount, own.VoronoiCellsZCount,
            own.VoronoiCellsXSizeVariation, own.VoronoiCellsYSizeVariation, own.VoronoiCellsZSizeVariation, own.GenerateNumChunks, own.SplitsWorldSpace, own.SplitRegularly);
        told.Say(own.SplitXProbability, own.SplitYProbability, own.SplitZProbability, own.SplitSizeVariation, own.SplitXVariation, own.SplitYVariation, own.SplitZVariation, own.SplitMappingTileU, own.SplitMappingTileV);
        told.Say(own.RandomSeed, own.AlwaysComputeColliders, own.IntegrateWithConcaveCollider, (int)own.ConcaveColliderAlgorithm, own.ConcaveColliderMaxHulls, own.ConcaveColliderMaxHullVertices, own.ConcaveColliderLegacySteps, own.DecomposeRadius);
        told.Say(own.EventDetachMinMass, own.EventDetachMinVelocity, own.EventDetachExitForce, own.EventDetachUpwardsModifier, own.EventDetachedMinLifeTime, own.EventDetachedMaxLifeTime, own.EventDetachedOffscreenLifeTime,
            own.EventDetachedMinMass, own.EventDetachedMinVelocity, own.EventDetachedMaxSounds, own.EventDetachedMaxPrefabs, own.EventExplosionPrefabsInstanceCount);
        Func<Color, string> hue = color => string.Join(",", new[] { color.r, color.g, color.b, color.a }.Select(part => Answers.Text(part)).ToArray());
        told.Say(hue(FracturedObject.GizmoColorSupport), hue(FracturedObject.GizmoColorNonSupport));
        told.Say(Held(own.GizmosMaterial, "shader", ""), Held(own.GizmosMaterial, "shader", ""));
        own.GizmosMaterial = null;
        told.Say(own.GizmosMaterial != null);
        var prefab = new FracturedObject.PrefabInfo();
        told.Say(prefab.MinLifeTime, prefab.MaxLifeTime);
    }

    static void Break()
    {
        Begin();
        if (Dice.Chance(20)) TellTheDefaults();
        FracturedObject own = Broken();
        Objects.Send(own, "Start");
        Tell(own);
        for (int i = 0; i < 8; i++)
        {
            int action = Dice.Roll(16);
            Vector3 at = Grid(5);
            float force = Share(3f), radius = Share(4f);
            FracturedChunk chunk = OneOf(own);
            bool first = Dice.Chance(), second = Dice.Chance();
            told.Say(action);
            switch (action)
            {
                case 0: own.Explode(at, force); break;
                case 1: own.Explode(at, force, radius, first, second, Dice.Chance(), Dice.Chance()); break;
                case 2: own.CollapseChunks(); break;
                case 3: own.ExplodeChunks(force, at, radius); break;
                case 4: told.Say(own.ResetChunks()); break;
                case 5: own.NotifyDetachChunkCollision(at, first); break;
                case 6: if (chunk != null) own.NotifyFreeChunkCollision(new FracturedChunk.CollisionInfo(chunk, at, first)); break;
                case 7: own.NotifyImpact(at); break;
                case 8: own.MarkNonSupportedChunks(); break;
                case 9: own.CheckDetachNonSupportedChunks(first); break;
                case 10: own.SetSingleMeshVisibility(first); break;
                case 11: if (own.ListFracturedChunks.Count(one => one != null) > 1) UnityEngine.Object.DestroyImmediate(chunk.gameObject); break;
                case 12: if (first && second) own.DeleteChunks(); break;
                case 13: own.OnCreateFracturedObject(); break;
                case 14: told.Say(Listed(own.GetDestructibleChunksInRadius(at, radius, first).Select(one => one.name))); break;
                default: Pass(own, "Update"); break;
            }
            Tell(own);
        }
    }

    static void Pass(MonoBehaviour own, string message)
    {
        float seconds = Dice.Of(1 / 64f, 0.25f);
        Objects.BeginAFrame(seconds, seconds);
        Objects.Send(own, message);
        Objects.EndAFrame();
    }

    static Collider Other(FracturedObject own)
    {
        GameObject on = Objects.New("other");
        on.transform.position = Grid(5);
        if (!Dice.Chance(4))
        {
            var rig = On<Rigidbody>(on);
            Hold(rig, "kinematic", Dice.Chance(3));
            Hold(rig, "mass", Share(8f));
            Hold(rig, "velocity", Spot());
        }
        if (Dice.Chance(3))
        {
            var chunk = On<FracturedChunk>(on);
            chunk.IsDetachedChunk = Dice.Chance();
            chunk.FracturedObjectSource = Dice.Chance() ? own : null;
        }
        return (Collider)Objects.Part(on, typeof(BoxCollider));
    }

    static void Quietly(Action act)
    {
        try { act(); }
        catch (TargetInvocationException failed) { if (!(failed.InnerException is NullReferenceException)) throw; }
    }

    static Collision Meeting(Collider other)
    {
        Collision collision = Touches.With(other, other.GetComponent<Rigidbody>(), Grid(5));
        if (Dice.Chance(6)) Answers.Set(collision, "m_Contacts", new ContactPoint[0]);
        Answers.Set(collision, "m_RelativeVelocity", Spot());
        return collision;
    }

    static void Hit()
    {
        Begin();
        FracturedObject own = Broken();
        Objects.Send(own, "Start");
        own.DecomposeRadius = 1f + Share(4f);
        for (int i = 0; i < 8; i++)
        {
            int action = Dice.Roll(9);
            FracturedChunk chunk = OneOf(own), next = OneOf(own);
            if (chunk == null) break;
            told.Say(action, chunk.name);
            switch (action)
            {
                case 0: Quietly(() => Answers.Call(chunk, "OnTriggerEnter", Other(own))); break;
                case 1: chunk.Impact(Grid(5), Share(3f), Share(4f), Dice.Chance()); break;
                case 2: if (next != chunk) chunk.ConnectTo(next, Share(16f)); break;
                case 3: chunk.DisconnectFrom(next); break;
                case 4:
                    chunk.PreviewDecompositionValue = Share(16f);
                    chunk.UpdatePreviewDecompositionPosition();
                    break;
                case 5: chunk.ResetChunk(own); break;
                case 6:
                    Hold(chunk.GetComponent<Renderer>(), "visible", Dice.Chance(4));
                    Pass(chunk, "Update");
                    break;
                case 7:
                    isMet = Dice.Chance();
                    GameObject below = Objects.In(chunk.gameObject, "below");
                    met = Dice.Chance() ? chunk.GetComponent<Collider>() : On<BoxCollider>(below);
                    if (Dice.Chance(3)) met = Other(own);
                    FracturedChunk found = FracturedChunk.ChunkRaycast(Vector3.zero, Vector3.one, out RaycastHit _);
                    told.Say(found == null ? "nothing" : found.name);
                    UnityEngine.Object.DestroyImmediate(below);
                    break;
                default: Quietly(() => Answers.Call(chunk, "OnCollisionEnter", Meeting(Other(own)))); break;
            }
            told.Say(chunk != null && next != null && chunk.IsConnectedTo(next), chunk != null && chunk.IsDestructibleChunk());
            Tell(own);
        }
    }

    static void Fall()
    {
        Begin();
        FracturedObject own = Broken();
        GameObject on = own.gameObject;
        if (Dice.Chance()) Hold(On<BoxCollider>(on), "enabled", Dice.Chance());
        if (!Dice.Chance(3)) Hold(On<Rigidbody>(on), "kinematic", Dice.Chance(3));
        foreach (FracturedChunk chunk in own.ListFracturedChunks)
            if (Dice.Chance(3)) Hold(On<MeshCollider>(Objects.In(chunk.gameObject, "hull")), "trigger", true);
        Objects.Send(own, "Start");
        told.Say(on.GetComponent<CheckDynamicCollision>() != null);
        CheckDynamicCollision check = on.GetComponent<CheckDynamicCollision>() ?? On<CheckDynamicCollision>(on);
        Objects.Send(check, "Start");
        TellTheColliders(own);
        for (int i = 0; i < 3 && on.GetComponent<Collider>() != null; i++)
        {
            Collision collision = Meeting(Other(own));
            Answers.Call(check, "OnCollisionEnter", collision);
            Tell(own);
            TellTheColliders(own);
        }
    }

    static void TellTheColliders(FracturedObject own)
    {
        var collider = own.GetComponent<Collider>();
        var rig = own.GetComponent<Rigidbody>();
        told.Say(collider != null && collider.enabled, rig != null && rig.isKinematic);
        foreach (FracturedChunk chunk in own.ListFracturedChunks)
            told.Say(Listed(chunk.GetComponentsInChildren<Collider>().Select(one => Answers.Text(one.enabled) + ":" + Answers.Text(one.isTrigger))));
    }

    static void Blast()
    {
        Begin();
        FracturedObject own = Broken();
        var source = Objects.New<ExplosionSource>("source");
        told.Say(source.InfluenceRadius, source.Force, source.CheckStructureIntegrity, source.MoveManually, source.MoveDuration);
        source.transform.position = Grid(5);
        source.InfluenceRadius = Share(4f);
        source.Force = Share(3f);
        source.CheckStructureIntegrity = Dice.Chance();
        source.MoveManually = Dice.Chance(3);
        source.PosStart = Grid(5);
        source.PosEnd = Grid(5);
        source.MoveDuration = 0.5f + Share(16f);
        Pass(source, "Start");
        for (int i = 0; i < 4; i++)
        {
            Pass(source, "Update");
            told.Say(In(source.transform.position));
            Tell(own);
        }
    }
}
