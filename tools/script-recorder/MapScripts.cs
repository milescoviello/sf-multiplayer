using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;

/// The small scripts of maps, each on an object `own` of a map, with an `other` one that is off and a `clock` whose
/// `TimeEvent`s call them.
static partial class MapScripts
{
    static readonly List<MonoBehaviour> Scripts = new List<MonoBehaviour>();
    static readonly List<GameObject> Made = new List<GameObject>();
    static Answers told;
    static GameObject map, own, other, clock;
    public static Vector3 constantForce;
    static bool isHost, areSnakes;
    static Action before, after, whenGone;
    static float framesPerSecond;

    delegate void Give(IntPtr own, IntPtr value);
    delegate void Spawn(MultiplayerManager on, GameObject thing, Vector3 at, float turned, bool isShared);
    delegate void SpawnTurned(MultiplayerManager on, GameObject thing, Vector3 at, Vector3 turned, bool isShared);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("ConstantForce::INTERNAL_get_force", new Give((own, value) => Objects.Write(value, constantForce)));
        Engine.On("ConstantForce::INTERNAL_set_force", new Give((own, value) => constantForce = Objects.Read(value)));
        Engine.Instead(typeof(MultiplayerManager), new Spawn(SpawnObject).Method);
        Engine.Instead(typeof(MultiplayerManager), new SpawnTurned(SpawnObject).Method);
        Action hostsAgain = Engine.Instead(typeof(MultiplayerManager), new Func<bool>(get_IsServer).Method);
        Objects.Cloned = Made.Add;
        Objects.TurnsAreReal = true;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) => { if (force.x != 0f || force.y != 0f || force.z != 0f) Moving.TellAPush(force + Vector3.zero, mode); };
        Row<MoveObject>(100, script => script.speed = Share(7f) - 3f);
        Row<RandomVariation>(200, script =>
        {
            script.scaleRange = Share(20f);
            script.positionRange = Share(5f);
            script.rotationRange = Dice.Roll(200);
        });
        Row<RandomScale>(100, script =>
        {
            script.min = Share(20f);
            script.max = script.min + Share(9f);
            script.curve = Moving.Curve();
        });
        Row<ShrinkOverTime>(60, script => script.secondsToShrink = (1 + Dice.Roll(9)) / 7f);
        Row<RemoveAfterSeconds>(60, script => script.time = Share(9f));
        Row<RemoveOffScreen>(100, script => { });
        Row<IgnorePlayerWhenOffScreen>(100, script => own.layer = Dice.Roll(32));
        Row<EnableAfterFrame>(20, script => script.obj = other);
        Row<EnableObject>(60, script =>
        {
            script.delay = Share(9f);
            script.go = other;
        });
        Row<TimeEvent>(200, script =>
        {
            Time(script);
            var spawner = Add<SpawnObject>(own);
            spawner.obj = Thing(0);
            script.timeEvent.AddListener(spawner.GO);
            Calls(script.Go, script.Stop, script.StopAndHide);
        });
        Row<SpawnObject>(100, script =>
        {
            script.obj = Thing(0);
            script.canOnlyBeCalledOnce = Dice.Chance();
            script.identityRotation = Dice.Chance();
            Calls(script.GO);
        });
        Row<SpawnObjectAfterDelay>(200, script =>
        {
            script.objectToSpawn = Thing(0);
            script.secondsBeforeSpawn = Share(9f);
            script.removeSelf = Dice.Chance();
            script.dontStartCounting = Dice.Chance();
            if (Dice.Chance(3)) script.specificSpawnRotation = new Vector3(Dice.Roll(3), Dice.Roll(3), Dice.Roll(3)) * 180f;
            script.identitySpawnRotation = script.specificSpawnRotation == Vector3.zero && Dice.Chance(3);
            Calls(script.StartCounting, script.Spawn);
        });
        Row<ObjectSpawner>(100, script =>
        {
            script.objectToSpawn = Thing(Dice.Roll(3));
            script.startDelay = Share(9f);
            script.rate = Share(20f);
            script.addedRandom = Share(9f);
            script.allowedSpawns = Dice.Of(9999, 2);
            Answers.Set(script, "m_SyncPosition", Dice.Chance());
        });
        Row<SpawnObjectInRandomRange>(100, script =>
        {
            script.obj = Thing(Dice.Roll(3));
            script.spawn = At();
            script.randomSpawn = At();
            script.cd = Share(20f);
            script.aditionalRandomCd = Share(9f);
            script.randomX = Dice.Chance();
            script.useThisTransformsPosition = Dice.Chance();
            script.removeItemOnOutOfScreen = Dice.Chance();
            script.alwaysGo = Dice.Chance();
            Answers.Set(script, "m_SyncPosition", Dice.Chance());
        });
        Row<Spin>(200, script =>
        {
            script.spinVector = new Vector3(Dice.Roll(900) - 450, Dice.Of(0, 0, 50), Dice.Of(0, 0, -70));
            script.startCurve = Moving.Curve();
            script.secondsToStart = Dice.Of(0f, Share(9f));
            script.secondsBeforeStarting = Dice.Of(0f, Share(20f));
        });
        Row<HelpUp>(50, script =>
        {
            Objects.Part(own, typeof(Rigidbody));
            Objects.Part(own, typeof(ConstantForce));
            constantForce = new Vector3(0f, Share(0.07f), 0f);
        });
        Row<SnakeSpawner>(100, script => Answers.Set(script, "Spawns", Dice.Some(0, 3, _ => new SnakeSpawner.Spawn
        {
            Snake = Thing(Dice.Roll(3)),
            Rot = new Vector3(Dice.Roll(360), Dice.Of(0f, 180f), 0f),
            Pos = At(),
        }).ToList()));
        Row<AddForce>(50, script =>
        {
            script.force = (1 + Dice.Roll(90)) / 7f;
            Objects.Part(own, typeof(Rigidbody));
        });
        Row<AddForceToAllRigidbodyChildren>(50, script =>
        {
            script.force = (1 + Dice.Roll(90)) / 7f;
            script.selfForward = Dice.Chance();
            Objects.Part(own, typeof(Rigidbody));
            for (int i = 0; i < 2; i++)
            {
                GameObject below = Objects.In<Rigidbody>(own, "below" + i).gameObject;
                Objects.Stand(below, Vector3.zero, Dice.Roll(360), Vector3.one);
            }
        });
        RecordPlatforms();
        RecordSmallScripts();
        Moving.Pushed = pushed;
        Objects.TurnsAreReal = false;
        Objects.Cloned = made => { };
        hostsAgain();
    }

    static void Row<T>(int steps, Action<T> set) where T : MonoBehaviour => told.Row("Map." + typeof(T).Name, steps, _ => Play(set));

    static void Play<T>(Action<T> set) where T : MonoBehaviour
    {
        Levels.Start();
        Steam.Tell = text => { };
        Scripts.Clear();
        constantForce = Vector3.zero;
        areSnakes = typeof(T) == typeof(SnakeSpawner);
        before = after = whenGone = () => { };
        framesPerSecond = 60f;
        map = Objects.New("map");
        Objects.Stand(map, At(), 0f, Vector3.one);
        own = Objects.In(map, "own");
        Vector3 scale = new Vector3(1f, (1 + Dice.Roll(9)) / 7f, (1 + Dice.Roll(9)) / 3f);
        Objects.Stand(own, At() * Dice.Of(1, 1, 5), Dice.Of(0f, 0f, Dice.Roll(2880) / 4f - 360f), scale);
        other = Objects.In(map, "other");
        clock = Objects.In(map, "clock");
        other.SetActive(false);
        Objects.New<MultiplayerManager>("network");
        T script = Add<T>(own);
        set(script);
        GameManager.inFight = Dice.Chance();
        GameManager.stillInMenu = Dice.Chance(4);
        bool isOnline = Dice.Chance(3);
        isHost = Dice.Chance();
        Options.Network(isOnline, isHost, isPublic: false);
        foreach (MonoBehaviour one in Scripts)
        {
            Objects.Send(one, "Awake");
            Objects.Send(one, "OnEnable");
        }
        foreach (MonoBehaviour one in Scripts) Objects.Send(one, "Start");
        Tell();
        for (int i = 0; i < 40; i++)
        {
            float seconds = (1 + Dice.Roll(6)) / framesPerSecond;
            Objects.BeginAFrame(seconds, seconds);
            Sounds.Speed = new Vector3(0f, Dice.Roll(9) - 4, 0f);
            before();
            SendToAll("FixedUpdate");
            SendToAll("Update");
            Objects.GoOnWithTheRoutines();
            SendToAll("LateUpdate");
            Objects.EndAFrame();
            Tell();
        }
    }

    static void SendToAll(string message)
    {
        foreach (MonoBehaviour one in Scripts.Where(one => one != null && one.isActiveAndEnabled && one.enabled).ToArray()) Objects.Send(one, message);
    }

    static T Add<T>(GameObject on) where T : MonoBehaviour
    {
        var script = (T)Objects.Part(on, typeof(T));
        Scripts.Add(script);
        return script;
    }

    static void Calls(params UnityAction[] all)
    {
        foreach (UnityAction one in all)
        {
            var timer = Add<TimeEvent>(clock);
            Time(timer);
            timer.timeEvent.AddListener(one);
        }
    }

    static void Time(TimeEvent script)
    {
        script.timeEvent = new UnityEvent();
        script.time = Share(20f);
        script.repeat = Dice.Chance();
        script.disableAfter = Dice.Of(float.PositiveInfinity, Share(9f));
        script.canOnlyBeCalledOnce = Dice.Chance();
    }

    static float Share(float parts) => Dice.Roll(9) / parts;

    static Vector3 At() => new Vector3(0f, (Dice.Roll(17) - 8) / 3f, (Dice.Roll(17) - 8) / 1.7f);

    static GameObject Thing(int number) => Objects.New("thing" + number);

    public static string In(Vector3 value) => string.Join(",", new[] { value.x, value.y, value.z }.Select(Word).ToArray());

    static string In(Quaternion value) => string.Join(",", new[] { value.x, value.y, value.z, value.w }.Select(Word).ToArray());

    static string Word(float value) => BitConverter.ToUInt32(BitConverter.GetBytes(value + 0f), 0).ToString("x8");

    static bool get_IsServer() => isHost;

    static void SpawnObject(MultiplayerManager on, GameObject thing, Vector3 at, float turned, bool isShared) =>
        told.Say("spawns", thing, In(at), In(new Vector3(turned, 0f, 0f)), isShared);

    static void SpawnObject(MultiplayerManager on, GameObject thing, Vector3 at, Vector3 turned, bool isShared) =>
        told.Say("spawns", thing, In(at), In(turned), isShared);

    static void Tell()
    {
        foreach (GameObject made in Made)
        {
            if (areSnakes) made.transform.rotation = made.transform.rotation;
            told.Say("makes", made, In(made.transform.position), In(made.transform.rotation));
        }
        Made.Clear();
        if (own == null)
        {
            told.Say("gone", other.activeSelf);
            whenGone();
            return;
        }
        Transform at = own.transform;
        told.Say(In(at.position), In(at.localRotation), In(at.localScale), own.activeSelf, own.layer, other.activeSelf, constantForce.y);
        after();
    }
}
