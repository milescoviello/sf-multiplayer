using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.Serialization;
using UnityEngine;

/// `GameManager`: its lists of guns, who is alive, whose devices it keeps, and its clocks.
static class Managers
{
    static readonly string[] GunLists = { "weapons", "weaponsT2", "weaponsT3", "weaponSpeciaTier" };

    public static void Record(Answers answers)
    {
        Engine.On("Cursor::set_lockState", new Action<int>(_ => { }));
        answers.Row("GameManager.FindWeaponByIndex", 200, _ => Guns(answers));
        answers.Row("GameManager.KillAllPlayers", 100, _ => Players(answers));
        answers.Row("GameManager.Update", 40, _ => Clocks(answers));
        answers.Row("GameManager.IsInLobby", 60, _ => Lobby(answers));
        answers.Row("GameManager.OnMapSizeChanged", 200, _ => Sizes(answers, TellWhatFightsFeel));
        answers.Row("MapSizeOnTheScreen", 200, _ => Sizes(answers, TellWhatIsSeen));
    }

    static string Gun() => Dice.Of("Gun", "Gun", "gun", "Gun ", "") + Dice.Roll(12) + Dice.Of("", "", "(Clone)", " ");

    static void Guns(Answers answers)
    {
        Levels.Start();
        var own = Objects.New<GameManager>("game");
        foreach (string list in GunLists)
        {
            GameObject[] guns = Dice.Some(0, 6, _ => Objects.New(Gun()));
            Answers.Set(own, list, guns);
            answers.Say(list, guns);
        }
        for (int i = 0; i < 8; i++)
        {
            answers.Ask(own, "FindWeaponByIndex", Dice.Roll(12));
            answers.Ask(own, "FindWeaponIdByName", Gun());
            answers.Ask(own, "GetWeaponWithIndexAndOverFlow", (byte)Dice.Roll(16));
        }
    }

    static void Players(Answers answers)
    {
        Levels.Start();
        var own = Objects.New<GameManager>("game");
        List<Controller> players = Enumerable.Range(0, 1 + Dice.Roll(4)).Select(_ => Player()).ToList();
        List<CharacterActions> devices = players.Select(player => player.PlayerActions).ToList();
        own.playersAlive = players.ToList();
        for (int i = 0; i < 12; i++)
        {
            List<Controller> some = players.Where(player => player != null && Dice.Chance()).ToList();
            switch (Dice.Roll(6))
            {
                case 0: own.SaveDevicesForNextGame(some); break;
                case 1: answers.Say("killed", own.KillAllPlayers(true)); break;
                case 2: own.KillAllPlayers(some); break;
                case 3:
                case 4: if (own.SavedDevicesForNetwork.Count > 1) answers.Say("device", devices.IndexOf(own.GetNextSavedDeviceForNetwork())); break;
                default: answers.Ask(own, "GetPlayersAlive"); break;
            }
            Objects.EndTheFrame();
            answers.Say(own.playersAlive.Select(player => players.IndexOf(player)), own.SavedDevicesForNetwork.Select(device => devices.IndexOf(device)));
        }
    }

    static Controller Player()
    {
        var player = Objects.New<Controller>("player");
        Answers.Set(player, "mHasControl", !Dice.Chance(4));
        Answers.Set(player, "mPlayerActions", FormatterServices.GetUninitializedObject(typeof(CharacterActions)));
        return player;
    }

    static void Clocks(Answers answers)
    {
        Levels.Start();
        var own = Objects.New<GameManager>("game");
        var bots = Objects.New<HoardHandler>("bots");
        Answers.Set(own, "hoardHandler", bots);
        Answers.Set(own, "secondsBeforeSuddendeath", Dice.Of(0f, 25f));
        OptionsHolder.weaponsSpawn = 2;
        OptionsHolder.bots = Dice.Roll(11);
        for (int i = 0; i < 60; i++)
        {
            GameManager.inFight = !Dice.Chance(15);
            GameManager.stillInMenu = Dice.Chance(40);
            Objects.BeginAFrameWithTheRoutines(Dice.Of(1f / 60f, 0.1f, 0.33f, 1.7f));
            answers.Ask(own, "Update");
            answers.Say(own.matchTime, bots.specificNumber, Answers.Get<float>(own, "randomWeaponCounter"));
        }
    }

    static float Some(float parts) => (1 + Dice.Roll(40)) / parts;

    static Vector3 Side(float parts) => new Vector3(Some(parts), Some(parts), Some(parts));

    static void Sizes(Answers answers, Action<Answers, GameManager, GameObject[]> tell)
    {
        Levels.Start();
        var own = Objects.New<GameManager>("game");
        GameObject edge = Objects.New("Death");
        GameObject box = Objects.In<BoxCollider>(edge, "Death").gameObject;
        box.transform.localScale = new Vector3(10f, 11f, 65f);
        Objects.New<BoxCollider>("floor");
        Answers.Set(own, "m_CameraAspectFix", Objects.New<AspectFix>("camera"));
        own.GameCanvas = Objects.New("canvas");
        own.GameCanvas.transform.localScale = Side(300f);
        own.winText = Objects.In<TMPro.TextMeshProUGUI>(own.GameCanvas, "words");
        GameObject[] all = { edge, own.GameCanvas, Objects.New<BarsHandler>("bars").gameObject, Objects.New<BackGround>("background").gameObject, Objects.New<BackGround>("another").gameObject };
        foreach (GameObject background in all.Skip(3)) background.GetComponent<BackGround>().StartScale = Side(13f);
        for (int i = 0; i < 6; i++)
        {
            own.winText.gameObject.SetActive(true);
            answers.Ask(own, "OnMapSizeChanged", Dice.Of(10f, Some(3f), Some(0.7f)));
            tell(answers, own, all);
        }
    }

    static float[] Numbers(GameObject own) => new[] { own.transform.localScale.x, own.transform.localScale.y, own.transform.localScale.z };

    static void TellWhatFightsFeel(Answers answers, GameManager own, GameObject[] all) =>
        answers.Say(own.LastAppliedScale, Answers.Get<float>(Answers.Get<AspectFix>(own, "m_CameraAspectFix"), "mapSize"), Numbers(all[0]));

    static void TellWhatIsSeen(Answers answers, GameManager own, GameObject[] all) =>
        answers.Say(own.winText.gameObject.activeSelf, all.Skip(1).SelectMany(Numbers));

    static void Lobby(Answers answers)
    {
        Levels.Start();
        var own = Objects.New<GameManager>("game");
        own.lastMapNumber = new MapWrapper { MapType = (byte)Dice.Roll(3), MapData = BitConverter.GetBytes(Dice.Roll(3)) };
        answers.Say(own.GetCurrentMap());
        answers.Ask(own, "IsInLobby");
    }
}
