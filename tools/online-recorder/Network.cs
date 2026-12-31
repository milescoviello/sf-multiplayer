using System;
using System.Collections.Generic;
using System.Linq;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using Landfall.Network.Sockets;
using Lidgren.Network;

/// The library writes and reads its messages itself; only what would reach a wire is told or taken from the scenario.
static class Network
{
    const long Identifier = 4711;

    static readonly Queue<NetIncomingMessage> Arrived = new Queue<NetIncomingMessage>();
    static IPEndPoint datagramFrom;
    static byte[] datagram;

    public static void Begin()
    {
        foreach (KeyValuePair<Type, Type> own in new Dictionary<Type, Type> { { typeof(NetPeer), typeof(OfAPeer) }, { typeof(NetConnection), typeof(OfAConnection) }, { typeof(UdpClient), typeof(OfAUdpClient) } })
            foreach (MethodInfo method in own.Value.GetMethods(BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
                if (!method.Name.StartsWith("<")) Engine.Instead(own.Key, method);
    }

    public static void Clear()
    {
        Arrived.Clear();
        MatchMakingHandlerSockets.Instance = Objects.New<MatchMakingHandlerSockets>("sockets");
        Match.Set(typeof(MatchMakingHandlerSockets), "m_IsServer", false);
        Match.Set(typeof(MatchmakingHandler), "<RunningOnSockets>k__BackingField", false);
        UdpSockets.instance = null;
        datagram = null;
        Match.Set(Objects.New<UdpSockets>("udp"), "clientList", new List<IPEndPoint>());
    }

    public static void GiveBothPeers()
    {
        MatchMakingHandlerSockets own = MatchMakingHandlerSockets.Instance;
        Match.Set(own, "m_Client", new NetClient(new NetPeerConfiguration("a client")));
        Match.Set(own, "m_Server", new NetworkSocketServer());
    }

    public static bool Prepare(string what, string[] with)
    {
        switch (what)
        {
            case "sockets": RunOnSockets(with[0]); return true;
            case "peers": GiveBothPeers(); return true;
            case "arrives": Arrived.Enqueue(Message(with[0], with.Skip(1).ToArray())); return true;
            case "udp-port": Objects.Tell("port " + PortOf(UdpSockets.instance)); return true;
            case "datagram": datagramFrom = Address(with[0]); datagram = Match.Bytes(with[1]); return true;
            default: return false;
        }
    }

    static string PortOf(UdpSockets own)
    {
        var client = (UdpClient)Match.Get(Match.Get(own, "connection"), "connection");
        var at = (IPEndPoint)client.Client.LocalEndPoint;
        client.Client.Close();
        return at == null ? "any" : at.Port.ToString();
    }

    static void RunOnSockets(string how)
    {
        Match.Set(typeof(MatchmakingHandler), "<RunningOnSockets>k__BackingField", true);
        Match.Set(typeof(MatchMakingHandlerSockets), "m_IsServer", how == "host");
    }

    public static IPEndPoint Address(string text) => new IPEndPoint(IPAddress.Parse(text.Split(':')[0]), int.Parse(text.Split(':')[1]));

    public static NetIncomingMessage Message(string kind, string[] with)
    {
        bool isOfAStatus = Enum.IsDefined(typeof(NetConnectionStatus), kind);
        var type = isOfAStatus ? NetIncomingMessageType.StatusChanged : (NetIncomingMessageType)Enum.Parse(typeof(NetIncomingMessageType), kind);
        var own = (NetIncomingMessage)Activator.CreateInstance(typeof(NetIncomingMessage), BindingFlags.NonPublic | BindingFlags.Instance, null, new object[] { type }, null);
        byte[] data = with.Length > 1 ? Match.Bytes(with[1]) : new[] { isOfAStatus ? (byte)(NetConnectionStatus)Enum.Parse(typeof(NetConnectionStatus), kind) : (byte)0 };
        Match.Set(own, "m_data", data);
        Match.Set(own, "m_bitLength", 8 * data.Length);
        if (with[0].Contains(":")) Match.Set(own, "m_senderEndPoint", Address(with[0]));
        else Match.Set(own, "m_senderConnection", Match.Connection(with[0]));
        return own;
    }

    static string Written(NetOutgoingMessage message) => message == null ? "" : " with " + Match.Text(message.PeekDataBuffer().Take(message.LengthBytes).ToArray());

    static class OfAPeer
    {
        static void Start(NetPeer own)
        {
            NetPeerConfiguration how = own.Configuration;
            string heard = string.Join(" ", Enum.GetValues(typeof(NetIncomingMessageType)).Cast<NetIncomingMessageType>().Where(how.IsMessageTypeEnabled).Select(type => type.ToString()).ToArray());
            Objects.Tell("starts a " + own.GetType().Name + " of " + how.AppIdentifier + " at " + how.Port + " that hears " + heard);
            Match.Set(own, "m_status", NetPeerStatus.Running);
            Match.Set(own, "m_uniqueIdentifier", Identifier);
        }

        static void DiscoverLocalPeers(NetPeer own, int port) => Objects.Tell("looks for peers at " + port);

        static NetConnection Connect(NetPeer own, string host, int port, NetOutgoingMessage hail)
        {
            Objects.Tell("connects to " + host + ":" + port + Written(hail));
            return null;
        }

        static NetConnection Connect(NetPeer own, IPEndPoint to)
        {
            Objects.Tell("connects to " + to);
            return null;
        }

        static void SendDiscoveryResponse(NetPeer own, NetOutgoingMessage message, IPEndPoint to) => Objects.Tell("answers " + to + Written(message));

        static NetIncomingMessage ReadMessage(NetPeer own)
        {
            NetIncomingMessage next = Arrived.Count > 0 ? Arrived.Dequeue() : null;
            if (next != null && next.MessageType == NetIncomingMessageType.StatusChanged) Match.Set(next.SenderConnection, "m_visibleStatus", (NetConnectionStatus)next.PeekByte());
            return next;
        }

        static NetSendResult SendMessage(NetPeer own, NetOutgoingMessage message, NetConnection to, NetDeliveryMethod method, int channel)
        {
            if (to == null) throw new ArgumentNullException("recipient");
            byte[] bytes = message.PeekDataBuffer().Take(message.LengthBytes).ToArray();
            Objects.Tell("over the socket to " + Steam.Packet(Match.NameOf(to), bytes) + " " + method + " on " + channel);
            return NetSendResult.Sent;
        }
    }

    static class OfAConnection
    {
        static void Disconnect(NetConnection own, string bye) => Objects.Tell("disconnects " + Match.NameOf(own) + " " + bye);
    }

    static class OfAUdpClient
    {
        static int Send(UdpClient own, byte[] bytes, int count, IPEndPoint to)
        {
            Objects.Tell("sends " + Match.Text(bytes.Take(count).ToArray()) + " to " + to);
            return count;
        }

        static IAsyncResult BeginReceive(UdpClient own, AsyncCallback then, object state)
        {
            Objects.Tell("waits for a datagram");
            return null;
        }

        static byte[] EndReceive(UdpClient own, IAsyncResult result, ref IPEndPoint from)
        {
            from = datagramFrom;
            return datagram ?? throw new SocketException();
        }

        static void Close(UdpClient own) => Objects.Tell("closes");
    }
}
