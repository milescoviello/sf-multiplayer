using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using LevelEditor;
using Steamworks;
using UnityEngine;

/// The maps of the Steam Workshop and those on this computer, with folders on the disk and a Steam that only tells what it was asked.
static partial class Workshop
{
    public const string Root = "C:/sf-workshop/";
    const string Own = Root + "own/CustomLevels", Shop = Root + "Workshop/Content/674940";
    const ulong FirstMap = 1000001;

    public static readonly Dictionary<ulong, uint> States = new Dictionary<ulong, uint>();
    static readonly string[] LocalNames = { "boat", "Arena", "temp", "x y", "zoo" };

    static Answers told;
    static ulong[] subscribed = new ulong[0];
    static SteamUGCDetails_t[] results = new SteamUGCDetails_t[0];
    public static bool isInitialized;
    static bool refuses;
    static int secondsAheadOfUtc;
    static WorkshopMapsLoader loader;
    static MapSelectionHandler maps;

    delegate uint AskItem(ulong item);
    delegate uint Ask();
    delegate uint Fill(IntPtr items, uint room);
    delegate byte Download(ulong item, byte isUrgent);
    delegate ulong Order(ulong item);
    delegate ulong Query(IntPtr items, uint count);
    delegate byte Result(ulong handle, uint index, IntPtr into);
    delegate ulong Load(ulong file, uint priority);
    delegate int ReadFile(ulong file, IntPtr into, int size, uint from, int action);
    delegate IntPtr Path();
    delegate DateTime Local(ref DateTime own);

    public static void Begin()
    {
        Engine.OnSteam("ISteamUtils_GetAppID", new Ask(() => 674940));
        Engine.OnSteam("ISteamUGC_GetItemState", new AskItem(item => States.TryGetValue(item, out uint state) ? state : 0));
        Engine.OnSteam("ISteamUGC_GetNumSubscribedItems", new Ask(() => (uint)subscribed.Length));
        Engine.OnSteam("ISteamUGC_GetSubscribedItems", new Fill((items, room) =>
        {
            for (int i = 0; i < room; i++) Marshal.WriteInt64(items, 8 * i, (long)subscribed[i]);
            return room;
        }));
        Engine.OnSteam("ISteamUGC_DownloadItem", new Download((item, isUrgent) =>
        {
            told.Say("downloads", item, isUrgent != 0);
            return (byte)(refuses ? 0 : 1);
        }));
        Engine.OnSteam("ISteamUGC_SubscribeItem", new Order(item => { told.Say("subscribes to", item); return 1; }));
        Engine.OnSteam("ISteamUGC_UnsubscribeItem", new Order(item => { told.Say("unsubscribes from", item); return 2; }));
        Engine.OnSteam("ISteamUGC_CreateQueryUGCDetailsRequest", new Query((items, count) =>
        {
            told.Say("asks about", Enumerable.Range(0, (int)count).Select(index => (ulong)Marshal.ReadInt64(items, 8 * index)).ToArray());
            return 3;
        }));
        Engine.OnSteam("ISteamUGC_SendQueryUGCRequest", new Order(handle => 4));
        Engine.OnSteam("ISteamUGC_GetQueryUGCResult", new Result((handle, index, into) =>
        {
            if (index >= results.Length || results[index].m_nPublishedFileId.m_PublishedFileId == 0) return 0;
            Marshal.StructureToPtr(results[index], into, false);
            return 1;
        }));
        Engine.OnSteam("ISteamRemoteStorage_UGCDownload", new Load((file, priority) => { told.Say("loads", file, priority); return 5; }));
        Engine.OnSteam("ISteamRemoteStorage_UGCRead", new ReadFile((file, into, size, from, action) =>
        {
            Marshal.Copy(Enumerable.Range(0, size).Select(index => (byte)((int)file + index)).ToArray(), 0, into, size);
            return size;
        }));
        Engine.On("Application::get_persistentDataPath", new Path(() => Engine.Address(Root + "own")));
        Engine.On("Application::get_dataPath", new Path(() => Engine.Address(Root + "a/b/c")));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        CultureInfo before = Thread.CurrentThread.CurrentCulture;
        Thread.CurrentThread.CurrentCulture = new CultureInfo("en-US");
        Action[] undo =
        {
            Engine.Instead(typeof(SteamManager), new Func<bool>(get_Initialized).Method),
            Engine.Instead(typeof(DateTime), new Local(ToLocalTime).Method),
            Engine.Instead(typeof(LoadingScreenManager), new Action<LoadingScreenManager>(StopLoading).Method),
            Engine.Instead(typeof(LoadingScreenManager), new Action<LoadingScreenManager, string>(ChangeLoadingScreenText).Method),
            Engine.Instead(typeof(LoadingScreenManager), new Action<LoadingScreenManager, ConnectionErrorType, string>(LoadThenFail).Method),
        };
        Editor.RecordWithTheWorkshop();
        answers.Row("WorkshopMapsLoader", 200, _ => Use());
        answers.Row("EditorLoadSave.SerializeLevel", 100, _ => Write());
        answers.Row("StronglyTypedBinder", 30, _ => Bind());
        RecordTheMapInfo();
        foreach (Action one in undo) one();
        Thread.CurrentThread.CurrentCulture = before;
        if (Directory.Exists(Root)) Directory.Delete(Root, true);
    }

    static bool get_Initialized() => isInitialized;

    static DateTime ToLocalTime(ref DateTime own) => own.AddSeconds(secondsAheadOfUtc);

    static void StopLoading(LoadingScreenManager own)
    {
        own.isShowingLoadingScreen = false;
        told.Say("stops loading");
    }

    static void ChangeLoadingScreenText(LoadingScreenManager own, string text) => told.Say("writes", text);

    static void LoadThenFail(LoadingScreenManager own, ConnectionErrorType why, string more) => told.Say("fails with", why + more);

    public static string Short(string path) => path.Replace('\\', '/').Replace(Root, "").Replace("a/b/c/../../../", "").TrimEnd('/');

    static ulong Map() => FirstMap + (ulong)Dice.Roll(6);

    static float Share() => Dice.Roll(100) / 8f;

    public static CustomLevel Level() => new CustomLevel
    {
        SpawnPoints = Enumerable.Range(0, 4).Select(_ => new SerializableVector2 { X = Share(), Y = Share() }).ToArray(),
        PlacedObjects = Dice.Some(0, 3, index => new SaveableLevelObject { PositionX = Share(), ScaleX = Share(), ObjectID = "block " + index, PropsSeed = Dice.Roll(99) }).ToList(),
        PlacedWeapons = Dice.Some(0, 2, index => new SaveableWeaponObject { PositionY = Share(), WeaponIndex = index }).ToList(),
        MapSize = Dice.Chance() ? 0f : Share(),
        Theme = Dice.Roll(4),
        Version = "1",
    };

    static void Furnish(string folder, bool isFromTheShop)
    {
        Directory.CreateDirectory(folder);
        if (isFromTheShop && Dice.Chance(5)) File.WriteAllBytes(folder + "/A.txt", new byte[] { 1, 2, 3 });
        int kind = Dice.Roll(5);
        if (kind == 0) File.WriteAllBytes(folder + "/Level.bin", new byte[] { 0, 1, 0, 0, 0 });
        else if (kind > 1) EditorLoadSave.SerializeLevel(folder + "/Level.bin", Level());
        if (Dice.Chance()) File.WriteAllBytes(folder + "/ScreenShot.png", Dice.Some(1, 5, _ => (byte)Dice.Roll(256)));
    }

    static void SetUp()
    {
        Levels.Start();
        if (Directory.Exists(Root)) Directory.Delete(Root, true);
        Directory.CreateDirectory(Root + "a/b/c");
        foreach (string name in LocalNames) if (Dice.Chance()) Furnish(Own + "/" + name, false);
        for (ulong map = FirstMap; map < FirstMap + 6; map++)
        {
            if (Dice.Chance()) Furnish(Shop + "/" + map, true);
            States[map] = (uint)Dice.Of(0, 1, 4, 5, 5, 8, 12, 13);
        }
        if (Dice.Chance(6)) Furnish(Shop + "/notes", true);
        subscribed = Dice.Some(0, 4, _ => Map());
        isInitialized = !Dice.Chance(4);
        secondsAheadOfUtc = (Dice.Roll(25) - 12) * 3600;
        refuses = false;
        Answers.Call(Objects.New<StickFightDirectoryPaths>("paths"), "Awake");
        Answers.Set(typeof(LoadingScreenManager), "_instance", Objects.New<LoadingScreenManager>("loading"));
        maps = Dice.Chance(3) ? MapChoice.OfChance(new WorkshopMapWrapper[0]) : null;
        loader = Objects.New<WorkshopMapsLoader>("loader");
    }

    static void Use()
    {
        SetUp();
        told.Try("awake", () => Answers.Call(loader, "Awake"));
        TellTheLocal(loader.AllLocalLevels);
        told.Try("start", () => Answers.Call(loader, "Start"));
        for (int i = 0; i < 14; i++)
        {
            refuses = Dice.Chance(6);
            told.Try("acts", Act);
            told.Say(loader.IsDownloading, loader.m_lastMapNeededDownloading, LoadingScreenManager.Instance.isShowingLoadingScreen);
        }
        TellTheLoaded();
        if (maps != null) told.Say(maps.FindSingleMapByIndex("8000000") != null, maps.FindSingleMapByIndex("8000001") != null);
    }

    static void Act()
    {
        switch (Dice.Roll(18))
        {
            case 0: told.Say(loader.LoadAllWorkshopMaps().Select(own => own.PublishID.m_PublishedFileId).ToArray()); break;
            case 1: foreach (PlayableWorkshopLevel own in loader.GetAllWorkshopMaps()) told.Say(Short(own.Path), own.MapID); break;
            case 2:
            case 3:
            case 4:
                bool isSilent = Dice.Chance(3);
                told.Say(loader.NewMapCycleLoaded(Dice.Some(0, 3, _ => Map()), CallBack(), isSilent));
                break;
            case 5: told.Say(loader.CheckNewWorkshopMaps(Map(), CallBack(), Dice.Chance())); break;
            case 6:
            case 7:
            case 8:
            case 9:
                Answers.Call(loader, "OnItemDownloaded", new DownloadItemResult_t
                {
                    m_unAppID = new AppId_t(Dice.Chance(9) ? 1u : 674940u),
                    m_nPublishedFileId = new PublishedFileId_t(Map()),
                    m_eResult = Dice.Chance(7) ? EResult.k_EResultFail : EResult.k_EResultOK,
                });
                break;
            case 10:
            case 11: Answers.Call(loader, "OnSteamUGCQueryCompleted", Completed(), Dice.Chance(9)); break;
            case 12: TellTheLocal(loader.LoadAllLocalCustomLevels()); break;
            case 13: told.Say((object)loader.LoadAllLocalMaps().Select(own => Short(own.FullName)).ToArray()); break;
            case 14:
                string path = Dice.Of(Own + "/boat", Own + "/boat/Level.bin", Own + "/Arena/Level.bin", Own + "/zoo", Own + "/nowhere");
                Tell(loader.GetWorkshopMapOnDisk(path));
                break;
            case 15: Tell(loader.GetWorkshopMapOnDisk(Map())); break;
            case 16: Subscribe(); break;
            default: Wait(); break;
        }
    }

    static Action CallBack() => Dice.Chance() ? null : new Action(() => told.Say("calls back"));

    static SteamUGCQueryCompleted_t Completed()
    {
        results = Dice.Some(0, 4, index => new SteamUGCDetails_t
        {
            m_nPublishedFileId = new PublishedFileId_t(Dice.Chance(8) ? 0 : Dice.Chance() ? Map() : 8000000 + (ulong)index),
            m_rgchTitle = Dice.Chance(6) ? "" : "map " + index,
            m_rgchDescription = "it is " + index,
            m_rgchTags = "",
            m_pchFileName = "",
            m_rgchURL = "",
            m_ulSteamIDOwner = (ulong)Dice.Roll(1000),
            m_rtimeCreated = (uint)(Dice.Roll(40000) * 100000 + Dice.Roll(86400)),
            m_eVisibility = (ERemoteStoragePublishedFileVisibility)Dice.Roll(3),
            m_hPreviewFile = new UGCHandle_t((ulong)Dice.Roll(1000)),
        });
        return new SteamUGCQueryCompleted_t
        {
            m_handle = new UGCQueryHandle_t(3),
            m_eResult = Dice.Chance(7) ? EResult.k_EResultFail : EResult.k_EResultOK,
            m_unNumResultsReturned = (uint)results.Length,
        };
    }

    public static void LoadTheWrappers(WorkshopMapsLoader own)
    {
        results = Enumerable.Range(0, 2).Select(index => new SteamUGCDetails_t
        {
            m_nPublishedFileId = new PublishedFileId_t(FirstMap + (ulong)index), m_rgchTitle = "shop " + index, m_rgchDescription = "", m_rgchTags = "",
            m_pchFileName = "", m_rgchURL = "",
        }).ToArray();
        Answers.Call(own, "OnSteamUGCQueryCompleted", new SteamUGCQueryCompleted_t { m_eResult = EResult.k_EResultOK, m_unNumResultsReturned = 2 }, false);
    }

    static void Subscribe()
    {
        switch (Dice.Roll(5))
        {
            case 0: Answers.Call(loader, "SubscribeToItem", new PublishedFileId_t(Map())); break;
            case 1: Answers.Call(loader, "OnSubscribdedAction", new Action(() => told.Say("hears it is subscribed"))); break;
            case 2: Answers.Call(loader, "OnSubscribed", default(RemoteStorageSubscribePublishedFileResult_t), false); break;
            case 3: loader.DeleteWorkshopMap(Levels.Loaded(1), () => told.Say("hears it is unsubscribed")); break;
            default: Answers.Call(loader, "OnUnSubscribed", default(RemoteStorageUnsubscribePublishedFileResult_t), false); break;
        }
    }

    static void Wait()
    {
        var waiting = (IEnumerator)Answers.Call(loader, "WaitThenPerformAction", Dice.Roll(9) / 2f, new Action(() => told.Say("performs")));
        while (waiting.MoveNext()) told.Say("waits", Answers.Get<float>(waiting.Current, "m_Seconds"));
    }

    static void Tell(CustomLevel own) => told.Say(own == null ? "no level" : own.PlacedObjects.Count + " " + own.PlacedWeapons.Count + " " + own.Theme);

    static void TellTheLocal(LocalWorkshopWrapper[] all)
    {
        foreach (LocalWorkshopWrapper own in all) told.Say(own.MapName, Short(own.MapPath), own.ImageData ?? new byte[0]);
    }

    static void TellTheLoaded()
    {
        if (loader.LoadedCustomLevels == null) return;
        foreach (WorkshopMapWrapper own in loader.LoadedCustomLevels)
        {
            Answers.Call(own, "OnPreviewImageDownloaded", new RemoteStorageDownloadUGCResult_t
            {
                m_eResult = Dice.Chance(4) ? EResult.k_EResultFail : EResult.k_EResultOK,
                m_hFile = new UGCHandle_t((ulong)Dice.Roll(200)),
                m_nSizeInBytes = Dice.Roll(5),
            }, Dice.Chance(4));
            told.Say(own.LevelName, own.Description, own.DateTime, own.PublishID, own.AuthorID, (int)own.Visibility, own.PreviewFileData ?? new byte[0]);
        }
    }

    static void Write()
    {
        var level = new CustomLevel
        {
            SpawnPoints = Enumerable.Range(0, 4).Select(_ => new SerializableVector2 { X = Share(), Y = Share() }).ToArray(),
            PlacedObjects = Added(Dice.Some(0, 9, _ => new SaveableLevelObject
            {
                PositionX = Share(), PositionY = Share(), RotationX = Share(), RotationY = Share(), ScaleX = Share(), ScaleY = Share(),
                ObjectID = "block " + Dice.Roll(5), HasMirrorObject = Dice.Chance(), PropsSeed = Dice.Chance() ? int.MinValue : Dice.Roll(99), NetworkID = Dice.Roll(9) - 1,
            })),
            PlacedWeapons = Added(Dice.Some(0, 9, _ => new SaveableWeaponObject
            {
                PositionX = Share(), PositionY = Share(), WeaponIndex = Dice.Roll(60), HasMirrorObject = Dice.Chance(), NetworkID = Dice.Roll(9) - 1,
            })),
            MapSize = Share(),
            Theme = Dice.Roll(4),
            Version = Dice.Chance() ? null : "version " + Dice.Roll(9),
        };
        Directory.CreateDirectory(Root);
        told.Say(EditorLoadSave.SerializeLevel(Root + "Level.bin", level));
        told.Say(File.ReadAllBytes(Root + "Level.bin"));
        CustomLevel read = EditorLoadSave.DeserializeLevel(Root + "Level.bin");
        told.Say(read.PlacedObjects.Count, read.PlacedWeapons.Count, read.MapSize, read.Theme, read.Version, read.PlacedObjects.Count(own => own.HasValidSeed));
    }

    /// The editor adds one after another, and the file tells how often a list changed and how much room it has.
    static List<T> Added<T>(T[] all)
    {
        var list = new List<T>();
        foreach (T own in all) list.Add(own);
        return list;
    }

    static void Bind()
    {
        string[] names = { "LevelEditor.CustomLevel", "System.Int32", "System.Object", "System.Diagnostics.Process", "LevelEditor.SaveableLevelObject[]", "" };
        Bind(new StronglyTypedBinder<CustomLevel>(), names);
        Bind(new StronglyTypedBinder<Dictionary<string, int>[][][][]>(), names);
    }

    static void Bind<T>(StronglyTypedBinder<T> own, string[] names)
    {
        told.Say(own.BindToType("Assembly-CSharp", names[Dice.Roll(names.Length)]).FullName);
        foreach (string name in Answers.Get<Dictionary<string, Type>>(typeof(StronglyTypedBinder<T>), "allowedTypes").Keys.OrderBy(name => name, StringComparer.Ordinal)) told.Say(name);
    }
}
