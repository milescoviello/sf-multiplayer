using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using LevelEditor;
using UnityEngine;

/// Two fighters that hurt each other: `HealthHandler`, `BodyPart` and `BlockHandler` with `Controller`, `GrabHandler` and
/// `CharacterInformation`. Weapons, the network and the end of a round only say that they were asked.
static partial class Fighters
{
    const int DeathClips = 4, BlockConnectClips = 3;

    static readonly GameObject[] All = new GameObject[2];
    static readonly bool[] Armed = new bool[2];
    static Answers told;
    static DestructiblePiece piece;
    static float mass;
    static bool isKinematic;
    static Vector3 middle;
    static HoardHandler hoard;
    static readonly HashSet<SteamStatsAndAchievements.EAchievement> Unlocked = new HashSet<SteamStatsAndAchievements.EAchievement>();
    public static Func<Renderer, Bounds> BoundsOf = own => new Bounds(middle, Vector3.one);

    delegate void Share(IntPtr own, float value);
    delegate void Whole(IntPtr own, int value);
    delegate void Turn(IntPtr own, IntPtr turn);
    delegate float AskShare(IntPtr own);
    delegate byte Play(IntPtr own);
    delegate void Tells(NetworkPlayer own, float damage, bool killingBlow, DamageType type, bool playParticles, Vector3 at, Vector3 toward);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("ParticleSystem/MainModule::SetStartSpeedMultiplier", new Share((own, speed) => told.Say("flies at", speed)));
        Engine.On("ParticleSystem::INTERNAL_CALL_Emit", new Whole((own, count) => told.Say("bleeds", count, In(((ParticleSystem)Engine.At(own)).transform.position))));
        Engine.On("Rigidbody::get_mass", new AskShare(own => mass));
        Objects.IsHeld = own => isKinematic;
        Engine.On("Renderer::INTERNAL_get_bounds", new Turn((own, bounds) => Marshal.StructureToPtr(BoundsOf((Renderer)Engine.At(own)), bounds, false)));
        Engine.Instead(typeof(Fighting), new Action<Fighting, bool>(DropWeapon).Method);
        Engine.Instead(typeof(NetworkPlayer), new Tells(UnitWasDamaged).Method);
        Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, byte, Vector3, ForceMode>(SendAddedForce).Method);
        Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer>(FlushChannels).Method);
        Engine.Instead(typeof(GameManager), new Action<GameManager, Controller>(KillPlayer).Method);
        Action[] undo =
        {
            Engine.Instead(typeof(WorkshopStateHandler), new Action(ExitPlayMode).Method),
            Engine.Instead(typeof(SteamStatsAndAchievements), new Action<SteamStatsAndAchievements, SteamStatsAndAchievements.EAchievement>(UnlockAchievement).Method),
        };
        Screens.Played = particles => { };
        Achievements.SinceLevelLoad = () => Objects.Time;
        Action<object[]> tellTheSound = Sounds.Told;
        Sounds.Told = words => told.Say("plays", words[2], words[3]);
        answers.Row("HealthHandler", 400, _ => Fight());
        RecordWhatLies(answers);
        RecordTheNetwork(answers);
        RecordTheShots(answers);
        RecordTheHits(answers);
        RecordTheGround(answers);
        foreach (Action one in undo) one();
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", null);
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        Sounds.Told = tellTheSound;
        Achievements.SinceLevelLoad = Achievements.OwnCount;
        Screens.Played = Screens.TellWhatPlays;
    }

    static int Index(Component own) => own == null ? -1 : Array.IndexOf(All, own.gameObject);

    static void DropWeapon(Fighting own, bool networkSpawn)
    {
        Armed[Index(own)] = false;
        own.weapon = null;
    }

    static void UnitWasDamaged(NetworkPlayer own, float damage, bool killingBlow, DamageType type, bool playParticles, Vector3 at, Vector3 toward) =>
        told.Say("tells of", Index(own), damage, killingBlow, type, playParticles ? In(toward) : "no blood");

    static void SendAddedForce(NetworkPlayer own, byte index, Vector3 force, ForceMode mode) => told.Say("tells of a push", Index(own), In(force), mode);

    static void FlushChannels(NetworkPlayer own) { }

    static void ExitPlayMode() => told.Say("leaves the play mode");

    static void UnlockAchievement(SteamStatsAndAchievements own, SteamStatsAndAchievements.EAchievement achievement) => Unlocked.Add(achievement);

    static void KillPlayer(GameManager own, Controller player)
    {
        told.Say("dies", Index(player));
        own.playersAlive.Remove(player);
    }

    static string In(Vector3 value) => string.Join(",", new[] { value.x, value.y, value.z }.Select(part => BitConverter.ToUInt32(BitConverter.GetBytes(part), 0).ToString("x8")).ToArray());

    static Vector3 Way() => new Vector3(0f, (Dice.Roll(9) - 4) / 4f, (Dice.Roll(9) - 4) / 4f);

    static float Damage() => Dice.Chance(6) ? 666.666f : Dice.Roll(400) / 7f;

    static GameObject Fighter(int index)
    {
        GameObject own = Objects.New("p" + index);
        foreach (Type part in new[] { typeof(CharacterInformation), typeof(Controller), typeof(GrabHandler), typeof(BlockHandler), typeof(Fighting), typeof(NetworkPlayer), typeof(HealthHandler) }) Objects.Part(own, part);
        Objects.In<AudioSource>(own, "voice");
        GameObject hip = Objects.In(own, "hip");
        foreach (Type part in new[] { typeof(Rigidbody), typeof(Hip), typeof(RigidBodyIndexHolder) }) Objects.Part(hip, part);
        own.GetComponent<CharacterInformation>().headTransform = Objects.In(own, "head").transform;
        GameObject blood = Objects.In(own, "blood");
        Objects.Part(blood, typeof(DamageParticle));
        Objects.Part(blood, typeof(ParticleSystem));
        GameObject sparks = Objects.In(own, "sparks");
        foreach (Type part in new[] { typeof(BlockParticle), typeof(ParticleSystem) }) Objects.Part(sparks, part);
        Objects.In<ParticleSystem>(sparks, "more sparks");
        Objects.In<AimTarget>(own, "aim");
        Objects.In<BlockAnimation>(own, "shield");
        foreach (string name in new[] { "flesh", "gun" }) Objects.Part(Objects.In<Rigidbody>(own, name).gameObject, typeof(BodyPart));
        return own;
    }

    static void MakeAComputerPlayer(GameObject own, HoardHandler hoard)
    {
        if (Dice.Chance(6)) Objects.Part(own, typeof(SnakeAI));
        if (!Dice.Chance(4)) return;
        var brain = (AI)Objects.Part(own, typeof(AI));
        brain.reactionHitReset = Dice.Of(0f, -0.5f, -0.25f);
        own.GetComponent<Controller>().isAI = true;
        Answers.Get<List<Controller>>(hoard, "charactersAlive").Add(own.GetComponent<Controller>());
    }

    static AudioClip[] Clips(int count) => Enumerable.Range(0, count).Select(at => Objects.Bare<AudioClip>("clip" + at)).ToArray();

    static void Prepare(bool isOnline)
    {
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", isOnline);
        Answers.Set(typeof(GameManager), "_instance", Objects.New<GameManager>("manager"));
        var clients = new List<ConnectedClientData>();
        hoard = Objects.New<HoardHandler>("spawner");
        Unlocked.Clear();
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", Objects.New<SteamStatsAndAchievements>("stats"));
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", Dice.Chance(5));
        for (int i = 0; i < All.Length; i++)
        {
            Armed[i] = false;
            All[i] = Fighter(i);
            clients.Add(new ConnectedClientData { PlayerObject = All[i] });
            var health = All[i].GetComponent<HealthHandler>();
            health.deathClips = Clips(DeathClips);
            health.fallOutClips = Clips(Dice.Roll(DeathClips + 1));
            health.hasWeakness = Dice.Chance();
            Answers.Set(All[i].GetComponent<Controller>(), "mHasControl", i == 0 || Dice.Chance());
            MakeAComputerPlayer(All[i], hoard);
            Answers.Call(health, "Awake");
            Answers.Call(health, "Start");
            var blocks = All[i].GetComponent<BlockHandler>();
            blocks.blockConnectClips = Clips(BlockConnectClips);
            Answers.Call(blocks, "Start");
            health.sinceSpawn = 1f;
            health.sinceDamage = 5f;
            foreach (BodyPart part in All[i].GetComponentsInChildren<BodyPart>())
            {
                part.multiplier = (1 + Dice.Roll(8)) / 3f;
                part.gunHp = Dice.Roll(40) / 3f;
                Answers.Call(part, "Start");
                Answers.Call(part, "OnEnable");
                part.isGun = part.gameObject.name == "gun";
            }
        }
        var manager = Objects.New<MultiplayerManager>("network");
        Answers.Set(manager, "mConnectedClients", clients.ToArray());
        Choose();
    }

    static void Fight()
    {
        Levels.Start();
        Prepare(Dice.Chance());
        foreach (GameObject one in All) Objects.In<Torso>(one, "torso");
        GameObject heavy = Objects.New("heavy");
        foreach (Type part in new[] { typeof(Rigidbody), typeof(MeshRenderer) }) Objects.Part(heavy, part);
        piece = Objects.Part(heavy, typeof(DestructiblePiece)) as DestructiblePiece;
        for (int i = 0; i < 25; i++)
        {
            int own = Dice.Roll(2), what = Dice.Roll(23);
            told.Say(what, own);
            told.Try("it", () => Hurt(All[own], All[Dice.Roll(2)], what));
            Tell(All[own]);
        }
    }

    static void Choose()
    {
        OptionsHolder.HP = Dice.Of(100, 200, 300, 25);
        OptionsHolder.regen = Dice.Roll(2);
        GameManager.inFight = !Dice.Chance(6);
        GameManager.stillInMenu = Dice.Chance(6);
    }

    static void Hurt(GameObject own, GameObject other, int what)
    {
        var health = own.GetComponent<HealthHandler>();
        Controller damager = Dice.Chance(3) ? null : other.GetComponent<Controller>();
        DamageType type = Dice.Of(DamageType.Punch, DamageType.LocalDamage, DamageType.Other);
        BodyPart part = own.GetComponentsInChildren<BodyPart>()[Dice.Roll(2)];
        switch (what)
        {
            case 0: case 1: case 2:
                Objects.BeginAFrame((1 + Dice.Roll(8)) / 60f, 0f);
                if (Dice.Chance(8)) Objects.Time += 1.5f;
                Objects.Real = Objects.Time;
                health.GetComponent<CharacterInformation>().headTransform.position = new Vector3(0f, Dice.Chance(12) ? -250f : 1f, 0f);
                foreach (GameObject one in All) Answers.Call(one.GetComponent<HealthHandler>(), "Update");
                Objects.GoOnWithTheRoutines();
                break;
            case 3: case 4: told.Say(health.TakeDamage(Damage(), damager, type, Dice.Chance(), Way(), Way())); break;
            case 5: health.TakeDamage(Damage(), (byte)Index(other.transform), other.GetComponent<Controller>().HasControl); break;
            case 6: health.DealLavaDamage(Way()); break;
            case 7: health.FallOut(); break;
            case 8: if (Dice.Chance(3)) health.ForcedDie(); break;
            case 9: Choose(); break;
            case 10:
                own.GetComponent<CharacterInformation>().isDead = false;
                health.health = 100f;
                health.sinceSpawn = Dice.Roll(3) / 2f;
                health.bossHealthZ = Dice.Of(100f, 100f, 400f);
                break;
            case 11:
                Armed[Index(health)] = true;
                own.GetComponent<Fighting>().weapon = (Weapon)Objects.Part(Objects.New("sword"), typeof(Weapon));
                break;
            case 12: part.TakeDamage(Damage(), damager); break;
            case 13: part.TakeDamageWithParticle(Damage(), Way(), Way(), damager, type); break;
            case 14: part.TakeDamageWithParticle(Damage(), Way(), Way(), true, damager); break;
            case 15: Answers.Call(part, Dice.Chance() ? "OnEnable" : "LateUpdate"); break;
            case 16:
                Answers.Call(own.GetComponent<CharacterInformation>(), "Fall", Dice.Roll(40) / 7f);
                told.Say(own.GetComponent<CharacterInformation>().sinceFallen);
                break;
            case 17:
                mass = Dice.Roll(700) / 0.9f;
                float[] share = Dice.Some(3, 3, _ => Dice.Roll(90) / 7f);
                Sounds.Speed = new Vector3(share[0], share[1], share[2]);
                told.Ask(part, "KineticEnergy", part.GetComponent<Rigidbody>());
                break;
            case 18: own.GetComponent<BlockHandler>().DoBlock(); break;
            case 21: PassAKillingFloor(); break;
            case 22: LetAHoleSeeTheEnd(); break;
            default: Crush(own.GetComponentsInChildren<BodyPart>(), part, damager); break;
        }
    }

    static void FindTheLiving() =>
        GameManager.Instance.playersAlive = All.Where(one => !one.GetComponent<CharacterInformation>().isDead).Select(one => one.GetComponent<Controller>()).ToList();

    static void PassAKillingFloor()
    {
        FindTheLiving();
        foreach (GameObject one in All) one.GetComponentInChildren<Torso>().transform.position = Way();
        var floor = (KillingFloor)Objects.Part(Objects.New("floor"), typeof(KillingFloor));
        floor.transform.position = Way();
        Answers.Call(floor, "Start");
        Answers.Call(floor, "Update");
    }

    static void LetAHoleSeeTheEnd()
    {
        FindTheLiving();
        ((BlackHole)Objects.Part(Objects.New("hole"), typeof(BlackHole))).OnMatchEnded();
    }

    static void Crush(BodyPart[] parts, BodyPart part, Controller damager)
    {
        Objects.Step = 1f / 60f;
        mass = Dice.Of(650f, 750f, 800f);
        isKinematic = Dice.Chance(6);
        middle = new Vector3(0f, Dice.Roll(9) / 7f, 0f);
        foreach (BodyPart one in parts) one.transform.position = new Vector3(0f, Dice.Roll(5) / 7f, 0f);
        piece.damager = damager;
        var collision = new Collision();
        Answers.Set(collision, "m_Rigidbody", piece.GetComponent<Rigidbody>());
        Answers.Call(part, "OnCollisionStay", collision);
    }

    static void Tell(GameObject own)
    {
        var health = own.GetComponent<HealthHandler>();
        var controller = own.GetComponent<Controller>();
        MemoryBucket memory = controller.GetMemoryBucket(Controller.EMemoryBucketType.Transient);
        told.Say(health.health, health.maxHealth, health.sinceDamage, health.sinceSpawn, own.GetComponent<CharacterInformation>().isDead, Index(controller.damager), own.GetComponent<GrabHandler>().grabStrength,
            own.GetComponent<Fighting>().counter, Answers.Get<List<Controller>>(hoard, "charactersAlive").Count, own.GetComponents<RemoveAI>().Length,
            health.FirstDeathFlag, health.DiedWithinSeconds(1.5f), Armed[Index(health)], memory.Copy<float>("DamageTaken").GetValue(0f), memory.Copy<BlockHandler.BlockData>("BlockData").GetValue(new BlockHandler.BlockData(null, -1f)).blockTimeStamp);
        told.Say(own.GetComponentsInChildren<BodyPart>().Select(part => part.weakness).ToArray(), own.GetComponentsInChildren<BodyPart>().Select(part => Answers.Get<float>(part, "currentGunHp")).ToArray(),
            Unlocked.OrderBy(one => one).Select(one => one.ToString()).ToArray());
    }
}
