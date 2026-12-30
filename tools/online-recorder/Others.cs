using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using UnityEngine;

static class Others
{
    public static Action<string> Tell = text => { };
    public static int PlayersHere;
    public static ulong[] CustomMaps;
    public static bool NeedsToDownload;

    static readonly Dictionary<Type, Type> StandIns = new Dictionary<Type, Type>
    {
        { typeof(GameManager), typeof(OfTheGame) },
        { typeof(MatchmakingHandler), typeof(OfTheLobby) },
        { typeof(MultiplayerManager), typeof(OfTheManager) },
        { typeof(OnlineBox), typeof(OfTheBox) },
        { typeof(OnlineRoom), typeof(OfTheRoom) },
        { typeof(HostLeverHandler), typeof(OfTheLever) },
        { typeof(LoadingScreenManager), typeof(OfTheLoadingScreen) },
        { typeof(OnlinePlayerUI), typeof(OfTheUi) },
        { typeof(WinCounterUI), typeof(OfTheWinCounter) },
        { typeof(LevelSelection), typeof(OfTheLevels) },
        { typeof(WorkshopMapsLoader), typeof(OfTheWorkshop) },
        { typeof(OptionsHolder), typeof(OfTheOptions) },
        { typeof(NetworkPlayer), typeof(OfAPlayer) },
        { typeof(NetworkSyncableObject), typeof(OfAnObject) },
        { typeof(UnityEngine.Analytics.Analytics), typeof(OfTheAnalytics) },
    };

    public static void Begin()
    {
        foreach (KeyValuePair<Type, Type> own in StandIns)
            foreach (MethodInfo method in own.Value.GetMethods(BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
                if (!method.Name.StartsWith("<")) Engine.Instead(own.Key, method);
    }

    static string Name(UnityEngine.Object own) => own == null ? "null" : own.name;

    static string Hex(byte[] bytes) => "x" + BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant();

    static string Map(MapWrapper map) => map.MapType + ":" + Hex(map.MapData);

    static class OfTheGame
    {
        static void KillPlayer(GameManager game, Controller player) => Tell("KillPlayer " + Name(player));
        static int KillAllPlayers(GameManager game, bool network) { Tell("KillAllPlayers"); return PlayersHere; }
        static void DisableAllPlayers(GameManager game) => Tell("DisableAllPlayers");
        static void SaveDevicesForNextGame(GameManager game, List<Controller> players) => Tell("SaveDevicesForNextGame " + string.Join(" ", players.Select(own => Name(own)).ToArray()));
        static void NetworkAllPlayersDiedButOne(GameManager game, MapWrapper map, byte winner) => Tell("NetworkAllPlayersDiedButOne " + Map(map) + " " + winner);
        static void StartMatch(GameManager game, MapWrapper map, bool movePlayers) => Tell("StartMatch " + Map(map) + " " + movePlayers);
        static byte FindWeaponIdByName(GameManager game, string name) => byte.Parse(name.Substring("weapon".Length));
        static GameObject GetWeaponWithIndexAndOverFlow(GameManager game, byte id) { GameObject own = Objects.New("weapon" + id); Objects.Part(own, typeof(WeaponPickUp)); return own; }
    }

    static class OfTheLobby
    {
        static void TryReconnect(MatchmakingHandler lobby) => Tell("TryReconnect");
        static bool Disconnect(MatchmakingHandler lobby, bool showScreen) { Tell("Disconnect " + showScreen); return showScreen; }
    }

    static class OfTheManager
    {
        static GameObject SpawnPlayerDummy(MultiplayerManager manager, byte seat)
        {
            Tell("SpawnPlayerDummy " + seat);
            return Objects.Body("dummy" + seat);
        }

        static void OnWeaponSpawned(MultiplayerManager manager, WeaponPickUp weapon, ushort id, ushort syncIndex, bool initSyncableObject) =>
            Tell("OnWeaponSpawned " + Name(weapon) + " " + id + " " + syncIndex);
    }

    static class OfTheBox
    {
        static void PlayBoxAnimation(OnlineBox box) => Tell("PlayBoxAnimation");
    }

    static class OfTheRoom
    {
        static void GoBack(OnlineRoom room) => Tell("GoBack");
    }

    static class OfTheLever
    {
        static void SetLeverActive(HostLeverHandler lever) => Tell("SetLeverActive");
    }

    static class OfTheLoadingScreen
    {
        static void LoadForSeconds(LoadingScreenManager screen, float seconds) => Tell("LoadForSeconds " + seconds);
        static void StopLoading(LoadingScreenManager screen) => Tell("StopLoading");
        static void LoadThenFail(LoadingScreenManager screen, ConnectionErrorType type, string extra) => Tell("LoadThenFail " + type + " " + extra);
    }

    static class OfTheUi
    {
        static void Init(OnlinePlayerUI ui) => Tell("Init");
        static void TextStay(OnlinePlayerUI ui) => Tell("TextStay");
    }

    static class OfTheWinCounter
    {
        static void RefreshWinTexts(WinCounterUI ui) => Tell("RefreshWinTexts");
    }

    static class OfTheLevels
    {
        static void RemoveAllLocalMapsFromWorkshopCycle(LevelSelection levels) => Tell("RemoveAllLocalMapsFromWorkshopCycle");
        static PlayableWorkshopLevel[] GetAllCustomMapsActive(LevelSelection levels, bool includeLocalMaps) => CustomMaps.Select(own => new PlayableWorkshopLevel { MapID = own }).ToArray();
    }

    static class OfTheWorkshop
    {
        static bool NewMapCycleLoaded(WorkshopMapsLoader loader, ulong[] maps, Action then, bool silentDownload)
        {
            Tell("NewMapCycleLoaded " + string.Join(" ", maps.Select(own => own.ToString()).ToArray()));
            return NeedsToDownload;
        }
    }

    static class OfTheOptions
    {
        static void NetworkOptionsChanged(byte[] data) => Tell("NetworkOptionsChanged " + Hex(data));
    }

    static class OfAPlayer
    {
        static void SetActive(NetworkPlayer player, bool active) => Tell("SetActive " + Name(player));
    }

    static class OfAnObject
    {
        static void UpdateHost(NetworkSyncableObject own) => Tell("UpdateHost " + Name(own));
    }

    static class OfTheAnalytics
    {
        static UnityEngine.Analytics.AnalyticsResult CustomEvent(string name) => 0;
        static UnityEngine.Analytics.AnalyticsResult CustomEvent(string name, IDictionary<string, object> data) => 0;
    }
}
