using System;
using System.Linq;
using System.Runtime.Serialization;
using LevelEditor;
using Steamworks;
using UnityEngine;

/// `LevelSelection`: the order of the worlds, what comes next, and the bytes that stand for a map.
static class Levels
{
    static readonly string[] Lists =
    {
        "forestLevels", "desertLevels", "factoryLevels", "castleLevels", "winterLevels", "westernLevels", "laserLevels", "lavaLevels",
        "xmasLevels", "halloweenLevels",
    };

    public static void Record(Answers answers)
    {
        answers.Row("LevelSelection.GetOrderedLevel", 40, _ => Order(answers));
        answers.Row("LevelSelection.GetLevelsWithWorld", 5, _ => Worlds(answers));
        answers.Row("LevelSelection.MakeMapWrapperOf", 400, _ => Wrap(answers));
        answers.Row("LevelSelection.GetNextLevel", 40, _ => Next(answers));
    }

    public static LevelSelection Some(int least, int most)
    {
        var own = Objects.New<LevelSelection>("levels");
        foreach (string list in Lists) Answers.Set(own, list, Dice.Some(least, most, _ => 1 + Dice.Roll(200)));
        Answers.Set(own, "m_ImageData", new LevelSelection.ImageData());
        return own;
    }

    static void Order(Answers answers)
    {
        Start();
        LevelSelection own = Some(Dice.Chance(4) ? 0 : 1, 3);
        OptionsHolder.maps = 0;
        if (Dice.Chance()) PlayerPrefs.SetInt("HasChangedLevelPref", Dice.Roll(2));
        for (int i = 0; i < 50; i++)
        {
            answers.Ask(own, "GetOrderedLevel");
            answers.Say(OptionsHolder.maps);
        }
    }

    static void Worlds(Answers answers)
    {
        Start();
        LevelSelection own = Some(0, 4);
        foreach (MapWorldsEnum world in Enum.GetValues(typeof(MapWorldsEnum))) answers.Say(world, own.GetLevelsWithWorld(world));
    }

    static void Wrap(Answers answers)
    {
        Start();
        MapType kind = Dice.Of(MapType.Landfall, MapType.CustomLocal, MapType.CustomOnline);
        string index = kind == MapType.Landfall ? (Dice.Roll(2000) - 1000).ToString()
            : kind == MapType.CustomOnline ? (1234567890123UL * (ulong)Dice.Roll(1000)).ToString()
            : new string(Dice.Some(0, Dice.Of(3, 40, 300), _ => Dice.Of('a', 'Z', '/', ' ', ':', 'å', '画')));
        var map = (SingleMapUI)FormatterServices.GetUninitializedObject(typeof(SingleMapUI));
        map.MapTypeEnum = kind;
        map.MapIndex = index;
        answers.Say(kind, index);
        answers.Ask(Some(0, 0), "MakeMapWrapperOf", map);
    }

    static void Next(Answers answers)
    {
        Start();
        LevelSelection own = Some(0, 0);
        own.multiplayerBlackList = Dice.Some(0, 5, _ => Dice.Roll(20));
        bool online = Dice.Chance();
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", online);
        WorkshopMapWrapper[] loaded = Dice.Some(0, 5, Loaded);
        if (!Dice.Chance(4))
        {
            var loader = Objects.New<WorkshopMapsLoader>("loader");
            loader.m_lastMapNeededDownloading = Dice.Chance();
            Answers.Set(loader, "m_IsDownloading", Dice.Chance());
            Answers.Set(loader, "m_loadedCustomLevels", loaded.ToList());
            Answers.Set(own, "m_WorkshopLoader", loader);
            answers.Say(own.IsDownloadingMaps(), own.LastMapNeededDownloading());
        }
        MapSelectionHandler maps = MapChoice.OfChance(loaded);
        for (int i = 0; i < 70; i++) answers.Ask(own, "GetNextLevel");
        answers.Say(own.GetAllCustomMapsActive(true).Select(level => level.MapID).ToArray());
        own.RemoveAllLocalMapsFromWorkshopCycle();
        MapChoice.Tell(answers, maps);
    }

    public static WorkshopMapWrapper Loaded(int index)
    {
        var level = (WorkshopMapWrapper)FormatterServices.GetUninitializedObject(typeof(WorkshopMapWrapper));
        Give(level, "LevelName", "level " + index);
        Give(level, "DateTime", "day " + index);
        Give(level, "PublishID", new PublishedFileId_t(7000000000UL + (ulong)index));
        Give(level, "Visibility", (ERemoteStoragePublishedFileVisibility)Dice.Roll(3));
        return level;
    }

    static void Give(object own, string property, object value) => Answers.Set(own, "<" + property + ">k__BackingField", value);

    public static void Start()
    {
        Objects.ClearTheTree();
        Steam.Clear();
        Settings.Clear(Dice.Roll(1000000));
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
    }
}
