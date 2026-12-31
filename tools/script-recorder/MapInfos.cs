using System;
using System.IO;
using System.Linq;
using InControl;
using Steamworks;
using TMPro;
using UnityEngine;

/// `CustomMapInfoSubscriberHandler`: what a map is called and who made it, and the three punches that subscribe to it.
static partial class Workshop
{
    static readonly InputControlType[] Punching = { InputControlType.RightTrigger, InputControlType.Action3 };

    static CustomMapInfoSubscriberHandler info;
    static CodeStateAnimation[] moving;
    static TextMeshProUGUI[] texts;
    static InputDevice pad;

    static void RecordTheMapInfo()
    {
        Action undo = Engine.Instead(typeof(CharacterActions), new Func<CharacterActions>(CreateWithAnyBindings).Method);
        InputDevice before = Answers.Get<InputDevice>(typeof(InputManager), "activeDevice");
        Action<string> tell = Steam.Tell;
        Steam.Tell = text => told.Say(text);
        told.Row("CustomMapInfoSubscriberHandler", 200, _ => Inform());
        Steam.Tell = tell;
        Answers.Set(typeof(InputManager), "activeDevice", before);
        undo();
        Pointing.Down[0] = false;
        Settings.WentDown.Clear();
        Steam.Strangers.Clear();
    }

    static CharacterActions CreateWithAnyBindings() => null;

    static void Inform()
    {
        Levels.Start();
        States.Clear();
        Steam.Strangers.Clear();
        Answers.Set(typeof(MapSelectionHandler), "<Instance>k__BackingField", MapChoice.OfChance(new LevelEditor.WorkshopMapWrapper[0]));
        pad = new InputDevice("pad");
        foreach (InputControlType kind in Punching) pad.AddControl(kind, kind.ToString());
        Answers.Set(typeof(InputManager), "activeDevice", pad);
        GameObject canvas = Objects.New("canvas");
        GameObject about = Objects.In<CodeStateAnimation>(canvas, "MapInfo").gameObject;
        texts = new[] { "CurrentMapText", "By" }.Select(name => Objects.In<TextMeshProUGUI>(about, name)).ToArray();
        GameObject subscribe = Objects.In<CodeStateAnimation>(canvas, "Subscribe").gameObject;
        moving = new[] { about, subscribe }.Select(own => own.GetComponent<CodeStateAnimation>())
            .Concat(new[] { "Image1", "Image2", "Image3" }.Select(name => Objects.In<CodeStateAnimation>(subscribe, name))).ToArray();
        info = (CustomMapInfoSubscriberHandler)Objects.Part(canvas, typeof(CustomMapInfoSubscriberHandler));
        Answers.Call(info, "Awake");
        for (int i = 0; i < 25; i++)
        {
            Objects.BeginAFrame(0.02f, 0.02f);
            told.Try("happens", HappenToTheInfo);
            Punch();
            Answers.Call(info, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(moving.Select(own => own.state1).ToArray(), texts[0].text ?? "", "|", texts[1].text ?? "");
        }
    }

    static void HappenToTheInfo()
    {
        switch (Dice.Roll(12))
        {
            case 0:
            case 1:
            case 2: info.AssignNewMap(SomeMap()); break;
            case 3:
            case 4: Answers.Call(info, "OnSteamUGCQueryCompleted", Asked(), Dice.Chance(9)); break;
            case 5: info.HideMapInfo(); break;
            case 6:
            case 7: info.ShowSubscribe(); break;
            case 8: if (Dice.Chance()) info.HideSubscribe(); break;
            case 9: Steam.Strangers.Clear(); break;
            case 10: States[Map()] = (uint)Dice.Roll(2); break;
        }
    }

    static MapWrapper SomeMap()
    {
        var kind = (MapType)Dice.Roll(3);
        byte[] data = kind == MapType.Landfall ? BitConverter.GetBytes(Dice.Chance() ? 999 : Dice.Roll(20))
            : kind == MapType.CustomOnline ? BitConverter.GetBytes(Map())
            : InBytes("C:/levels/" + Dice.Roll(5));
        return new MapWrapper { MapType = (byte)kind, MapData = Dice.Chance(9) ? data.Take(2).ToArray() : data };
    }

    public static byte[] InBytes(string path)
    {
        var bytes = new MemoryStream();
        new BinaryWriter(bytes).Write(path);
        return bytes.ToArray();
    }

    static SteamUGCQueryCompleted_t Asked()
    {
        ulong owner = Steam.User(Dice.Of("a", "b", "c"));
        if (Dice.Chance(3)) Steam.Strangers.Add(owner);
        results = Dice.Some(0, 1, _ => new SteamUGCDetails_t
        {
            m_nPublishedFileId = new PublishedFileId_t(Map()),
            m_rgchTitle = "map " + Dice.Roll(9),
            m_rgchDescription = "",
            m_rgchTags = "",
            m_pchFileName = "",
            m_rgchURL = "",
            m_ulSteamIDOwner = owner,
        });
        return new SteamUGCQueryCompleted_t { m_handle = new UGCQueryHandle_t(3), m_eResult = Dice.Chance(9) ? EResult.k_EResultFail : EResult.k_EResultOK };
    }

    static void Punch()
    {
        foreach (InputControlType kind in Punching) Answers.Set(pad.GetControl(kind), "thisState", new InputControlState { State = Dice.Chance(9) });
        Settings.WentDown.Clear();
        if (Dice.Chance(9)) Settings.WentDown.Add(KeyCode.C);
        Pointing.Down[0] = Dice.Chance(9);
    }
}
