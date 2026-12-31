using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using LevelEditor;
using UnityEngine;

/// Maps of the level editor in a match, its picture of a level, and the camera that fits every screen.
static partial class Editor
{
    static readonly Dictionary<IntPtr, Vector3[]> Joints = new Dictionary<IntPtr, Vector3[]>();
    static readonly List<float> Looked = new List<float>();

    delegate void Sample(IntPtr own, float u, float v, IntPtr color);
    delegate void Scan(IntPtr own, IntPtr source, int x, int y, byte mipmaps);
    delegate IntPtr Encode(IntPtr own);
    delegate int Format(IntPtr own);
    delegate IntPtr Pixels(IntPtr own, int x, int y, int width, int height, int level);
    delegate void Render(IntPtr own);

    static Vector3[] JointOf(IntPtr own)
    {
        if (!Joints.TryGetValue(own, out Vector3[] kept)) Joints[own] = kept = new[] { new Vector3(0.5f, 0.25f, -1f), new Vector3(1f, 0f, 0f), Vector3.zero };
        return kept;
    }

    static void BeginTheOthers()
    {
        Engine.On("Joint::INTERNAL_get_anchor", new Give((own, value) => Objects.Write(value, JointOf(own)[0])));
        Engine.On("Joint::INTERNAL_get_axis", new Give((own, value) => Objects.Write(value, JointOf(own)[1])));
        Engine.On("Joint::INTERNAL_set_axis", new Give((own, value) => JointOf(own)[1] = Objects.Read(value)));
        Engine.On("Joint::INTERNAL_set_connectedAnchor", new Give((own, value) => JointOf(own)[2] = Objects.Read(value)));
        Engine.On("Texture2D::INTERNAL_CALL_GetPixelBilinear", new Sample((own, u, v, color) =>
        {
            Looked.Add(u);
            Looked.Add(v);
            Marshal.Copy(new[] { u, v, 0f, 1f }, 0, color, 4);
        }));
        Engine.On("Texture2D::INTERNAL_CALL_ReadPixels", new Scan((own, source, x, y, mipmaps) => { }));
        Engine.On("Texture2D::GetPixels", new Pixels((own, x, y, width, height, level) => Engine.Address(new Color[width * height])));
        Engine.On("Texture2D::get_format", new Format(own => (int)TextureFormat.RGB24));
        Engine.On("Texture2D::EncodeToPNG", new Encode(own => Engine.Address(new byte[] { 1, 2, 3 })));
        Engine.On("Camera::Render", new Render(own => told.Say("renders", ((Camera)Engine.At(own)).gameObject.activeInHierarchy)));
        Engine.On("Camera::set_targetTexture", new Give((own, picture) => { }));
    }

    static void RecordTheOthers()
    {
        Action undo = Engine.Instead(typeof(WeaponPickUp), new Action<WeaponPickUp>(InitGroundWeapon).Method);
        told.Row("LevelEditor.WorkshopLevelManager", 150, _ => SpawnInAMatch());
        told.Row("LevelEditor.AspectFix", 60, _ => Fit());
        told.Row("LevelEditor.ScreenshotHandler", 3, _ => Photograph());
        undo();
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
    }

    static void InitGroundWeapon(WeaponPickUp own)
    {
        if (!float.IsPositiveInfinity(own.flyUpAfter)) told.Say("flies up");
        told.Say("lays", own.gameObject.name);
    }

    static void SpawnInAMatch()
    {
        Start();
        Objects.Tell = TellALog;
        Moving.Directed = Objects.DirectionInTheWorld;
        Joints.Clear();
        SetUpTheFolders();
        LevelObject.NetworkIDSetter = 0;
        Answers.Set(typeof(WorkshopLevelManager), "<LastLoadedLevel>k__BackingField", null);
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        prefabs = new[] { 0, 1, 2, 3, 4, 6 }.Select(index => Prefab(index == 0 ? "GROUND" : Known[index], Made[index])).Concat(new[] { Hanging() }).ToArray();
        weapons = Dice.Some(1, 3, index => Prefab("Gun" + index, typeof(WeaponPickUp), typeof(Rigidbody), typeof(BoxCollider)));
        SetUpTheManagers();
        if (Dice.Chance()) levels.Destruct();
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", Dice.Chance());
        Wake(Hidden<StickFightDirectoryPaths>("paths"));
        Wake(loader = Hidden<WorkshopMapsLoader>("loader"));
        SaveSomeLevels();
        var selection = Hidden<LevelSelection>("selection");
        Wire(selection, "m_WorkshopLoader", loader);
        Answers.Set(loader, "m_IsDownloading", Dice.Chance(9));
        for (int i = 0; i < 3; i++)
        {
            told.Try("loads", () => told.Say(selection.LoadCustomLevel(SomeCustomMap(), size => told.Say("size", size))));
            Objects.EndTheFrame();
            TellTheScene();
        }
        CustomLevel last = WorkshopLevelManager.LastLoadedLevel;
        if (last != null)
        {
            last.SpawnPoints = Dice.Chance() ? null : Dice.Some(3, 5, _ => new SerializableVector2 { X = Share(9f), Y = Share(9f) });
            told.Try("spawns", () => Answers.Call(typeof(WorkshopLevelManager), "SpawnSpawnPoints", Objects.New("alone"), last.SpawnPoints));
            TellTheScene();
        }
        Moving.Directed = (own, direction) => direction;
        Objects.Tell = text => told.Say(text);
    }

    static GameObject Hanging()
    {
        GameObject own = Prefab("Lamp", typeof(MeshRenderer), typeof(NetworkSyncableObject));
        GameObject bulb = Objects.In(own, "bulb");
        bulb.transform.localScale = new Vector3(1f, 2f, 0.5f);
        Objects.Part(bulb, typeof(ConfigurableJoint));
        Objects.Part(bulb, typeof(NetworkSyncableObject));
        return own;
    }

    static void SaveSomeLevels()
    {
        foreach (string folder in new[] { OwnLevels + "boat", Workshop.Root + "Workshop/Content/674940/1000001", Workshop.Root + "Workshop/Content/674940/1000002" })
        {
            Directory.CreateDirectory(folder);
            if (Dice.Chance(9)) continue;
            EditorLoadSave.SerializeLevel(folder + "/Level.bin", new CustomLevel
            {
                PlacedObjects = Dice.Some(0, 5, SavedInAMatch).ToList(),
                PlacedWeapons = Dice.Some(0, 3, _ => new SaveableWeaponObject
                {
                    PositionX = Share(20f) - 9f, PositionY = Share(20f) - 9f, WeaponIndex = Dice.Roll(weapons.Length + (Dice.Chance(9) ? 1 : 0)), NetworkID = Dice.Roll(4) - 1,
                }).ToList(),
                SpawnPoints = Dice.Some(4, Dice.Chance(9) ? 5 : 4, _ => new SerializableVector2 { X = Share(20f) - 9f, Y = Share(20f) - 9f }),
                MapSize = Dice.Chance(3) ? 0f : Share(20f),
                Theme = Dice.Roll(themeCount + (Dice.Chance(9) ? 1 : 0)),
            });
        }
    }

    static SaveableLevelObject SavedInAMatch(int index)
    {
        SaveableLevelObject own = Saved(index);
        if (Dice.Chance(3)) own.ObjectID = "lamp";
        return own;
    }

    static MapWrapper SomeCustomMap()
    {
        var kind = (MapType)Dice.Of(0, 1, 1, 2, 2, 2);
        byte[] data = kind == MapType.CustomLocal ? Workshop.InBytes(OwnLevels + Dice.Of("boat", "boat", "nowhere")) : BitConverter.GetBytes(1000001UL + (ulong)Dice.Roll(3));
        return new MapWrapper { MapType = (byte)kind, MapData = data };
    }

    static void Fit()
    {
        Start();
        Texts.Tall = 0f;
        Drawing.Sees = new Drawing.Eye { Aspect = 1f + Share(2f), Rect = new float[4] };
        Drawing.ScreenWidth = Dice.Of(640, 1280, 1921, 3440);
        Drawing.ScreenHeight = Dice.Of(480, 720, 1080);
        var own = Objects.New<AspectFix>("eye");
        Objects.Part(own.gameObject, typeof(Camera));
        Objects.Send(own, "Start");
        MapSizeHandler size = null;
        if (Dice.Chance())
        {
            size = Objects.New<MapSizeHandler>("size");
            size.mapSize = 5f + Share(10f);
            Objects.Send(size, "Awake");
        }
        else Answers.Set(typeof(MapSizeHandler), "<Instance>k__BackingField", null);
        for (int i = 0; i < 12; i++)
        {
            if (Dice.Chance(3)) own.SetMapSize(5f + Share(20f));
            if (Dice.Chance(4)) own.scale = !own.scale;
            Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", Dice.Chance(4));
            Answers.Call(own, "FixedUpdate");
            told.Say(Texts.Tall);
            var sprite = (LevelEditorSprite)Objects.Part(own.gameObject, typeof(LevelEditorSprite));
            Answers.Call(sprite, "Start");
        }
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        Answers.Set(typeof(MapSizeHandler), "<Instance>k__BackingField", null);
    }

    static void Photograph()
    {
        Start();
        Objects.Tell = text => { if (!text.EndsWith(".RenderTexture")) TellALog(text); };
        Directory.CreateDirectory(Workshop.Root);
        Drawing.ScreenWidth = Dice.Of(640, 1280, 1921);
        Drawing.ScreenHeight = Dice.Of(480, 720, 1080);
        GameObject photographer = Objects.New("photographer");
        photographer.SetActive(false);
        Objects.In<Camera>(photographer, "lens");
        loadSave = Objects.New<EditorLoadSaveUI>("load and save");
        Wire(loadSave, "m_ScreenShotCameraObject", photographer);
        Looked.Clear();
        Action<object[]> draws = Drawing.Told;
        Drawing.Told = words => { };
        Objects.LooksIntoWhatIsOff = true;
        System.Collections.IEnumerator routine = ScreenshotHandler.Instance.RenderFrameAndCaptureScreenshot(Workshop.Root + "picture.png");
        while (routine.MoveNext()) { }
        Objects.LooksIntoWhatIsOff = false;
        Drawing.Told = draws;
        told.Say(photographer.activeSelf, File.ReadAllBytes(Workshop.Root + "picture.png"), Looked.Count);
        told.Say(Answers.Fingerprint(string.Join(" ", Looked.Select(own => BitConverter.ToUInt32(BitConverter.GetBytes(own), 0).ToString("x8")).ToArray())).ToString("x16"));
        Objects.Tell = text => told.Say(text);
    }
}
