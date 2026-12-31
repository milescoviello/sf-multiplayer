using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using InControl;
using LevelEditor;
using Steamworks;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// The whole level editor: its panels, dialogs, files, play mode and what it publishes, with somebody who clicks at random.
static partial class Editor
{
    const string OwnLevels = Workshop.Root + "own/CustomLevels/";

    static readonly EResult[] Results = { EResult.k_EResultOK, EResult.k_EResultOK, EResult.k_EResultFail };

    static DialougePanelUI dialog;
    static ThemeButtonsUI themeButtons;
    static EditorLoadSaveUI loadSave;
    static EditorWeaponUI weaponMenu;
    static EditorSystemUI systemUI;
    static PlaytestingUI playtesting;
    static MapSizeHandler mapSize;
    static WorkshopMapsLoader loader;
    static WorkshopItemCreator uploader;
    static GameObject menus, grid, toolButtons, gunMenu, frames;
    static TMP_InputField nameField;
    static AspectFix aspect;
    static float[] view;

    delegate ulong StartUpdate(uint app, ulong item);
    delegate ulong MakeAnItem(uint app, int kind);
    delegate byte WriteText(ulong update, IntPtr text);
    delegate ulong Submit(ulong update, IntPtr note);
    delegate void Open(IntPtr url);
    delegate void Look(IntPtr own, IntPtr rect);

    static void BeginThePanels()
    {
        Engine.OnSteam("ISteamUGC_CreateItem", new MakeAnItem((app, kind) => { told.Say("creates an item", app, kind); return 6; }));
        Engine.OnSteam("ISteamUGC_StartItemUpdate", new StartUpdate((app, item) => { told.Say("starts to update", item); return 7; }));
        Engine.OnSteam("ISteamUGC_SetItemTitle", new WriteText((update, text) => Tells("title", text)));
        Engine.OnSteam("ISteamUGC_SetItemDescription", new WriteText((update, text) => Tells("description", text)));
        Engine.OnSteam("ISteamUGC_SetItemContent", new WriteText((update, text) => Tells("content", text)));
        Engine.OnSteam("ISteamUGC_SetItemPreview", new WriteText((update, text) => Tells("preview", text)));
        Engine.OnSteam("ISteamUGC_SubmitItemUpdate", new Submit((update, note) => { Tells("submits", note); return 8; }));
        Engine.OnSteam("ISteamFriends_ActivateGameOverlayToWebPage", new Open(url => Tells("opens", url)));
        Engine.On("Camera::INTERNAL_set_rect", new Look((own, rect) => Marshal.Copy(rect, view, 0, 4)));
    }

    static byte Tells(string what, IntPtr text)
    {
        told.Say(what, Marshal.PtrToStringAnsi(text).Replace("a/b/c/../../../", ""));
        return 1;
    }

    public static void RecordWithTheWorkshop()
    {
        Action[] undo =
        {
            Engine.Instead(typeof(Controller), new Action<Controller, CharacterActions>(TakeLocalControl).Method),
            Engine.Instead(typeof(CharacterActions), new Func<CharacterActions>(CreateWithAnyBindings).Method),
        };
        Action photographs = Engine.Instead(typeof(ScreenshotHandler), new Action<ScreenshotHandler, string>(CaptureScreenshot).Method);
        Action<object[]> sounds = Sounds.Told;
        Sounds.Told = words => told.Say("sounds", words[2]);
        Action<string> loads = Natives.Loads;
        Natives.Loads = scene => told.Say("goes to", scene, PauseManager.isPaused, TimeHandler.managerTime, TimeHandler.pauseTime, DisableIfPlayed.hasPlayed);
        InTheEditor(() =>
        {
            WithACamera(() => told.Row("LevelEditor.Editor", 300, _ => Edit()));
            photographs();
            RecordTheOthers();
        });
        Sounds.Told = sounds;
        Natives.Loads = loads;
        foreach (Action one in undo) one();
    }

    static void CaptureScreenshot(ScreenshotHandler own, string path)
    {
        UnityEngine.Debug.Log("Trying to capture screenshot to parh: " + path);
        File.WriteAllBytes(path, new byte[] { 1, 2, 3 });
    }

    static void TakeLocalControl(Controller own, CharacterActions with) => told.Say("takes control of", own.gameObject.name);

    static CharacterActions CreateWithAnyBindings() => (CharacterActions)FormatterServices.GetUninitializedObject(typeof(CharacterActions));

    static readonly string[] OfTheLoader =
    {
        "Trying to load all", "Found: ", "State for: ", "Sending UGCQuery", "UGCQuery Returned", "Getting Subbed", "Returned UGC Results", "Trying To LoadAll",
        "Item STate", "Found Wrapper", "Returning: ", "UnSubbed", "Getting Workshop Map", "Trying to get file", "DeserializedMap", "Total Time", "Could NOt Find Map",
        "Several Files", "Parent of RectTransform",
    };

    /// What went wrong with a file has other words outside of the game's runtime, the loader keeps no log in the port, and
    /// only the stand-in for the engine gives every object a RectTransform.
    static void TellALog(string text)
    {
        if (OfTheLoader.Any(start => text.StartsWith("logs " + start))) return;
        int end = text.IndexOf("workshop maps: ", StringComparison.Ordinal);
        told.Say((end < 0 ? text : text.Substring(0, end)).Replace("a/b/c/../../../", ""));
    }

    static T Hidden<T>(string name) where T : Component
    {
        var own = Objects.New<T>(name);
        Aside.Add(own.gameObject);
        return own;
    }

    static GameObject Hidden(string name)
    {
        GameObject own = Objects.New(name);
        Aside.Add(own);
        return own;
    }

    static Button Labeled(string name, GameObject under = null)
    {
        Button own = under == null ? Hidden<Button>(name) : Objects.In<Button>(under, name);
        Objects.In<TextMeshProUGUI>(own.gameObject, "text");
        return own;
    }

    static string Label(Component own) => own.GetComponentInChildren<TextMeshProUGUI>().text ?? "";

    static void Wire(object own, params object[] fields)
    {
        for (int i = 0; i < fields.Length; i += 2) Answers.Set(own, (string)fields[i], fields[i + 1]);
    }

    static void Wake(MonoBehaviour own)
    {
        Objects.Send(own, "Awake");
        Objects.Send(own, "Start");
    }

    static void Edit()
    {
        Start();
        Objects.Tell = TellALog;
        Objects.LooksIntoWhatIsOff = makesOnlyPairs = true;
        SetUpTheFolders();
        SetUpTheCreator();
        Aside.Add(creator.gameObject);
        SetUpThePanels();
        int does = Dice.Roll(5);
        for (int i = 0; i < 30 && !DisableIfPlayed.hasPlayed; i++)
        {
            Objects.BeginAFrame(0.02f, 0.02f);
            told.Try("happens", () => Click(Next(does)));
            Objects.ForgetRoutines(routine => routine.GetType().Name.Contains("BeginMove") && MovesNothing(routine));
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            TellThePanels();
            TellTheFiles();
            TellTheLevel();
            TellTheScene();
        }
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        Answers.Set(typeof(DialougePanelUI), "<IsOpen>k__BackingField", false);
        Objects.LooksIntoWhatIsOff = makesOnlyPairs = false;
        Objects.Tell = text => told.Say(text);
    }

    static int Next(int does)
    {
        if (does == 2 && !Dice.Chance(4)) return Dice.Of(15, 15, 38, 39, 39, 40, 18, 22, 23, 33, 12, 30, 10);
        if (does == 3 && Dice.Chance()) return 43;
        if (does == 4 && !Dice.Chance(6)) return Dice.Of(7, 7, 12, 17, 18, 18, 22, 30, 33, 37, 37, 10);
        return Dice.Roll(44);
    }

    static void SetUpTheFolders()
    {
        if (Directory.Exists(Workshop.Root)) Directory.Delete(Workshop.Root, true);
        Directory.CreateDirectory(Workshop.Root + "a/b/c");
        Directory.CreateDirectory(OwnLevels);
        Workshop.States.Clear();
        Workshop.isInitialized = !Dice.Chance(5);
        for (ulong map = 1000001; map < 1000003; map++)
        {
            string folder = Workshop.Root + "Workshop/Content/674940/" + map;
            Directory.CreateDirectory(folder);
            if (!Dice.Chance(4)) EditorLoadSave.SerializeLevel(folder + "/Level.bin", Workshop.Level());
            Workshop.States[map] = 5;
        }
    }

    static void SetUpThePanels()
    {
        Answers.Set(typeof(WorkshopStateHandler), "mIsPlaytestMode", false);
        Answers.Get<System.Collections.IDictionary>(typeof(EditorUIBase), "UI_BUTTONS").Clear();
        WorkshopDataHolder.Instance.workshopData = new WorkshopDataHolder.WorkshopData();
        DisableIfPlayed.hasPlayed = false;
        PauseManager.isPaused = true;
        TimeHandler.managerTime = TimeHandler.pauseTime = 0f;
        view = new[] { 0.25f, 0.125f, 1f, 1f };
        Drawing.Sees = new Drawing.Eye { Aspect = 1.5f, Rect = view };
        Drawing.ScreenWidth = 1280;
        Drawing.ScreenHeight = 720;
        Texts.Tall = 0f;
        Wire(resources, "m_CharacterObject", Prefab("hero", typeof(Controller)));
        Wake(Hidden<EditorCameraHandler>("camera"));
        Wake(themes = Hidden<ThemeHandler>("themes"));
        frames = Hidden("frames");
        mapSize = Hidden<MapSizeHandler>("size");
        mapSize.mapSizeFrame = Objects.In(frames, "frame").transform;
        Wake(mapSize);
        menus = Hidden("menus");
        Wire(InterfaceManager.Instance, "m_UIParent", menus);
        SetUpTheDialog();
        themeButtons = Hidden<ThemeButtonsUI>("theme buttons");
        Wire(themeButtons, "m_ThemeButton", Labeled("theme"), "m_GoLeftButton", Labeled("left"), "m_GoRightButton", Labeled("right"));
        Wake(themeButtons);
        Wake(Hidden<StickFightDirectoryPaths>("paths"));
        Wake(loader = Hidden<WorkshopMapsLoader>("loader"));
        Workshop.LoadTheWrappers(loader);
        told.Try("start", () => Answers.Call(creator, "Start"));
        SetUpTheLenses();
        SetUpTheFiles();
        SetUpTheTools();
        uploader = new WorkshopItemCreator();
        Wire(WorkshopContentHandler.Instance, "m_WorkshopLevelCreator", uploader);
        systemUI = Hidden<EditorSystemUI>("system");
        Wire(systemUI, "m_QuitButton", Labeled("quit"));
        Wake(systemUI);
        playtesting = Hidden<PlaytestingUI>("playtesting");
        Wire(playtesting, "m_PlaytestingButton", Labeled("play"));
        Wake(playtesting);
        SetUpTheSounds();
        var welcome = Hidden<WelcomeHandler>("welcome");
        Objects.Send(welcome, "Awake");
        told.Say(welcome.gameObject.activeSelf, Settings.Preference("PlayedEditor"));
    }

    static void SetUpTheDialog()
    {
        dialog = Hidden<DialougePanelUI>("dialog");
        GameObject panel = Hidden("panel");
        panel.SetActive(Dice.Chance());
        Wire(dialog, "m_Panel", panel, "m_Questiontext", Hidden<TextMeshProUGUI>("question"), "m_YesButton", Labeled("yes", panel),
            "m_NoButton", Labeled("no", panel), "m_CancelButton", Labeled("cancel", panel));
        Wake(dialog);
    }

    static void SetUpTheLenses()
    {
        GameObject photographer = Hidden("photographer");
        var lens = Objects.In<Camera>(photographer, "lens");
        aspect = (AspectFix)Objects.Part(lens.gameObject, typeof(AspectFix));
        Objects.Send(aspect, "Start");
        loadSave = Hidden<EditorLoadSaveUI>("load and save");
        Wire(loadSave, "m_ScreenShotCameraObject", photographer);
    }

    static void SetUpTheFiles()
    {
        grid = Hidden("grid");
        GameObject cell = Hidden("level");
        var button = (LevelButtonUI)Objects.Part(cell, typeof(LevelButtonUI));
        Wire(button, "m_LevelNameText", Objects.In<TextMeshProUGUI>(cell, "name"), "m_WorkshopIcon", Objects.In<Image>(cell, "icon"),
            "m_LevelButton", Labeled("open", cell), "m_deleteButton", Labeled("delete", cell));
        nameField = Hidden<TMP_InputField>("name");
        nameField.text = Dice.Of("boat", "Arena", "");
        loadSave.AutosaveTimers = Dice.Chance() ? new List<int>() : new List<int> { 0, 1, 5 };
        Wire(loadSave, "m_LevelCreator", creator, "m_SaveButton", Labeled("save"), "m_LoadButton", Labeled("load"), "m_UploadButton", Labeled("upload"),
            "m_ClearButton", Labeled("clear"), "m_AutoSaveButton", Labeled("autosave"), "m_CurrentLoadedLevelText", Hidden<TextMeshProUGUI>("current"),
            "m_SaveNameInputField", nameField, "m_LoadGridAnimation", Hidden<CodeStateAnimation>("moving grid"), "m_LoadGrid", grid.transform, "m_LevelPrefab", cell);
        Answers.Set(EditorLoadSave.Instance, "m_LoadedLevelPath", "");
        Answers.Set(EditorLoadSave.Instance, "<HasbeenTouched>k__BackingField", false);
        Answers.Set(typeof(EditorLoadSave), "m_SavePath", OwnLevels);
        Objects.Send(loadSave, "Start");
    }

    static void SetUpTheTools()
    {
        toolButtons = Hidden("tool buttons");
        GameObject tool = Labeled("tool").gameObject;
        Objects.Part(tool, typeof(ToolButtonUI));
        var populate = (PopulateToolButtons)Objects.Part(toolButtons, typeof(PopulateToolButtons));
        Wire(populate, "m_ToolButtonPrefab", tool);
        Objects.Send(populate, "Start");
        gunMenu = Hidden("guns");
        gunMenu.SetActive(false);
        Objects.In(gunMenu, "Panel");
        weaponMenu = Hidden<EditorWeaponUI>("weapon menu");
        Wire(weaponMenu, "m_GunMenu", gunMenu, "m_Cell", Labeled("cell").gameObject);
        Wake(weaponMenu);
    }

    static void SetUpTheSounds()
    {
        var sounds = Hidden<LevelEditorSoundHandler>("sounds");
        Objects.Part(sounds.gameObject, typeof(AudioSource));
        Func<string, AudioClip> clip = name => Dice.Chance(5) ? null : Objects.Bare<AudioClip>(name);
        Func<string, AudioClip[]> clips = name => Dice.Some(1, 3, index => clip(name + index));
        Wire(sounds, "m_PlaceSounds", clips("place"), "m_DragSounds", clips("drag"), "m_RemoveSounds", clips("remove"),
            "m_ChangeThemeSound", clip("theme"), "m_ChangeToggleSound", clip("toggle"), "m_OkSound", clip("ok"), "m_NoSound", clip("no"));
        Wake(sounds);
    }

    static Button Pressed(object own, string field) => Answers.Get<Button>(own, field);

    static void Click(int what)
    {
        switch (what)
        {
            case 0:
            case 1:
            case 2: Under<ToolButtonUI>(toolButtons)?.OnButtonWasClicked(); break;
            case 3:
            case 4:
            case 5:
            case 6: Place(); break;
            case 7:
            case 8:
            case 9: Pressed(loadSave, "m_SaveButton").onClick.Invoke(); break;
            case 10:
            case 11: nameField.text = Dice.Of("boat", "Arena", " spaced ", "", "a:b", "temp", "zoo"); break;
            case 12:
            case 13:
            case 14: Pressed(loadSave, "m_LoadButton").onClick.Invoke(); break;
            case 15: Pressed(loadSave, "m_UploadButton").onClick.Invoke(); break;
            case 16: Pressed(loadSave, "m_ClearButton").onClick.Invoke(); break;
            case 17: Pressed(loadSave, "m_AutoSaveButton").onClick.Invoke(); break;
            case 18:
            case 19:
            case 20:
            case 21: Pressed(dialog, "m_YesButton").onClick.Invoke(); break;
            case 22: Pressed(dialog, "m_NoButton").onClick.Invoke(); break;
            case 23: Pressed(dialog, "m_CancelButton").onClick.Invoke(); break;
            case 24:
            case 25:
                Button themeButton = Pressed(themeButtons, Dice.Of("m_ThemeButton", "m_GoLeftButton", "m_GoRightButton"));
                themeButton.GetComponent<EventTrigger>().triggers[0].callback.Invoke(null);
                break;
            case 26: if (Dice.Chance()) Pressed(systemUI, "m_QuitButton").onClick.Invoke(); break;
            case 27: Pressed(playtesting, "m_PlaytestingButton").onClick.Invoke(); break;
            case 28:
            case 29:
                Settings.WentDown.Add(Dice.Of(KeyCode.Escape, KeyCode.Space));
                try { Answers.Call(playtesting, "Update"); }
                finally { Settings.WentDown.Clear(); }
                break;
            case 30:
            case 31:
            case 32:
                LevelButtonUI level = Under<LevelButtonUI>(grid);
                if (level != null) level.DoAction();
                break;
            case 33:
                LevelButtonUI unwanted = Under<LevelButtonUI>(grid);
                if (unwanted != null) Answers.Call(unwanted, "DoDeleteAction");
                break;
            case 34:
                if (Dice.Chance()) nameField.onSelect.Invoke("typed");
                else nameField.onDeselect.Invoke("typed");
                break;
            case 35: Under<Button>(toolButtons, "weapon").onClick.Invoke(); break;
            case 36: Under<Button>(gunMenu.transform.Find("Panel").gameObject).onClick.Invoke(); break;
            case 37:
                Objects.Step = Dice.Roll(90);
                Answers.Call(loadSave, "Update");
                break;
            case 38: Answers.Call(uploader, "OnItemCreated", Created(), Dice.Chance(9)); break;
            case 39: Answers.Call(uploader, "OnSubmitItemUpdateResult", new SubmitItemUpdateResult_t { m_eResult = Dice.Of(Results) }, false); break;
            case 40: Answers.Call(loader, "OnUnSubscribed", default(RemoteStorageUnsubscribePublishedFileResult_t), false); break;
            case 41:
                Answers.Call(uploader, "OnItemDownloaded", new DownloadItemResult_t { m_nPublishedFileId = new PublishedFileId_t(5), m_eResult = Dice.Of(Results) });
                break;
            case 42: Talk(); break;
            case 43:
                PressForTheCreator(true);
                try { Answers.Call(creator, "Update"); }
                finally { Release(); }
                break;
        }
    }

    static CreateItemResult_t Created() => new CreateItemResult_t
    {
        m_eResult = Dice.Of(Results),
        m_nPublishedFileId = new PublishedFileId_t(9000 + (ulong)Dice.Roll(9)),
        m_bUserNeedsToAcceptWorkshopLegalAgreement = Dice.Chance(4),
    };

    static void Talk()
    {
        switch (Dice.Roll(5))
        {
            case 0: dialog.Prompt("a prompt"); break;
            case 1: dialog.Message("a message"); break;
            case 2: dialog.HideMessage(); break;
            case 3: dialog.GiveChoice("a choice", () => { }, "this", () => { }, "that"); break;
            default: told.Say(dialog.IsShowing()); break;
        }
    }

    static T Under<T>(GameObject own, string name = null) where T : Component
    {
        T[] all = own.GetComponentsInChildren<T>(true).Where(one => one.transform.parent == own.transform)
            .Where(one => name == null || one.gameObject.name.ToLower().Contains(name)).ToArray();
        return all.Length == 0 ? null : all[Dice.Roll(all.Length)];
    }

    static void TellThePanels()
    {
        var panel = Answers.Get<GameObject>(dialog, "m_Panel");
        told.Say("dialog", DialougePanelUI.IsOpen, panel.activeSelf, Answers.Get<TextMeshProUGUI>(dialog, "m_Questiontext").text ?? "");
        foreach (string name in new[] { "m_YesButton", "m_NoButton", "m_CancelButton" }) told.Say(Pressed(dialog, name).gameObject.activeSelf, Label(Pressed(dialog, name)));
        told.Say("texts", Label(Pressed(themeButtons, "m_ThemeButton")), "|", nameField.text, "|", Answers.Get<TextMeshProUGUI>(loadSave, "m_CurrentLoadedLevelText").text ?? "",
            "|", Label(Pressed(loadSave, "m_AutoSaveButton")));
        told.Say("grid", Answers.Get<CodeStateAnimation>(loadSave, "m_LoadGridAnimation").state1);
        foreach (LevelButtonUI own in grid.GetComponentsInChildren<LevelButtonUI>(true))
            told.Say(own.gameObject.activeSelf, Answers.Get<TextMeshProUGUI>(own, "m_LevelNameText").text, Answers.Get<Image>(own, "m_WorkshopIcon").enabled);
        EditorLoadSave files = EditorLoadSave.Instance;
        told.Say("editor", files.HasbeenTouched, files.CurrentLoadedMap, WorkshopStateHandler.IsPlayTestingMode, LevelEditorInputManager.CanUseMouse, LevelEditorInputManager.CanUseKeyBoard);
        told.Say(menus.activeSelf, frames.activeSelf, gunMenu.activeSelf, creator.GetGridVisibility(), EditorWeaponUI.CurrentSelectedWeapon, LevelToolsHandler.Instance.CurrentToolState);
        told.Say(mapSize.mapSize, Text(mapSize.mapSizeFrame.localScale), Texts.Tall, aspect.scale, view[0], view[1], Time.timeScale);
        WorkshopDataHolder.WorkshopData data = WorkshopDataHolder.Instance.workshopData;
        told.Say(data.isNew, data.publishedFileID, data.levelName ?? "", "|", Short(data.path), "|", Short(data.directoryPath), "|", Short(data.previewImagePath), "|", data.description ?? "");
        foreach (GameObject button in new[] { toolButtons, gunMenu.transform.Find("Panel").gameObject })
            told.Say(button.GetComponentsInChildren<Button>(true).Select(own => own.gameObject.name + " " + Label(own)).ToArray().Length);
    }

    static string Short(string path) => Workshop.Short(path ?? "");

    static void TellTheFiles()
    {
        foreach (string folder in Directory.GetDirectories(OwnLevels).OrderBy(name => name, StringComparer.Ordinal))
            told.Say(Short(folder), Directory.GetFiles(folder).OrderBy(name => name, StringComparer.Ordinal)
                .Select(file => Path.GetFileName(file) + " " + Answers.Fingerprint(BitConverter.ToString(File.ReadAllBytes(file))).ToString("x16")).ToArray());
    }
}
