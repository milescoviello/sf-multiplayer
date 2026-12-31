using System;
using System.Linq;
using System.Runtime.Serialization;
using UnityEngine;
using UnityEngine.PostProcessing;

/// `OptionsHolder`: what the saved numbers mean, the resolution that is taken, and what a host tells the others.
static class Options
{
    static readonly string[] Names =
    {
        "Master", "SFX", "Shake", "Music", "Bots", "Auto Pickup", "Chat", "Ping", "Maps", "weaponSpawns", "AA", "Vsync", "Show Wins",
        "Resolution", "Fullscreen", "Framerate", "HP", "Regen",
    };

    static Resolution[] resolutions;
    static string shape, vsync;
    public static string rate;

    delegate IntPtr All();
    delegate void Number(int value);
    delegate void Shape(int width, int height, byte full, int rate);

    public static void Record(Answers answers)
    {
        Engine.On("Screen::get_resolutions", new All(() => Engine.Address(resolutions)));
        Engine.On("Screen::SetResolution", new Shape((width, height, full, _) => shape = width + "x" + height + (full != 0 ? " full" : "")));
        Engine.On("QualitySettings::set_vSyncCount", new Number(count => vsync = "vsync " + count));
        Engine.On("Application::set_targetFrameRate", new Number(frames => rate = "rate " + frames));
        answers.Row("OptionsHolder", 300, _ => Use(answers));
    }

    /// A match online in which `a` plays here and `b` somewhere else.
    public static MultiplayerManager Network(bool online, bool hosts, bool isPublic)
    {
        var manager = Objects.New<MultiplayerManager>("manager");
        var lobby = Objects.New<MatchmakingHandler>("lobby");
        Answers.Set(lobby, "m_Lobby", new Steamworks.CSteamID(Steam.Lobby));
        Answers.Set(typeof(MatchmakingHandler), "_instance", lobby);
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", online);
        Answers.Set(typeof(MatchmakingHandler), "mLobbyType", isPublic ? Steamworks.ELobbyType.k_ELobbyTypePublic : Steamworks.ELobbyType.k_ELobbyTypePrivate);
        Answers.Set(typeof(MultiplayerManager), "mMatchmakingHandler", lobby);
        var packets = Objects.New<P2PPackageHandler>("packets");
        Answers.Set(packets, "mHasHandler", true);
        Answers.Set(typeof(MultiplayerManager), "mPacketHandler", packets);
        Answers.Set(manager, "mConnectedClients", new[] { new ConnectedClientData { ClientID = new Steamworks.CSteamID(Steam.User("b")) } });
        Steam.Owner = Steam.User(hosts ? "a" : "b");
        return manager;
    }

    public static OptionsHolder On(GameObject root)
    {
        var own = (OptionsHolder)Objects.Part(root, typeof(OptionsHolder));
        own.profile = (PostProcessingProfile)FormatterServices.GetUninitializedObject(typeof(PostProcessingProfile));
        own.profile.antialiasing = new AntialiasingModel();
        resolutions = new[] { Mode(800, 600, 60) };
        return own;
    }

    static void Use(Answers answers)
    {
        Levels.Start();
        bool online = Dice.Chance(), hosts = Dice.Chance();
        Network(online, hosts, isPublic: true);
        Steam.Tell = text => answers.Say(text);
        OptionsHolder own = On(Objects.New("options"));
        foreach (string volume in new[] { "masterVolume", "SFXVolume", "musicVolume", "shake", "bots", "HP" }) Answers.Set(typeof(OptionsHolder), volume, 0);
        for (int i = 0; i < 4; i++)
        {
            foreach (string name in Names) if (Dice.Chance(3)) PlayerPrefs.SetInt(name, Dice.Roll(14) - 1);
            TakeTheScreens();
            shape = vsync = rate = null;
            OptionsHolder.CheckOptions(own);
            answers.Say(vsync, rate, shape, own.profile.antialiasing.enabled);
            Tell(answers);
            if (Dice.Chance(3)) OptionsHolder.NetworkOptionsChanged(Dice.Some(4, 4, _ => (byte)Dice.Roll(9)));
            else if (Dice.Chance()) OptionsHolder.DefaultSettings();
            else OptionsHolder.NetworkMapChanged((byte)Dice.Roll(5));
            Tell(answers);
            answers.Say(OptionsHolder.GetOptionsData());
        }
    }

    public static void TakeTheScreens() =>
        resolutions = Dice.Some(1, 12, _ => Mode(Dice.Of(800, 1280, 1920, 2560), Dice.Of(600, 720, 1080, 1200), Dice.Of(60, 144)));

    static Resolution Mode(int width, int height, int rate) => new Resolution { width = width, height = height, refreshRate = rate };

    static void Tell(Answers answers)
    {
        answers.Say(OptionsHolder.masterVolume, OptionsHolder.SFXVolume, OptionsHolder.musicVolume, OptionsHolder.shake, OptionsHolder.bots);
        answers.Say(OptionsHolder.pickup, OptionsHolder.chat, OptionsHolder.ping, OptionsHolder.maps, OptionsHolder.weaponsSpawn);
        answers.Say(OptionsHolder.AA, OptionsHolder.vSync, OptionsHolder.showWins, OptionsHolder.resolutionIndex, OptionsHolder.fullscreen, OptionsHolder.framerate);
        answers.Say(OptionsHolder.HP, OptionsHolder.regen, PlayerPrefs.GetInt("HasChangedLevelPref"));
    }
}
