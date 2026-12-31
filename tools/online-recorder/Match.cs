using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Reflection;
using System.Runtime.Serialization;
using Landfall.Network.Sockets;
using Lidgren.Network;
using Steamworks;
using UnityEngine;

class Match
{
    const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly;

    readonly List<string> told = new List<string>();
    readonly Dictionary<string, object> things = new Dictionary<string, object>();
    readonly bool isOnSockets;
    readonly MonoBehaviour manager;
    readonly MultiplayerManager steamManager;
    readonly P2PStatistics statistics;
    object it;
    readonly GameManager game;

    public Match(bool isOnSockets)
    {
        this.isOnSockets = isOnSockets;
        Objects.Clear();
        Objects.ClearTheFigures();
        Objects.ClearTheThings();
        Steam.Clear();
        Objects.Tell = Steam.Tell = Others.Tell = told.Add;
        Others.PlayersHere = 1;
        Others.CustomMaps = new ulong[0];
        Others.NeedsToDownload = false;
        steamManager = Objects.New<MultiplayerManager>("manager");
        manager = isOnSockets ? Objects.New<MultiplayerManagerSockets>("manager") : (MonoBehaviour)steamManager;
        played = manager;
        game = Objects.New<GameManager>("game");
        var lobby = Objects.New<MatchmakingHandler>("lobby");
        Set(lobby, "m_Lobby", new CSteamID(Steam.Lobby));
        Set(typeof(MatchmakingHandler), "_instance", lobby);
        Set(typeof(MatchmakingHandler), "mHasTriedJoiningOnline", false);
        Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
        Set(typeof(OptionsHolder), "HP", 1);
        OptionsHolder.chat = 0;
        Call("set_LastTimeStamp", new[] { "0" });
        Set(typeof(NetworkPlayer), "mLocalChatManager", null);
        Set(typeof(NetworkSyncableObject), "mHasControl", false);
        Set(typeof(UpdateIndexHandler), "m_updateIndex", -1);
        Set(typeof(UpdateIndexHandler), "<FRAME_UPDATE_INDEX>k__BackingField", 0);
        Set(typeof(UpdateIndexHandler), "<FRAME_UPDATE_INDEX_FIXED>k__BackingField", 0);
        game.mMultiplayerManager = steamManager;
        Set(typeof(SteamStatsAndAchievements), "_instance", Objects.New<SteamStatsAndAchievements>("achievements"));
        Set(lobby, "mMultiplayerManager", steamManager);
        foreach (string answer in new[] { "OnLobbyEnterCallResult", "OnLobbyMatchListCallResult", "OnLobbyCreatedCallResult" })
            Set(lobby, answer, Activator.CreateInstance(FieldOf(lobby, answer).FieldType, new object[] { null }));
        var packets = Objects.New<P2PPackageHandler>("packets");
        Set(packets, "mHasHandler", true);
        Set(packets, "mNetworkHandler", steamManager);
        SetOnBoth("mPacketHandler", packets);
        game.P2PPackageHandler = packets;
        statistics = Objects.New<P2PStatistics>("statistics");
        Objects.New<SyncableObjectManager>("synced").mMultiplayerManager = steamManager;
        Objects.New<UpdateIndexHandler>("indexes");
        Set(typeof(P2PStatistics), "mPackageTypeStats", new Dictionary<P2PPackageHandler.MsgType, PacketTypeStatisticsWrap>());
        Set(typeof(P2PStatistics), "mIsRecording", false);
        Call("statistics.Awake", new string[0]);
        SetOnBoth("mMatchmakingHandler", lobby);
        SetOnBoth("mGameManager", game);
        Set(typeof(GameManager), "inFight", false);
        game.lastMapNumber = new MapWrapper { MapType = 0, MapData = new byte[4] };
        Set(typeof(GameManager), "_instance", game);
        SetOnBoth("mGameUI", Objects.New<OnlinePlayerUI>("ui"));
        var steam = Objects.New<SteamManager>("steam");
        Set(steam, "m_bInitialized", true);
        Set(typeof(SteamManager), "s_instance", steam);
        Set(typeof(MatchmakingHandler), "mLobbyType", ELobbyType.k_ELobbyTypePrivate);
        Set(typeof(OnlineBox), "mJoined", false);
        Set(typeof(OptionsHolder), "maps", 0);
        var assets = Objects.New<MultiplayerManagerAssets>("assets");
        Set(assets, "m_PlayerPrefab", Objects.New("player"));
        Set(assets, "m_Colors", Enumerable.Range(0, 4).Select(Objects.Paint).ToArray());
        typeof(MultiplayerManagerAssets).GetMethod("Awake", Any).Invoke(assets, null);
        Set(typeof(LevelEditor.ResourcesManager), "_instance", Objects.New<LevelEditor.ResourcesManager>("resources"));
        Set(typeof(P2PPackageHandler), "_instance", packets);
        Network.Clear();
        if (isOnSockets) Network.GiveBothPeers();
        Objects.New<OnlineRoom>("room");
        Objects.New<HostLeverHandler>("lever");
        Objects.New<LoadingScreenManager>("loading");
        Objects.New<LevelSelection>("levels");
        Objects.New<WinCounterUI>("wins");
        var choice = Objects.New<WeaponSelectionHandler>("choice");
        Set(choice, "m_WeaponObjects", Enumerable.Range(0, 8).Select(own => Others.Weapon("choice" + own)).ToArray());
        SetOnBoth("mWeaponSelectionHandler", choice);
        Set(manager, "m_PlayerPrefab", assets.PlayerPrefab);
        Set(manager, "m_Colors", assets.Colors);
        Set(typeof(WorkshopMapsLoader), "_instance", Objects.New<WorkshopMapsLoader>("workshop"));
        Set(manager, "mDefaultWeaponPickUp", Objects.New<WeaponPickUp>("default weapon"));
        Set(manager, "mDefaultSyncableObject", Objects.New<NetworkSyncableObject>("default object"));
    }

    public string Play(string steps)
    {
        foreach (string step in steps.Split(new[] { "; " }, StringSplitOptions.None))
        {
            string[] words = step.Split(' ');
            try
            {
                if (!Prepare(words[0], words.Skip(1).ToArray())) Call(words[0], words.Skip(1).ToArray());
            }
            catch (Exception failed)
            {
                throw new InvalidOperationException("the step " + step, failed);
            }
        }
        return string.Join("; ", told.ToArray());
    }

    bool Prepare(string what, string[] with)
    {
        switch (what)
        {
            case "own": Steam.Own = Steam.User(with[0]); return true;
            case "owner": Steam.Owner = Steam.User(with[0]); return true;
            case "members": Steam.Members.AddRange(with.Select(Steam.User)); return true;
            case "limit": Steam.Limit = int.Parse(with[0]); return true;
            case "realtime": Steam.RealTime = uint.Parse(with[0]); return true;
            case "clients": Set(manager, "mConnectedClients", isOnSockets ? with.Select(Connected).ToArray() : (object)with.Select(Client).ToArray()); return true;
            case "fight": Set(typeof(GameManager), "inFight", true); return true;
            case "frame": Objects.Frame(float.Parse(with[0], CultureInfo.InvariantCulture)); return true;
            case "player": Set(manager, "mLocalPlayerIndex", byte.Parse(with[0])); return true;
            case "type": Set(typeof(MatchmakingHandler), "mLobbyType", Enum.Parse(typeof(ELobbyType), "k_ELobbyType" + with[0])); return true;
            case "lobby": Set(Get(manager, "mMatchmakingHandler"), "m_Lobby", new CSteamID(ulong.Parse(with[0]))); return true;
            case "weapon": ((Dictionary<ushort, WeaponPickUp>)Get(manager, "mSpawnedWeapons")).Add(ushort.Parse(with[0]), (WeaponPickUp)Thing(with[1], typeof(WeaponPickUp))); return true;
            case "spawnables": Set(manager, "m_NetworkSpawnableObjects", with.Select(Spawnable).ToArray()); return true;
            case "at": Objects.Time = float.Parse(with[0], CultureInfo.InvariantCulture); return true;
            case "map": game.lastMapNumber = (MapWrapper)Value(with[0], typeof(MapWrapper)); return true;
            case "saved": Set(game, "mSavedDevicesForNetwork", new List<CharacterActions>(new CharacterActions[int.Parse(with[0])])); return true;
            case "alive": Set(game, "playersAlive", new List<Controller>(new Controller[int.Parse(with[0])])); return true;
            case "make": it = Activator.CreateInstance(TypeCalled(with[0]), Any, null, Values(TypeCalled(with[0]).GetConstructors(Any), with.Skip(1).ToArray()), null); return true;
            case "set": Set(Owner(with[0]), with[0].Split('.').Last(), Value(with[1], FieldOf(Owner(with[0]), with[0].Split('.').Last()).FieldType)); return true;
            case "pings": told.Add("pings " + string.Join(" ", Clients().Select(own => Text(Get(own, "mPingInMs"))).ToArray())); return true;
            case "tag": Objects.New<MapInfoOnlineTag>("tag"); return true;
            case "needs": WorkshopMapsLoader.Instance.m_lastMapNeededDownloading = true; return true;
            case "refuses": Steam.Refuses = true; return true;
            case "steamless": Set(Objects.FirstOf<SteamManager>(), "m_bInitialized", false); return true;
            case "roll": Objects.NextRoll = int.Parse(with[0]); return true;
            case "mail": Steam.Post(int.Parse(with[0]), Steam.User(with[1]), Bytes(with[2])); return true;
            case "found": Find(with); return true;
            case "event": Hear(with[0], with.Skip(1).ToArray()); return true;
            case "log": Objects.Logs = true; return true;
            case "box": Set(Objects.New<OnlineBox>("box"), "mLoadingScreenManager", Objects.FirstOf<LoadingScreenManager>()); return true;
            case "at-limb": Objects.Put(Objects.Limb(BodyIn(with[0]), int.Parse(with[1])), Place(with[2])); return true;
            case "at-root": Objects.Put(BodyIn(with[0]), Place(with[1])); return true;
            case "speed": Objects.Speed(Objects.Limb(BodyIn(with[0]), 0), Place(with[1])); return true;
            case "stick": Set(BodyIn(with[0]).GetComponent<Controller>(), "mPlayerActions", Stick(with[1])); return true;
            case "shots": Set(BodyIn(with[0]).GetComponent<Fighting>(), "mProjectilePackages", with.Skip(1).Select(Shot).ToList()); return true;
            case "damager": BodyIn(with[0]).GetComponent<Controller>().damager = BodyIn(with[1]).GetComponent<Controller>(); return true;
            case "indexes": told.Add("indexes " + string.Join(" ", BodyIn(with[0]).GetComponentsInChildren<RigidBodyIndexHolder>().Select(own => own.Index.ToString()).ToArray())); return true;
            case "short": Rounded(with, own => { var both = new ShortVector2(new Vector3(0f, own, own)); return both.X + "/" + new ShortVector2(new Vector2(own, own)).Y; }); return true;
            case "byte": Rounded(with, own => { var both = new ByteVector2(new Vector3(0f, own, own)); return both.X + "/" + new ByteVector2(new Vector2(own, own)).Y + "/" + new ByteVector2(new Vector3(0f, own, own), true).Y; }); return true;
            case "thing": Objects.Synced(with[0], ushort.Parse(with[1]), int.Parse(with[2]), with.Skip(3).ToArray()); return true;
            case "at-thing": Objects.Put(SyncedCalled(with[0]).gameObject, Place(with[1])); return true;
            case "turn-thing": Objects.TurnTo(SyncedCalled(with[0]).gameObject, with[1].Split(',').Select(Share).ToArray()); return true;
            case "body-of-thing": MoveTheBodyOf(SyncedCalled(with[0]), Place(with[1]), Place(with[2])); return true;
            case "hold-thing": Objects.Hold(SyncedCalled(with[0]).gameObject); return true;
            case "off-thing": Objects.SwitchOff(SyncedCalled(with[0]).gameObject); return true;
            case "match": game.matchTime = Share(with[0]); return true;
            case "things": told.Add("things " + string.Join(" ", ((Dictionary<ushort, NetworkSyncableObject>)Get(manager, "mSpawnedSyncableObjects")).Values.Select(InWords).ToArray())); return true;
            case "look": told.Add(with[0] + " " + Exact(Get(Owner(with[0]), with[0].Split('.').Last()))); return true;
            case "numbers": told.Add("numbers " + string.Join(" ", ((Dictionary<ushort, WeaponPickUp>)Get(manager, "mSpawnedWeapons")).Values.Select(own => Text(own) + own.NetworkSpawnIndex).ToArray())); return true;
            case "ground": Ground(with[0], with[1]); return true;
            case "facts": SetFacts(ushort.Parse(with[0]), int.Parse(with[1]), int.Parse(with[2]), with[3] == "true"); return true;
            case "part": Do("AddMapDataObject", SyncedPart.At(with[0]).GetStartPos(), SyncedPart.Last); return true;
            case "wake-part": SyncedPart.Wake(Place(with[0]), Bytes(with[1])); return true;
            case "blocker": Objects.Part(BodyIn(with[0]), typeof(BlockHandler)); return true;
            case "known": Know(ushort.Parse(with[0]), ushort.Parse(with[1]), with[2]); return true;
            case "here": Others.PlayersHere = int.Parse(with[0]); return true;
            case "custom": Others.CustomMaps = with.Select(ulong.Parse).ToArray(); return true;
            case "downloads": Others.NeedsToDownload = true; return true;
            case "lobbydata": Steam.LobbyData[with[0]] = with[1]; return true;
            case "bodies": Seat(with); return true;
            case "stats": SetStats(with); return true;
            case "wins": told.Add("wins " + string.Join(" ", Clients().Select(BodyOf).Where(own => own != null).Select(StatsOf).ToArray())); return true;
            case "seats": told.Add("seats " + string.Join(" ", Clients().Select(BodyOf).Select(own => own == null ? "." : own.name).ToArray()) + " / " + string.Join(" ", (Players).Select(own => own == null ? "." : own.name + own.playerID).ToArray())); return true;
            case "see": told.Add(with[0] + " " + Text(Get(manager, with[0]))); return true;
            default: return Network.Prepare(what, with);
        }
    }

    void Ground(string at, string name)
    {
        GameObject own = Others.Weapon(name);
        Objects.Part(own, typeof(NetworkSyncableObject));
        Do("AddPreSpawnedWeapon", Value(at, typeof(Vector2)), own.GetComponent<WeaponPickUp>());
    }

    void SetFacts(ushort id, int weaponId, int ability, bool isUnending)
    {
        WeaponPickUp weapon = ((Dictionary<ushort, WeaponPickUp>)Get(manager, "mSpawnedWeapons"))[id];
        weapon.id = weaponId;
        weapon.sendTheMovementAbility = ability;
        weapon.unEnding = isUnending;
    }

    void Know(ushort id, ushort syncIndex, string weaponId)
    {
        GameObject own = Objects.New("weapon" + weaponId);
        var weapon = (WeaponPickUp)Objects.Part(own, typeof(WeaponPickUp));
        weapon.InitNetwork(id);
        Set(Objects.Part(own, typeof(NetworkSyncableObject)), "m_Index", syncIndex);
        ((Dictionary<ushort, WeaponPickUp>)Get(manager, "mSpawnedWeapons")).Add(id, weapon);
    }

    static void Find(string[] lobbies)
    {
        foreach (string[] own in lobbies.Select(own => own.Split(':')))
        {
            Steam.Found.Add(ulong.Parse(own[0]));
            Steam.LobbyData[own[0] + " Version"] = own[1];
        }
    }

    static void MoveTheBodyOf(NetworkSyncableObject own, Vector3 at, Vector3 speed)
    {
        GameObject body = own.GetComponentInChildren<Rigidbody>().gameObject;
        Objects.Put(body, at);
        Objects.Speed(body, speed);
    }

    static NetworkSyncableObject SyncedCalled(string name) => Objects.Every<NetworkSyncableObject>().First(own => own.name == name);

    static string InWords(NetworkSyncableObject own) =>
        own.name + ":" + own.Index + ":" + Get(own, "m_SyncRotation") + ":" + Convert.ToString(own.DontSyncForSeconds, CultureInfo.InvariantCulture) + ":" + own.ListeningForPackages;

    static MonoBehaviour played;

    public static List<Controller> Players => (List<Controller>)Get(played, "m_Players");

    public static object[] Clients() => (object[])Get(played, "mConnectedClients");

    public static GameObject BodyOf(object client) => client == null ? null : (GameObject)Get(client, "PlayerObject");

    GameObject BodyIn(string seat) => BodyOf(Clients()[int.Parse(seat)]);

    Vector3 Place(string text) => (Vector3)Value(text, typeof(Vector3));

    static float Share(string text) => float.Parse(text, CultureInfo.InvariantCulture);

    static CharacterActions Stick(string y)
    {
        var stick = (InControl.TwoAxisInputControl)FormatterServices.GetUninitializedObject(typeof(InControl.TwoAxisInputControl));
        Set(stick, "<Y>k__BackingField", Share(y));
        var actions = (CharacterActions)FormatterServices.GetUninitializedObject(typeof(CharacterActions));
        actions.Movement = stick;
        return actions;
    }

    ProjectilePackageStruct Shot(string text)
    {
        string[] own = text.Split(':');
        return new ProjectilePackageStruct { shootPosition = new ShortVector2(Place(own[0])), shootVector = new ByteVector2(Place(own[1])), syncIndex = ushort.Parse(own[2]) };
    }

    void Rounded(string[] bits, Func<float, string> how) =>
        told.Add(string.Join(" ", bits.Select(own => how(BitConverter.ToSingle(BitConverter.GetBytes(Convert.ToInt32(own, 16)), 0))).ToArray()));

    void Seat(string[] names)
    {
        for (int i = 0; i < names.Length; i++)
        {
            if (names[i] == ".") continue;
            GameObject body = Objects.Body(names[i]);
            Set(Clients()[i], "PlayerObject", body);
            Players[i] = body.GetComponent<Controller>();
        }
    }

    static readonly string[] Counted = { "wins", "kills", "deaths", "suicides", "falls", "crownSteals", "bulletsHit", "bulletsMissed", "bulletsShot", "blocks", "punchesLanded", "weaponsPickedUp", "weaponsThrown" };

    void SetStats(string[] with)
    {
        var stats = BodyIn(with[0]).GetComponent<CharacterStats>();
        for (int i = 0; i < Counted.Length; i++) Set(stats, Counted[i], int.Parse(with[1]) + i);
    }

    static string StatsOf(GameObject player)
    {
        var stats = player.GetComponent<CharacterStats>();
        return player.name + "=" + string.Join(",", Counted.Select(own => Text(Get(stats, own))).ToArray());
    }

    GameObject Spawnable(string name)
    {
        var own = (GameObject)Thing(name, typeof(GameObject));
        if (name.StartsWith("Gun")) Objects.Part(own, typeof(WeaponPickUp));
        return own;
    }

    object Thing(string name, Type type)
    {
        if (name == "default") return Get(manager, type == typeof(WeaponPickUp) ? "mDefaultWeaponPickUp" : "mDefaultSyncableObject");
        if (!things.ContainsKey(name)) things[name] = type == typeof(GameObject) ? (object)Objects.New(name) : Objects.Part(Objects.New(name), type);
        return things[name];
    }

    static global::ConnectedClientData Client(string who) =>
        who == "." ? null : new global::ConnectedClientData { ClientID = new CSteamID(Steam.User(who)), Ready = who.EndsWith("+") };

    static Landfall.Network.Sockets.ConnectedClientData Connected(string who) =>
        who == "." ? null : UnderControl(who.EndsWith("!"), new Landfall.Network.Sockets.ConnectedClientData("someone") { ClientSocketID = Connection(who), Ready = who.EndsWith("+") });

    static Landfall.Network.Sockets.ConnectedClientData UnderControl(bool isUnderControl, Landfall.Network.Sockets.ConnectedClientData own)
    {
        own.SetControl(isUnderControl);
        return own;
    }

    static readonly Dictionary<string, NetConnection> Connections = new Dictionary<string, NetConnection>();

    public static NetConnection Connection(string who)
    {
        string name = who.Replace("USER", "").Trim('@', '+', '!');
        if (name == "-") return null;
        if (Connections.TryGetValue(name, out NetConnection known)) return known;
        var own = (NetConnection)FormatterServices.GetUninitializedObject(typeof(NetConnection));
        Set(own, "m_currentMTU", (int)name[0]);
        return Connections[name] = own;
    }

    public static string NameOf(NetConnection own) => own == null ? "-" : ((char)own.CurrentMTU).ToString();

    void SetOnBoth(string field, object value)
    {
        foreach (Type type in new[] { typeof(MultiplayerManager), typeof(MultiplayerManagerSockets) }) Set(type, field, value);
    }

    void Do(string name, params object[] with) => manager.GetType().GetMethod(name, Any).Invoke(manager, with);

    static Type TypeCalled(string name) => typeof(MultiplayerManager).Assembly.GetType(name);

    object Owner(string name)
    {
        if (!name.Contains(".")) return manager;
        string owner = name.Split('.')[0];
        if (owner == "game") return game;
        if (owner == "manager") return manager;
        if (owner == "statistics") return statistics;
        if (owner.StartsWith("body")) return BodyIn(owner.Substring(4)).GetComponent(TypeCalled(name.Split('.')[1]));
        if (owner.StartsWith("seat")) return BodyIn(owner.Substring(4)).GetComponent<NetworkPlayer>();
        if (owner == "part") return SyncedPart.Last;
        if (owner == "synced") return Objects.FirstOf<SyncableObjectManager>();
        if (owner == "indexes") return Objects.FirstOf<UpdateIndexHandler>();
        if (owner.StartsWith("thing") && name.Split('.').Length == 3) return SyncedCalled(owner.Substring(5)).GetComponent(TypeCalled(name.Split('.')[1]));
        if (owner.StartsWith("thing")) return SyncedCalled(owner.Substring(5));
        if (owner == "loading") return Objects.FirstOf<LoadingScreenManager>();
        if (owner == "lobby") return MatchmakingHandler.Instance ?? Objects.FirstOf<MatchmakingHandler>();
        if (owner == "sockets") return MatchMakingHandlerSockets.Instance;
        if (owner == "udp") return name.Split('.').Length == 3 ? Get(UdpSockets.instance, "connection") : Objects.FirstOf<UdpSockets>();
        if (name.StartsWith("Landfall.")) return TypeCalled(name.Substring(0, name.LastIndexOf('.')));
        if (owner == "workshop") return WorkshopMapsLoader.Instance;
        return owner == "it" ? it : owner == "packets" ? Get(manager, "mPacketHandler") : TypeCalled(owner);
    }

    object[] Values(MethodBase[] all, string[] with)
    {
        ParameterInfo[] parameters = all.First(own => Takes(own, with)).GetParameters();
        return parameters.Select((own, i) => i < with.Length ? Value(with[i], own.ParameterType) : own.DefaultValue).ToArray();
    }

    void Call(string name, string[] with)
    {
        object owner = Owner(name);
        name = name.Split('.').Last();
        if (owner == null) throw new InvalidOperationException("nothing is called " + name);
        IEnumerable<MethodInfo> known = Lineage((owner as Type) ?? owner.GetType()).SelectMany(type => type.GetMethods(Any));
        MethodInfo[] all = known.Where(own => own.Name == name).ToArray();
        MethodInfo method = all.FirstOrDefault(own => Takes(own, with));
        if (method == null) throw new InvalidOperationException("no step " + name + " " + string.Join(" ", with));
        object[] values = Values(all, with);
        object result = null;
        if (Try(name, () => result = method.Invoke(method.IsStatic ? null : owner, values)) && method.ReturnType != typeof(void)) told.Add("gives " + (result is Vector3 ? Exact(result) : Text(result)));
    }

    bool Try(string name, Action call)
    {
        try
        {
            call();
            return true;
        }
        catch (TargetInvocationException failed)
        {
            told.Add("throws " + failed.InnerException.GetType().Name);
            Objects.Explain(name, failed.InnerException);
            return false;
        }
    }

    void Hear(string kind, string[] with)
    {
        foreach (string owner in new[] { "lobby.", "packets." })
        {
            object own = Owner(owner);
            foreach (FieldInfo field in own.GetType().GetFields(Any).Where(field => field.FieldType.Name.StartsWith("Callback`") && field.FieldType.GetGenericArguments()[0].Name == kind))
            {
                object callback = field.GetValue(own);
                if (callback == null) continue;
                Type type = field.FieldType.GetGenericArguments()[0];
                object heard = with.Length > 0 ? Value(with[0], type) : Activator.CreateInstance(type);
                Try(kind, () => ((Delegate)Get(callback, "m_Func")).DynamicInvoke(heard));
            }
        }
    }

    static bool Takes(MethodBase method, string[] with)
    {
        ParameterInfo[] parameters = method.GetParameters();
        return with.Length <= parameters.Length && parameters.Skip(with.Length).All(own => own.IsOptional)
            && (method.DeclaringType == typeof(MultiplayerManagerSockets) || !with.Where((text, i) => text.StartsWith("@") != (parameters[i].ParameterType == typeof(NetConnection))).Any())
            && with.Where((text, i) => Commas(parameters[i].ParameterType) != text.Split(':')[0].Count(own => own == ',')).Count() == 0;
    }

    static int Commas(Type type) =>
        type == typeof(Quaternion) ? 3 : type == typeof(Vector3) ? 2 : type == typeof(Vector2) || type == typeof(MapInfoSyncableBase) ? 1 : 0;

    object Value(string text, Type type)
    {
        if (type == typeof(MapInfoSyncableBase)) return SyncedPart.At(text);
        if (type == typeof(NetConnection)) return Connection(text);
        if (type == typeof(System.Net.IPEndPoint)) return Network.Address(text);
        if (type == typeof(NetIncomingMessage)) return Network.Message(text.Contains(":") ? "DiscoveryRequest" : "Connected", new[] { text });
        if (type == typeof(MultiplayerManager)) return steamManager;
        if (text == "null") return null;
        if (type == typeof(CSteamID) && text.Length > 1) return new CSteamID(ulong.Parse(text));
        if (type == typeof(CallResult<LobbyEnter_t>.APIDispatchDelegate)) return new CallResult<LobbyEnter_t>.APIDispatchDelegate(steamManager.OnServerJoined);
        if (type == typeof(LobbyMatchList_t)) return new LobbyMatchList_t { m_nLobbiesMatching = uint.Parse(text) };
        if (type == typeof(LobbyChatUpdate_t)) return new LobbyChatUpdate_t { m_ulSteamIDMakingChange = Steam.User(text.Split(':')[0]), m_rgfChatMemberStateChange = uint.Parse(text.Split(':')[1]) };
        if (type == typeof(GameLobbyJoinRequested_t)) return new GameLobbyJoinRequested_t { m_steamIDLobby = new CSteamID(ulong.Parse(text.Split(':')[0])), m_steamIDFriend = new CSteamID(Steam.User(text.Split(':')[1])) };
        if (type == typeof(PersonaStateChange_t)) return new PersonaStateChange_t { m_ulSteamID = Steam.User(text) };
        if (type == typeof(P2PSessionRequest_t)) return new P2PSessionRequest_t { m_steamIDRemote = new CSteamID(Steam.User(text)) };
        if (type == typeof(P2PSessionConnectFail_t)) return new P2PSessionConnectFail_t { m_steamIDRemote = new CSteamID(Steam.User(text)), m_eP2PSessionError = 4 };
        if (type == typeof(LobbyEnter_t)) return new LobbyEnter_t { m_ulSteamIDLobby = ulong.Parse(text) };
        if (type == typeof(LobbyCreated_t)) return new LobbyCreated_t { m_eResult = (EResult)int.Parse(text.Split(':')[0]), m_ulSteamIDLobby = ulong.Parse(text.Split(':')[1]) };
        if (type == typeof(global::ClientStats)) return new global::ClientStats(1, 2, 3);
        if (type == typeof(Landfall.Network.Sockets.ClientStats)) return new Landfall.Network.Sockets.ClientStats(1, 2, 3);
        if (typeof(UnityEngine.Object).IsAssignableFrom(type)) return Thing(text, type);
        if (type == typeof(MapWrapper)) return new MapWrapper { MapType = byte.Parse(text.Split(':')[0]), MapData = Bytes(text.Split(':')[1]) };
        if (type == typeof(byte[])) return Bytes(text);
        if (type == typeof(CSteamID)) return new CSteamID(Steam.User(text));
        if (type == typeof(ulong) && text.StartsWith("USER")) return Steam.User(text.Substring(4));
        if (type.IsEnum && char.IsDigit(text[0])) return Enum.ToObject(type, int.Parse(text));
        if (type.IsEnum) return Enum.Parse(type, type == typeof(EP2PSend) ? "k_EP2PSend" + text : type == typeof(ELobbyType) ? "k_ELobbyType" + text : text);
        if (type == typeof(Vector2)) return new Vector2(Part(text, 0), Part(text, 1));
        if (type == typeof(Quaternion)) return new Quaternion(Part(text, 0), Part(text, 1), Part(text, 2), Part(text, 3));
        if (type == typeof(Vector3)) return new Vector3(Part(text, 0), Part(text, 1), Part(text, 2));
        return Convert.ChangeType(text, type, CultureInfo.InvariantCulture);
    }

    public static byte[] Bytes(string text) =>
        Enumerable.Range(0, text.Length / 2).Select(i => Convert.ToByte(text.Substring(1 + 2 * i, 2), 16)).ToArray();

    public static float Part(string text, int index) => float.Parse(text.Split(',')[index], CultureInfo.InvariantCulture);

    static string Exact(object own) => own is Vector3 spot ? Objects.Bits(spot) : own is float share && Math.Round(share, 1) != share ? Objects.Bits(share) : Text(own);

    public static string Text(object own)
    {
        if (own == null) return "null";
        if (own is global::ConnectedClientData client) return Steam.Name(client.ClientID.m_SteamID) + (client.Ready ? "+" : "");
        if (own is Landfall.Network.Sockets.ConnectedClientData connected) return NameOf(connected.ClientSocketID) + (connected.Ready ? "+" : "");
        if (own is NetConnection connection) return NameOf(connection);
        if (own is NetIncomingMessage message) return message.MessageType.ToString();
        if (own is UnityEngine.Object thing) return thing.name.Split(' ')[0];
        if (own is CSteamID user) return Steam.Name(user.m_SteamID);
        if (own is byte[] bytes) return "x" + BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant();
        if (own is Landfall.Network.Sockets.ClientStats counts) return counts.Kills + " " + counts.Deaths + " " + counts.Points;
        if (own is global::ClientStats stats) return stats.Kills + " " + stats.Deaths + " " + stats.Points;
        if (own is IDictionary all) return "[" + string.Join(" ", all.Keys.Cast<object>().Select(key => Text(key) + "=" + Text(all[key])).ToArray()) + "]";
        if (own is Vector2 place) return place.x.ToString(CultureInfo.InvariantCulture) + "," + place.y.ToString(CultureInfo.InvariantCulture);
        if (own is IEnumerable list && !(own is string)) return "[" + string.Join(" ", list.Cast<object>().Select(Text).ToArray()) + "]";
        return Convert.ToString(own, CultureInfo.InvariantCulture);
    }

    static FieldInfo FieldOf(object own, string field) =>
        Lineage((own as Type) ?? own.GetType()).Select(type => type.GetField(field, Any)).First(found => found != null);

    static IEnumerable<Type> Lineage(Type type)
    {
        for (; type != null; type = type.BaseType) yield return type;
    }

    public static object Get(object own, string field) => FieldOf(own, field).GetValue(own is Type ? null : own);

    public static void Set(object own, string field, object value) => FieldOf(own, field).SetValue(own is Type ? null : own, value);
}

class SyncedPart : MapInfoSyncableBase
{
    byte[] state;

    public static SyncedPart At(string text)
    {
        string[] parts = text.Split(':');
        var own = (SyncedPart)Objects.Part(Objects.New("part"), typeof(SyncedPart));
        own.m_StartPos = new Vector2(Match.Part(parts[0], 0), Match.Part(parts[0], 1));
        own.state = Match.Bytes(parts[1]);
        return Last = own;
    }

    public static SyncedPart Last { get; private set; }

    public static void Wake(Vector3 at, byte[] state)
    {
        GameObject own = Objects.New("part");
        Objects.Put(own, at);
        Last = (SyncedPart)Objects.Part(own, typeof(SyncedPart));
        Last.state = state;
        Last.Awake();
    }

    public override byte[] GetData() => state;

    public override void SetData(byte[] data) => Objects.Tell("SetData " + Match.Text(m_StartPos) + " " + Match.Text(data));
}
