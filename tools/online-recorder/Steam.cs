using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using Steamworks;

static class Steam
{
    const ulong FirstUser = 0x01100001ffffff00;
    public const ulong Lobby = 0x0184000000000077;
    static readonly IntPtr Text = Marshal.AllocHGlobal(256);

    public static Action<string> Tell = text => { };
    public static ulong Own;
    public static ulong Owner;
    public static uint RealTime;
    public static int Limit;
    public static bool Refuses;
    public static readonly Dictionary<string, string> LobbyData = new Dictionary<string, string>();
    public static readonly List<ulong> Members = new List<ulong>();
    public static readonly HashSet<ulong> Strangers = new HashSet<ulong>();
    public static readonly List<ulong> Found = new List<ulong>();
    static readonly Dictionary<int, Queue<KeyValuePair<ulong, byte[]>>> Mail = new Dictionary<int, Queue<KeyValuePair<ulong, byte[]>>>();

    delegate IntPtr Client();
    delegate ulong Id();
    delegate uint Now();
    delegate IntPtr NameOf(ulong user);
    delegate byte Send(ulong to, IntPtr data, uint count, int method, int channel);
    delegate byte Close(ulong user);
    delegate byte Known(ulong user, byte nameOnly);
    delegate byte State(ulong user, IntPtr state);
    delegate ulong OwnerOf(ulong lobby);
    delegate int Count(ulong lobby);
    delegate ulong Member(ulong lobby, int index);
    delegate byte Allow(ulong lobby, byte yes);
    delegate IntPtr Ask(ulong lobby, IntPtr key);
    delegate void Register(IntPtr own, ulong call);
    delegate void Listen(IntPtr own, int callback);
    delegate void Ignore(IntPtr own);
    delegate void Filter(int distance);
    delegate ulong Request();
    delegate ulong ByIndex(int index);
    delegate ulong Create(int type, int most);
    delegate ulong Join(ulong lobby);
    delegate void Leave(ulong lobby);
    delegate byte Change(ulong lobby, int type);
    delegate byte Peek(IntPtr size, int channel);
    delegate byte Read(IntPtr into, uint room, IntPtr size, IntPtr from, int channel);
    delegate byte Picture(int image, IntPtr into, int size);
    delegate byte Inform(ulong user, byte onlyTheName);
    delegate byte Note(ulong lobby, IntPtr key, IntPtr value);

    public static ulong User(string name) => name == "-" ? 0 : FirstUser + name[0];

    public static string Name(ulong user) =>
        user == 0 ? "-" : user >= FirstUser && user < FirstUser + 128 ? ((char)(user - FirstUser)).ToString() : user.ToString();

    public static void Begin()
    {
        Engine.OnSteam("SteamClient_", new Client(() => Text));
        Engine.OnSteam("ISteamUser_GetSteamID", new Id(() => Own));
        Engine.OnSteam("ISteamUtils_GetServerRealTime", new Now(() => RealTime));
        Engine.OnSteam("ISteamFriends_GetPersonaName", new Client(() => WriteName(Own)));
        Engine.OnSteam("ISteamFriends_GetFriendPersonaName", new NameOf(user => Strangers.Contains(user) ? WriteText("") : WriteName(user)));
        Engine.OnSteam("ISteamFriends_RequestUserInformation", new Known((user, nameOnly) => 0));
        Engine.OnSteam("ISteamNetworking_SendP2PPacket", new Send(TellThePacket));
        Engine.OnSteam("ISteamNetworking_CloseP2PSessionWithUser", new Close(user => { Tell("closes " + Name(user)); return 1; }));
        Engine.OnSteam("ISteamNetworking_GetP2PSessionState", new State((user, state) => 0));
        Engine.OnSteam("RegisterCallback", new Listen((own, callback) => { }));
        Engine.OnSteam("UnregisterCallback", new Ignore(own => { }));
        Engine.OnSteam("RegisterCallResult", new Register((own, call) => { }));
        Engine.OnSteam("UnregisterCallResult", new Register((own, call) => { }));
        Engine.OnSteam("ISteamFriends_RequestUserInformation", new Inform((user, onlyTheName) => { Tell("asks about " + Name(user)); return (byte)(Strangers.Contains(user) ? 1 : 0); }));
        Engine.OnSteam("ISteamFriends_GetSmallFriendAvatar", new Count(user => 1));
        Engine.OnSteam("ISteamUtils_GetImageRGBA", new Picture((image, into, size) => 1));
        Engine.OnSteam("ISteamNetworking_AcceptP2PSessionWithUser", new Close(user => { Tell("accepts " + Name(user)); return (byte)(Refuses ? 0 : 1); }));
        Engine.OnSteam("ISteamNetworking_IsP2PPacketAvailable", new Peek(IsThereMail));
        Engine.OnSteam("ISteamNetworking_ReadP2PPacket", new Read(TakeMail));
        Engine.OnSteam("ISteamMatchmaking_AddRequestLobbyListDistanceFilter", new Filter(distance => Tell("looks as far as " + distance)));
        Engine.OnSteam("ISteamMatchmaking_RequestLobbyList", new Request(() => { Tell("asks for the lobbies"); return 1; }));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyByIndex", new ByIndex(index => Found[index]));
        Engine.OnSteam("ISteamMatchmaking_CreateLobby", new Create((type, most) => { Tell("creates a lobby " + (ELobbyType)type + " for " + most); return 2; }));
        Engine.OnSteam("ISteamMatchmaking_JoinLobby", new Join(lobby => { Tell("joins " + lobby); return 3; }));
        Engine.OnSteam("ISteamMatchmaking_LeaveLobby", new Leave(lobby => Tell("leaves " + lobby)));
        Engine.OnSteam("ISteamMatchmaking_SetLobbyType", new Change((lobby, type) => { Tell("changes the lobby to " + (ELobbyType)type); return 1; }));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyOwner", new OwnerOf(lobby => Owner));
        Engine.OnSteam("ISteamMatchmaking_GetNumLobbyMembers", new Count(lobby => Members.Count));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyMemberLimit", new Count(lobby => Limit));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyMemberByIndex", new Member((lobby, index) => Members.ElementAtOrDefault(index)));
        Engine.OnSteam("ISteamMatchmaking_SetLobbyJoinable", new Allow((lobby, yes) => { Tell("SetLobbyJoinable " + (yes != 0)); return 1; }));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyData", new Ask((lobby, key) => WriteText(LobbyData[(Found.Contains(lobby) ? lobby + " " : "") + Marshal.PtrToStringAnsi(key)])));
        Engine.OnSteam("ISteamMatchmaking_SetLobbyData", new Note((lobby, key, value) =>
        {
            LobbyData[Marshal.PtrToStringAnsi(key)] = Marshal.PtrToStringAnsi(value);
            Tell("SetLobbyData " + Marshal.PtrToStringAnsi(key) + " " + Marshal.PtrToStringAnsi(value));
            return 1;
        }));
    }

    public static void Clear()
    {
        Own = Owner = User("a");
        RealTime = 7;
        Limit = 4;
        Refuses = false;
        Members.Clear();
        LobbyData.Clear();
        Found.Clear();
        Mail.Clear();
        LobbyData["Version"] = "25";
        LobbyData["LobbyType"] = "k_ELobbyTypePublic";
    }

    public static void Post(int channel, ulong from, byte[] bytes)
    {
        if (!Mail.ContainsKey(channel)) Mail[channel] = new Queue<KeyValuePair<ulong, byte[]>>();
        Mail[channel].Enqueue(new KeyValuePair<ulong, byte[]>(from, bytes));
    }

    static byte IsThereMail(IntPtr size, int channel)
    {
        Queue<KeyValuePair<ulong, byte[]>> all;
        bool isThere = Mail.TryGetValue(channel, out all) && all.Count > 0;
        if (isThere) Marshal.WriteInt32(size, all.Peek().Value.Length);
        return (byte)(isThere ? 1 : 0);
    }

    static byte TakeMail(IntPtr into, uint room, IntPtr size, IntPtr from, int channel)
    {
        KeyValuePair<ulong, byte[]> letter = Mail[channel].Dequeue();
        Marshal.Copy(letter.Value, 0, into, letter.Value.Length);
        Marshal.WriteInt32(size, letter.Value.Length);
        Marshal.WriteInt64(from, (long)letter.Key);
        return 1;
    }

    static IntPtr WriteName(ulong user) => WriteText(Name(user));

    static IntPtr WriteText(string text)
    {
        byte[] bytes = System.Text.Encoding.ASCII.GetBytes(text + "\0");
        Marshal.Copy(bytes, 0, Text, bytes.Length);
        return Text;
    }

    public static string Packet(string to, byte[] bytes)
    {
        string body = BitConverter.ToString(bytes).Replace("-", "").Substring(10).ToLowerInvariant();
        return to + " " + (P2PPackageHandler.MsgType)bytes[4] + " x" + body + " at " + BitConverter.ToUInt32(bytes, 0);
    }

    static byte TellThePacket(ulong to, IntPtr data, uint count, int method, int channel)
    {
        var bytes = new byte[count];
        Marshal.Copy(data, bytes, 0, bytes.Length);
        Tell("to " + Packet(Name(to), bytes) + " " + ((EP2PSend)method).ToString().Substring("k_EP2PSend".Length) + " on " + channel);
        return 1;
    }
}
