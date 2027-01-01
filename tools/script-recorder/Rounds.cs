using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using TMPro;
using UnityEngine;
using UnityEngine.Analytics;

/// `GameManager` when a round ends: who killed whom, who wears the crown, who won, and which map comes next.
static class Rounds
{
    static readonly string[] Texts = { "WON", "GOT IT" };
    static readonly AudioClip[] Clips = new AudioClip[3];

    static Answers told;
    static GameManager own;
    static List<Controller> players;
    static GameObject[] pieces;
    static readonly HashSet<IntPtr> Held = new HashSet<IntPtr>();
    static int maps, inLobby;

    public static void Record(Answers answers)
    {
        told = answers;
        Action[] undo =
        {
            Engine.Instead(typeof(LevelSelection), new Func<LevelSelection, MapWrapper>(GetNextLevel).Method),
            Engine.Instead(typeof(GameManager), new Func<GameManager, MapWrapper, bool, IEnumerator>(StartMapSequence).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager, MapWrapper, byte>(ChangeMap).Method),
            Engine.Instead(typeof(MultiplayerManager), new Func<MultiplayerManager, bool, int>(GetPlayersInLobby).Method),
            Engine.Instead(typeof(WinCounterUI), new Action<WinCounterUI>(RefreshWinTexts).Method),
            Engine.Instead(typeof(Analytics), new Func<string, AnalyticsResult>(SetUserId).Method),
            Engine.Instead(typeof(AnalyticsTracker), new Action<AnalyticsTracker>(TriggerEvent).Method),
            Engine.Instead(typeof(CustomMapInfoSubscriberHandler), new Action<CustomMapInfoSubscriberHandler>(ShowSubscribe).Method),
            Engine.Instead(typeof(SteamStatsAndAchievements), new Action<SteamStatsAndAchievements, SteamStatsAndAchievements.EAchievement>(UnlockAchievement).Method),
            Engine.Instead(typeof(P2PStatistics), new Action(StopRecording).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, bool>(SetActive).Method),
        };
        Action<object[]> tellTheSound = Sounds.Told;
        Sounds.Told = words => told.Say("plays", ((AudioClip)words[2]).name);
        Func<IntPtr, bool> isHeld = Objects.IsHeld;
        Objects.IsHeld = Held.Contains;
        answers.Row("GameManager.KillPlayer", 400, _ => Round());
        answers.Row("GameManager.NetworkAllPlayersDiedButOne", 100, _ => RoundOfTheHost());
        RecordTheRestart(answers);
        Objects.IsHeld = isHeld;
        Sounds.Told = tellTheSound;
        foreach (Action one in undo) one();
        Answers.Set(typeof(MultiplayerManager), "mMatchmakingHandler", null);
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", null);
        Answers.Set(typeof(GameManager), "m_AnalyticsTrigger", null);
        Answers.Set(typeof(ControllerHandler), "_instance", null);
        GameManager.stillInMenu = true;
        GameManager.inFight = false;
    }

    static int get_loadedLevel() => 0;
    static void LoadLevel(int index) => told.Say("loads level", index);
    static void Disconnect(MatchmakingHandler handler, bool showScreen) => told.Say("disconnects", showScreen);

    static void RecordTheRestart(Answers answers)
    {
        Action[] undo =
        {
            Engine.Instead(typeof(Application), new Func<int>(get_loadedLevel).Method), Engine.Instead(typeof(Application), new Action<int>(LoadLevel).Method),
            Engine.Instead(typeof(MatchmakingHandler), new Action<MatchmakingHandler, bool>(Disconnect).Method),
        };
        answers.Row("GameManager.RestartGame", 60, _ => Restart());
        foreach (Action one in undo) one();
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
        PauseManager.isPaused = false;
        DisableIfPlayed.hasPlayed = false;
        GameManager.playersBeingMoved = 0;
    }

    static void Restart()
    {
        Levels.Start();
        Options.Network(Dice.Chance(), hosts: true, isPublic: false);
        own = Objects.New<GameManager>("game");
        GameManager.stillInMenu = Dice.Chance();
        PauseManager.isPaused = Dice.Chance();
        GameManager.inFight = Dice.Chance();
        GameManager.playersBeingMoved = Dice.Roll(3);
        Time.timeScale = Dice.Of(0f, 0.5f, 1f);
        TimeHandler.managerTime = Dice.Of(0.25f, 1f);
        TimeHandler.pauseTime = Dice.Of(0f, 1f);
        DisableIfPlayed.hasPlayed = Dice.Chance();
        told.Ask(own, "RestartGame");
        told.Say(GameManager.stillInMenu, PauseManager.isPaused, GameManager.inFight, GameManager.playersBeingMoved, Time.timeScale, TimeHandler.managerTime, TimeHandler.pauseTime, DisableIfPlayed.hasPlayed);
    }

    static MapWrapper GetNextLevel(LevelSelection levels)
    {
        UnityEngine.Random.Range(0, 2);
        return new MapWrapper { MapType = 0, MapData = BitConverter.GetBytes(1 + maps++ % 2) };
    }

    static IEnumerator StartMapSequence(GameManager manager, MapWrapper map, bool movePlayers)
    {
        told.Say("goes to", map, movePlayers);
        return new object[0].GetEnumerator();
    }

    static void ChangeMap(MultiplayerManager manager, MapWrapper map, byte winner) => told.Say("tells of", map, winner);

    static int GetPlayersInLobby(MultiplayerManager manager, bool excludeSelf) => inLobby;

    static void RefreshWinTexts(WinCounterUI wins) => told.Say("refreshes the wins");

    static AnalyticsResult SetUserId(string user) => AnalyticsResult.Ok;

    static void TriggerEvent(AnalyticsTracker tracker)
    {
        AnalytcisTrigger trigger = AnalytcisTrigger.Instance;
        told.Say("counts a match", trigger.IsNetworkMatch, trigger.IsCustomMatch);
    }

    static void ShowSubscribe(CustomMapInfoSubscriberHandler info) => told.Say("offers to subscribe");

    static void UnlockAchievement(SteamStatsAndAchievements stats, SteamStatsAndAchievements.EAchievement achievement) => told.Say("unlocks", achievement);

    static void StopRecording() => told.Say("stops counting bytes");

    static void SetActive(NetworkPlayer player, bool active) => Answers.Set(player, "mIsActive", active);

    static int Index(Controller player) => players.IndexOf(player);

    static Controller Player(int index)
    {
        GameObject body = Objects.New("p" + index);
        foreach (Type part in new[] { typeof(CharacterInformation), typeof(Controller), typeof(CharacterStats), typeof(NetworkPlayer) }) Objects.Part(body, part);
        Objects.In<HeadRenderer>(body, "head");
        GameObject looks = Objects.In<SpriteRenderer>(body, "looks").gameObject;
        ((SetColorWhenDamaged)Objects.Part(looks, typeof(SetColorWhenDamaged))).startColor = new Color(index, 0f, 0f, 1f);
        body.GetComponent<NetworkPlayer>().InitNetworkSpawnID((ushort)index);
        var own = body.GetComponent<Controller>();
        Answers.Set(own, "mHasControl", !Dice.Chance(3));
        return own;
    }

    static void Prepare(bool isOnline)
    {
        Levels.Start();
        maps = 0;
        Options.Network(isOnline, Dice.Chance(), isPublic: false);
        inLobby = 1 + Dice.Roll(3);
        for (int i = 0; i < Clips.Length; i++) Clips[i] = Objects.Bare<AudioClip>("clip" + i);
        own = Objects.New<GameManager>("game");
        GameManager.stillInMenu = Dice.Chance(3);
        GameManager.inFight = true;
        OptionsHolder.weaponsSpawn = Dice.Roll(4);
        own.lastMapNumber = new MapWrapper { MapType = (byte)Dice.Roll(3), MapData = BitConverter.GetBytes((long)Dice.Roll(3)) };
        own.currentMapInfo = Objects.New<MapInfo>("map");
        int scene = own.lastMapNumber.MapType == 0 ? own.lastMapNumber.MapData[0] : 0;
        if (Dice.Chance() && scene > 0) own.currentMapInfo.metaData.Add("IceWorld");
        pieces = Dice.Some(0, 3, number => Objects.New<DestructiblePiece>("piece" + number).gameObject);
        foreach (GameObject piece in pieces) Objects.Part(piece, typeof(Rigidbody));
        Answers.Set(own, "extraSpawnWeaponTime", Dice.Roll(4) / 3f);
        Answers.Set(own, "levelSelector", Objects.New<LevelSelection>("levels"));
        Answers.Set(own, "onlineRoom", Objects.New<OnlineRoom>("room"));
        Answers.Set(own, "crown", Objects.New<Crown>("crown"));
        Answers.Set(own, "m_CustomMapInfoHandler", Objects.New<CustomMapInfoSubscriberHandler>("info"));
        Answers.Set(own, "au", Objects.New<AudioSource>("voice"));
        var victory = Objects.New<Vicotory>("victory");
        victory.standard = Texts;
        Answers.Set(own, "vicotory", victory);
        own.winClips = Clips;
        own.winText = Objects.New<TextMeshProUGUI>("words");
        own.winText.gameObject.SetActive(false);
        own.enableOnStart = new[] { Objects.New("edge") };
        own.enableOnStart[0].SetActive(false);
        own.disableOnStart = new GameObject[0];
        Answers.Set(own, "mNetworkManager", Objects.New<MultiplayerManager>("network"));
        Objects.New<WinCounterUI>("wins");
        var trigger = Objects.New<AnalytcisTrigger>("analytics");
        Answers.Set(typeof(AnalytcisTrigger), "_instance", trigger);
        Answers.Set(trigger, "m_MatchEndTracker", Objects.New<AnalyticsTracker>("tracker"));
        Answers.Call(own, "InitAnalytics");
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", Objects.New<SteamStatsAndAchievements>("stats"));
        players = Enumerable.Range(0, 2 + Dice.Roll(3)).Select(Player).ToList();
        own.playersAlive = players.ToList();
        var handler = Objects.New<ControllerHandler>("players");
        handler.players = players.ToList();
        var network = Answers.Get<MultiplayerManager>(own, "mNetworkManager");
        Answers.Set(network, "m_Players", players.ToList());
        Answers.Set(handler, "mNetworkManager", network);
        Answers.Set(typeof(ControllerHandler), "_instance", handler);
    }

    static void FreezeSome()
    {
        Held.Clear();
        foreach (GameObject piece in pieces.Where(_ => Dice.Chance(3))) Held.Add(Engine.Address(piece.GetComponent<Rigidbody>()));
    }

    static void Round()
    {
        Prepare(isOnline: Dice.Chance(3));
        for (int i = 0; i < 7; i++)
        {
            if (Dice.Chance(4))
            {
                own.playersAlive = players.ToList();
                foreach (Controller player in players) player.GetComponent<CharacterInformation>().isDead = false;
            }
            FreezeSome();
            SteamStatsAndAchievements.Instance.TransientMemory.Put("DeathsByFalling", Dice.Roll(4));
            Controller victim = players[Dice.Roll(players.Count)];
            Controller killer = players[Dice.Roll(players.Count)];
            victim.damager = Dice.Chance(4) ? null : killer;
            killer.isAI = Dice.Chance(6);
            victim.GetComponent<CharacterInformation>().isDead = !Dice.Chance(5);
            Kill(victim);
        }
    }

    static void RoundOfTheHost()
    {
        Prepare(isOnline: true);
        for (int i = 0; i < 5; i++)
        {
            FreezeSome();
            SteamStatsAndAchievements.Instance.TransientMemory.Put("DeathsByFalling", Dice.Roll(4));
            GameManager.inFight = Dice.Chance();
            foreach (Controller player in players) Answers.Set(player.GetComponent<NetworkPlayer>(), "mIsActive", true);
            byte winner = Dice.Chance(4) ? byte.MaxValue : (byte)Dice.Roll(5);
            told.Say("the host says", winner);
            told.Ask(own, "NetworkAllPlayersDiedButOne", GetNextLevel(null), winner);
            told.Say(players.Select(player => Answers.Get<bool>(player.GetComponent<NetworkPlayer>(), "mIsActive")));
            Tell();
        }
    }

    static void Kill(Controller victim)
    {
        told.Say("kills", Index(victim), victim.damager == null ? -1 : Index(victim.damager));
        told.Ask(own, "KillPlayer", victim);
        Tell();
    }

    static void Tell()
    {
        foreach (CharacterStats stats in players.Select(player => player.GetComponent<CharacterStats>())) told.Say(stats.wins, stats.kills, stats.deaths, stats.suicides, stats.crownSteals);
        told.Say(own.playersAlive.Select(Index), own.LastWinner == null ? -1 : Index(own.LastWinner), Answers.Get<Crown>(own, "crown").crownBarrer == null ? -1 : Index(Answers.Get<Crown>(own, "crown").crownBarrer));
        told.Say(GameManager.inFight, own.enableOnStart[0].activeSelf, Answers.Get<float>(own, "randomWeaponCounter"), Answers.Get<float>(own, "secondsBeforeSuddendeath"), Answers.Get<OnlineRoom>(own, "onlineRoom").hasStarted);
        told.Say(own.winText.gameObject.activeSelf, own.winText.text ?? "nothing", (int)own.winText.color.r);
    }
}
