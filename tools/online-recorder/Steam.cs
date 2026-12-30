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
    public static readonly Dictionary<string, string> LobbyData = new Dictionary<string, string>();
    public static readonly List<ulong> Members = new List<ulong>();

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
    delegate byte Note(ulong lobby, IntPtr key, IntPtr value);

    public static ulong User(string name) => name == "-" ? 0 : FirstUser + name[0];

    public static string Name(ulong user) => user == 0 ? "-" : ((char)(user - FirstUser)).ToString();

    public static void Begin()
    {
        Engine.OnSteam("SteamClient_", new Client(() => Text));
        Engine.OnSteam("ISteamUser_GetSteamID", new Id(() => Own));
        Engine.OnSteam("ISteamUtils_GetServerRealTime", new Now(() => RealTime));
        Engine.OnSteam("ISteamFriends_GetPersonaName", new Client(() => WriteName(Own)));
        Engine.OnSteam("ISteamFriends_GetFriendPersonaName", new NameOf(WriteName));
        Engine.OnSteam("ISteamFriends_RequestUserInformation", new Known((user, nameOnly) => 0));
        Engine.OnSteam("ISteamNetworking_SendP2PPacket", new Send(TellThePacket));
        Engine.OnSteam("ISteamNetworking_CloseP2PSessionWithUser", new Close(user => { Tell("closes " + Name(user)); return 1; }));
        Engine.OnSteam("ISteamNetworking_GetP2PSessionState", new State((user, state) => 0));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyOwner", new OwnerOf(lobby => Owner));
        Engine.OnSteam("ISteamMatchmaking_GetNumLobbyMembers", new Count(lobby => Members.Count));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyMemberLimit", new Count(lobby => Limit));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyMemberByIndex", new Member((lobby, index) => Members.ElementAtOrDefault(index)));
        Engine.OnSteam("ISteamMatchmaking_SetLobbyJoinable", new Allow((lobby, yes) => { Tell("SetLobbyJoinable " + (yes != 0)); return 1; }));
        Engine.OnSteam("ISteamMatchmaking_GetLobbyData", new Ask((lobby, key) => WriteText(LobbyData[Marshal.PtrToStringAnsi(key)])));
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
        Members.Clear();
        LobbyData.Clear();
        LobbyData["Version"] = "25";
        LobbyData["LobbyType"] = "k_ELobbyTypePublic";
    }

    static IntPtr WriteName(ulong user) => WriteText(Name(user));

    static IntPtr WriteText(string text)
    {
        byte[] bytes = System.Text.Encoding.ASCII.GetBytes(text + "\0");
        Marshal.Copy(bytes, 0, Text, bytes.Length);
        return Text;
    }

    static byte TellThePacket(ulong to, IntPtr data, uint count, int method, int channel)
    {
        var bytes = new byte[count];
        Marshal.Copy(data, bytes, 0, bytes.Length);
        string body = BitConverter.ToString(bytes).Replace("-", "").Substring(10).ToLowerInvariant();
        Tell("to " + Name(to) + " " + (P2PPackageHandler.MsgType)bytes[4] + " x" + body + " at " + BitConverter.ToUInt32(bytes, 0)
            + " " + ((EP2PSend)method).ToString().Substring("k_EP2PSend".Length) + " on " + channel);
        return 1;
    }
}
