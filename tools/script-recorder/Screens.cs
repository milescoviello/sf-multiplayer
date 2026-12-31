using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

/// `LoadingScreenManager` while matches are looked for and fail, and `WinCounterUI` with players who come and go.
static class Screens
{
    static readonly HashSet<IntPtr> Playing = new HashSet<IntPtr>();
    static Answers told;

    public static Action<object> Played = TellWhatPlays;

    delegate byte Play(IntPtr own);
    delegate byte Stop(IntPtr own, int how);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("ParticleSystem::Internal_Play", new Play(own => { Playing.Add(own); Played(Engine.At(own)); return 1; }));
        Engine.On("ParticleSystem::Internal_Stop", new Stop((own, how) => { if (Playing.Remove(own)) told.Say("stops", Engine.At(own)); return 1; }));
        Engine.On("ParticleSystem::get_isPlaying", new Play(own => (byte)(Playing.Contains(own) ? 1 : 0)));
        Engine.Instead(typeof(MatchmakingHandler), new Func<MatchmakingHandler, bool, bool>(Disconnect).Method);
        Engine.Instead(typeof(UnityEngine.Analytics.Analytics), new Func<string, IDictionary<string, object>, UnityEngine.Analytics.AnalyticsResult>(CustomEvent).Method);
        Engine.Instead(typeof(GameManager), new Action<GameManager>(RestartGame).Method);
        Engine.Instead(typeof(Steamworks.SteamFriends), new Action<string>(ActivateGameOverlayToWebPage).Method);
        answers.Row("LoadingScreenManager", 60, _ => Load());
        answers.Row("WinCounterUI", 200, _ => Count());
    }

    public static void ForgetWhatPlays() => Playing.Clear();

    public static void TellWhatPlays(object particles) => told.Say("plays", particles);

    static void RestartGame(GameManager own) => told.Say("restarts");

    static void ActivateGameOverlayToWebPage(string page) => told.Say("opens", page);

    static bool Disconnect(MatchmakingHandler own, bool showScreen)
    {
        told.Say("disconnects", showScreen);
        return false;
    }

    static UnityEngine.Analytics.AnalyticsResult CustomEvent(string name, IDictionary<string, object> with) => UnityEngine.Analytics.AnalyticsResult.Ok;

    static void Load()
    {
        Levels.Start();
        Playing.Clear();
        Steam.Tell = text => told.Say(text);
        Answers.Set(typeof(LoadingScreenManager), "mConnectionTries", new Dictionary<ConnectionErrorType, ushort>());
        Answers.Set(typeof(MatchmakingHandler), "_instance", Objects.New<MatchmakingHandler>("lobby"));
        Answers.Set(typeof(GameManager), "_instance", Objects.New<GameManager>("manager"));
        var own = Objects.New<LoadingScreenManager>("loading");
        own.img = Objects.New<Image>("img");
        own.img.color = new Color(1f, 1f, 1f, 0f);
        own.part = Objects.New<ParticleSystem>("part");
        own.crossPart = Objects.New<ParticleSystem>("cross");
        var text = Objects.New<TextMeshProUGUI>("error");
        text.text = "";
        text.gameObject.SetActive(false);
        Answers.Set(own, "m_ErrorText", text.gameObject);
        Answers.Call(own, "Awake");
        for (int i = 0; i < 120; i++)
        {
            float seconds = Dice.Of(1, 2, 8) / 64f;
            Objects.BeginAFrame(seconds, Dice.Of(1, 2, 8, 24) / 64f);
            Settings.WentDown.Clear();
            if (Dice.Chance(5)) Settings.WentDown.Add(KeyCode.Return);
            switch (Dice.Roll(24))
            {
                case 0: own.LoadForSeconds(Dice.Of(0.1f, 0.5f)); break;
                case 1:
                case 2: own.LoadThenFail((ConnectionErrorType)Dice.Roll(10), Dice.Of("", "more")); break;
                case 3: own.StartLoading(); break;
                case 4: own.StopLoading(); break;
            }
            Answers.Call(own, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(own.isShowingLoadingScreen, own.img.color.a, Answers.Get<float>(own, "sinceStopped"));
            told.Say(text.gameObject.activeSelf, text.text.Replace('\n', '|'), LoadingScreenManager.GetMostFrequentError());
        }
    }

    static void Count()
    {
        Levels.Start();
        var own = Objects.New<WinCounterUI>("wins");
        var texts = Enumerable.Range(1, 4).Select(number => Objects.New<TextMeshProUGUI>(number.ToString())).ToArray();
        Answers.Set(own, "mPlayerWinTexts", texts);
        var handler = Objects.New<ControllerHandler>("players");
        Answers.Set(typeof(ControllerHandler), "_instance", handler);
        handler.players = Dice.Some(0, 5, _ => Dice.Chance(4) ? null : Player(Dice.Roll(12))).ToList();
        PlayerPrefs.SetInt("Show Wins", Dice.Of(0, 1, 2));
        Answers.Set(own, "mPlayerColors", Enumerable.Range(0, 4).Select(_ => new Color(Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(5) / 4f)).ToArray());
        Answers.Call(own, "Start");
        Tell(texts);
        for (int i = 0; i < 12; i++)
        {
            int kind = Dice.Roll(4);
            if (kind == 0) own.ToggleWinCounterVisibility(Dice.Chance());
            else if (kind == 1 && handler.players.Count > 0)
            {
                Controller player = handler.players[Dice.Roll(handler.players.Count)];
                if (player != null) player.GetComponent<CharacterStats>().wins++;
            }
            else own.IncrementWinCounter(null);
            Tell(texts);
        }
    }

    static Controller Player(int wins)
    {
        var player = Objects.New<Controller>("player");
        ((CharacterStats)Objects.Part(player.gameObject, typeof(CharacterStats))).wins = wins;
        return player;
    }

    static void Tell(TextMeshProUGUI[] texts)
    {
        foreach (TextMeshProUGUI text in texts) told.Say(text.gameObject.activeSelf, text.text, text.color.r, text.color.g, text.color.b, text.color.a);
    }
}
