using System;
using System.Collections.Generic;
using System.Linq;
using UltimateFracturing;
using UnityEngine;
using UnityEngine.SceneManagement;

/// The scripts of the sample scenes that came with the library of the fractures.
static partial class Fractures
{
    delegate void Begins(IntPtr own);
    delegate float AskSize(IntPtr own);
    delegate byte AskWhether(IntPtr own);
    delegate void AskEdges(IntPtr own, int which, IntPtr to);
    delegate int AskEdge(IntPtr own);
    delegate void SetEdge(IntPtr own, int pixels);

    static int scenes;
    static bool isPressed;
    static Color hue;

    static int get_sceneCountInBuildSettings() => scenes;
    static void LoadScene(int scene) => told.Say("loads", scene);
    static void LoadScene(string scene) => told.Say("loads", scene);
    static void Box(Rect at, string text) => told.Say("box", Touching.Text(at), text);
    static void Label(string text, GUILayoutOption[] options) => told.Say("label", text);
    static void Space(float pixels) => told.Say("space", pixels);
    static Color get_color() => hue;
    static void set_color(Color color) => told.Say("color", Touching.Text(hue = color));
    static void DrawTexture(Rect at, Texture texture, ScaleMode scale, bool blends) => told.Say("draws", Touching.Text(at), texture.name, (int)scale, blends);
    static void PlayClipAtPoint(AudioClip clip, Vector3 at, float volume) => told.Say("sound", clip.name, In(at), volume);
    static void WakeUp(Rigidbody own) => told.Say("wakes", own.name);
    static void set_solverIterations(Rigidbody own, int count) => told.Say("solves", count);
    static void RotateAroundInternal(Transform own, Vector3 axis, float radians) => told.Say("turns around", In(axis), radians);

    static bool Button(string text, GUILayoutOption[] options)
    {
        told.Say("button", text);
        return isPressed;
    }

    static IEnumerable<Action> StandInForTheSamples()
    {
        yield return Engine.Instead(typeof(SceneManager), new Func<int>(get_sceneCountInBuildSettings).Method);
        yield return Engine.Instead(typeof(SceneManager), new Action<int>(LoadScene).Method);
        yield return Engine.Instead(typeof(SceneManager), new Action<string>(LoadScene).Method);
        yield return Engine.Instead(typeof(GUI), new Action<Rect, string>(Box).Method);
        yield return Engine.Instead(typeof(GUI), new Func<Color>(get_color).Method);
        yield return Engine.Instead(typeof(GUI), new Action<Color>(set_color).Method);
        yield return Engine.Instead(typeof(GUI), new Action<Rect, Texture, ScaleMode, bool>(DrawTexture).Method);
        yield return Engine.Instead(typeof(GUILayout), new Action<string, GUILayoutOption[]>(Label).Method);
        yield return Engine.Instead(typeof(GUILayout), new Func<string, GUILayoutOption[], bool>(Button).Method);
        yield return Engine.Instead(typeof(GUILayout), new Action<float>(Space).Method);
        yield return Engine.Instead(typeof(AudioSource), new Action<AudioClip, Vector3, float>(PlayClipAtPoint).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Action<Rigidbody, int>(set_solverIterations).Method);
        yield return Engine.Instead(typeof(Rigidbody), new Action<Rigidbody>(WakeUp).Method);
        yield return Engine.Instead(typeof(Transform), new Action<Transform, Vector3, float>(RotateAroundInternal).Method);
    }

    // The class that lays out labels and buttons asks for the sizes of an empty style before its first use.
    static void BeginTheLayout()
    {
        foreach (string call in new[] { "Init", "Cleanup" }) Engine.On("RectOffset::" + call, new Begins(own => { }));
        foreach (string side in new[] { "left", "right", "top", "bottom" })
        {
            Engine.On("RectOffset::get_" + side, new AskEdge(own => 0));
            Engine.On("RectOffset::set_" + side, new SetEdge((own, pixels) => { }));
        }
        foreach (string size in new[] { "Width", "Height" })
        {
            Engine.On("GUIStyle::get_fixed" + size, new AskSize(own => 0f));
            Engine.On("GUIStyle::get_stretch" + size, new AskWhether(own => 0));
        }
        Engine.On("GUIStyle::INTERNAL_CALL_GetRectOffsetPtr", new AskEdges((own, which, to) => System.Runtime.InteropServices.Marshal.WriteIntPtr(to, IntPtr.Zero)));
    }

    static void RecordTheSamples(Answers answers)
    {
        BeginTheLayout();
        Action[] undo = StandInForTheSamples().ToArray();
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) => told.Say("pushes", own.name, In(force), (int)mode);
        answers.Row("LogicGlobalFracturing", 300, _ => LookAtTheHelp());
        answers.Row("UltimateFracturingFPS", 400, _ => WalkWithAGun());
        Moving.Pushed = pushed;
        Settings.WentDown.Clear();
        PauseMenu.Keys.Clear();
        foreach (Action one in undo) one();
    }

    static void LookAtTheHelp()
    {
        const int FirstNumber = (int)KeyCode.Alpha1;
        Begin();
        typeof(LogicGlobalFracturing).TypeInitializer.Invoke(null, null);
        told.Say(LogicGlobalFracturing.HelpVisible);
        scenes = Dice.Roll(8);
        LogicGlobalFracturing.HelpVisible = Dice.Chance();
        var help = Objects.New<LogicGlobalFracturing>("help");
        if (Dice.Chance()) Objects.Send(help, "Start");
        var sphere = Objects.New<LogicCollidingSphere>("sphere");
        sphere.ObjectToDrop = On<Rigidbody>(Objects.New("falls"));
        sphere.ObjectToDrop.isKinematic = Dice.Chance();
        Objects.Send(sphere, "Start");
        var goblin = Objects.New<LogicExplodingGoblin>("goblin");
        told.Say(goblin.ExplosionForce);
        goblin.ExplosionForce = Share(3f);
        FracturedObject target = goblin.TargetFracturedObject = Broken();
        Objects.Send(target, "Start");
        MonoBehaviour[] samples = { sphere, Objects.New<LogicCompoundObject>("compound"), Objects.New<LogicArcsAndColumns>("arcs"), goblin, Objects.New<LogicExplodingFloor>("floor") };
        for (int i = 0; i < 6; i++)
        {
            Settings.WentDown.Clear();
            for (int number = 0; number < 9; number++) if (Dice.Chance(6)) Settings.WentDown.Add((KeyCode)(FirstNumber + number));
            if (Dice.Chance(3)) Settings.WentDown.Add(KeyCode.F1);
            isPressed = Dice.Chance(3);
            Objects.Send(help, "Update");
            Objects.Send(Dice.Of(samples), "OnGUI");
            Objects.Send(sphere, "Update");
            var info = new FracturedChunk.CollisionInfo(OneOf(target), Vector3.zero, true) { bCancelCollisionEvent = Dice.Chance() };
            string hears = Dice.Of("OnChunkDetach", "OnFreeChunkCollision", "");
            if (hears != "") Answers.Call(sphere, hears, info);
            told.Say(LogicGlobalFracturing.HelpVisible, info.bCancelCollisionEvent, sphere.ObjectToDrop.isKinematic);
            Tell(target);
        }
    }

    static void TellTheDefaults(UltimateFracturingFPS own) =>
        told.Say((int)own.ShootMode, own.MouseSpeed, own.HUDSize, own.WeaponShotVolume, own.ExplosionForce, own.ExplosionRadius, own.RecoilDuration, own.RecoilIntensity,
            own.InitialObjectSpeed, own.ObjectScale, own.ObjectMass, own.ObjectLife);

    static UltimateFracturingFPS Armed()
    {
        var own = Objects.New<UltimateFracturingFPS>("walker");
        TellTheDefaults(own);
        Objects.Stand(own.gameObject, Grid(5), Dice.Roll(360), Vector3.one);
        own.ShootMode = (UltimateFracturingFPS.Mode)Dice.Roll(2);
        own.MouseSpeed = Share(16f);
        own.HUDSize = Share(64f);
        own.HUDTexture = Objects.Bare<Texture2D>("cross");
        own.HUDColorNormal = new Color(Share(16f), Share(16f), Share(16f), 1f);
        own.HUDColorRaycast = new Color(Share(16f), Share(16f), Share(16f), 1f);
        if (!Dice.Chance(4))
        {
            own.Weapon = Objects.In(own.gameObject, "gun").transform;
            Objects.Stand(own.Weapon.gameObject, Grid(5), Dice.Roll(360), Vector3.one);
            On<MeshRenderer>(own.Weapon.gameObject);
        }
        own.AudioWeaponShot = MaybeAClip("shot");
        own.WeaponShotVolume = Share(16f);
        own.ExplosionForce = Share(3f);
        own.ExplosionRadius = Share(4f);
        own.RecoilDuration = 0.125f + Share(64f);
        own.RecoilIntensity = Share(16f);
        if (!Dice.Chance(4)) On<Rigidbody>(own.ObjectToShoot = Objects.New("ball"));
        own.InitialObjectSpeed = Share(2f);
        own.ObjectScale = 0.5f + Share(8f);
        own.ObjectMass = 0.5f + Share(8f);
        own.ObjectLife = Share(2f);
        return own;
    }

    static void WalkWithAGun()
    {
        const int LeftButton = -1;
        Begin();
        hue = Color.white;
        UltimateFracturingFPS own = Armed();
        FracturedObject target = Broken();
        Objects.Send(target, "Start");
        Drawing.ScreenWidth = Dice.Of(640, 1281);
        Drawing.ScreenHeight = Dice.Of(360, 721);
        Pointing.Mouse = new Vector2(Dice.Roll(640), Dice.Roll(360));
        Objects.Send(own, "Start");
        for (int i = 0; i < 10; i++)
        {
            Settings.WentDown.Clear();
            PauseMenu.Keys.Clear();
            if (Dice.Chance(5)) Settings.WentDown.Add(KeyCode.W);
            if (Dice.Chance()) Settings.WentDown.Add(KeyCode.Space);
            if (Dice.Chance()) PauseMenu.Keys.Add(LeftButton);
            Pointing.Down[0] = Dice.Chance(3);
            if (Dice.Chance()) Pointing.Mouse = new Vector2(Dice.Roll(640), Dice.Roll(360));
            FracturedChunk chunk = OneOf(target);
            isMet = chunk != null && Dice.Chance();
            met = isMet ? chunk.GetComponent<Collider>() : null;
            DieTimer[] before = Objects.Every<DieTimer>().ToArray();
            Pass(own, "Update");
            foreach (DieTimer timer in Objects.Every<DieTimer>().Except(before).Where(timer => timer.name.StartsWith("ball")))
                told.Say("shoots", In(timer.transform.position), In(timer.transform.localScale), timer.GetComponent<Rigidbody>().mass, timer.SecondsToDie);
            Objects.Send(own, "OnGUI");
            told.Say((int)own.ShootMode, MapScripts.In(own.transform.localRotation));
            if (own.Weapon != null) told.Say(In(own.Weapon.localPosition), MapScripts.In(own.Weapon.localRotation), own.Weapon.GetComponent<Renderer>().enabled);
            Tell(target);
        }
        Pointing.Down[0] = false;
        PauseMenu.Keys.Clear();
    }
}
