using System.Linq;
using System.Text.RegularExpressions;
using TMPro;
using UnityEngine;

/// `StatLevel`: who is named with which number, in which wording, and how it types itself. Only the names, the numbers and
/// the length of everything else are told, the words belong to the game.
static class Statistics
{
    static readonly string[] Checks =
    {
        "CheckForBestKiller", "CheckForWorstKiller", "CheckForFallOut", "CheckForBulletHits", "CheckForPickups", "CheckForBulletFired",
        "CheckForPunches", "CheckForBlocks", "CheckForBulletMissed", "CheckForCrownSteals", "CheckForThrows",
    };

    static readonly string[] Counts =
    {
        "wins", "kills", "deaths", "suicides", "falls", "crownSteals", "bulletsHit", "bulletsMissed", "bulletsShot", "blocks", "punchesLanded",
        "weaponsPickedUp", "weaponsThrown",
    };

    public static void Record(Answers answers)
    {
        answers.Row("StatLevel.Checks", 300, _ => Check(answers));
        answers.Row("StatLevel", 6, _ => Play(answers));
        answers.Row("CharacterStats.SetRandomStats", 50, _ => Shuffle(answers));
    }

    static StatLevel Level(out TextMeshProUGUI text)
    {
        Levels.Start();
        for (int i = Dice.Roll(5); i > 0; i--)
        {
            var player = Objects.New<Controller>("player");
            player.playerID = Dice.Roll(5);
            player.isAI = Dice.Chance(5);
            var stats = (CharacterStats)Objects.Part(player.gameObject, typeof(CharacterStats));
            foreach (string count in Counts) Answers.Set(stats, count, Dice.Roll(5));
        }
        var own = Objects.New<StatLevel>("level");
        text = Objects.In<TextMeshProUGUI>(own.gameObject, "Text");
        return own;
    }

    static string Shape(string text) => Regex.Replace(text ?? "", @"\b(YELLOW|BLUE|RED|GREEN)\b|\d|[^\d]", own => own.Length > 1 || char.IsDigit(own.Value[0]) ? own.Value : ".");

    static void Check(Answers answers)
    {
        StatLevel own = Level(out _);
        answers.Ask(own, "StartStatLevel");
        foreach (string check in Checks) answers.Say(check, Shape((string)Answers.Call(own, check)));
    }

    static void Play(Answers answers)
    {
        StatLevel own = Level(out TextMeshProUGUI text);
        answers.Ask(own, "Start");
        for (int i = 0; i < 2600; i++)
        {
            Objects.BeginAFrameWithTheRoutines(Dice.Of(1, 2, 3) / 64f);
            answers.Ask(own, "Update");
            answers.Say(Shape(text.text));
        }
    }

    static void Shuffle(Answers answers)
    {
        Levels.Start();
        var own = Objects.New<CharacterStats>("stats");
        foreach (string count in Counts) Answers.Set(own, count, Dice.Roll(100));
        answers.Ask(own, "SetRandomStats");
        answers.Ask(own, "GetString");
    }
}
