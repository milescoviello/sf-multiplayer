using System;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;

/// `ChatManager` of a player here and one elsewhere while keys go down, someone talks and players come, and `DontBeRude`
/// with words of our own in place of the game's.
static partial class Chat
{
    static readonly string[] Said = { "", "hi", "nice one", "Two LEMONS please", "that is Sour", "ΟΔΟΣ", "İstanbul", "ÉTÉ" };
    static readonly string[][] Rude = { new[] { "Lemon", "lime" }, new[] { "sour" }, new string[0], new[] { "οδοσ", "été" }, new[] { "istanbul" } };
    static readonly string[] Instead = { "fruit is fine", "sweet", "never", "a road", "a town" };

    static Answers told;

    delegate byte Flag();
    delegate void PlayOneShot(IntPtr own, IntPtr clip, float volume);
    delegate void Draw(IntPtr vector);
    delegate void Make(IntPtr own, int display);
    delegate void Forget(IntPtr own);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("Event::Init", new Make((own, display) => { }));
        Engine.On("Event::Cleanup", new Forget(own => { }));
        Engine.On("Input::get_anyKeyDown", new Flag(() => (byte)(Settings.WentDown.Count > 0 ? 1 : 0)));
        Engine.On("AudioSource::PlayOneShot", new PlayOneShot((own, clip, volume) => told.Say("plays", Engine.At(own), Engine.At(clip), volume)));
        Engine.On("Random::INTERNAL_get_insideUnitSphere", new Draw(vector => Objects.Write(vector, new Vector3(Dice.Roll(9), Dice.Roll(9), Dice.Roll(9)) / 8f)));
        Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method);
        Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(Play).Method);
        Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, string>(OnTalked).Method);
        answers.Row("DontBeRude", 200, _ => Censor());
        answers.Row("ChatManager", 60, _ => Talk());
        BeginToType();
        answers.Row("TMP_InputField", 100, _ => Type());
    }

    static void AddShake(ScreenshakeHandler own, Vector3 direction) => told.Say("shakes", direction.x, direction.y, direction.z);

    static void Play(CodeAnimation own) => told.Say("bobs", own);

    static void OnTalked(NetworkPlayer own, string text) => told.Say("says", own, text);

    static DontBeRude Filter()
    {
        var own = new DontBeRude();
        Answers.Set(own, "m_badWordsCollection", Rude);
        Answers.Set(own, "m_goodWordsCollection", Instead);
        return own;
    }

    static void Censor()
    {
        string text = string.Join(Dice.Of("", " "), Dice.Some(0, 3, _ => Dice.Of(Said)));
        Filter().CensorString(ref text);
        told.Say(text);
    }

    static ChatManager Player(string name, bool isHere)
    {
        GameObject body = Objects.New(name);
        Objects.Part(body, typeof(AudioSource));
        Answers.Set(Objects.Part(body, typeof(NetworkPlayer)), "mHasLocalControl", isHere);
        GameObject chat = Objects.In(body, name + "'s chat");
        ((CodeStateAnimation)Objects.Part(chat, typeof(CodeStateAnimation))).state1 = false;
        var own = (ChatManager)Objects.Part(chat, typeof(ChatManager));
        Answers.Set(own, "textFilter", Filter());
        own.StartTypeClip = Clip("start typing");
        own.endTypeClip = Clip("end typing");
        own.startBubbleClip = Clip("start bubble");
        own.updateBubbleClip = Clip("update bubble");
        Objects.In<CodeAnimation>(chat, name + "'s bubble");
        Objects.In<TextMeshPro>(chat, name + "'s text").text = "";
        return own;
    }

    static AudioClip Clip(string name) => Objects.Bare<AudioClip>(name);

    static void Talk()
    {
        Levels.Start();
        EventSystem.current = Objects.New<EventSystem>("events");
        var manager = Objects.New<GameManager>("manager");
        Answers.Set(typeof(GameManager), "_instance", manager);
        Answers.Set(typeof(ScreenshakeHandler), "_instance", Objects.New<ScreenshakeHandler>("camera"));
        TMP_InputField field = manager.chatInputField = Objects.New<TMP_InputField>("field");
        var slides = (CodeStateAnimation)Objects.Part(field.gameObject, typeof(CodeStateAnimation));
        OptionsHolder.chat = 0;
        PauseManager.isPaused = false;
        ChatManager.isTyping = Dice.Chance();
        ChatManager[] all = { Player("here", true), Player("elsewhere", false) };
        Objects.Tell = text => told.Say(text);
        foreach (ChatManager own in all)
        {
            Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", Dice.Chance());
            Answers.Call(own, "Awake");
        }
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", true);
        foreach (ChatManager own in all) Answers.Call(own, "Start");
        for (int i = 0; i < 100; i++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 16) / 64f, 1 / 64f);
            Settings.WentDown.Clear();
            if (Dice.Chance(4)) Settings.WentDown.Add(KeyCode.Return);
            if (Dice.Chance(16)) Settings.WentDown.Add(KeyCode.Escape);
            if (Dice.Chance(4)) Settings.WentDown.Add(KeyCode.A);
            switch (Dice.Roll(24))
            {
                case 0: OptionsHolder.chat = Dice.Roll(3); break;
                case 1: PauseManager.isPaused = Dice.Chance(); break;
                case 2: Answers.Call(all[Dice.Roll(2)], "Start"); break;
                case 3:
                case 4:
                case 5: all[Dice.Roll(2)].Talk(Dice.Of(Said)); break;
                case 6: EventSystem.current.SetSelectedGameObject(null); break;
            }
            if (ChatManager.isTyping && Dice.Chance(3)) field.text += Dice.Of(Said);
            foreach (ChatManager own in all) Answers.Call(own, "Update");
            told.Say(ChatManager.isTyping, EventSystem.current.currentSelectedGameObject == field.gameObject, slides.state1, field.text);
            foreach (ChatManager own in all)
                told.Say(Answers.Get<float>(own, "disableChatIn"), own.GetComponent<CodeStateAnimation>().state1, own.GetComponentInChildren<TextMeshPro>().text);
        }
    }
}
