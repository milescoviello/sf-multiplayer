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
        { typeof(WeaponPickUp), typeof(OfAPickup) },
        { typeof(Fighting), typeof(OfAFighter) },
        { typeof(HealthHandler), typeof(OfTheHealth) },
        { typeof(Controller), typeof(OfTheController) },
        { typeof(BlockHandler), typeof(OfABlock) },
        { typeof(OnlineBox), typeof(OfTheBox) },
        { typeof(OnlineRoom), typeof(OfTheRoom) },
        { typeof(HostLeverHandler), typeof(OfTheLever) },
        { typeof(LoadingScreenManager), typeof(OfTheLoadingScreen) },
        { typeof(OnlinePlayerUI), typeof(OfTheUi) },
        { typeof(WinCounterUI), typeof(OfTheWinCounter) },
        { typeof(LevelSelection), typeof(OfTheLevels) },
        { typeof(WorkshopMapsLoader), typeof(OfTheWorkshop) },
        { typeof(OptionsHolder), typeof(OfTheOptions) },
        { typeof(ChatManager), typeof(OfTheChat) },
        { typeof(PunchForce), typeof(OfTheFist) },
        { typeof(SteamStatsAndAchievements), typeof(OfTheAchievements) },
        { typeof(UnityEngine.Analytics.Analytics), typeof(OfTheAnalytics) },
    };

    public static void Begin()
    {
        foreach (KeyValuePair<Type, Type> own in StandIns)
            foreach (MethodInfo method in own.Value.GetMethods(BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
                if (!method.Name.StartsWith("<")) Engine.Instead(own.Key, method);
    }

    static string Name(UnityEngine.Object own) => own == null ? "null" : own.name;

    public static GameObject Weapon(string name)
    {
        GameObject own = Objects.New(name);
        foreach (Type part in new[] { typeof(WeaponPickUp), typeof(Rigidbody), typeof(ConstantForce) }) Objects.Part(own, part);
        return own;
    }

    static string Hex(byte[] bytes) => "x" + BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant();

    static string Map(MapWrapper map) => map.MapType + ":" + Hex(map.MapData);

    static class OfTheGame
    {
        static void KillPlayer(GameManager game, Controller player)
        {
            int seat = UnityEngine.Object.FindObjectOfType<MultiplayerManager>().PlayerControllers.IndexOf(player);
            Tell("KillPlayer " + Name(player) + " in seat " + seat);
        }

        static int KillAllPlayers(GameManager game, bool network) { Tell("KillAllPlayers"); return PlayersHere; }
        static void DisableAllPlayers(GameManager game) => Tell("DisableAllPlayers");
        static void SaveDevicesForNextGame(GameManager game, List<Controller> players) => Tell("SaveDevicesForNextGame " + string.Join(" ", players.Select(own => Name(own)).ToArray()));
        static void NetworkAllPlayersDiedButOne(GameManager game, MapWrapper map, byte winner) => Tell("NetworkAllPlayersDiedButOne " + Map(map) + " " + winner);
        static void StartMatch(GameManager game, MapWrapper map, bool movePlayers) => Tell("StartMatch " + Map(map) + " " + movePlayers);
        static void RestartGame(GameManager game) => Tell("RestartGame");
        static void StartCountDown(GameManager game) => Tell("StartCountDown");
        static void RevivePlayer(GameManager game, Controller player, bool newMap) => Tell("RevivePlayer " + Name(player));
        static CharacterActions GetNextSavedDeviceForNetwork(GameManager game) { Tell("GetNextSavedDeviceForNetwork"); return null; }
        static GameObject FindWeaponByIndex(GameManager game, int index) => Weapon("number" + index);
        static byte FindWeaponIdByName(GameManager game, string name) => byte.Parse(name.Substring("weapon".Length));
        static GameObject GetWeaponWithIndexAndOverFlow(GameManager game, byte id) => Weapon("weapon" + id);
    }

    static class OfAPickup
    {
        static void ChangeToPresent(WeaponPickUp weapon) => Tell("ChangeToPresent " + Name(weapon));
    }

    static class OfAFighter
    {
        static void PickUpWeapon(Fighting fighter, int id, GameObject weapon) => Tell("PickUpWeapon " + Name(fighter) + " " + id);
        static void SetMovementAbility(Fighting fighter, int ability) => Tell("SetMovementAbility " + Name(fighter) + " " + ability);
        static void SetFightState(Fighting fighter, byte state) => Tell("SetFightState " + Name(fighter) + " " + state);
        static void NetworkPickUpWeapon(Fighting fighter, byte weapon) => Tell("NetworkPickUpWeapon " + Name(fighter) + " " + weapon);
        static void FirePackages(Fighting fighter, ProjectilePackageStruct[] shots, byte weapon) =>
            Tell("FirePackages " + Name(fighter) + " [" + string.Join(" ", shots.Select(own => own.shootPosition.X + "," + own.shootPosition.Y + ":" + own.shootVector.X + "," + own.shootVector.Y + ":" + own.syncIndex).ToArray()) + "] " + weapon);
        static void NetworkThrowWeapon(Fighting fighter, bool justDrop, byte weapon, Vector3 position, Vector3 rotation, Vector3 aim, ushort spawnIndex, ushort syncIndex) =>
            Tell("NetworkThrowWeapon " + Name(fighter) + " " + justDrop + " " + weapon + " " + Objects.Bits(position) + " " + Objects.Bits(rotation) + " " + Objects.Bits(aim) + " " + spawnIndex + " " + syncIndex);
    }

    static class OfTheHealth
    {
        static void ForcedDie(HealthHandler health)
        {
            ConnectedClientData[] clients = UnityEngine.Object.FindObjectOfType<MultiplayerManager>().ConnectedClients;
            int client = Array.FindIndex(clients, own => own != null && own.PlayerObject == health.gameObject);
            Tell("ForcedDie " + Name(health) + " of client " + client);
        }

        static void TakeDamage(HealthHandler health, float damage, byte attacker, bool hasControl) =>
            Tell("TakeDamage " + Name(health) + " " + Objects.Bits(damage) + " by " + attacker + " " + hasControl);
    }

    static class OfTheChat
    {
        static void Talk(ChatManager chat, string text) => Tell("Talk " + Name(chat) + " " + text);
    }

    static class OfTheFist
    {
        static void PlayPunchSound(PunchForce fist) => Tell("PlayPunchSound " + Name(fist));
    }

    static class OfTheAchievements
    {
        static void UnlockAchievement(SteamStatsAndAchievements all, SteamStatsAndAchievements.EAchievement own) => Tell("unlocks " + own);
    }

    static class OfTheController
    {
        static void SetCollision(Controller player, bool enabled) => Tell("SetCollision " + Name(player) + " " + enabled);
        static void OnFallOut(Controller player) => Tell("OnFallOut " + Name(player));
        static void TakeLocalControl(Controller player, CharacterActions actions) => Tell("Controller.TakeLocalControl " + Name(player));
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
        static void OnUpdated(OnlinePlayerUI ui) => Tell("OnUpdated");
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

    static class OfABlock
    {
        static void DoBlock(BlockHandler own) => Tell("DoBlock " + Name(own));
    }

    static class OfTheAnalytics
    {
        static UnityEngine.Analytics.AnalyticsResult CustomEvent(string name) => 0;
        static UnityEngine.Analytics.AnalyticsResult CustomEvent(string name, IDictionary<string, object> data) => 0;
    }
}
