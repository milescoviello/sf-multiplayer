using System;
using System.Collections.Generic;
using System.Linq;
using LevelEditor;
using UnityEngine;

/// A snake among two players: whom `SnakeAI` hunts, how it winds, pulls and bites. Damage and the network only say that
/// they were asked.
static class Snakes
{
    static readonly Dictionary<Rigidbody, Vector3[]> Pushes = new Dictionary<Rigidbody, Vector3[]>();
    static readonly HashSet<SteamStatsAndAchievements.EAchievement> Unlocked = new HashSet<SteamStatsAndAchievements.EAchievement>();
    static Answers told;
    static bool isOnline, isHost;

    delegate bool Hurt(HealthHandler own, float damage, Controller damager, DamageType type, bool playParticles, Vector3 at, Vector3 toward);

    public static void Record(Answers answers)
    {
        told = answers;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) =>
        {
            Vector3[] sums = Pushes[own];
            int kind = mode == ForceMode.Acceleration ? 0 : 1;
            sums[kind] += force;
        };
        Action[] undo =
        {
            Engine.Instead(typeof(MultiplayerManager), new Func<bool>(get_IsServer).Method),
            Engine.Instead(typeof(HealthHandler), new Hurt(TakeDamage).Method),
            Engine.Instead(typeof(NetworkSyncableObject), new Action<NetworkSyncableObject, byte>(NewSnakeTarget).Method),
            Engine.Instead(typeof(SteamStatsAndAchievements), new Action<SteamStatsAndAchievements, SteamStatsAndAchievements.EAchievement>(UnlockAchievement).Method),
        };
        answers.Row("SnakeAI", 300, _ => Hunt());
        foreach (Action one in undo) one();
        Moving.Pushed = pushed;
    }

    static bool TakeDamage(HealthHandler own, float damage, Controller damager, DamageType type, bool playParticles, Vector3 at, Vector3 toward)
    {
        var info = own.GetComponent<CharacterInformation>();
        if (info.isDead || own.health <= 0f) return false;
        own.health -= damage;
        info.isDead = !isOnline && own.health <= 0f;
        return true;
    }

    static void NewSnakeTarget(NetworkSyncableObject own, byte player)
    {
        if (isOnline) told.Say("targets", player);
    }

    static void UnlockAchievement(SteamStatsAndAchievements own, SteamStatsAndAchievements.EAchievement achievement) => Unlocked.Add(achievement);

    static bool get_IsServer() => isHost;

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Somewhere() => new Vector3(0f, Dice.Roll(17) / 8f, Dice.Roll(17) / 4f);

    static Rigidbody Body(GameObject on)
    {
        var body = On<Rigidbody>(on);
        Pushes[body] = new Vector3[2];
        return body;
    }

    static void Hunt()
    {
        Levels.Start();
        Pushes.Clear();
        Unlocked.Clear();
        isOnline = Dice.Chance();
        isHost = Dice.Chance();
        MultiplayerManager network = Options.Network(isOnline, isHost, isPublic: false);
        bool isPlayTesting = Dice.Chance(6);
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", isPlayTesting);
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", Objects.New<SteamStatsAndAchievements>("achievements"));
        var manager = Objects.New<GameManager>("game");
        Answers.Set(typeof(GameManager), "_instance", manager);
        var handler = On<ControllerHandler>(manager.gameObject);
        Answers.Set(typeof(ControllerHandler), "_instance", handler);
        Answers.Set(handler, "mNetworkManager", network);
        if (!isOnline) handler.players.AddRange(new Controller[2]);
        var players = new Controller[2];
        var hips = new Rigidbody[2];
        for (int i = 0; i < 2; i++)
        {
            GameObject player = Objects.New("player " + i);
            players[i] = handler.players[i] = On<Controller>(player);
            Answers.Set(players[i], "mHasControl", Dice.Chance());
            On<CharacterInformation>(player);
            On<HealthHandler>(player).health = Dice.Of(100f, 100f, 3f);
            On<NetworkPlayer>(player).InitNetworkSpawnID((ushort)i);
            if (i == 0) On<CharacterStats>(player);
            hips[i] = Body(Objects.In<Hip>(player, "hip").gameObject);
        }
        GameObject snake = Objects.New("snake");
        var info = On<CharacterInformation>(snake);
        var own = On<SnakeAI>(snake);
        On<NetworkSyncableObject>(snake);
        own.rigs = new[] { "head", "middle", "tail" }.Select(name => Body(Objects.In(snake, name))).ToArray();
        own.mainRig = own.rigs[0];
        own.movementSpeed = Dice.Roll(900) / 7f;
        own.gravity = Share(3f);
        own.playerForceMultiplier = Dice.Of(1f, -1f, Share(4f));
        own.playerForceMultiplierUp = Share(4f);
        own.rangeMultiplier = Share(4f);
        own.damageMultiplier = Share(4f);
        own.targetRange = Share(2f);
        Objects.Send(own, "Awake");
        Objects.Send(own, "Start");
        told.Say(own.movementSpeed);
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.1f), 0f);
            foreach (Vector3[] sums in Pushes.Values) sums[0] = sums[1] = Vector3.zero;
            foreach (Rigidbody one in new[] { own.mainRig }.Concat(hips))
                if (Dice.Chance(4)) one.transform.position = Somewhere();
            foreach (Controller player in players)
            {
                var one = player.GetComponent<CharacterInformation>();
                if (Dice.Chance(20)) one.isDead = !one.isDead;
            }
            if (Dice.Chance(40)) info.isDead = !info.isDead;
            if (isOnline && Dice.Chance(6)) own.NetworkForceNewTarget(Dice.Of(null, players[0], players[1]));
            if (Dice.Chance(12)) manager.OnMatchEnded();
            Objects.Send(own, "Update");
            foreach (Rigidbody one in own.rigs.Concat(hips)) told.Say(MapScripts.In(Pushes[one][0]), MapScripts.In(Pushes[one][1]));
            told.Say(NameOf(Answers.Get<Rigidbody>(own, "target")), NameOf(Answers.Get<Controller>(own, "mTargetController")), Answers.Get<float>(own, "snakeCounter"), Answers.Get<float>(own, "reactionCounter"));
            told.Say(players.Select(player => player.GetComponent<HealthHandler>().health).ToArray(), Unlocked.Contains(SteamStatsAndAchievements.EAchievement.Snake), Unlocked.Contains(SteamStatsAndAchievements.EAchievement.StickIrvin));
            Objects.EndAFrame();
        }
        Objects.Send(own, "OnDisable");
        told.Say(manager.OnMatchEnded == null);
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", null);
        Answers.Set(typeof(GameManager), "_instance", null);
        Answers.Set(typeof(ControllerHandler), "_instance", null);
    }

    static string NameOf(Component own) => own == null ? "nobody" : own.transform.root.name;
}
