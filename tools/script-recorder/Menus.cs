using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using Steamworks;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// Small scripts of the menus and of what hangs over the players: sequences of animations, names, the crown, texts that change
/// their color or say who can join.
static class Menus
{
    static Answers told;

    delegate void GiveColor(IntPtr own, int name, IntPtr color);
    delegate IntPtr Give(IntPtr own);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("Renderer::get_sharedMaterial", new Give(own => Engine.Address(Drawn[Engine.At(own)])));
        Engine.On("Material::INTERNAL_CALL_GetColorImpl", new GiveColor((own, name, color) => Marshal.Copy(Paints[Engine.At(own)], 0, color, 4)));
        answers.Row("AnimationSequence", 200, _ => PlayInTurn());
        answers.Row("OnlinePlayerUI", 100, _ => Name());
        answers.Row("Crown", 100, _ => Crown());
        answers.Row("ServerLobbyTextUI", 20, _ => Wait());
        answers.Row("WhiteTextOnHover", 100, _ => Hover());
        answers.Row("SetTextColorOnSelected", 20, _ => Remember());
        answers.Row("SetImageColor", 20, _ => Paint());
    }

    public static readonly Dictionary<object, Material> Drawn = new Dictionary<object, Material>();
    public static readonly Dictionary<object, float[]> Paints = new Dictionary<object, float[]>();

    static Color AnyColor() => new Color(Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(5) / 4f);

    static void Say(Color color) => told.Say(color.r, color.g, color.b, color.a);

    static void PlayInTurn()
    {
        Levels.Start();
        var own = Objects.New<AnimationSequence>("sequence");
        own.selectedState = own.currentState = true;
        own.stateAnimations = Dice.Some(0, 4, _ =>
        {
            var animation = Objects.New<CodeStateAnimation>("part");
            animation.state1 = Dice.Chance();
            return animation;
        });
        own.delayBeforePlayingEvent = own.stateAnimations.Select(_ => Dice.Of(0.02f, 0.1f, 0.3f)).ToArray();
        own.delayBeforePlayingEventWhenReturning = own.stateAnimations.Select(_ => Dice.Of(0.02f, 0.1f, 0.3f)).ToArray();
        for (int i = 0; i < 60; i++)
        {
            Objects.BeginAFrame(0f, Dice.Of(1, 3, 9) / 64f);
            switch (Dice.Roll(12))
            {
                case 0:
                case 1: own.Play(); break;
                case 2: own.Play(Dice.Chance()); break;
                case 3: own.StartCoroutine((IEnumerator)Answers.Call(own, "PlayAnimations")); break;
            }
            Answers.Call(own, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(own.isPlaying, own.selectedState, own.currentState, own.stateAnimations.Select(animation => animation.state1).ToArray());
        }
    }

    static ConnectedClientData Client(int index)
    {
        if (Dice.Chance(4)) return null;
        var client = new ConnectedClientData { ClientID = new CSteamID(Dice.Chance(6) ? 0 : Steam.User(Dice.Of("a", "b", "c"))) };
        Answers.Set(client, "mPingInMs", (float)Dice.Roll(300));
        if (Dice.Chance(4)) return client;
        client.PlayerObject = Objects.New("player");
        Move(Objects.In<Torso>(client.PlayerObject, "torso").gameObject);
        return client;
    }

    static void Move(GameObject own) => Objects.Put(own, new Vector3(0f, Dice.Roll(40) / 3f, Dice.Roll(40) / 7f), Vector2.zero);

    static void Name()
    {
        Levels.Start();
        Steam.Tell = text => { };
        Options.Network(online: Dice.Chance(), hosts: true, isPublic: true);
        OptionsHolder.ping = Dice.Roll(2);
        var own = Objects.New<OnlinePlayerUI>("names");
        TextMeshProUGUI[] texts = Enumerable.Range(0, 4).Select(_ => Objects.New<TextMeshProUGUI>("name")).ToArray();
        foreach (TextMeshProUGUI text in texts)
        {
            text.text = "";
            ((CodeStateAnimation)Objects.Part(text.gameObject, typeof(CodeStateAnimation))).state1 = false;
        }
        Answers.Set(own, "mPlayerTexts", texts);
        Answers.Set(own, "mPlayerColors", Enumerable.Range(0, 4).Select(_ => AnyColor()).ToArray());
        Answers.Call(own, "Awake");
        foreach (TextMeshProUGUI text in texts) Say(text.color);
        ConnectedClientData[] clients = Enumerable.Range(0, 4).Select(Client).ToArray();
        MultiplayerManager manager = UnityEngine.Object.FindObjectOfType<MultiplayerManager>();
        Answers.Set(manager, "mConnectedClients", clients);
        for (int i = 0; i < 50; i++)
        {
            Objects.BeginAFrame(1 / 64f, Dice.Of(2, 8, 20) / 64f);
            int who = Dice.Roll(4);
            switch (Dice.Roll(16))
            {
                case 0: told.Try("Init", own.Init); break;
                case 1: told.Try("OnUpdated", own.OnUpdated); break;
                case 2: own.TextStay(); break;
                case 3: clients[who] = Client(who); break;
                case 4:
                    if (clients[who] != null && clients[who].PlayerObject != null) UnityEngine.Object.Destroy(clients[who].PlayerObject);
                    break;
                case 5:
                case 6:
                case 7:
                    if (clients[who] != null && clients[who].PlayerObject != null) Move(clients[who].PlayerObject.transform.GetChild(0).gameObject);
                    break;
            }
            told.Try("Update", () => Answers.Call(own, "Update"));
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            foreach (TextMeshProUGUI text in texts)
                told.Say(text.GetComponent<CodeStateAnimation>().state1, ((Component)text).transform.position.y, ((Component)text).transform.position.z, "'" + text.text + "'");
        }
    }

    static void Crown()
    {
        Levels.Start();
        var own = Objects.New<Crown>("crown");
        own.crownLevels = Enumerable.Range(0, 3).Select(level => Objects.New("level")).ToArray();
        for (int i = 1; i < 3; i++) own.crownLevels[i].SetActive(false);
        Controller[] players = Enumerable.Range(0, 3).Select(_ => Objects.New<Controller>("player")).ToArray();
        GameObject[] heads = players.Select(player => Objects.In<HeadRenderer>(player.gameObject, "head").gameObject).ToArray();
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(1 / 64f, 1 / 64f);
            int who = Dice.Roll(3);
            switch (Dice.Roll(8))
            {
                case 0: own.SetNewKing(players[who], Dice.Chance()); break;
                case 1: own.SetNewKing(null, Dice.Chance()); break;
                case 2: Answers.Call(own, "SetCrownLevel", Dice.Roll(5)); break;
                case 3: Answers.Call(own, "ResetKing"); break;
                case 4: Move(heads[who]); break;
                case 5: Answers.Call(own, "BeKing"); break;
                case 6: own.StartCoroutine((IEnumerator)Answers.Call(own, "ChangeOwner")); break;
            }
            Answers.Call(own, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(Array.IndexOf(players, own.crownBarrer), own.transform.position.y, own.transform.position.z, own.crownLevels.Select(level => level.activeSelf).ToArray(), Objects.HowManyWait);
        }
    }

    static void Wait()
    {
        Levels.Start();
        ELobbyType type = Dice.Of(ELobbyType.k_ELobbyTypePrivate, ELobbyType.k_ELobbyTypeFriendsOnly, ELobbyType.k_ELobbyTypePublic, ELobbyType.k_ELobbyTypeInvisible);
        Answers.Set(typeof(MatchmakingHandler), "mLobbyType", type);
        var text = Objects.New<TextMeshPro>("wait");
        var own = (ServerLobbyTextUI)Objects.Part(text.gameObject, typeof(ServerLobbyTextUI));
        Answers.Call(own, "Awake");
        Answers.Call(own, "OnEnable");
        told.Say(type, text.text);
    }

    static void Hover()
    {
        Levels.Start();
        var events = Objects.New<EventSystem>("events");
        EventSystem.current = events;
        var module = (ExtendedInputModule)Objects.Part(events.gameObject, typeof(ExtendedInputModule));
        Answers.Set(module, "m_PointerData", new Dictionary<int, PointerEventData>());
        Answers.Set(module, "m_EventSystem", events);
        Answers.Call(module, "Awake");
        GameObject[] all = Enumerable.Range(0, 3).Select(_ => Objects.New("button")).ToArray();
        var texts = all.Select(button => Objects.In<TextMeshProUGUI>(button, "text")).ToArray();
        var own = all.Select(button => (WhiteTextOnHover)Objects.Part(button, typeof(WhiteTextOnHover))).ToArray();
        foreach (WhiteTextOnHover script in own) Answers.Call(script, "Start");
        for (int i = 0; i < 20; i++)
        {
            int who = Dice.Roll(3);
            WhiteTextOnHover.CURRENTLY_SELECTED = Dice.Chance() ? null : all[Dice.Roll(3)];
            switch (Dice.Roll(9))
            {
                case 0: own[who].BeginHover(); break;
                case 1: own[who].EndHover(); break;
                case 2: own[who].BeginSelect(); break;
                case 3: own[who].EndSelect(); break;
                case 4: own[who].OnPointerEnter(null); break;
                case 5: own[who].OnPointerExit(null); break;
                default:
                    Answers.Set(events, "m_CurrentSelected", Dice.Chance() ? null : all[Dice.Roll(3)]);
                    PointerEventData data = ExtendedInputModule.GetPointerEventData();
                    data.hovered.Clear();
                    data.hovered.AddRange(all.Where(_ => Dice.Chance(3)));
                    foreach (WhiteTextOnHover script in own) Answers.Call(script, "Update");
                    break;
            }
            foreach (TextMeshProUGUI text in texts) Say(text.color);
        }
    }

    static void Remember()
    {
        Levels.Start();
        GameObject button = Objects.New("button");
        Objects.In<TextMeshProUGUI>(button, "text").color = AnyColor();
        var own = (SetTextColorOnSelected)Objects.Part(button, typeof(SetTextColorOnSelected));
        Answers.Call(own, "Start");
        Say(Answers.Get<Color>(own, "c"));
    }

    static void Paint()
    {
        Levels.Start();
        GameObject root = Objects.New("character");
        LineRenderer line = Objects.In<LineRenderer>(root, "line");
        var material = (Material)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(Material));
        Drawn[line] = material;
        Color color = AnyColor();
        Paints[material] = new[] { color.r, color.g, color.b, color.a };
        var image = Objects.In<Image>(root, "image");
        Answers.Call(Objects.Part(image.gameObject, typeof(SetImageColor)), "Awake");
        Say(image.color);
    }
}
