using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using InControl;
using Steamworks;
using UnityEngine;

/// What a player does, counted by `MemoryBucket`, `Controller` and `SteamStatsAndAchievements`, with a Steam that takes
/// or refuses what it is asked.
static class Achievements
{
    const ulong Game = 674940;
    const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static;

    static readonly string[] Groups = { "_1to32", "_33to64", "_65to96", "_97to128", "_129to160" };
    static readonly Dictionary<string, int> Stats = new Dictionary<string, int>();
    static readonly Dictionary<string, bool> Known = new Dictionary<string, bool>();

    static Answers told;
    static bool isInitialized, takesRequests, hearsLogs, isHost;

    public static Action AskSteamItself;
    static float sinceLevelLoad;

    public static Func<float> SinceLevelLoad = OwnCount;

    delegate float AskTime();

    static class OfSteam
    {
        public static bool RequestCurrentStats() => Asked("requests");

        public static bool StoreStats() => Asked("stores");

        public static bool SetStat(string name, int value) => Say("sets", name, value);

        public static bool SetAchievement(string name) => Say("achieves", name);

        public static bool GetAchievement(string name, out bool achieved) => Known.TryGetValue(name, out achieved);

        public static string GetAchievementDisplayAttribute(string name, string key) => key + " of " + name;

        public static bool GetStat(string name, out int value) => Stats.TryGetValue(name, out value);

        static bool Asked(string what)
        {
            told.Say(what, takesRequests);
            return takesRequests;
        }

        static bool Say(params object[] words)
        {
            told.Say(words);
            return true;
        }
    }

    public static void Begin() => Engine.On("Time::get_timeSinceLevelLoad", new AskTime(() => SinceLevelLoad()));

    public static void Record(Answers answers)
    {
        told = answers;
        foreach (MethodInfo own in typeof(OfSteam).GetMethods(BindingFlags.Public | BindingFlags.Static | BindingFlags.DeclaredOnly)) Engine.Instead(typeof(SteamUserStats), own);
        AskSteamItself = Engine.Instead(typeof(SteamManager), new Func<bool>(get_Initialized).Method);
        Engine.Instead(typeof(SteamUtils), new Func<AppId_t>(GetAppID).Method);
        Action undo = Engine.Instead(typeof(Debug), new Action<object>(Log).Method);
        answers.Row("MemoryBucket", 300, _ => ABucket());
        answers.Row("SteamStatsAndAchievements", 200, _ => TheStats());
        answers.Row("Controller.Achievements", 300, _ => Kills());
        Engine.Instead(typeof(LoadingScreenManager), new Action<LoadingScreenManager, ConnectionErrorType, string>(LoadThenFail).Method);
        Engine.Instead(typeof(MatchmakingHandler), new Func<MatchmakingHandler, bool, bool>(Disconnect).Method);
        Engine.Instead(typeof(MatchmakingHandler), new Func<MatchmakingHandler, bool>(get_IsHost).Method);
        answers.Row("Controller.CheckForKick", 50, _ => Idle());
        undo();
    }

    static bool get_Initialized() => isInitialized;

    static AppId_t GetAppID() => new AppId_t((uint)Game);

    static void Log(object message)
    {
        if (hearsLogs) told.Say("logs", message);
    }

    static void ABucket()
    {
        var own = new MemoryBucket();
        for (int i = 0; i < 25; i++)
        {
            string key = Dice.Of("a", "b", "c");
            int whole = Dice.Roll(9) - 4, turn = i;
            float part = (whole + 0.5f) / 7f;
            int what = Dice.Roll(15);
            told.Say(what, key, whole);
            Attempt(() => ChangeABucket(own, what, key, whole, part, turn));
        }
        hearsLogs = true;
        own.Log();
        hearsLogs = false;
        own.ClearEventBindings();
    }

    static void Attempt(Action act) => told.Try("it", act);

    static void ChangeABucket(MemoryBucket own, int what, string key, int whole, float part, int turn)
    {
        switch (what)
        {
            case 0: case 1: own.Put(key, whole); break;
            case 2: case 3: own.Put(key, part); break;
            case 4: Tell(own.Copy<int>(key), whole); break;
            case 5: Tell(own.Copy<float>(key), part); break;
            case 6: Tell(own.Take<int>(key), whole); break;
            case 7: Tell(own.Take<float>(key), part); break;
            case 8: own.OnValueChanged<int>(key, (name, value) => told.Say("changed", turn, name, value)); break;
            case 9: own.OnValueChanged<float>(key, (name, value) => told.Say("changed", turn, name, value)); break;
            case 10: own.OnValueRemoved<int>(key, name => told.Say("removed", turn, name)); break;
            case 11: own.OnValueRemoved<float>(key, name => told.Say("removed", turn, name)); break;
            case 12: if (Dice.Chance(3)) own.ClearMemory(); break;
            case 13: if (Dice.Chance(3)) own.ClearEventBindings(); break;
            default: if (Dice.Chance(3)) Answers.Call(own, "Finalize"); break;
        }
    }

    static void Tell<T>(Optional<T> found, T otherwise)
    {
        told.Say(found.IsSet(), found.GetValue(otherwise));
        found.SetValue(otherwise);
    }

    static SteamStatsAndAchievements Fresh()
    {
        Levels.Start();
        Answers.Set(typeof(SteamStatsAndAchievements), "PersistentMemory", new MemoryBucket());
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", null);
        bool nearlyAll = Dice.Chance();
        isInitialized = !Dice.Chance(8);
        takesRequests = !Dice.Chance(4);
        Stats.Clear();
        Known.Clear();
        Stats["STAT_Kills"] = 90 + Dice.Roll(15);
        Stats["STAT_SniperKills"] = 70 + Dice.Roll(12);
        foreach (string kind in new[] { "STAT_LevelsCompleted", "STAT_LevelsWon" })
            foreach (string group in Groups)
                if (!Dice.Chance(6)) Stats[kind + group] = nearlyAll ? ~(1 << Dice.Roll(32)) : Dice.Roll(1000);
        for (var own = (SteamStatsAndAchievements.EAchievement)0; own < SteamStatsAndAchievements.EAchievement.MAX; own++)
            if (!Dice.Chance(20)) Known[own.ToString()] = nearlyAll ? !Dice.Chance(12) : Dice.Chance(3);
        var stats = Objects.New<SteamStatsAndAchievements>("stats");
        Answers.Call(stats, "Awake");
        return stats;
    }

    static void TheStats()
    {
        SteamStatsAndAchievements own = Fresh();
        var manager = Objects.New<GameManager>("manager");
        Answers.Set(typeof(GameManager), "_instance", manager);
        told.Try("enable", () => Answers.Call(own, "OnEnable"));
        own.Start();
        for (int i = 0; i < 25; i++)
        {
            told.Try("it", () => ChangeTheStats(own, manager));
            told.Say(Answers.Get<bool>(own, "m_bRequestedStats"), Answers.Get<bool>(own, "m_bStatsValid"), Answers.Get<bool>(own, "m_bStoreStats"), own.mAchievements.Count(known => known.Value.m_bAchieved));
        }
        foreach (var known in own.mAchievements) told.Say(known.Key, known.Value.m_strName, known.Value.m_strDescription, known.Value.m_bAchieved);
        own.OnDisabled();
        told.Say(manager.OnMatchEnded == null);
    }

    static EResult Result() => Dice.Of(EResult.k_EResultOK, EResult.k_EResultOK, EResult.k_EResultInvalidParam, EResult.k_EResultFail);

    static ulong SomeGame() => Dice.Chance(6) ? 1 : Game;

    static void ChangeTheStats(SteamStatsAndAchievements own, GameManager manager)
    {
        MemoryBucket memory = SteamStatsAndAchievements.PersistentMemory;
        int what = Dice.Roll(11);
        told.Say(what);
        switch (what)
        {
            case 0: case 1: Answers.Call(own, "Update"); break;
            case 2: case 3: Answers.Call(own, "OnUserStatsReceived", new UserStatsReceived_t { m_nGameID = SomeGame(), m_eResult = Result() }); break;
            case 4: Answers.Call(own, "OnUserStatsStored", new UserStatsStored_t { m_nGameID = SomeGame(), m_eResult = Result() }); break;
            case 5: Answers.Call(own, "OnAchievementStored", new UserAchievementStored_t { m_nGameID = SomeGame(), m_rgchAchievementName = "Ace", m_nMaxProgress = (uint)Dice.Roll(2) }); break;
            case 6: own.UnlockAchievement((SteamStatsAndAchievements.EAchievement)Dice.Roll(28)); break;
            case 7: memory.Put("STAT_Kills", memory.Copy<int>("STAT_Kills").GetValue(0) + Dice.Roll(4)); break;
            case 8: memory.Put("STAT_SniperKills", memory.Copy<int>("STAT_SniperKills").GetValue(0) + Dice.Roll(4)); break;
            case 9:
                own.TransientMemory.Put("DeathsByFalling", 1);
                own.CleanUpAndStoreStats();
                told.Say(own.TransientMemory.Copy<int>("DeathsByFalling").IsSet());
                break;
            default: EndAMatch(own, manager); break;
        }
    }

    static void EndAMatch(SteamStatsAndAchievements own, GameManager manager)
    {
        int level = Dice.Roll(170);
        manager.lastMapNumber = new MapWrapper { MapType = (byte)(Dice.Chance(6) ? 1 : 0), MapData = BitConverter.GetBytes(level) };
        manager.playersAlive = Dice.Chance(8) ? null : Dice.Some(0, 2, _ => Dice.Chance(6) ? null : Player(Dice.Chance(), false)).ToList();
        told.Say("level", level);
        if (manager.OnMatchEnded != null) manager.OnMatchEnded();
        MemoryBucket memory = SteamStatsAndAchievements.PersistentMemory;
        foreach (string group in Groups) told.Say(memory.Copy<int>("STAT_LevelsCompleted" + group).GetValue(0), memory.Copy<int>("STAT_LevelsWon" + group).GetValue(0));
    }

    static Controller Player(bool hasControl, bool isAI)
    {
        var own = Objects.New<Controller>("player");
        Answers.Set(own, "mHasControl", hasControl);
        own.isAI = isAI;
        return own;
    }

    static void Bind(Controller own)
    {
        foreach (string script in new[] { "Transient", "Persistent" }) Answers.Set(own, script + "Memory", new MemoryBucket());
        own.GetMemoryBucket(Controller.EMemoryBucketType.Transient).OnValueChanged<int>("RoundKills", own.OnRoundKillCounterChanged);
        own.GetMemoryBucket(Controller.EMemoryBucketType.Transient).OnValueChanged<int>("MultiKill", own.OnMultiKill);
        own.GetMemoryBucket(Controller.EMemoryBucketType.Persistent).OnValueChanged<int>("KillingSpree", own.OnKillingSpreeChanged);
    }

    static void Kills()
    {
        SteamStatsAndAchievements stats = Fresh();
        isInitialized = true;
        Answers.Call(stats, "OnEnable");
        Answers.Call(stats, "OnUserStatsReceived", new UserStatsReceived_t { m_nGameID = Game, m_eResult = EResult.k_EResultOK });
        var manager = Objects.New<GameManager>("manager");
        Answers.Set(typeof(GameManager), "_instance", manager);
        var handler = Objects.New<ControllerHandler>("handler");
        Answers.Set(typeof(ControllerHandler), "_instance", handler);
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
        Controller[] all = Dice.Some(2, 4, at => Player(at == 0 || Dice.Chance(3), Dice.Chance(8)));
        foreach (Controller own in all) Bind(own);
        handler.players = all.ToList();
        sinceLevelLoad = 0f;
        for (int i = 0; i < 40; i++)
        {
            sinceLevelLoad += Dice.Roll(12) / 4f;
            Controller own = all[Dice.Chance() ? 0 : Dice.Roll(all.Length)], other = Dice.Of(all);
            int what = Dice.Roll(11);
            told.Say(what, Array.IndexOf(all, own), Array.IndexOf(all, other));
            switch (what)
            {
                case 0: own.OnDeath(); break;
                case 1: if (Dice.Chance(3)) own.OnUnloadMap(); break;
                case 2: own.OnTakeDamage(Dice.Roll(40) / 8f); break;
                case 3:
                    GameManager.inFight = Dice.Chance();
                    Answers.Set(manager, "<LastWinner>k__BackingField", Dice.Chance(4) ? null : other);
                    own.OnFallOut();
                    break;
                case 4: if (Dice.Chance(4)) stats.CleanUpAndStoreStats(); break;
                default: own.OnKilledEnemy(other); break;
            }
            told.Say(Counters(own), SteamStatsAndAchievements.PersistentMemory.Copy<int>("STAT_Kills").GetValue(0));
        }
    }

    static void LoadThenFail(LoadingScreenManager own, ConnectionErrorType why, string more) => told.Say("fails", why, more);

    public static float OwnCount() => sinceLevelLoad;

    static bool get_IsHost(MatchmakingHandler own) => isHost;

    static bool Disconnect(MatchmakingHandler own, bool showScreen)
    {
        told.Say("disconnects", showScreen);
        return showScreen;
    }

    static void Idle()
    {
        Levels.Start();
        Controller own = Player(true, false);
        Objects.New<LoadingScreenManager>("loading");
        var lobby = Objects.New<MatchmakingHandler>("lobby");
        Answers.Set(typeof(MatchmakingHandler), "_instance", lobby);
        Answers.Set(typeof(MultiplayerManager), "mMatchmakingHandler", lobby);
        Answers.Set(typeof(Controller), "mIsNetworkMatch", Dice.Chance());
        isHost = Dice.Chance();
        for (int i = 0; i < 20; i++)
        {
            int what = Dice.Roll(4), seconds = Dice.Roll(30);
            Objects.Frame(seconds);
            told.Say(what, seconds);
            Answers.Call(own, what == 0 ? "LateUpdate" : what == 1 && Dice.Chance() ? "ResetKickTimer" : "IncrementKickTimer");
            told.Say(Answers.Call(own, "CheckForInput"), Answers.Get<float>(own, "m_KickCounter"));
        }
    }

    static string Counters(Controller own)
    {
        MemoryBucket transient = own.GetMemoryBucket(Controller.EMemoryBucketType.Transient), persistent = own.GetMemoryBucket(Controller.EMemoryBucketType.Persistent);
        int[] counts = { transient.Copy<int>("MultiKill").GetValue(0), transient.Copy<int>("RoundKills").GetValue(0), persistent.Copy<int>("KillingSpree").GetValue(0) };
        float[] parts = { transient.Copy<float>("DamageTaken").GetValue(0f), transient.Copy<float>("DamageTakenTimeStamp").GetValue(0f), transient.Copy<float>("LastKillTimeStamp").GetValue(0f) };
        return string.Join(" ", counts.Select(count => count.ToString()).Concat(parts.Select(part => BitConverter.ToUInt32(BitConverter.GetBytes(part), 0).ToString("x8"))).ToArray());
    }
}
