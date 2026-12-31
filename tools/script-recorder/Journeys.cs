using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;
using UnityEngine.SceneManagement;

/// `GameManager` between two maps: time slows down, the next map loads, players fly there while the maps slide, and the
/// fight begins, at once or after a countdown.
static class Journeys
{
    static readonly Dictionary<IntPtr, bool> Held = new Dictionary<IntPtr, bool>();

    static Answers told;
    static GameManager own;
    static GameObject holder;
    static List<Controller> players;
    const byte Known = 7, Unknown = 8;

    static int asked;
    static CodeStateAnimation nameOfTheMap;

    delegate void GiveScene(IntPtr own, IntPtr scene);
    delegate IntPtr GiveName(int scene);

    public static void Begin()
    {
        Engine.On("GameObject::INTERNAL_get_scene", new GiveScene((own, scene) => System.Runtime.InteropServices.Marshal.WriteInt32(scene, 1)));
        Engine.On("SceneManagement.Scene::GetNameInternal", new GiveName(scene => Engine.Address("MainScene")));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action[] undo =
        {
            Engine.Instead(typeof(SceneManager), new Action<int, LoadSceneMode>(LoadScene).Method),
            Engine.Instead(typeof(SceneManager), new Func<int, bool>(UnloadScene).Method),
            Engine.Instead(typeof(SceneManager), new Func<int, Scene>(GetSceneByBuildIndex).Method),
            Engine.Instead(typeof(LevelSelection), new Func<LevelSelection, MapWrapper, Action<float>, bool>(LoadCustomLevel).Method),
            Engine.Instead(typeof(LoadingScreenManager), new Action<LoadingScreenManager, ConnectionErrorType, string>(LoadThenFail).Method),
            Engine.Instead(typeof(Controller), new Action<Controller, bool>(SetCollision).Method),
            Engine.Instead(typeof(Controller), new Action<Controller>(OnUnloadMap).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, bool>(SetActive).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager>(CheckForGroundWeapons).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager>(UpdateUI).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager>(InitMapDataObjects).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager>(InitSyncedObjects).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager>(ReadyUp).Method),
            Engine.Instead(typeof(P2PStatistics), new Action(StartRecording).Method),
            Engine.Instead(typeof(CountDown), new Action<CountDown>(Countdown).Method),
            Engine.Instead(typeof(WinCounterUI), new Action<WinCounterUI>(RefreshWinTexts).Method),
            Engine.Instead(typeof(SteamStatsAndAchievements), new Action<SteamStatsAndAchievements>(CleanUpAndStoreStats).Method),
            Engine.Instead(typeof(CustomMapInfoSubscriberHandler), new Action<CustomMapInfoSubscriberHandler>(ShowSubscribe).Method),
            Engine.Instead(typeof(CustomMapInfoSubscriberHandler), new Action<CustomMapInfoSubscriberHandler>(HideSubscribe).Method),
            Engine.Instead(typeof(CustomMapInfoSubscriberHandler), new Action<CustomMapInfoSubscriberHandler, MapWrapper>(AssignNewMap).Method),
        };
        Objects.StandsStill = (body, on) => Held[body] = on;
        answers.Row("GameManager.StartMapSequence", 8, _ => Travel());
        Objects.StandsStill = (body, on) => { };
        foreach (Action one in undo) one();
        Answers.Set(typeof(SceneManager), "sceneLoaded", null);
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", null);
        TimeHandler.managerTime = TimeHandler.pauseTime = 1f;
        GameManager.stillInMenu = true;
        GameManager.inFight = false;
        GameManager.playersBeingMoved = 0;
    }

    static void LoadScene(int scene, LoadSceneMode mode) => asked = scene;

    static bool UnloadScene(int scene)
    {
        foreach (MapInfo map in Objects.Every<MapInfo>().Where(map => map.name == "map" + scene).ToArray()) UnityEngine.Object.DestroyImmediate(map.gameObject);
        return true;
    }

    /// The game makes it at once, a frame before ours. Nothing moves, looks for a map or draws one in between.
    static bool LoadCustomLevel(LevelSelection levels, MapWrapper map, Action<float> changesTheSize)
    {
        if (map.MapData[0] != Known) return false;
        changesTheSize(20f);
        asked = Known;
        return true;
    }

    static void LoadThenFail(LoadingScreenManager screen, ConnectionErrorType why, string more) => told.Say("fails", why);

    static Scene GetSceneByBuildIndex(int scene) => default;

    static void SetCollision(Controller player, bool on) { }

    static void OnUnloadMap(Controller player) { }

    static void SetActive(NetworkPlayer player, bool on) { }

    static void CheckForGroundWeapons(MultiplayerManager manager) { }

    static void InitMapDataObjects(MultiplayerManager manager) { }

    static void InitSyncedObjects(MultiplayerManager manager) { }

    static void StartRecording() { }

    static void Countdown(CountDown digits) { }

    static void CleanUpAndStoreStats(SteamStatsAndAchievements stats) { }

    static void RefreshWinTexts(WinCounterUI wins) { }

    static void UpdateUI(MultiplayerManager manager) => told.Say("updates the interface");

    static void ReadyUp(MultiplayerManager manager) => told.Say("is ready");

    static void ShowSubscribe(CustomMapInfoSubscriberHandler info) => told.Say("offers to subscribe");

    static void HideSubscribe(CustomMapInfoSubscriberHandler info) => told.Say("takes the offer back");

    static void AssignNewMap(CustomMapInfoSubscriberHandler info, MapWrapper map) => told.Say("names", map);

    static AnimationCurve Steps(float from, float to) =>
        new AnimationCurve(Enumerable.Range(0, 5).Select(step => new Keyframe(step / 4f, from + (to - from) * (step / 4f))).ToArray());

    static Controller Player(int index)
    {
        GameObject body = Objects.New("p" + index);
        foreach (Type part in new[] { typeof(CharacterInformation), typeof(Controller), typeof(HealthHandler), typeof(GrabHandler), typeof(Fighting), typeof(NetworkPlayer), typeof(SetMovementAbility) }) Objects.Part(body, part);
        GameObject hip = Objects.In(body, "hip");
        foreach (Type part in new[] { typeof(Rigidbody), typeof(Hip), typeof(DragHandler) }) Objects.Part(hip, part);
        var ability = body.GetComponent<SetMovementAbility>();
        ability.abilities = new MovementAbility[0];
        Answers.Set(ability, "health", body.GetComponent<HealthHandler>());
        Answers.Set(ability, "controller", body.GetComponent<Controller>());
        Answers.Set(ability, "anim", Objects.In<CodeStateAnimation>(body, "bar"));
        var own = body.GetComponent<Controller>();
        Answers.Set(own, "mHasControl", !Dice.Chance(3));
        return own;
    }

    static void Prepare()
    {
        Levels.Start();
        Curves.Clear();
        Held.Clear();
        asked = 0;
        Options.Network(online: Dice.Chance(), hosts: true, isPublic: false);
        TimeHandler.managerTime = TimeHandler.pauseTime = 1f;
        OptionsHolder.weaponsSpawn = 2;
        GameManager.stillInMenu = true;
        GameManager.inFight = false;
        own = Objects.New<GameManager>("game");
        Objects.In(own.gameObject, "Map");
        Answers.Set(typeof(GameManager), "_instance", own);
        own.lastMapNumber = new MapWrapper { MapType = 0, MapData = new byte[4] };
        own.enableOnStart = own.disableOnStart = new GameObject[0];
        own.movePlayerCurve = Steps(0f, 1f);
        own.movePlayerTime = 2f;
        holder = Objects.New("maps");
        holder.transform.localPosition = new Vector3(0f, 0f, -40f);
        var slides = (CodeStateAnimation)Objects.Part(holder, typeof(CodeStateAnimation));
        slides.useX = slides.useY = false;
        slides.scaleWithTimeScale = true;
        slides.curve = Steps(40f, 0f);
        slides.curve2 = Steps(0f, 40f);
        // Every object here has the place of a screen element, the holder of the maps has none in the game.
        Answers.Call(slides, "Start");
        Answers.Set(slides, "rectTrans", null);
        Answers.Set(slides, "baseZ", holder.transform.localPosition.z);
        own.mapAnimation = slides;
        own.winText = Objects.New<TMPro.TextMeshProUGUI>("words");
        own.GameCanvas = Objects.New("canvas");
        Answers.Set(own, "m_CameraAspectFix", Objects.New<AspectFix>("camera"));
        Answers.Set(own, "mWaitTextAnimator", Objects.New<CodeStateAnimation>("waits"));
        Answers.Get<CodeStateAnimation>(own, "mWaitTextAnimator").state1 = false;
        Answers.Set(own, "mCountDownHandler", Objects.New<CountDown>("digits"));
        Objects.New<LoadingScreenManager>("loading");
        Answers.Set(own, "levelSelector", Objects.New<LevelSelection>("levels"));
        Answers.Set(Answers.Get<LevelSelection>(own, "levelSelector"), "m_WorkshopLoader", Objects.New<WorkshopMapsLoader>("loader"));
        nameOfTheMap = Objects.New<CodeStateAnimation>("name");
        nameOfTheMap.state1 = false;
        Answers.Set(own, "m_CustomMapInfoHandler", Objects.New<CustomMapInfoSubscriberHandler>("info"));
        Answers.Set(Answers.Get<CustomMapInfoSubscriberHandler>(own, "m_CustomMapInfoHandler"), "m_MapInfoAnim", nameOfTheMap);
        own.mMultiplayerManager = Objects.New<MultiplayerManager>("network");
        Answers.Set(own, "mNetworkManager", own.mMultiplayerManager);
        Answers.Set(typeof(SteamStatsAndAchievements), "_instance", Objects.New<SteamStatsAndAchievements>("stats"));
        players = Enumerable.Range(0, 1 + Dice.Roll(4)).Select(Player).ToList();
        own.playersAlive = players.ToList();
        var handler = Objects.New<ControllerHandler>("players");
        handler.players = players.ToList();
        Answers.Set(own.mMultiplayerManager, "m_Players", players.ToList());
        Answers.Set(handler, "mNetworkManager", own.mMultiplayerManager);
        Answers.Set(own, "controllerHandler", handler);
    }

    static void Make(string name)
    {
        var map = Objects.New<MapInfo>(name);
        map.spawnPoints = new[] { Objects.In(map.gameObject, "one").transform, Objects.In(map.gameObject, "two").transform };
    }

    static MapWrapper Next(int trip)
    {
        int kind = Dice.Roll(4);
        if (trip == 0 || kind > 1) return new MapWrapper { MapType = 0, MapData = BitConverter.GetBytes(1 + trip % 2) };
        return new MapWrapper { MapType = 2, MapData = BitConverter.GetBytes((ulong)(kind == 0 && trip == 1 ? Known : Unknown)) };
    }

    static void ComesInTheNextFrame()
    {
        if (asked == 0) return;
        int scene = asked;
        asked = 0;
        Make("map" + scene);
        if (scene == Known) return;
        told.Say("map", scene, "is there");
        Answers.Get<UnityAction<Scene, LoadSceneMode>>(typeof(SceneManager), "sceneLoaded")(default, LoadSceneMode.Additive);
        Answers.Set(typeof(SceneManager), "sceneLoaded", null);
    }

    static void Travel()
    {
        Prepare();
        for (int trip = 0; trip < 3; trip++)
        {
            int frames = Dice.Of(320, 400);
            told.Say("trip", trip);
            MapWrapper next = Next(trip);
            own.StartMatch(next, MovePlayers: !Dice.Chance(3));
            Tell();
            int fall = Dice.Roll(frames), who = Dice.Roll(players.Count);
            for (int i = 0; i < frames; i++)
            {
                if (i == fall && MatchmakingHandler.IsNetworkMatch) DieAtTheChangeOfMaps(players[who].GetComponent<HealthHandler>());
                float seconds = Dice.Of(1, 1, 2) / 64f;
                Objects.EndAFrame();
                Objects.BeginAFrame(seconds * Time.timeScale, seconds);
                foreach (Controller player in players) HoldSomething(player);
                ComesInTheNextFrame();
                Objects.Send(holder.GetComponent<CodeStateAnimation>(), "Update");
                Time.timeScale = TimeHandler.managerTime;
                Objects.GoOnWithTheRoutines();
                Objects.EndTheFrame();
                Tell();
            }
            if (next.MapData[0] == Unknown) break;
        }
        if (own.playersAlive.Count > 0 && Dice.Chance()) own.playersAlive.RemoveAt(0);
        own.DisableAllPlayers();
        told.Say(players.Select(player => player.gameObject.activeSelf));
    }

    static void HoldSomething(Controller player)
    {
        player.GetComponentInChildren<DragHandler>().extraDrag = 1f;
        Answers.Set(player.GetComponent<Fighting>(), "mRequestedThrow", true);
    }

    static bool HoldsNothing(Controller player) =>
        player.GetComponentInChildren<DragHandler>().extraDrag == 0f && !Answers.Get<bool>(player.GetComponent<Fighting>(), "mRequestedThrow");

    static void DieAtTheChangeOfMaps(HealthHandler health)
    {
        health.GetComponent<CharacterInformation>().isDead = health.FirstDeathFlag = true;
        Answers.Set(health, "DeathFlagTime", Time.unscaledTime);
    }

    static void Tell()
    {
        if (nameOfTheMap.state1) told.Say("hides the name of the map");
        nameOfTheMap.state1 = false;
        if (players.All(HoldsNothing)) told.Say("disarms the players");
        MapInfo map = own.currentMapInfo;
        told.Say(TimeHandler.managerTime, own.isLoading, GameManager.inFight, GameManager.stillInMenu, own.lastMapNumber, own.playersAlive.Count, players.Select(player => player.GetComponent<CharacterInformation>().isDead), players.Select(player => player.GetComponent<HealthHandler>().FirstDeathFlag));
        told.Say(holder.transform.localPosition.z, own.mapAnimation.state1, own.mapAnimation.isAnimating, map != null && map.gameObject.activeSelf, Objects.Every<MapInfo>().Count());
        told.Say(Answers.Get<CodeStateAnimation>(own, "mWaitTextAnimator").state1, Answers.Get<bool>(own, "mPlayingCountdown"), Held.TryGetValue(Engine.Address(players[0].GetComponentInChildren<Hip>().GetComponent<Rigidbody>()), out bool held) && held, own.LastAppliedScale);
    }
}
