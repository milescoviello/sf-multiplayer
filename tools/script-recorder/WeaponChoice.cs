using System.Collections.Generic;
using System.Linq;
using LevelEditor;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// `WeaponSelectionHandler` with its menu: which weapons fall, how often, and what is kept.
static class WeaponChoice
{
    public static void Record(Answers answers) => answers.Row("WeaponSelectionHandler", 80, _ => Use(answers));

    static void Use(Answers answers)
    {
        Levels.Start();
        Answers.Set(typeof(WeaponSelectionHandler), "<SelectableWeapons>k__BackingField", null);
        string[] held = Dice.Some(6, 30, _ => Dice.Of("Pistol", "Big Gun", "big gun", "Saw", "ICE  gun", "Lava Beam", "Spike Ball", "Bow"));
        GameObject menu = Objects.New("menu");
        var own = (WeaponSelectionHandler)Objects.Part(menu, typeof(WeaponSelectionHandler));
        Answers.Set(own, "m_Selector", Objects.In(menu, "selector").transform);
        Answers.Set(own, "m_CategoryActiveColor", Color.red);
        Answers.Set(own, "m_CategoryDeactiveColor", Color.blue);
        Answers.Set(typeof(ResourcesManager), "_instance", Resources(held));
        EventSystem.current = Objects.In<EventSystem>(menu, "events");
        List<Toggle> toggles = Menu(menu, held);
        if (!Dice.Chance(3)) PlayerPrefs.SetString("SavedWeapons", JsonUtility.ToJson(new WeaponSelectionHandler.SavedWeapons { Actives = Dice.Some(Dice.Chance(4) ? 0 : 34, 40, _ => !Dice.Chance(3)) }));
        answers.Ask(own, "Start");
        Tell(answers, own);
        for (int i = 0; i < 15; i++) Step(answers, own, toggles);
    }

    static ResourcesManager Resources(string[] held)
    {
        GameObject player = Objects.New("player"), weapons = Objects.In(player, "Weapons");
        for (int i = 0; i < held.Length; i++)
        {
            var weapon = Objects.In<Weapon>(weapons, i + " " + held[i]);
            weapon.weaponDrop = Objects.New("drop" + i);
            Answers.Set(weapon, "m_Rarity", (byte)Dice.Roll(5));
        }
        var resources = Objects.New<ResourcesManager>("resources");
        Answers.Set(resources, "m_CharacterObject", player);
        return resources;
    }

    static List<Toggle> Menu(GameObject menu, string[] held)
    {
        var toggles = new List<Toggle>();
        int categories = 1 + Dice.Roll(4);
        for (int i = 0; i < categories; i++)
        {
            string name = Dice.Of("Guns", "Snakes", "guns", "Other");
            GameObject category = Objects.In<WeaponCategoryTAG>(menu, name).gameObject;
            toggles.Add(Labelled(category, "Toggle", name.ToUpper(), true));
            GameObject grid = Objects.In(category, "Grid");
            foreach (string weapon in Dice.Some(0, 6, _ => Dice.Chance(40) ? "Nothing" : Dice.Of(held)))
                toggles.Add(Labelled(grid, "cell", weapon, Dice.Chance()));
            Objects.In<Image>(category, "Panel");
        }
        for (int i = 0; i < toggles.Count; i++) Objects.Put(toggles[i].gameObject, new Vector3(3.5f * i, 0.7f * i, 0.25f), Vector2.one);
        return toggles;
    }

    static Toggle Labelled(GameObject under, string name, string text, bool isOn)
    {
        var toggle = Objects.In<Toggle>(under, name);
        Answers.Set(toggle, "m_IsOn", isOn);
        Answers.Set(Objects.In<TextMeshProUGUI>(toggle.gameObject, "Text"), "m_text", text);
        return toggle;
    }

    static void Step(Answers answers, WeaponSelectionHandler own, List<Toggle> toggles)
    {
        Toggle toggle = toggles[Dice.Roll(toggles.Count)];
        switch (Dice.Roll(5))
        {
            case 0: answers.Try("press", () => toggle.isOn = !toggle.isOn); break;
            case 1: answers.Try("select", () => EventSystem.current.SetSelectedGameObject(toggle.gameObject)); break;
            case 2: answers.Ask(own, "GetWeaponByIndex", Dice.Roll(32)); break;
            case 3: answers.Ask(own, "GetSelectableWeaponByIndex", Dice.Roll(32)); break;
            default:
                for (int i = 0; i < 9; i++)
                    answers.Try("draws", () =>
                    {
                        int drawn = own.GetRandomWeaponIndex(true, out GameObject weapon);
                        answers.Say("draws", drawn, weapon);
                    });
                break;
        }
        Tell(answers, own);
    }

    static void Tell(Answers answers, WeaponSelectionHandler own)
    {
        answers.Say(Settings.Preference("SavedWeapons"));
        foreach (WeaponSelectionHandler.WeaponCategoryUI category in Answers.Get<List<WeaponSelectionHandler.WeaponCategoryUI>>(own, "m_Categories"))
            answers.Say(category.Category, category.Index, category.IsActive);
        foreach (WeaponSelectionHandler.SingleWeaponUI weapon in Answers.Get<List<WeaponSelectionHandler.SingleWeaponUI>>(own, "m_Weapons"))
            answers.Say(weapon.WeaponName, weapon.Category, weapon.WeaponIndex, weapon.Rarity, weapon.IsLocallyActive);
        foreach (Image panel in own.GetComponentsInChildren<Image>()) answers.Say(panel.color.r, panel.color.b);
        Vector3 at = Answers.Get<Transform>(own, "m_Selector").position;
        answers.Say(at.x, at.y, at.z);
    }
}
