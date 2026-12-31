using System;
using System.Collections.Generic;
using System.Linq;
using LevelEditor;
using Steamworks;
using UnityEngine;

/// The join room and what belongs to every map: `OnlineBox`, `CountDown`, `BackGround`, the way to the level editor, and
/// small holders of values.
static class Rooms
{
    static Answers told;

    delegate void SetFlag(IntPtr own, IntPtr name, byte value);

    public static void Begin()
    {
        Engine.On("Animator::SetBoolString", new SetFlag((own, name, value) => told.Say(Engine.At(name), value != 0)));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        answers.Row("CountDown", 60, _ => Count());
        answers.Row("BackGround", 80, _ => Fade());
        answers.Row("StickFightConstants", 1, _ => Names());
        answers.Row("CustomLevelWrapper", 20, _ => Wrap());
        Action[] undo =
        {
            Engine.Instead(typeof(MatchmakingHandler), new Action<MatchmakingHandler, int, bool>(CreateSteamLobby).Method),
            Engine.Instead(typeof(MatchmakingHandler), new Action<MatchmakingHandler>(JoinRandomServer).Method),
            Engine.Instead(typeof(MatchmakingHandler), new Func<MatchmakingHandler, bool, bool>(Disconnect).Method),
            Engine.Instead(typeof(LoadingScreenManager), new Action<LoadingScreenManager, ConnectionErrorType, string>(LoadThenFail).Method),
            Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(Play).Method),
        };
        answers.Row("OnlineBox", 100, _ => Enter());
        Action<string> loads = Natives.Loads;
        Natives.Loads = scene => told.Say("loads", scene);
        answers.Row("PauseManager.GoToLevelEditor", 40, _ => GoToTheEditor());
        Natives.Loads = loads;
        foreach (Action one in undo) one();
    }

    static void CreateSteamLobby(MatchmakingHandler own, int maxPlayers, bool privateLobby) => told.Say("creates a lobby", maxPlayers, privateLobby);

    static void JoinRandomServer(MatchmakingHandler own) => told.Say("joins a server");

    static bool Disconnect(MatchmakingHandler own, bool showScreen)
    {
        told.Say("disconnects", showScreen);
        return true;
    }

    static void LoadThenFail(LoadingScreenManager own, ConnectionErrorType type, string about) => told.Say("fails", type, about);

    static void Play(CodeAnimation own) => told.Say("plays its animation");

    static float Share(float parts) => Dice.Roll(17) / parts;

    static void Count()
    {
        Levels.Start();
        var own = Objects.New<CountDown>("count down");
        GameObject[] digits = new[] { "3", "2", "1", "Fight" }.Select(name => Objects.New(name)).ToArray();
        own.obj3 = digits[0];
        own.obj2 = digits[1];
        own.obj1 = digits[2];
        own.objFight = digits[3];
        foreach (GameObject digit in digits) digit.SetActive(false);
        for (int i = 0; i < 60; i++)
        {
            Objects.BeginAFrame(0f, Dice.Of(1 / 60f, 1 / 64f, 0.05f));
            if (Dice.Chance(20)) own.Countdown();
            Objects.GoOnWithTheRoutines();
            if (digits.Any(digit => digit.activeSelf)) told.Say(digits.Where(digit => digit.activeSelf));
            foreach (GameObject digit in digits) digit.SetActive(false);
            Objects.EndAFrame();
        }
    }

    static void Fade()
    {
        Levels.Start();
        GameObject on = Objects.New("background");
        var own = (BackGround)Objects.Part(on, typeof(BackGround));
        SpriteRenderer[] sprites = Dice.Some(1, 3, at => Objects.In<SpriteRenderer>(on, "sprite " + at));
        foreach (SpriteRenderer sprite in sprites) sprite.color = new Color(Share(16f), Share(16f), Share(16f), Share(16f));
        on.transform.localScale = new Vector3(1f, Share(9f), Share(9f));
        on.transform.position = new Vector3(3f, 1f, 2f);
        Objects.New<GameManager>("manager").LastAppliedScale = 0.3f + Share(9f);
        GameManager.stillInMenu = Dice.Chance();
        Objects.Send(own, "Start");
        told.Say(Touching.Text(own.StartScale), Touching.Text(on.transform.localScale));
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 60f, 1 / 64f, 0.05f), 0f);
            if (Dice.Chance(12)) own.FadeOut();
            if (Dice.Chance(12)) GameManager.stillInMenu = !GameManager.stillInMenu;
            Objects.Send(own, "LateUpdate");
            told.Say(Touching.Text(on.transform.position), string.Join(" ", sprites.Select(sprite => Touching.Text(sprite.color)).ToArray()));
        }
    }

    static void Names()
    {
        told.Say(StickFightConstants.LOBBY_TYPE_KEY, StickFightConstants.VERSION_KEY, StickFightConstants.VERSION_VALUE);
        told.Say(AnalyticsEvents.NEVER_GOT_TO_PLAY_ONLINE, AnalyticsEvents.CONNECTION_ERROR_EVENT, AnalyticsEvents.CONNECTION_SUCCESSFUL_EVENT);
    }

    static void Wrap()
    {
        ulong id = (ulong)Dice.Roll(1000000);
        var level = new CustomLevel { MapSize = Dice.Roll(20) };
        var wrapper = new CustomLevelWrapper(level, new PublishedFileId_t(id));
        told.Say(wrapper.PublishID.m_PublishedFileId, wrapper.LevelData.MapSize);
    }

    static void Enter()
    {
        Levels.Start();
        Screens.ForgetWhatPlays();
        GameObject on = Objects.New(Dice.Of("HOST", "Quick"));
        Vector3 at = new Vector3(0f, Share(5f), Share(3f));
        on.transform.position = at;
        foreach (Type part in new[] { typeof(Animator), typeof(CodeAnimation), typeof(OnlineBox) }) Objects.Part(on, part);
        Objects.In<ParticleSystem>(on, "dust");
        var own = on.GetComponent<OnlineBox>();
        own.blockers = Objects.New("blockers");
        var game = Objects.New<GameManager>("game");
        Answers.Set(typeof(GameManager), "_instance", game);
        var network = Objects.New<MultiplayerManager>("network");
        Answers.Set(typeof(MatchmakingHandler), "_instance", Objects.New<MatchmakingHandler>("lobby"));
        Objects.New<LoadingScreenManager>("loading");
        Transform[] torsos = Dice.Some(0, 3, index =>
        {
            var player = Objects.New<Controller>("player " + index);
            game.playersAlive.Add(player);
            return Objects.In<Torso>(player.gameObject, "torso").transform;
        });
        foreach (string message in new[] { "Awake", "Start" }) Objects.Send(own, message);
        for (int i = 0; i < 30; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 60f, 0.1f, 0.4f), 0f);
            foreach (Transform torso in torsos)
                if (Dice.Chance(3)) torso.position = at + (Dice.Chance(6) ? new Vector3(0f, 2f, 3f) : new Vector3(0f, Share(16f) - 0.1f, Share(16f) - 0.1f));
            if (Dice.Chance(25)) own.StartLoading();
            if (Dice.Chance(25)) OnlineBox.Joined();
            if (Dice.Chance(20)) Answers.Set(typeof(OnlineBox), "mDisconnectTimer", 119.7f);
            if (Dice.Chance(20)) own.PlayBoxAnimation();
            Objects.Send(own, "Update");
            told.Say(Answers.Get<float>(own, "counter"), Answers.Get<bool>(own, "done"), own.blockers.activeSelf, Answers.Get<OnlineBox>(network, "mOnlineBox") == own,
                Answers.Get<float>(typeof(OnlineBox), "mDisconnectTimer"));
        }
        Answers.Set(typeof(GameManager), "_instance", null);
        Answers.Set(typeof(MatchmakingHandler), "_instance", null);
    }

    static void GoToTheEditor()
    {
        Levels.Start();
        var own = Objects.New<PauseManager>("pause");
        AudioSource[] sources = new[] { "special", "special2", "music" }.Select(name => Objects.New<AudioSource>(name)).ToArray();
        foreach (AudioSource source in sources) source.volume = Share(16f);
        var music = Objects.New<MusicHandler>("music");
        Answers.Set(music, "specialAu", sources[0]);
        Answers.Set(music, "specialAu2", sources[1]);
        Answers.Set(music, "au", sources[2]);
        Answers.Set(typeof(MusicHandler), "instance", music);
        Answers.Set(typeof(MatchmakingHandler), "_instance", Objects.New<MatchmakingHandler>("lobby"));
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", Dice.Chance());
        PauseManager.isPaused = !Dice.Chance(4);
        for (int i = 0; i < 15; i++)
        {
            Objects.BeginAFrame(1 / 64f, Dice.Of(1 / 64f, 1 / 60f, 0.03f));
            if (i == 1 || Dice.Chance(9))
            {
                own.GoToLevelEditor();
                PauseManager.isPaused = Dice.Chance();
            }
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(PauseManager.isPaused, Touching.Text(sources.Select(source => source.volume).ToArray()), Objects.HowManyWait);
        }
        Answers.Set(typeof(MatchmakingHandler), "_instance", null);
        Answers.Set(typeof(MusicHandler), "instance", null);
        PauseManager.isPaused = false;
    }
}
