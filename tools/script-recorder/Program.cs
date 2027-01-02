using System;

static class Program
{
    static int Main(string[] arguments)
    {
        if (arguments.Length != 1)
        {
            Console.Error.WriteLine("usage: ScriptRecorder OUT_FILE\nLets the game's own scripts take random steps and writes a fingerprint of what each of them answered.");
            return 2;
        }
        Objects.Begin();
        Drawing.Begin();
        Objects.BeginTheTree();
        Objects.BeginTheTurns();
        FighterScripts.Begin();
        Objects.BeginTheRoutines();
        Curves.Begin();
        Sounds.Begin();
        Touching.Begin();
        Natives.Begin();
        Library.Begin();
        Texts.Begin();
        ControllerExamples.Begin();
        Leftovers.Begin();
        Settings.Begin();
        Editor.Begin();
        Workshop.Begin();
        Steam.Begin();
        MainScene.Begin();
        Rooms.Begin();
        Computers.Begin();
        MapScripts.Begin();
        Grips.Begin();
        Bosses.Begin();
        Touches.Begin();
        Rest.Begin();
        Dust.Begin();
        Achievements.Begin();
        Journeys.Begin();
        UnityEngine.Debug.logger.logEnabled = Environment.GetEnvironmentVariable("SF_WHY") == "all";
        using (var answers = new Answers(arguments[0]))
        {
            Levels.Record(answers);
            MapChoice.Record(answers);
            Managers.Record(answers);
            Rounds.Record(answers);
            Journeys.Record(answers);
            WeaponChoice.Record(answers);
            Options.Record(answers);
            Statistics.Record(answers);
            Moving.Record(answers);
            Effects.Record(answers);
            Sounds.Record(answers);
            Screens.Record(answers);
            Menus.Record(answers);
            PauseMenu.Record(answers);
            Pointing.Record(answers);
            Chat.Record(answers);
            Lobby.Record(answers);
            Geometry.Record(answers);
            Touching.Record(answers);
            Achievements.Record(answers);
            Fighters.Record(answers);
            Natives.Record(answers);
            Pads.Record(answers);
            Library.Record(answers);
            MapScripts.Record(answers);
            FighterScripts.Record(answers);
            Breakables.Record(answers);
            TextExamples.Record(answers);
            ControllerExamples.Record(answers);
            Leftovers.Record(answers);
            Editor.Record(answers);
            Workshop.Record(answers);
            MainScene.Record(answers);
            Players.Record(answers);
            Steering.Record(answers);
            Rooms.Record(answers);
            Computers.Record(answers);
            Grips.Record(answers);
            Snakes.Record(answers);
            Bosses.Record(answers);
            Touches.Record(answers);
            Followers.Record(answers);
            Rest.Record(answers);
            Fractures.Record(answers);
            Dust.Record(answers);
            Looks.Record(answers);
            Punches.Record(answers);
            Starts.Record(answers);
        }
        Environment.Exit(0);
        return 0;
    }
}
