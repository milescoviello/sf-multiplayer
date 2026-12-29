using System;

static class Program
{
    static int Main(string[] arguments)
    {
        if (arguments.Length != 1)
        {
            Console.Error.WriteLine("usage: ControllerRecorder OUT_FOLDER");
            return 2;
        }
        Engine.SetText("unityVersion", "5.6.7f1");
        Engine.SetNumber("platform", (float)UnityEngine.RuntimePlatform.WindowsPlayer);
        using (var profiles = new Recording(arguments[0], "profiles.tsv"))
            Profiles.Record(profiles);
        using (var matching = new Recording(arguments[0], "matching.tsv"))
            Matching.Record(matching);
        using (var devices = new Recording(arguments[0], "devices.tsv"))
            Devices.Record(devices);
        using (var actions = new Recording(arguments[0], "actions.tsv"))
            Actions.Record(actions);
        Environment.Exit(0);
        return 0;
    }
}
