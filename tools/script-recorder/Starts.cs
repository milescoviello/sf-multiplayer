using System;
using System.Linq;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

/// Small scripts that do nearly everything when they start, and the values that others start with.
static class Starts
{
    static Answers told;

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Color Hue() => new Color(Share(16f), Share(16f), Share(16f), Share(16f));

    public static void Record(Answers answers)
    {
        told = answers;
        answers.Row("SetImageColorByID", 200, _ => TakeTheColor());
        answers.Row("ShakeOnImpact", 40, _ => FindTheSpeaker());
        answers.Row("MapInfo", 1, _ => TellOfANewMap());
        answers.Row("WeaponPickUp.InitNetwork", 40, _ => NumberTheWeapons());
        answers.Row("DontBeRude.Words", 1, _ => CountTheWords());
    }

    static void TakeTheColor()
    {
        Levels.Start();
        GameObject root = Objects.New("player");
        if (!Dice.Chance(6)) On<Controller>(root).playerID = Dice.Roll(6) - 1;
        GameObject bar = Objects.In(root, "bar");
        Image image = Dice.Chance(4) ? null : On<Image>(bar);
        TextMeshProUGUI text = Dice.Chance() ? null : On<TextMeshProUGUI>(bar);
        if (image != null) image.color = Hue();
        if (text != null) text.color = Hue();
        var own = On<SetImageColorByID>(bar);
        own.orang = Hue();
        own.blu = Hue();
        own.rad = Hue();
        own.gren = Hue();
        Objects.Send(own, "Start");
        told.Say(image == null ? "none" : Touching.Text(image.color), text == null ? "none" : Touching.Text(text.color));
    }

    static void FindTheSpeaker()
    {
        Levels.Start();
        GameObject on = Objects.New("crate");
        AudioSource beside = Dice.Chance() ? On<AudioSource>(on) : null;
        AudioSource linked = Dice.Chance() ? On<AudioSource>(Objects.New("elsewhere")) : null;
        var own = On<ShakeOnImpact>(on);
        told.Say(own.ignoreRigidbodies, own.amount, own.threshold, own.scaleWithImpact);
        own.au = linked;
        Objects.Send(own, "Start");
        told.Say(own.au == null ? "none" : own.au == linked ? "linked" : own.au == beside ? "beside" : "another");
    }

    static void TellOfANewMap()
    {
        Levels.Start();
        var own = Objects.New<MapInfo>("map");
        told.Say(own.dontFollowTheSwoosher, own.dontSpawnItems, own.dontSpawnBots, own.extraWeaponSpawnTime, own.metaData.Count);
    }

    static void NumberTheWeapons()
    {
        Levels.Start();
        WeaponPickUp[] weapons = { Objects.New<WeaponPickUp>("first"), Objects.New<WeaponPickUp>("second") };
        for (int i = 0; i < 6; i++)
        {
            WeaponPickUp own = Dice.Of(weapons);
            Objects.BeginAFrame(Dice.Of(0.25f, 0.5f), 0.5f);
            if (Dice.Chance()) own.InitNetwork((ushort)Dice.Roll(65536));
            else own.DelayBy(Dice.Of(-0.5f, 0.5f, 2f));
            Objects.EndAFrame();
            told.Say(weapons.Select(one => one.NetworkSpawnIndex + " " + Answers.Text(one.CurrentDeadTime) + " " + Touching.Text(one.StartPos)).ToArray());
        }
    }

    // Only how many words there are and a fingerprint of them: the words themselves are the game's.
    static void CountTheWords()
    {
        var own = new DontBeRude();
        string[][] words = Enumerable.Range(0, 5).Select(list => Answers.Get<string[]>(own, "m_badwords" + list)).ToArray();
        foreach (string[] list in words.Concat(new[] { Answers.Get<string[]>(own, "m_goodWordsCollection") })) told.Say(list.Length, Answers.Fingerprint(string.Join("\n", list)).ToString("x16"));
    }
}
