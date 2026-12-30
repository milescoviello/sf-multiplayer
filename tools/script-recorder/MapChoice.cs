using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using InControl;
using LevelEditor;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// `MapSelectionHandler` with its menu: categories, pages, what is on, what is kept, and which map comes next.
static class MapChoice
{
    public static void Record(Answers answers)
    {
        answers.Row("MapSelectionHandler", 60, _ => Use(answers));
        answers.Row("MapSelectionHandler.FindFreeWorldEnum", 60, _ => Free(answers));
    }

    static MapSelectionHandler.MapCategoryUI Category(string name, int index) => new MapSelectionHandler.MapCategoryUI(name, index, null, null);

    static MapSelectionHandler With(params MapSelectionHandler.MapCategoryUI[] categories)
    {
        var own = Objects.New<MapSelectionHandler>("maps");
        Answers.Set(own, "m_Categories", categories.ToList());
        return own;
    }

    public static MapSelectionHandler OfChance(WorkshopMapWrapper[] loaded)
    {
        MapWorldsEnum[] worlds = { MapWorldsEnum.Woods, MapWorldsEnum.Lava, MapWorldsEnum.CustomLocal, MapWorldsEnum.CustomOnline };
        MapSelectionHandler own = With(worlds.Select((world, index) => Category(world.ToString(), index)).ToArray());
        List<MapSelectionHandler.MapCategoryUI> categories = Answers.Get<List<MapSelectionHandler.MapCategoryUI>>(own, "m_Categories");
        foreach (MapSelectionHandler.MapCategoryUI category in categories) category.IsActive = !Dice.Chance(4);
        // The game never ends its search when no map is left.
        categories[0].AddMapToCategory(new SingleMapUI("level", "Woods", 999, !Dice.Chance(4), new byte[0]));
        for (int i = 0; i < 2; i++)
            foreach (int level in Dice.Some(i, 7, _ => Dice.Roll(20)))
                categories[i].AddMapToCategory(new SingleMapUI("level", categories[i].CategoryName, level, !Dice.Chance(4), new byte[0]));
        foreach (int level in Dice.Some(0, 4, index => index))
            categories[2].AddMapToCategory(new SingleMapUI("own", "CustomLocal", "C:/levels/" + level, !Dice.Chance(4), null));
        foreach (WorkshopMapWrapper level in loaded)
            categories[3].AddMapToCategory(new SingleMapUI(level, "CustomOnline", !Dice.Chance(4)));
        Answers.Set(own, "m_RandomOrderMaps", Dice.Chance());
        return own;
    }

    static void Free(Answers answers)
    {
        Levels.Start();
        string[] names = Enum.GetNames(typeof(MapWorldsEnum)).Where(_ => !Dice.Chance(6)).Select(name => Dice.Chance(5) ? name.ToLower() : name).ToArray();
        MapSelectionHandler own = With(names.Select(Category).ToArray());
        string current = Dice.Of("blubb", names.FirstOrDefault() ?? "", "LAVA");
        answers.Say(current, names);
        answers.Ask(own, "FindFreeWorldEnum", current);
    }

    static void Use(Answers answers)
    {
        Levels.Start();
        GameObject menu = Objects.New("menu");
        LevelSelection levels = Levels.Some(1, 20);
        var loader = Objects.New<WorkshopMapsLoader>("loader");
        Answers.Set(typeof(WorkshopMapsLoader), "_instance", loader);
        Answers.Set(loader, "m_AllLocalLevels", Dice.Some(0, 10, index => new LocalWorkshopWrapper("own " + index, "C:/levels/" + index, new byte[index])));
        var own = (MapSelectionHandler)Objects.Part(menu, typeof(MapSelectionHandler));
        Answers.Set(own, "m_LevelSelection", levels);
        Answers.Set(own, "m_CategoryActiveColor", Color.red);
        Answers.Set(own, "m_CategoryDeactiveColor", Color.blue);
        Answers.Set(own, "m_MapCell", Cell());
        Answers.Set(own, "m_RandomOrderMapsToggle", Objects.In<Toggle>(menu, "order"));
        Answers.Set(own, "m_Selector", Objects.In(menu, "selector").transform);
        Answers.Set(own, "m_PresetMaps", Dice.Chance(3) ? new[] { Presets(MapWorldsEnum.Lava) } : new MapSelectionHandler.PresetMapCategoryUI[0]);
        Categories(menu);
        EventSystem.current = Objects.In<EventSystem>(menu, "events");
        PauseManager.usedKeyboard = Dice.Chance();
        if (Dice.Chance(3) == false) Save(levels);
        answers.Ask(own, "Start");
        Tell(answers, own);
        for (int i = 0; i < 25; i++) Step(answers, own);
    }

    static MapSelectionHandler.PresetMapCategoryUI Presets(MapWorldsEnum world) => new MapSelectionHandler.PresetMapCategoryUI
    {
        WorldEnum = world,
        Maps = Dice.Some(0, 5, index => new MapSelectionHandler.PresetSingleMapUI { MapName = "preset " + index }).ToList(),
    };

    static GameObject Cell()
    {
        var cell = Objects.New<Toggle>("cell");
        Objects.Part(cell.gameObject, typeof(SingleWeaponCellUI));
        Objects.In<TextMeshProUGUI>(cell.gameObject, "Text");
        Answers.Set(cell, "m_IsOn", true);
        return cell.gameObject;
    }

    static void Categories(GameObject menu)
    {
        int count = Dice.Of(12, 12, 13, 5);
        for (int i = 0; i < count; i++)
        {
            string name = Dice.Chance(6) ? "Lava" : "blubb";
            GameObject category = Objects.In<MapCategoryTAG>(menu, name).gameObject;
            var toggle = Objects.In<Toggle>(category, "Toggle");
            Answers.Set(Objects.In<TextMeshProUGUI>(toggle.gameObject, "Text"), "m_text", name.ToUpper());
            Answers.Set(toggle, "m_IsOn", true);
            Objects.Put(toggle.gameObject, new Vector3(-300.25f, 100f - 17.3f * i, 0.5f), new Vector2(100f + i, 20f));
            Objects.In(category, "Grid");
            Objects.In<Image>(category, "Panel");
        }
    }

    static void Save(LevelSelection levels)
    {
        var saved = new MapSelectionHandler.SavedMaps { RandomOrderedMaps = Dice.Chance() };
        if (!Dice.Chance(6))
            saved.SaveableCategories = Dice.Some(0, 14, index => new MapSelectionHandler.SaveableCategory
            {
                CategoryName = ((MapWorldsEnum)Math.Min(index, 12)).ToString(),
                CategoryActive = !Dice.Chance(4),
                Actives = Dice.Some(0, 20, _ => Dice.Chance()),
                Indexes = Dice.Some(0, 20, map => index == 10 ? "C:/levels/" + Dice.Roll(12) : index == 11 ? (7000000000UL + (ulong)map).ToString() : map.ToString()),
            });
        PlayerPrefs.SetString("SavedMaps", JsonUtility.ToJson(saved));
    }

    static List<MapSelectionHandler.MapCategoryUI> All(MapSelectionHandler own) => Answers.Get<List<MapSelectionHandler.MapCategoryUI>>(own, "m_Categories");

    static void Step(Answers answers, MapSelectionHandler own)
    {
        SingleMapUI[] shown = All(own).SelectMany(category => category.GetMapsForPage(Answers.Get<int>(own, "m_PageIndex"), 8)).Where(map => map.MapToggle != null).ToArray();
        switch (Dice.Roll(9))
        {
            case 0: answers.Ask(own, "OnLeftArrowClicked"); break;
            case 1: answers.Ask(own, "OnRightArrowClicked"); break;
            case 2: answers.Ask(own, "OnRandomOrderMapsToggleClicked", Dice.Chance()); break;
            case 3: answers.Ask(own, "CustomMapsWasLoaded", Dice.Some(0, 5, Levels.Loaded).ToList()); break;
            case 4:
                if (shown.Length > 0) Press(answers, shown[Dice.Roll(shown.Length)].MapToggle);
                break;
            case 5:
                Press(answers, All(own)[Dice.Roll(All(own).Count)].CategoryToggle);
                break;
            case 6:
                if (shown.Length > 0) Select(answers, shown[Dice.Roll(shown.Length)].MapToggle);
                break;
            case 7: Select(answers, All(own)[Dice.Roll(All(own).Count)].CategoryToggle); break;
            default:
                for (int i = 0; i < 6; i++) answers.Say("draws", own.GetRandomLevel(true)?.MapIndex);
                break;
        }
        Objects.EndTheFrame();
        Tell(answers, own);
    }

    static void Press(Answers answers, Toggle toggle) => answers.Try("press", () => toggle.isOn = !toggle.isOn);

    static void Select(Answers answers, Toggle toggle) => answers.Try("select", () => EventSystem.current.SetSelectedGameObject(toggle.gameObject));

    public static void Tell(Answers answers, MapSelectionHandler own)
    {
        answers.Say(Answers.Get<bool>(own, "m_RandomOrderMaps"), Answers.Get<int>(own, "m_MaxPages"), Answers.Get<int>(own, "m_PageIndex"), Settings.Preference("SavedMaps"));
        int page = Answers.Get<int>(own, "m_PageIndex");
        foreach (MapSelectionHandler.MapCategoryUI category in All(own))
        {
            answers.Say(category.CategoryName, category.IsActive, category.Index, Links(own, category.CategoryToggle));
            foreach (SingleMapUI map in category.CategoryMaps) answers.Say(map.IsLocallyActive, map.MapName, map.CategoryName, map.MapIndex, map.MapTypeEnum);
            foreach (SingleMapUI map in category.GetMapsForPage(page, 8)) answers.Say(map.MapIndex, Links(own, map.MapToggle));
        }
        foreach (Image panel in own.GetComponentsInChildren<Image>()) answers.Say(panel.color.r, panel.color.b);
        var selector = Answers.Get<RectTransform>(own, "m_Selector");
        if (selector != null) answers.Say(selector.position.x, selector.position.y, selector.position.z);
    }

    static string Links(MapSelectionHandler own, Toggle toggle)
    {
        if (toggle == null) return "none";
        Navigation links = toggle.navigation;
        return string.Join(" ", new[] { links.selectOnLeft, links.selectOnRight, links.selectOnUp, links.selectOnDown }.Select(link => NameOf(own, link)).ToArray());
    }

    static string NameOf(MapSelectionHandler own, Selectable link)
    {
        if (link == null) return "-";
        List<MapSelectionHandler.MapCategoryUI> all = All(own);
        for (int i = 0; i < all.Count; i++)
        {
            if (all[i].CategoryToggle == link) return "c" + i;
            int map = all[i].CategoryMaps.FindIndex(known => known.MapToggle == link);
            if (map >= 0) return i + "/" + map;
        }
        return "?";
    }
}
