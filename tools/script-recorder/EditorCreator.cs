using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using LevelEditor;
using UnityEngine;
using UnityEngine.UI;

/// `LevelCreator` with a mouse and keys. The camera looks straight at the map, and what a ray meets are the boxes around the
/// colliders without their turns, the newest first.
static partial class Editor
{
    static readonly Toggle[] Toggles = new Toggle[4];
    static readonly List<string> Heard = new List<string>();

    static LevelCreator creator;
    static EditorToolsUI toolsUI;
    static Transform[] points;
    static bool holdsLeft, holdsRight;

    delegate IntPtr Cast(IntPtr from, IntPtr along, float far, int layers, int triggers);
    delegate IntPtr CastABox(IntPtr middle, IntPtr half, IntPtr along, IntPtr turned, float far, int layers, int triggers);
    delegate void Pause(byte on);

    static void BeginTheCreator()
    {
        Engine.On("Collider::INTERNAL_get_bounds", new Give((own, value) => System.Runtime.InteropServices.Marshal.StructureToPtr(BoxOf((BoxCollider)Engine.At(own)), value, false)));
        Engine.On("Physics::INTERNAL_CALL_RaycastAll", new Cast((from, along, far, layers, triggers) => Hits(Met(Objects.Read(from), Vector3.zero))));
        Engine.On("Physics::INTERNAL_CALL_BoxCastAll", new CastABox((middle, half, along, turned, far, layers, triggers) => Hits(Met(Objects.Read(middle), Objects.Read(half)))));
        Engine.On("AudioListener::set_pause", new Pause(on => told.Say("pauses", on != 0)));
    }

    static void TellALine(Vector3 from, Vector3 to) => told.Say("line", Touching.GizmoColor, Text(from), Text(to));

    static void RecordTheCreator()
    {
        Func<Vector3, Vector3> screen = Texts.ToTheScreen, view = Touching.SeenAt;
        Func<Vector3, float[]> ray = Texts.RayThrough;
        Func<IntPtr, IntPtr, IntPtr, byte> meets = Texts.Meets;
        Func<Renderer, Bounds> bounds = Fighters.BoundsOf;
        Action<Vector3, float> ball = Natives.DrawsABall;
        Natives.DrawsABall = (at, radius) => told.Say("sphere", Touching.GizmoColor, Text(at), radius);
        Texts.ToTheScreen = at => new Vector3((at.z / 36f + 0.5f) * 1280f, (at.y / 20f + 0.5f) * 720f, at.x + 30f);
        Touching.SeenAt = at => new Vector3(at.z - 30f, (at.y - 0.5f) * 20f, (at.x - 0.5f) * 36f);
        Texts.RayThrough = at => new[] { -30f, (at.y / 720f - 0.5f) * 20f, (at.x / 1280f - 0.5f) * 36f, 1f, 0f, 0f };
        Texts.Meets = Meet;
        Touching.DrawsLines = TellALine;
        Fighters.BoundsOf = own => new Bounds(own.transform.position, Whole(own.transform.lossyScale));
        Action[] undo =
        {
            Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(Play).Method), Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(OnDisable).Method),
        };
        told.Row("LevelEditor.SnapPosition", 300, _ => Snap());
        told.Row("LevelEditor.LevelCreator", 200, _ => Create());
        foreach (Action one in undo) one();
        Texts.ToTheScreen = screen;
        Texts.RayThrough = ray;
        Texts.Meets = meets;
        Touching.SeenAt = view;
        Touching.DrawsLines = null;
        Fighters.BoundsOf = bounds;
        Natives.DrawsABall = ball;
        Release();
    }

    static void Play(CodeAnimation own)
    {
        told.Say("plays", own.gameObject.name);
        Answers.Set(own, "m_IsPlaying", true);
    }

    static void OnDisable(CodeAnimation own) => Answers.Set(own, "m_IsPlaying", false);

    static Vector3 Whole(Vector3 own) => new Vector3(Mathf.Abs(own.x), Mathf.Abs(own.y), Mathf.Abs(own.z));

    static Bounds BoxOf(BoxCollider own)
    {
        Vector3 scale = own.transform.lossyScale;
        return new Bounds(Vector3.Scale(own.center, scale) + own.transform.position, Whole(Vector3.Scale(own.size, scale)));
    }

    static BoxCollider[] Met(Vector3 middle, Vector3 half)
    {
        Func<float, float, float, float, bool> meets = (a, reachOfA, b, reachOfB) => Mathf.Abs((float)(a - b)) <= (float)(reachOfA + reachOfB);
        BoxCollider[] all = Objects.Every<BoxCollider>().ToArray();
        return all.Reverse().Where(own => own.gameObject.activeInHierarchy).Where(own =>
        {
            Bounds box = BoxOf(own);
            return meets(middle.y, half.y, box.center.y, box.extents.y) && meets(middle.z, half.z, box.center.z, box.extents.z);
        }).ToArray();
    }

    static IntPtr Hits(BoxCollider[] met)
    {
        var hits = new RaycastHit[met.Length];
        for (int i = 0; i < met.Length; i++)
        {
            object hit = hits[i];
            Answers.Set(hit, "m_Collider", met[i]);
            hits[i] = (RaycastHit)hit;
        }
        return Engine.Address(hits);
    }

    static byte Meet(IntPtr from, IntPtr along, IntPtr into)
    {
        Vector3 start = Objects.Read(from);
        BoxCollider met = Met(start, Vector3.zero).FirstOrDefault();
        if (met == null) return 0;
        Bounds box = BoxOf(met);
        float front = box.center.x - box.extents.x;
        Texts.Hand(into, met, front - start.x, new Vector3(front, start.y, start.z));
        return 1;
    }

    static void Snap()
    {
        var face = new LevelCreator.Vector2Pair { Vec_A = new Vector2(Share(9f), Share(9f)), Vec_B = new Vector2(Share(9f), Share(9f)) };
        var axis = (LevelCreator.SnapAxis)Dice.Roll(3);
        var mask = (LevelCreator.SnapMask)Dice.Roll(3);
        Vector3 at = Somewhere();
        int kind = Dice.Roll(3);
        var own = kind == 0 ? new LevelCreator.SnapPosition(at) : kind == 1 ? new LevelCreator.SnapPosition(at, axis) : new LevelCreator.SnapPosition(face, at, axis);
        for (int i = 0; i < 4; i++)
        {
            if (Dice.Chance()) own.SetNewDiff(Somewhere());
            if (Dice.Chance(3)) own.SetNewPoint(Somewhere());
            told.Try("reaches", () => told.Say(own.HasReachedThreshold(Somewhere(), Share(9f))));
            var copy = new LevelCreator.SnapPosition(own);
            told.Say(Text(copy.Point), copy.Axis, copy.Type);
        }
        var corner = new LevelCreator.SnapCorner(face.Vec_A, mask);
        var side = new LevelCreator.SnapFace(face, mask);
        told.Say(corner.x, corner.y, Text(corner.Point), corner.Mask, Text(side.Vec_A), Text(side.Vec_B), side.Mask);
    }

    static void Create()
    {
        Start();
        SetUpTheCreator();
        told.Try("start", () => Answers.Call(creator, "Start"));
        if (!Dice.Chance(10)) creator.Init();
        bool dragsBlocks = Dice.Chance();
        if (dragsBlocks) told.Try("begins", BeginToDrag);
        for (int i = 0; i < 30; i++)
        {
            Objects.BeginAFrame(0.02f, 0.02f);
            if (!dragsBlocks || Dice.Chance(8)) told.Try("happens", Happen);
            PressForTheCreator(dragsBlocks);
            told.Try("update", () => Answers.Call(creator, "Update"));
            Objects.ForgetRoutines(MovesNothing);
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(string.Join(" ", Heard.ToArray()));
            Heard.Clear();
            TellTheCreator();
            TellTheLevel();
            TellTheScene();
        }
        creator.Destruct();
        Answers.Set(typeof(DialougePanelUI), "<IsOpen>k__BackingField", false);
    }

    static void BeginToDrag()
    {
        creator.SetSelectedGameObjectFromUI("ground");
        if (!Toggles[1].isOn) toolsUI.ToggleSnap();
        if (Dice.Chance()) toolsUI.ToggleMirror();
    }

    /// The engine fails a script that touches what is destroyed.
    static bool MovesNothing(IEnumerator routine) => Answers.Get<Transform>(routine, "moveTransform") == null;

    static void SetUpTheCreator()
    {
        ResetTheTools();
        LevelObject.NetworkIDSetter = 0;
        LevelEditorInputManager.Instance.Destruct();
        LevelEditorInputManager.SetNewInputState(true, true);
        EditorWeaponUI.CurrentSelectedWeapon = 0;
        holdsLeft = holdsRight = false;
        Pointing.Mouse = new Vector2(640f, 360f);
        prefabs = new[] { 0, 1, 2, 3, 4, 6 }.Select(index => Prefab(index == 0 ? "GROUND" : Known[index], Made[index])).ToArray();
        weapons = Dice.Some(1, 3, index => Prefab("Gun" + index, typeof(WeaponPickUp), typeof(Rigidbody), typeof(BoxCollider)));
        SetUpTheManagers();
        if (!Dice.Chance(4))
        {
            var wall = Objects.New<BoxCollider>("Wall");
            wall.transform.position = new Vector3(5f, 0f, 0f);
            wall.size = new Vector3(1f, 100f, 100f);
        }
        GameObject map = Objects.New("Map");
        points = Enumerable.Range(1, 4).Select(index => Objects.In<CodeAnimation>(map, index.ToString()).transform).ToArray();
        foreach (Transform point in points)
        {
            Objects.Part(point.gameObject, typeof(BoxCollider));
            Answers.Set(point.GetComponent<CodeAnimation>(), "playOnAwake", false);
            point.position = Somewhere();
        }
        Objects.New<Camera>("eye");
        Answers.Call(Objects.New<InterfaceManager>("interface"), "Awake");
        SetUpTheToolsUI();
        creator = Objects.New<LevelCreator>("creator");
        Answers.Set(creator, "m_SizeX", 1 + Dice.Roll(4));
        GameObject window = Objects.New("DragWindow");
        Objects.Part(window, typeof(MeshRenderer));
        window.SetActive(false);
        Answers.Set(creator, "m_DragWindow", window.transform);
        Answers.Call(creator, "Awake");
        creator.AddOnDragAction(() => Heard.Add("drag"));
        creator.AddOnPlaceAction(() => Heard.Add("place"));
        creator.AddOnRemoveAction(() => Heard.Add("remove"));
        creator.AddOnToggleChangedAction(() => Heard.Add("toggle"));
        levels.AddOnObjectAddedAction(() => Heard.Add("added"));
    }

    static void SetUpTheToolsUI()
    {
        toolsUI = Objects.New<EditorToolsUI>("tools");
        string[] names = { "m_MirrorToggle", "m_SnapToggle", "m_MirrorRotationToggle", "m_AudioToggle" };
        for (int i = 0; i < 4; i++)
        {
            Toggles[i] = Objects.New<Toggle>(names[i]);
            Toggles[i].isOn = Dice.Chance();
            Objects.Shelve(Toggles[i].gameObject);
            Answers.Set(toolsUI, names[i], Toggles[i]);
        }
        Answers.Call(toolsUI, "Awake");
        Answers.Call(toolsUI, "Start");
    }

    static void Happen()
    {
        switch (Dice.Roll(30))
        {
            case 0:
            case 1:
            case 2:
            case 3:
            case 4:
            case 5: creator.SetSelectedGameObjectFromUI(Dice.Chance(9) ? Unknown : prefabs[Dice.Roll(prefabs.Length)].name.ToLower()); break;
            case 6: creator.ShowGrid(Dice.Chance()); break;
            case 7:
            case 8:
                EditorWeaponUI.CurrentSelectedWeapon = Dice.Roll(weapons.Length + (Dice.Chance(8) ? 1 : 0));
                creator.OnWeaponBrushChanged();
                break;
            case 9: creator.OnPlayTestStarted(); break;
            case 10: creator.OnPlayTestEnded(); break;
            case 11: Answers.Set(typeof(DialougePanelUI), "<IsOpen>k__BackingField", Dice.Chance(3)); break;
            case 12: LevelEditorInputManager.SetNewInputState(!Dice.Chance(4), !Dice.Chance(4)); break;
            case 13: if (Dice.Chance()) levels.ClearLevel(); break;
            case 14: toolsUI.ToggleMirror(); break;
            case 15: toolsUI.ToggleSnap(); break;
            case 16: toolsUI.ToggleMirrorRotation(); break;
            case 17: Toggles[3].isOn = !Toggles[3].isOn; break;
            case 18: foreach (Transform point in points) Answers.Set(point.GetComponent<CodeAnimation>(), "m_IsPlaying", false); break;
        }
    }

    static void PressForTheCreator(bool dragsBlocks)
    {
        Release();
        if (Dice.Chance(dragsBlocks ? 6 : 3)) Pointing.Mouse = new Vector2(Share(1400f) - 40f, Share(800f) - 20f);
        else if (Dice.Chance()) Pointing.Mouse = new Vector2(Pointing.Mouse.x + (Share(60f) - 30f), Pointing.Mouse.y + (Share(60f) - 30f));
        bool changes = Dice.Chance(dragsBlocks ? 5 : 3);
        Pointing.Down[0] = changes && !holdsLeft;
        Pointing.Up[0] = changes && holdsLeft;
        holdsLeft ^= changes;
        holdsRight = Dice.Chance(9);
        if (holdsLeft) PauseMenu.Keys.Add(-1);
        if (holdsRight) PauseMenu.Keys.Add(-2);
        foreach (KeyCode key in new[] { KeyCode.R, KeyCode.F }) if (Dice.Chance(8)) Settings.WentDown.Add(key);
        foreach (KeyCode key in new[] { KeyCode.M, KeyCode.S, KeyCode.I, KeyCode.X, KeyCode.D, KeyCode.Escape }) if (Dice.Chance(16)) Settings.WentDown.Add(key);
        foreach (KeyCode key in new[] { KeyCode.LeftShift, KeyCode.RightShift, KeyCode.LeftControl, KeyCode.X }) if (Dice.Chance(6)) PauseMenu.Keys.Add((int)key);
    }

    static void TellWhatLiesAt(Vector3 onTheScreen)
    {
        MethodInfo look = typeof(LevelCreator).GetMethod("CastRaycastFromScreenPos", BindingFlags.Instance | BindingFlags.NonPublic, null,
            new[] { typeof(Vector3), typeof(RaycastHit).MakeByRefType() }, null);
        object[] with = { onTheScreen, null };
        bool isMet = (bool)look.Invoke(creator, with);
        var hit = (RaycastHit)with[1];
        told.Say("looks", isMet ? hit.collider.gameObject.name + " " + Text(hit.point) : "nothing");
    }

    static void TellTheCreator()
    {
        Settings.IsPlaying = !Dice.Chance(10);
        Answers.Call(creator, "OnDrawGizmos");
        Settings.IsPlaying = true;
        TellWhatLiesAt(new Vector2(Share(1280f), Share(720f)));
        LevelToolsHandler tools = LevelToolsHandler.Instance;
        told.Say(creator.GetGridVisibility(), EditorWeaponUI.CurrentSelectedWeapon, tools.CurrentToolState, tools.IsMirroring, tools.IsMirroringRotation, tools.IsSnapping);
        told.Say(Toggles.Select(toggle => toggle.isOn).ToArray(), Toggles[2].interactable);
        foreach (Transform point in points) told.Say(point.GetComponent<CodeAnimation>().IsPlaying, point.GetComponent<CodeAnimation>().looping);
    }
}
