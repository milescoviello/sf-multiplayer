using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using LevelEditor;
using Steamworks;
using UnityEngine;

/// The managers of the level editor in a scene with blocks, spikes, barrels and chains.
static partial class Editor
{
    public static readonly Dictionary<Renderer, Material> Painted = new Dictionary<Renderer, Material>();
    static readonly Dictionary<IntPtr, Vector3> Centers = new Dictionary<IntPtr, Vector3>(), Sizes = new Dictionary<IntPtr, Vector3>();
    const string Unknown = "nothing known";

    static readonly string[] Known = { "Block", "Spike", "Barrel", "Chain", "Weapon", "Ground", "Flipper" };
    static readonly Type[][] Made =
    {
        new[] { typeof(BoxCollider), typeof(MeshRenderer) },
        new[] { typeof(MeshRenderer), typeof(SpikeRotateFromNormal), typeof(BoxCollider) },
        new[] { typeof(MeshRenderer), typeof(BoxCollider), typeof(Rigidbody), typeof(NetworkComponentTAG) },
        new[] { typeof(EnableAfterFrame), typeof(ConstantForce), typeof(HingeJoint), typeof(Rigidbody) },
        new[] { typeof(EditorCollider), typeof(RemoveOnLevelChange) },
        new[] { typeof(MeshRenderer), typeof(BoxCollider), typeof(HingeJoint) },
        new[] { typeof(BoxCollider), typeof(MeshRenderer), typeof(ProprFlipAroundYIndeadOfX) },
    };
    static readonly DateTime Now = new DateTime(2020, 1, 2, 3, 4, 5);

    static readonly HashSet<GameObject> Aside = new HashSet<GameObject>();

    static Answers told;
    static int heard;
    static bool makesOnlyPairs;
    static LevelManager levels;
    static ResourcesManager resources;
    static ThemeHandler themes;
    static GameObject[] prefabs, weapons;
    static int themeCount;

    delegate void Give(IntPtr own, IntPtr value);
    delegate IntPtr Make(int kind);
    delegate IntPtr Find(IntPtr name);
    delegate void Sow(int seed);

    public static void Begin()
    {
        Engine.On("Renderer::set_material", new Give((own, material) => Painted[(Renderer)Engine.At(own)] = (Material)Engine.At(material)));
        Engine.On("BoxCollider::INTERNAL_get_center", new Give((own, value) => Objects.Write(value, Centers.TryGetValue(own, out Vector3 kept) ? kept : Vector3.zero)));
        Engine.On("BoxCollider::INTERNAL_set_center", new Give((own, value) => Centers[own] = Objects.Read(value)));
        Engine.On("BoxCollider::INTERNAL_get_size", new Give((own, value) => Objects.Write(value, Sizes.TryGetValue(own, out Vector3 kept) ? kept : Vector3.one)));
        Engine.On("BoxCollider::INTERNAL_set_size", new Give((own, value) => Sizes[own] = Objects.Read(value)));
        Engine.On("GameObject::CreatePrimitive", new Make(kind => Engine.Address(Cube())));
        Engine.On("GameObject::Find", new Find(name => Engine.Address(Objects.Every<GameObject>().FirstOrDefault(own => own.name == (string)Engine.At(name)))));
        Engine.On("Random::InitState", new Sow(Settings.Sow));
        BeginTheCreator();
        BeginThePanels();
        BeginTheOthers();
    }

    public static void Record(Answers answers)
    {
        told = answers;
        InTheEditor(() =>
        {
            answers.Row("LevelEditor.MapSpace", 200, _ => Space());
            answers.Row("LevelEditor.MapGrid", 40, _ => Grid());
            answers.Row("LevelEditor.LevelToolsHandler", 100, _ => Tools());
            answers.Row("LevelEditor.LevelEditorInputManager", 100, _ => Inputs());
            answers.Row("LevelEditor.InterfaceManager", 60, _ => Interface());
            answers.Row("LevelEditor.MapSizeHandler", 100, _ => MapSize());
            answers.Row("LevelEditor.SpikeRotateFromNormal", 200, _ => Spike());
            answers.Row("LevelEditor.LevelManager", 200, _ => Level());
            answers.Row("LevelEditor.SnapPosition", 300, _ => Snap());
            WithACamera(() => answers.Row("LevelEditor.LevelCreator", 200, _ => Create()));
        });
    }

    static void InTheEditor(Action rows)
    {
        Objects.TurnsAreReal = true;
        Objects.Tell = text => told.Say(text);
        UnityEngine.Debug.logger.logEnabled = true;
        Action undo = Engine.Instead(typeof(DateTime), new Func<DateTime>(get_Now).Method);
        rows();
        undo();
        UnityEngine.Debug.logger.logEnabled = Environment.GetEnvironmentVariable("SF_WHY") == "all";
        Objects.Tell = text => { };
        Objects.TurnsAreReal = false;
    }

    static DateTime get_Now() => Now;

    static float Share(float most) => Dice.Roll(1000) * most / 1000f;

    static Vector3 Somewhere() => new Vector3(Share(3f) - 1f, Share(30f) - 15f, Share(40f) - 20f);

    static string Text(Vector3 at) => Touching.Text(at);

    static string Text(Vector2 at) => Touching.Text(at);

    static void Start()
    {
        Levels.Start();
        Objects.Tell = text => told.Say(text);
        Objects.Logs = true;
        Painted.Clear();
        Centers.Clear();
        Sizes.Clear();
        PauseMenu.Keys.Clear();
        heard = 0;
        Aside.Clear();
    }

    static void Hear() => heard++;

    static void TellWhatWasHeard()
    {
        told.Say("heard", heard);
        heard = 0;
    }

    static GameObject Cube()
    {
        GameObject own = Objects.New("Cube");
        foreach (Type part in new[] { typeof(MeshFilter), typeof(BoxCollider), typeof(MeshRenderer) }) Objects.Part(own, part);
        return own;
    }

    static void Space()
    {
        var own = new MapSpace(Somewhere(), Somewhere());
        Vector3 from = Somewhere(), to = Somewhere();
        told.Say(Text(own.BotLeft), own.IsOnDifferentSides(from, to), Text(own.GetMirroredPosition(from)), own.GetDistanceToMiddle(to));
        told.Say(own.GetLengthInX(), own.GetLengthInY());
    }

    static void Grid()
    {
        Start();
        var space = new MapSpace(new Vector3(0f, -Share(9f) - 1f, -Share(20f) - 1f), new Vector3(0f, Share(9f), Share(20f)));
        var own = new MapGrid(space, 1 + Dice.Roll(7));
        for (int i = Dice.Roll(3); i > 0; i--) own.AddOnSnapChangedAction(Hear);
        foreach (Vector2 at in own.GridPositions) told.Say(Text(at));
        for (int i = 0; i < 6; i++)
        {
            if (Dice.Chance()) own.Show(Dice.Chance());
            else if (Dice.Chance()) own.Show();
            else own.Hide();
            told.Say(own.UsingGrid, own.SnapX, own.SnapY);
            TellWhatWasHeard();
        }
        TellTheScene();
    }

    static LevelToolsHandler ResetTheTools()
    {
        LevelToolsHandler own = LevelToolsHandler.Instance;
        own.ClearActions();
        Answers.Set(own, "mToolState", LevelToolsHandler.ToolState.Dragging);
        LevelToolsHandler.SetNewMirrorRotationState(false);
        own.Destruct();
        return own;
    }

    static void Tools()
    {
        Start();
        LevelToolsHandler own = ResetTheTools();
        for (int i = 0; i < 20; i++)
        {
            switch (Dice.Roll(9))
            {
                case 0: own.AddOnMirrorAction(Hear); break;
                case 1: own.AddOnSnapAction(Hear); break;
                case 2: own.AddOnToolAction(before => told.Say("before", before)); break;
                case 3: if (Dice.Chance(4)) own.ClearActions(); break;
                case 4: if (Dice.Chance(4)) own.Destruct(); break;
                case 5: LevelToolsHandler.SetNewToolState((LevelToolsHandler.ToolState)Dice.Roll(3)); break;
                case 6: LevelToolsHandler.SetNewMirrorState(Dice.Chance()); break;
                case 7: LevelToolsHandler.SetNewMirrorRotationState(Dice.Chance()); break;
                default: LevelToolsHandler.SetNewSnapState(Dice.Chance()); break;
            }
            told.Say(own.CurrentToolState, own.IsMirroring, own.IsMirroringRotation, own.IsSnapping);
            TellWhatWasHeard();
        }
    }

    static void Inputs()
    {
        Start();
        LevelEditorInputManager.Instance.Destruct();
        LevelEditorInputManager.SetNewInputState(true, true);
        Action<bool, bool> changed = (mouse, keyboard) => told.Say("changed", mouse, keyboard);
        for (int i = 0; i < 12; i++)
        {
            switch (Dice.Roll(5))
            {
                case 0: LevelEditorInputManager.AddOnInputStateChangedAction(changed); break;
                case 1: if (Dice.Chance(3)) LevelEditorInputManager.Instance.Destruct(); break;
                case 2: LevelEditorInputManager.SetNewInputState(Dice.Chance(), Dice.Chance()); break;
                case 3: LevelEditorInputManager.SetNewKeyboardInputState(Dice.Chance()); break;
                default: LevelEditorInputManager.SetNewMouseInputState(Dice.Chance()); break;
            }
            Press();
            told.Say(LevelEditorInputManager.CanUseMouse, LevelEditorInputManager.CanUseKeyBoard, LevelEditorInputManager.DidPressSpace(),
                LevelEditorInputManager.DidPressEscape(), LevelEditorInputManager.DidPressFlip(), LevelEditorInputManager.DidPressRotate(),
                LevelEditorInputManager.DidReleasedMouse(), LevelEditorInputManager.IsHoldingPlace(), LevelEditorInputManager.DidClickPlace(),
                LevelEditorInputManager.DidClickDelete(), LevelEditorInputManager.IsHoldingDelete());
        }
        LevelEditorInputManager.Instance.Destruct();
        Release();
    }

    static void Press()
    {
        Release();
        foreach (KeyCode key in new[] { KeyCode.Space, KeyCode.Escape, KeyCode.F, KeyCode.R }) if (Dice.Chance()) Settings.WentDown.Add(key);
        for (int button = 0; button < 2; button++)
        {
            if (Dice.Chance()) PauseMenu.Keys.Add(-1 - button);
            Pointing.Down[button] = Dice.Chance();
            Pointing.Up[button] = Dice.Chance();
        }
    }

    static void Release()
    {
        Settings.WentDown.Clear();
        PauseMenu.Keys.Clear();
        for (int button = 0; button < 2; button++) Pointing.Down[button] = Pointing.Up[button] = false;
    }

    static void Interface()
    {
        Start();
        Objects.New<Camera>("eye");
        Time.timeScale = 0.5f;
        var own = Objects.New<InterfaceManager>("interface");
        GameObject parent = Objects.New("menus");
        Answers.Set(own, "m_UIParent", parent);
        Answers.Call(own, "Awake");
        told.Say(Time.timeScale);
        for (int i = 0; i < 6; i++)
        {
            Pointing.Mouse = new Vector2(Share(2000f) - 400f, Share(1200f) - 300f);
            if (Dice.Chance()) own.HideAllUI();
            else own.ShowAllUI();
            own.IsOverOtherObject();
            told.Say(own.IsOutsideOfEditorArea(), parent.activeSelf);
        }
        own.Destruct();
    }

    static void MapSize()
    {
        Start();
        var own = Objects.New<MapSizeHandler>("size");
        Answers.Call(own, "Awake");
        own.mapSize = Dice.Chance() ? MapSizeHandler.DefaultMapSize : 5f + Share(10f);
        own.mapSizeFrame = Objects.New("frame").transform;
        BackGround[] skies = Dice.Some(0, 3, index => Objects.New<BackGround>("sky" + index));
        foreach (BackGround sky in skies) sky.StartScale = Somewhere();
        Answers.Call(own, "Start");
        for (int i = 0; i < 25; i++)
        {
            Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", Dice.Chance(6));
            Settings.WentDown.Clear();
            if (Dice.Chance(6)) Settings.WentDown.Add(KeyCode.H);
            Texts.Axes["Mouse ScrollWheel"] = Dice.Chance(3) ? Share(1f) - 0.5f : 0f;
            if (Dice.Chance(9)) own.LoadSize(5f + Share(10f));
            Answers.Call(own, "Update");
            Answers.Call(own, "FixedUpdate");
            told.Say(own.mapSize, own.GetMapScale(), Text(own.mapSizeFrame.localScale), string.Join(" ", skies.Select(sky => Text(sky.transform.localScale)).ToArray()));
        }
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        Texts.Axes.Clear();
        Settings.WentDown.Clear();
    }

    static void Spike()
    {
        Start();
        var own = Objects.New<SpikeRotateFromNormal>("Spike");
        own.transform.position = Somewhere();
        Collider[] around = { null, Objects.New<BoxCollider>("Block"), Objects.New<BoxCollider>("other SPIKE"), Objects.In<BoxCollider>(Objects.New("Spike"), "tip") };
        Func<IntPtr, IntPtr, IntPtr, byte> before = Texts.Meets;
        Texts.Meets = (from, along, into) =>
        {
            told.Say("looks", Text(Objects.Read(from)), Text(Objects.Read(along)));
            Collider met = Dice.Of(around);
            float distance = Share(4f);
            if (met != null) Texts.Hand(into, met, distance, Vector3.zero);
            return (byte)(met == null ? 0 : 1);
        };
        for (int i = 0; i < 5; i++)
        {
            if (Dice.Chance()) own.Begin();
            Answers.Call(own, "Update");
            told.Say(Turn(own.transform));
        }
        own.Exit();
        Texts.Meets = before;
    }

    static string Turn(Transform own) => Touching.Text(own.localRotation.x, own.localRotation.y, own.localRotation.z, own.localRotation.w);

    static void Level()
    {
        Start();
        LevelObject.NetworkIDSetter = 0;
        prefabs = Known.Take(6).Select((name, index) => Prefab(name, Made[index])).ToArray();
        weapons = Dice.Some(1, 3, index => Prefab("gun " + index, typeof(WeaponPickUp), typeof(Rigidbody), typeof(BoxCollider)));
        SetUpTheManagers();
        levels.AddSpawnPointRefs(Enumerable.Range(1, 4).Select(index => Objects.New("spawn " + index).transform).ToArray());
        for (int i = Dice.Roll(3); i > 0; i--) levels.AddOnClearedAction(Hear);
        for (int i = Dice.Roll(3); i > 0; i--) levels.AddOnObjectAddedAction(Hear);
        Objects.New("Map");
        Objects.New("Barriers");
        Objects.New<MapInfo>("info");
        themes = Objects.New<ThemeHandler>("themes");
        Answers.Call(themes, "Awake");
        Answers.Call(themes, "Start");
        for (int i = 0; i < 12; i++)
        {
            told.Try("step", Act);
            TellWhatWasHeard();
            Objects.EndTheFrame();
            TellTheLevel();
            TellTheScene();
        }
        levels.Destruct();
        resources.Destruct();
    }

    static void SetUpTheManagers()
    {
        Answers.Set(typeof(WeaponSelectionHandler), "<SelectableWeapons>k__BackingField", weapons.Select((gun, index) => new SelectableWeapon(index, gun.name, gun)).ToList());
        resources = Objects.New<ResourcesManager>("resources");
        Answers.Set(resources, "m_PlaceableObjects", prefabs);
        ThemeProps[] all = Dice.Some(1, 3, Theme);
        themeCount = all.Length;
        Answers.Set(resources, "m_ThemeProps", all);
        Answers.Call(resources, "Awake");
        levels = Objects.New<LevelManager>("levels");
        Answers.Call(levels, "Awake");
    }

    static GameObject Prefab(string name, params Type[] parts)
    {
        GameObject own = Objects.New(name);
        foreach (Type part in parts) Objects.Part(own, part);
        own.transform.rotation = Quaternion.Euler(Dice.Roll(4) * 90f, Dice.Roll(2) * 180f, 0f);
        if (own.GetComponent<EnableAfterFrame>() is EnableAfterFrame waits && waits != null)
        {
            GameObject link = Objects.In(own, "link");
            Objects.Part(link, typeof(Rigidbody));
            Objects.Part(link, typeof(HingeJoint));
            Objects.Part(link, typeof(NetworkComponentTAG));
            waits.obj = Objects.In(own, "hidden");
            Objects.Part(waits.obj, typeof(ConstantForce));
            waits.obj.SetActive(false);
        }
        Objects.Shelve(own);
        return own;
    }

    static ThemeProps Theme(int index) => new ThemeProps
    {
        ThemeName = "theme " + index,
        BackGroundObject = Prefab("sky " + index, typeof(MeshRenderer)),
        GroundMaterial = Dice.Chance(4) ? null : Objects.Bare<Material>("ground " + index),
        ThemeMaterial = Dice.Chance(4) ? null : Objects.Bare<Material>("theme " + index),
        VegetationProps = Dice.Some(0, 3, plant => Prefab("plant " + index + plant, typeof(MeshRenderer))),
    };

    static List<LevelObject> Placed => Answers.Get<List<LevelObject>>(levels, "m_PlacedLevelObjects");

    static List<WeaponObject> Guns => Answers.Get<List<WeaponObject>>(levels, "m_PlacedWeaponObjects");

    static GameObject[] Roots() => Objects.Every<GameObject>().ToArray().Where(own => own.transform.parent == null && !Aside.Contains(own)).ToArray();

    static GameObject Any()
    {
        GameObject[] roots = Roots();
        return roots[Dice.Roll(roots.Length)];
    }

    static GameObject Copy(GameObject of)
    {
        Quaternion turned = Quaternion.Euler(Dice.Chance(3) ? Share(360f) : Dice.Roll(4) * 90f, Dice.Roll(2) * 180f, 0f);
        GameObject own = UnityEngine.Object.Instantiate(of, Somewhere(), turned);
        own.transform.localScale = new Vector3(1f, 0.5f + Share(5f), Share(9f) - 3f);
        return own;
    }

    static void Act()
    {
        switch (Dice.Roll(17))
        {
            case 0:
            case 1:
            case 2: Place(); break;
            case 3:
                int index = Dice.Roll(weapons.Length);
                WeaponObject twin = Guns.Count > 0 && Dice.Chance() ? Guns[Dice.Roll(Guns.Count)] : null;
                levels.AddNewPlacedLevelWeaponObject(new WeaponObject(Copy(weapons[index]), index, twin));
                break;
            case 4:
            case 5: Moved(); break;
            case 6: told.Say(levels.RemovePlacedLevelObject(Any())); break;
            case 7: told.Say(levels.ContainsObject(Any())); break;
            case 8: Save(); break;
            case 9: if (Dice.Chance()) Clear(); break;
            case 10: themes.SetNewBackground(Dice.Roll(themeCount)); break;
            case 11: themes.ChangeBackground(Dice.Roll(themeCount)); break;
            case 12: themes.GenerateNewThemeProps(); break;
            case 13:
            case 14: Load(); break;
            case 15: Ask(); break;
            default:
                foreach (SerializableVector2 at in levels.SpawnPoints) told.Say(at.X, at.Y);
                told.Say(levels.GetPlacedGameObjet().name, levels.NumberOfPlacedObjects, levels.PlacedLevelObjects.Length);
                break;
        }
    }

    static void Place()
    {
        GameObject prefab = prefabs[Dice.Roll(prefabs.Length)];
        GameObject own = Copy(prefab);
        if (own.GetComponent<BoxCollider>() is BoxCollider box && box != null)
        {
            box.center = Somewhere();
            box.size = Somewhere();
        }
        LevelObject twin = Placed.Count > 0 && Dice.Chance() ? Placed[Dice.Roll(Placed.Count)] : null;
        if (makesOnlyPairs && twin != null && twin.HasMirrorObject()) twin = null;
        var made = new LevelObject(own, prefab.name, twin);
        bool isDragged = Dice.Chance();
        if (isDragged) made.InitGround();
        levels.AddNewPlacedLevelObject(made, Dice.Chance());
        if (isDragged) made.AddVegetationProps(LevelCreator.GenerateNewSeed());
    }

    static void Moved()
    {
        GameObject own = Any();
        own.transform.position = Somewhere();
        own.transform.rotation = Quaternion.Euler(Dice.Roll(4) * 90f, Dice.Roll(2) * 180f, 0f);
        told.Say(levels.UpdatePlacedObject(own));
        if (Placed.Count > 0 && Dice.Chance(3)) Placed[Dice.Roll(Placed.Count)].ForceUpdateAccordingToObject();
    }

    static void Save()
    {
        foreach (SaveableLevelObject own in levels.GetSaveableLevelObjects)
            told.Say(own.PositionX, own.PositionY, own.RotationX, own.RotationY, own.ScaleX, own.ScaleY, own.ObjectID, own.HasMirrorObject, own.PropsSeed, own.NetworkID);
        foreach (SaveableWeaponObject own in levels.GetSaveableLevelWeaponObjects)
            told.Say(own.PositionX, own.PositionY, own.WeaponIndex, own.HasMirrorObject, own.NetworkID);
    }

    static void Clear()
    {
        WorkshopDataHolder.WorkshopData data = WorkshopDataHolder.Instance.workshopData;
        data.isNew = false;
        data.levelName = data.description = data.path = data.directoryPath = data.previewImagePath = "old";
        data.publishedFileID = new PublishedFileId_t(77);
        levels.ClearLevel(Dice.Chance());
        told.Say(data.isNew, data.levelName, data.description, data.path, data.directoryPath, data.previewImagePath, data.publishedFileID);
    }

    static void Load()
    {
        CustomLevel level = Dice.Chance(12) ? null : new CustomLevel
        {
            PlacedObjects = Dice.Some(0, 4, Saved).ToList(),
            PlacedWeapons = Dice.Some(0, 3, _ => new SaveableWeaponObject
            {
                PositionX = Share(20f) - 9f, PositionY = Share(20f) - 9f, WeaponIndex = Dice.Roll(weapons.Length + (Dice.Chance(6) ? 1 : 0)), HasMirrorObject = Dice.Chance(4),
            }).ToList(),
            SpawnPoints = Dice.Some(3, Dice.Chance(6) ? 5 : 4, _ => new SerializableVector2 { X = Share(20f) - 9f, Y = Share(20f) - 9f }),
        };
        for (int i = 1; level != null && i < level.PlacedObjects.Count; i++)
            if (level.PlacedObjects[i - 1].HasMirrorObject && level.PlacedObjects[i].ObjectID == Unknown) level.PlacedObjects[i].ObjectID = Known[0];
        Answers.Set(typeof(WorkshopLevelManager), "<LastLoadedLevel>k__BackingField", level);
        levels.PopulateLevel();
    }

    static SaveableLevelObject Saved(int index) => new SaveableLevelObject
    {
        PositionX = Share(20f) - 9f,
        PositionY = Share(20f) - 9f,
        RotationX = Dice.Chance(3) ? Share(360f) : Dice.Roll(4) * 90f,
        RotationY = Dice.Roll(2) * 180f,
        ScaleX = Share(9f) - 3f,
        ScaleY = 0.5f + Share(5f),
        ObjectID = Dice.Chance(9) ? Unknown : Dice.Chance() ? Known[Dice.Roll(4)].ToUpper() : Known[Dice.Roll(4)],
        HasMirrorObject = Dice.Chance(4),
        PropsSeed = Dice.Chance() ? int.MinValue : Dice.Roll(100000),
    };

    static void Ask()
    {
        int theme = Dice.Roll(themeCount);
        told.Say(resources.GetNumberOfThemes(), resources.GetThemeName(theme), resources.GetThemeMaterial(theme), resources.GetThemeMaterial());
        told.Say(resources.GetRandomVegetationProps(theme), resources.GetRandomVegetationProps(), resources.GetBackground(theme), resources.GetFirstObject());
        told.Say(resources.PlaceableObjects, resources.GetObjectByName(Dice.Of("block", "Block", "bloc"), Dice.Chance()));
        GameObject ground = resources.GetGroundObject();
        resources.UpdateThemeMaterial(ground);
        told.Say(resources.GenerateRandomThemeProps(ground, int.MinValue, theme) == null);
        foreach (string name in Known.Take(6)) Tell(LevelObjectPropertiesFactory.GetObjectPropertiesFor(name.ToUpper()));
    }

    static void Tell(LevelObjectProperties own)
    {
        var copy = new LevelObjectProperties(own);
        told.Say(copy.GenerateSnapFaces, copy.CanOverlap, copy.HasEditorCollider);
    }

    static void TellTheLevel()
    {
        told.Say("theme", levels.CurrentMapSettings.Theme);
        foreach (LevelObject own in levels.PlacedLevelObjects)
        {
            told.Say(own.VisibleObject, own.Id, Text(own.Position), Text(own.LevelObjectOffsetFromPosition), Text(own.Rotation), Text(own.Scale), own.VegetationSeed,
                own.HasVegetation, own.NetworkID, own.HasMirrorObject() ? Placed.IndexOf(own.MirrorObject) : -2);
            Tell(own.ObjectProperties);
        }
        foreach (WeaponObject own in Guns)
        {
            told.Say(own.VisibleObject, own.Index, own.WeaponName, Text(own.Position), own.HasMirrorObject() ? Guns.IndexOf(own.MirrorObject) : -2);
            Tell(own.ObjectProperties);
        }
    }

    static void TellTheScene()
    {
        foreach (GameObject own in Roots()) Tell(own.transform, "");
    }

    static void Tell(Transform own, string before)
    {
        GameObject on = own.gameObject;
        string parts = string.Join(" ", on.GetComponents<Component>().Where(part => part != null && !(part is Transform)).Select(Named).ToArray());
        told.Say(before + on.name, on.activeSelf, Text(own.localPosition), Turn(own), Text(own.localScale), parts);
        for (int i = 0; i < own.childCount; i++) Tell(own.GetChild(i), before + "> ");
    }

    static string Named(Component own)
    {
        if (own is BoxCollider box) return "BoxCollider " + Text(box.center) + " " + Text(box.size);
        if (own is Renderer drawn && Painted.TryGetValue(drawn, out Material paint)) return own.GetType().Name + " " + (paint == null ? "unpainted" : paint.name);
        if (own is ConfigurableJoint joint) return "ConfigurableJoint " + Text(JointOf(Engine.Address(joint))[1]) + " " + Text(JointOf(Engine.Address(joint))[2]);
        if (own is MapInfo info && info.spawnPoints != null) return "MapInfo " + string.Join(" ", info.spawnPoints.Select(point => point == null ? "nothing" : point.gameObject.name).ToArray());
        return own.GetType().Name;
    }
}
