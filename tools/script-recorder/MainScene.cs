using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using Steamworks;
using UnityEngine;

/// Scripts of the main scene and of the test chamber that belong to nothing bigger, and first values that nothing else shows.
static class MainScene
{
    static Answers told;
    static int scenes;
    static bool restarts, begins, isMissing, isPacked;
    static SteamAPIWarningMessageHook_t hook;

    delegate void Toward(IntPtr from, IntPtr to, float radians, float length, IntPtr result);
    delegate int Number();
    delegate byte Yes();
    delegate byte Ask(uint app);
    delegate void Do();
    delegate void Hook(IntPtr hook);

    public static void Begin()
    {
        Engine.On("Vector3::INTERNAL_CALL_RotateTowards", new Toward((from, to, radians, length, result) =>
        {
            told.Say("turns", Text(from), Text(to), Touching.Text(radians), Touching.Text(length));
            Objects.Write(result, Objects.Read(to) * 0.5f);
        }));
        Engine.On("SceneManagement.SceneManager::get_sceneCountInBuildSettings", new Number(() => scenes));
        Engine.OnSteam("RestartAppIfNecessary", new Ask(app =>
        {
            told.Say("asks whether to start again", app);
            if (isMissing) throw new DllNotFoundException("CSteamworks");
            return Flag(restarts);
        }));
        Engine.OnSteam("Init", new Yes(() => { told.Say("begins"); return Flag(begins); }));
        Engine.OnSteam("Shutdown", new Do(() => told.Say("ends")));
        Engine.OnSteam("RunCallbacks", new Do(() => told.Say("runs the callbacks")));
        Engine.OnSteam("ISteamClient_SetWarningMessageHook", new Hook(own =>
        {
            told.Say("wants the warnings");
            hook = (SteamAPIWarningMessageHook_t)Marshal.GetDelegateForFunctionPointer(own, typeof(SteamAPIWarningMessageHook_t));
        }));
    }

    static byte Flag(bool own) => (byte)(own ? 1 : 0);

    static string Text(IntPtr at) => Touching.Text(Objects.Read(at));

    static float Share(float parts) => Dice.Roll(9) / parts;

    static Vector3 Somewhere() => new Vector3(Dice.Roll(9) - 4, Share(7f) * 9f, Share(3f) * 5f - 7f);

    public static void Record(Answers answers)
    {
        told = answers;
        answers.Row("DynamicCam", 100, _ => Follow());
        answers.Row("TestChamberSyncHandler", 60, _ => Sync());
        answers.Row("LevelSelection.Start", 20, _ => Count());
        answers.Row("TimeHandler", 10, _ => FirstValues());
        answers.Row("Poly2Tri.GetHashCode", 20, _ => Hash());
        Achievements.AskSteamItself();
        Action undo = Engine.Instead(typeof(Packsize), new Func<bool>(Test).Method);
        UnityEngine.Debug.logger.logEnabled = true;
        answers.Row("SteamManager", 80, _ => Link());
        Objects.Added = own => own;
        undo();
        Objects.Logs = false;
        UnityEngine.Debug.logger.logEnabled = Environment.GetEnvironmentVariable("SF_WHY") == "all";
    }

    static void Follow()
    {
        Levels.Start();
        GameObject rig = Objects.New("rig");
        Objects.Part(rig, typeof(Wobble));
        Objects.Part(rig, typeof(Rigidbody));
        Objects.In<Camera>(rig, "camera");
        var own = (DynamicCam)Objects.Part(rig, typeof(DynamicCam));
        own.cameraAllowedMovement = Moving.Curve();
        rig.transform.position = Somewhere();
        Drawing.Sees = new Drawing.Eye();
        Texts.Tall = 5f + Share(2f);
        List<Hip> hips = Dice.Some(1, 4, at => Objects.New<Hip>("hip " + at)).ToList();
        foreach (Hip hip in hips) hip.transform.position = Somewhere();
        Objects.Send(own, "Start");
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.3f, 0.7f), 0f);
            GameManager.inFight = !Dice.Chance(4);
            foreach (Hip hip in hips)
            {
                if (Dice.Chance()) hip.transform.position = Somewhere();
                hip.cameraImportance = Dice.Of(1f, 1f, Share(8f));
            }
            Drawing.Sees.Size = Texts.Tall;
            Objects.Send(own, Dice.Of("Update", "FixedUpdate"));
            told.Say(Texts.Tall, Touching.Text(rig.transform.position));
        }
    }

    static void Sync()
    {
        Levels.Start();
        var sender = Objects.New<TestChamberSyncObjectSender>("sender");
        var receiver = Objects.New<TestChamberSyncObjectReciever>("receiver");
        var own = Objects.New<TestChamberSyncHandler>("handler");
        sender.transform.position = Somewhere();
        receiver.transform.position = Somewhere();
        Answers.Set(own, "m_SimulatedMS", (uint)Dice.Roll(200));
        Answers.Set(own, "m_MessagesPerSecond", (uint)(1 + Dice.Roll(30)));
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = (forward, up, turned) =>
        {
            told.Say("looks", Text(forward), Text(up));
            Marshal.Copy(new[] { 0.6f, 0f, 0f, 0.8f }, 0, turned, 4);
        };
        foreach (MonoBehaviour script in new MonoBehaviour[] { sender, own }) Objects.Send(script, "Start");
        for (int i = 0; i < 30; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.1f), Dice.Of(1 / 64f, 0.05f));
            if (Dice.Chance(4)) sender.AssignNewDestination();
            if (Dice.Chance()) Answers.Call(sender, "FakeRandomMovement");
            Objects.Send(receiver, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.Send(own, "LateUpdate");
            Objects.EndAFrame();
            told.Say(Touching.Text(sender.transform.position), Touching.Text(receiver.transform.position), Touching.Text(receiver.transform.up));
        }
        Objects.LooksAlong = looks;
    }

    static void Count()
    {
        Levels.Start();
        scenes = Dice.Roll(200);
        Objects.IsEditor = Dice.Chance();
        WorkshopMapsLoader loader = Dice.Chance() ? Objects.New<WorkshopMapsLoader>("loader") : null;
        Answers.Set(typeof(WorkshopMapsLoader), "_instance", loader);
        LevelSelection own = Levels.Some(0, 0);
        if (Dice.Chance()) Objects.Send(own, "Start");
        UnityEngine.Debug.logger.logEnabled = Objects.Logs = true;
        Objects.Tell = text => told.Say(text);
        own.SetNewCustomMapCycle(new ulong[0]);
        Objects.Logs = false;
        told.Say(Answers.Get<int>(own, "numberOfMaps"), own.ForceID, Answers.Get<WorkshopMapsLoader>(own, "m_WorkshopLoader") != null);
        Objects.IsEditor = false;
        Answers.Set(typeof(WorkshopMapsLoader), "_instance", null);
    }

    static void FirstValues()
    {
        TimeHandler.managerTime = Share(4f);
        TimeHandler.pauseTime = Share(4f);
        typeof(TimeHandler).TypeInitializer.Invoke(null, null);
        told.Say(TimeHandler.managerTime, TimeHandler.pauseTime);
    }

    static void Hash()
    {
        double x = Dice.Roll(9), y = Dice.Roll(9);
        foreach (Func<object> make in new Func<object>[] { () => new Poly2Tri.Point2D(x, y), () => new Poly2Tri.Rect2D(), () => new Poly2Tri.SplitComplexPolygonNode() })
        {
            object own = make(), other = make();
            uint place = unchecked((uint)Engine.Address(own).ToInt64());
            told.Say(own.GetHashCode() == unchecked((int)((place << 3) * 2654435761u)), own.GetHashCode() == own.GetHashCode(), own.GetHashCode() == other.GetHashCode());
        }
    }

    static bool Test() => isPacked;

    static void Link()
    {
        Levels.Start();
        Objects.Logs = true;
        Objects.Tell = text => told.Say(text.Split('\n')[0]);
        Answers.Set(typeof(SteamManager), "s_instance", null);
        Answers.Set(typeof(SteamManager), "s_EverInialized", false);
        Objects.Added = Wake;
        hook = null;
        for (int i = 0; i < 12; i++)
        {
            restarts = Dice.Chance(6);
            begins = !Dice.Chance(3);
            isMissing = Dice.Chance(6);
            isPacked = !Dice.Chance(4);
            SteamManager[] all = Objects.Every<SteamManager>().Where(one => one != null).ToArray();
            SteamManager any = all.Length == 0 ? null : all[Dice.Roll(all.Length)];
            switch (Dice.Roll(7))
            {
                case 0:
                case 1: told.Try("Initialized", () => told.Say("Initialized", SteamManager.Initialized)); break;
                case 2: Objects.New("another").AddComponent<SteamManager>(); break;
                case 3: if (any != null) any.gameObject.SetActive(!any.gameObject.activeSelf); break;
                case 4: if (any != null) UnityEngine.Object.Destroy(any.gameObject); break;
                case 5: if (hook != null) hook(Dice.Roll(3), new StringBuilder("warning " + Dice.Roll(9))); break;
                default: if (any != null && any.gameObject.activeSelf) Objects.Send(any, "Update"); break;
            }
            foreach (SteamManager one in Objects.Every<SteamManager>().Where(one => Objects.IsDoomed(one.gameObject)).ToArray()) Objects.Send(one, "OnDestroy");
            Objects.EndTheFrame();
            told.Say(Objects.Every<SteamManager>().Select(one => Answers.Get<bool>(one, "m_bInitialized")), Answers.Get<SteamManager>(typeof(SteamManager), "s_instance") != null);
        }
    }

    static Component Wake(Component own)
    {
        if (own is SteamManager script)
            told.Try("Awake", () =>
            {
                Objects.Send(script, "Awake");
                Objects.Send(script, "OnEnable");
            });
        return own;
    }
}
