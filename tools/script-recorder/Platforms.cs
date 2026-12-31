using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// What a map keeps in step with the host: platforms that fade, pillars, what moves along a path, the choice of objects;
/// and the lava that starts and stops.
static partial class MapScripts
{
    static readonly Dictionary<object, bool> Switched = new Dictionary<object, bool>();

    public static bool IsOn(object own) => !Switched.TryGetValue(own, out bool on) || on;
    const float FramesThatAddUpExactly = 64f;
    static float offset;

    delegate void Switch(IntPtr own, byte on);
    delegate void AskOffset(IntPtr own, int name, IntPtr offset);

    public static void Begin()
    {
        Engine.On("Collider::set_enabled", new Switch((own, on) => Switched[Engine.At(own)] = on != 0));
        Engine.On("ConstantForce::INTERNAL_get_force", new Give((own, value) => Objects.Write(value, constantForce)));
        Engine.On("ConstantForce::INTERNAL_set_force", new Give((own, value) => constantForce = Objects.Read(value)));
    }

    static void RecordPlatforms()
    {
        Engine.On("ParticleSystem/EmissionModule::SetEnabled", new Switch((own, on) => Switched[Engine.At(own)] = on != 0));
        Engine.On("Renderer::get_material", new Take(own => Engine.Address(Menus.Drawn[Engine.At(own)])));
        Engine.On("Material::INTERNAL_CALL_GetTextureScaleAndOffsetImpl", new AskOffset((own, name, value) => Objects.Write(new IntPtr(value.ToInt64() + 8), new Vector2(offset, 0f))));
        Engine.On("Material::INTERNAL_CALL_SetTextureOffsetImpl", new AskOffset((own, name, value) => offset = Objects.Read(value, 2).x));
        Engine.Instead(typeof(GhostPlatformSound), new Action<GhostPlatformSound>(PlaySound).Method);
        Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager, MapInfoSyncableBase>(SyncMapData).Method);
        Row<GhostPlatform>(200, Haunt);
        Row<PillarHandler>(100, script =>
        {
            script.value = Share(3f);
            script.valueCap = Dice.Of(0f, -Share(4f));
            script.isBeingStoodOn = Dice.Chance();
            script.multiplier = Share(3f);
            KeepInStep(script, () => BitConverter.GetBytes(Share(3f) - 1f));
        });
        Row<MoveAlongPathUsingForce>(200, script =>
        {
            script.canPlay = Dice.Chance();
            script.auto = !Dice.Chance(3);
            script.forceAmount = Dice.Roll(90) / 0.7f;
            script.changeDirectionDelay = Share(9f);
            script.speedUpTime = (1 + Dice.Roll(9)) / 7f;
            script.startCounter = Dice.Of(0f, Share(9f));
            script.targets = new Transform[0];
            script.positions = Dice.Some(2, 4, _ => At() * Dice.Of(0.1f, 1f));
            script.forceMultipliers = Dice.Chance() ? Dice.Some(4, 4, _ => Share(4f)) : null;
            Objects.Part(own, typeof(Rigidbody));
            KeepInStep(script, () => new[] { (byte)Dice.Roll(script.positions.Length) });
            Action hearTheHost = before, tellTheData = after;
            before = () =>
            {
                hearTheHost();
                if (Dice.Chance(8)) script.SetNewPositionIndex((byte)Dice.Roll(script.positions.Length));
            };
            after = () =>
            {
                tellTheData();
                told.Say(script.GetCurrentPositionIndexWithLatency(100f));
            };
        });
        Row<EnableObjectsPerPlayer>(60, script =>
        {
            script.objects = Dice.Some(1, 5, at => Objects.In(map, "choice" + at));
            before = () => { if (Dice.Chance(20)) script.RecieveMapInfo(new[] { (byte)Dice.Of(3, 4) }.Concat(Dice.Some(3, 3, _ => (byte)Dice.Roll(script.objects.Length))).ToArray()); };
            after = () => told.Say(script.objects.Select(one => one.activeSelf).ToArray());
        });
        Row<LavaFlow>(60, Flow);
    }

    delegate IntPtr Take(IntPtr own);

    static void PlaySound(GhostPlatformSound on) => told.Say("sounds");

    static void SyncMapData(MultiplayerManager on, MapInfoSyncableBase thing) { }

    static void KeepInStep(MapInfoSyncableBase script, Func<byte[]> draw)
    {
        Answers.Set(typeof(MapInfoSyncableBase), "m_NetworkControl", false);
        before = () => { if (Dice.Chance(8)) script.SetData(draw()); };
        after = () => told.Say(script.GetData());
    }

    static void Haunt(GhostPlatform script)
    {
        framesPerSecond = FramesThatAddUpExactly;
        Switched.Clear();
        Answers.Set(typeof(GhostPlatformSound), "instance", Objects.New<GhostPlatformSound>("sound"));
        script.onTime = Share(9f) - 2f;
        script.offTime = Share(9f) - 2f;
        script.startAfter = Dice.Of(0f, Share(20f));
        script.startOn = Dice.Chance();
        script.offMat = Objects.Bare<Material>("off");
        var box = (BoxCollider)Objects.Part(own, typeof(BoxCollider));
        var renderer = (MeshRenderer)Objects.Part(own, typeof(MeshRenderer));
        Menus.Drawn[renderer] = Objects.Bare<Material>("on");
        var face = Objects.In<SpriteRenderer>(own, "face");
        Menus.Drawn[face] = Objects.Bare<Material>("face");
        var mist = (ParticleSystemRenderer)Objects.Part(Objects.In(own, "mist"), typeof(ParticleSystemRenderer));
        Menus.Drawn[mist] = Objects.Bare<Material>("mist");
        var particles = (ParticleSystem)Objects.Part(mist.gameObject, typeof(ParticleSystem));
        Switched[box] = Switched[particles] = true;
        var animation = Add<CodeStateAnimation>(own);
        animation.animationType = CodeStateAnimation.AnimationType.Scale;
        animation.useX = animation.useY = animation.useZ = true;
        animation.scaleWithTimeScale = true;
        animation.rectScale = false;
        animation.curve = Moving.Curve();
        animation.duration = Share(20f);
        animation.multiplier = 1f;
        animation.curve2 = Moving.Curve();
        animation.duration2 = Share(20f);
        animation.multiplier2 = 1f;
        KeepInStep(script, () => new[] { (byte)Dice.Roll(2) });
        Action tellTheData = after;
        after = () =>
        {
            tellTheData();
            told.Say(Switched[box], Switched[particles], Menus.Drawn[renderer], Menus.Drawn[face], Menus.Drawn[mist]);
        };
    }

    static void Flow(LavaFlow script)
    {
        GameObject roof = Objects.New("roof"), house = Objects.In(roof, "house");
        AudioSource voice = Objects.In<AudioSource>(house, "voice");
        voice.volume = Share(8f);
        map.transform.SetParent(house.transform);
        Menus.Drawn[Objects.Part(own, typeof(MeshRenderer))] = Objects.Bare<Material>("lava");
        offset = 0f;
        script.target = -Share(5f);
        script.alwaysOn = Dice.Chance();
        Func<string, Transform> part = name =>
        {
            Transform one = Objects.In(map, name).transform;
            one.localPosition = Vector3.zero;
            return one;
        };
        script.startCube = part("start");
        script.endCube = part("end");
        script.startPoint = part("source");
        script.damageCube = part("burning");
        script.startPoint.localPosition = At();
        after = () =>
        {
            foreach (Transform cube in new[] { script.startCube, script.endCube, script.damageCube }) told.Say(In(cube.position), In(cube.localScale), cube.gameObject.activeSelf);
            told.Say(offset, voice.volume);
        };
    }
}
