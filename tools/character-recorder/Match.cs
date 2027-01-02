using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using HarmonyLib;
using InControl;
using PictureRecorder;
using UnityEngine;
using UnityEngine.PostProcessing;
using UnityEngine.SceneManagement;
using Random = UnityEngine.Random;

namespace CharacterRecorder
{
    public class Match : Play
    {
        private const int Seed = 1;
        private const BindingFlags Hidden = BindingFlags.Instance | BindingFlags.NonPublic;
        private static readonly FieldInfo Counter = typeof(GameManager).GetField("randomWeaponCounter", Hidden);
        private static readonly Dictionary<WaitForSecondsRealtime, int> Until = new Dictionary<WaitForSecondsRealtime, int>();
        private static Match _current;

        private readonly HashSet<int> _pictures = new HashSet<int>();
        private readonly HashSet<string> _maps = new HashSet<string>();
        private readonly byte[] _options;
        private readonly ILookup<int, string> _menu;
        private readonly string _output;
        private readonly bool _keepsParticles;
        private readonly bool _showsOverlays;
        private int _frames;
        private bool _mouseIsOverTheWindow = true;

        public Match(string file, string output) : base(file, output)
        {
            _current = this;
            _output = Path.ChangeExtension(output, null);
            string[][] lines = File.ReadAllLines(file).Select(line => line.Split(' ')).ToArray();
            _menu = lines.Where(words => words[0] == "menu").ToLookup(words => int.Parse(words[1]), words => string.Join(" ", words.Skip(2).ToArray()));
            foreach (string[] words in lines)
            {
                if (words[0] == "particles") _keepsParticles = true;
                if (words[0] == "overlays") _showsOverlays = true;
                if (words[0] == "maps") _maps.UnionWith(words.Skip(1));
                if (words[0] == "options") _options = words.Skip(1).Select(byte.Parse).ToArray();
                if (words[0] == "pictures") foreach (string frame in words.Skip(1)) _pictures.Add(int.Parse(frame));
            }
        }

        public static void Patch(Harmony harmony)
        {
            harmony.Patch(typeof(WaitForSecondsRealtime).GetConstructor(new[] { typeof(float) }), null, Own("CountInFrames"));
            harmony.Patch(typeof(WaitForSecondsRealtime).GetProperty("keepWaiting").GetGetMethod(), Own("KeepWaiting"));
            harmony.Patch(typeof(Input).GetMethod("GetKeyDown", new[] { typeof(KeyCode) }), null, Own("PressEscape"));
            harmony.Patch(AccessTools.Method(typeof(PauseManager), "Update"), null, Own("UseTheMenu"));
            harmony.Patch(AccessTools.Method("Steamworks.SteamFriends:GetPersonaName"), Own("NameThePlayer"));
        }

        // The author of a saved level is the player. Without Steam the question fails, and the level never comes.
        private static bool NameThePlayer(ref string __result)
        {
            __result = "";
            return false;
        }

        private static string NameOf(MapWrapper map)
        {
            if (map.MapType == (byte)MapType.Landfall) return BitConverter.ToInt32(map.MapData, 0).ToString();
            using (var path = new BinaryReader(new MemoryStream(map.MapData))) return Path.GetFileName(path.ReadString());
        }

        private static HarmonyMethod Own(string name)
        {
            return new HarmonyMethod(typeof(Match).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic));
        }

        // These waits follow the wall clock, while the recording runs as fast as it can: they last as long as at 60 frames a second.
        private static void CountInFrames(WaitForSecondsRealtime __instance, float time)
        {
            Until[__instance] = Time.frameCount + Mathf.CeilToInt(time * Recorder.FramesPerSecond - 0.01f);
        }

        private static IEnumerable<string> DoneInTheMenu()
        {
            return _current == null ? Enumerable.Empty<string>() : _current._menu[_current._frames + 1];
        }

        private static void PressEscape(KeyCode key, ref bool __result)
        {
            __result |= key == KeyCode.Escape && DoneInTheMenu().Contains("Escape");
        }

        private static void UseTheMenu(PauseManager __instance)
        {
            foreach (string call in DoneInTheMenu().Where(call => call != "Escape"))
            {
                if (call.StartsWith("PointAt ")) CellOf(call.Substring("PointAt ".Length)).OnPointerEnter(null);
                else __instance.SendMessage(call);
            }
        }

        private static SingleWeaponCellUI CellOf(string map)
        {
            return Resources.FindObjectsOfTypeAll<SingleWeaponCellUI>().First(cell => cell.MapName == map);
        }

        private static bool KeepWaiting(WaitForSecondsRealtime __instance, ref bool __result)
        {
            __result = Time.frameCount < Until[__instance];
            return false;
        }

        internal static string Generator()
        {
            string state = JsonUtility.ToJson(Random.state);
            foreach (string mark in new[] { "{", "}", "\"", "s0:", "s1:", "s2:", "s3:" }) state = state.Replace(mark, "");
            return state.Replace(',', ' ');
        }

        private void NoteTheGenerator()
        {
            Out.WriteLine("random " + Generator());
        }

        // The generator is recorded, so a match keeps what shots do by chance.
        protected override void Take(Fighting fighting, int weapon)
        {
            fighting.PickUpWeapon(weapon, null);
        }

        protected override void AddPlayer(string[] words)
        {
            var pad = new ScriptedPad();
            InputManager.AttachDevice(pad);
            Pads.Add(pad);
        }

        protected override void Prepare()
        {
            Screen.SetResolution(Shot.Width, Shot.Height, false);
            Random.InitState(Seed);
            if (_keepsParticles) SeededParticles.Begin();
            Recorder.FramesSoFar = () => _frames;
            if (_maps.Count > 0) ChooseTheMaps();
            if (_options != null) OptionsHolder.NetworkOptionsChanged(_options);
            Out.WriteLine(TheClock());
            NoteTheTree();
            NoteTheIntro();
            NoteTheGenerator();
            // The game sets this right after it asks Steam for the player's number, which fails without Steam.
            typeof(GameManager).GetField("m_AnalyticsTrigger", BindingFlags.Static | BindingFlags.NonPublic).SetValue(null, AnalytcisTrigger.Instance);
        }

        private void ChooseTheMaps()
        {
            var handler = UnityEngine.Object.FindObjectOfType<MapSelectionHandler>();
            for (MapWorldsEnum world = MapWorldsEnum.Woods; world < MapWorldsEnum.CustomLocal; world++)
            {
                foreach (SingleMapUI map in handler.GetMaps(world, true)) map.IsLocallyActive = _maps.Contains(map.MapIndex);
            }
            var find = AccessTools.Method(typeof(MapSelectionHandler), "FindCategoryByName");
            var saved = (MapSelectionHandler.MapCategoryUI)find.Invoke(handler, new object[] { MapWorldsEnum.CustomLocal.ToString() });
            saved.IsActive = true;
            foreach (SingleMapUI map in saved.CategoryMaps) map.IsLocallyActive = _maps.Contains(map.MapName);
        }

        // Scripts only get the time as a float, too coarse to tell where the engine shows a smoothed object.
        internal static string TheClock()
        {
            const int Now = 0x60, Fixed = 0x30;
            return "clock " + Marshal.ReadInt64(Clock(), Now).ToString("x16") + " " + Marshal.ReadInt64(Clock(), Fixed).ToString("x16");
        }

        // The engine grows a new search tree over many steps, and in which order a cast meets shapes depends on when.
        private void NoteTheTree()
        {
            const int Actor = 0x60, Scene = 0x50, TreeOfMovingShapes = 0x1530, Steps = 0x54;
            IntPtr body = RuntimeNumbers.EngineObject(UnityEngine.Object.FindObjectOfType<Rigidbody>());
            IntPtr scene = Marshal.ReadIntPtr(Marshal.ReadIntPtr(body, Actor), Scene);
            Out.WriteLine("tree " + Marshal.ReadInt32(Marshal.ReadIntPtr(scene, TreeOfMovingShapes), Steps));
        }

        private void NoteTheIntro()
        {
            GameObject intro = GameObject.Find("GameManagement/Intro");
            if (intro == null) return;
            FieldInfo counter = typeof(TimeEvent).GetField("counter", Hidden);
            // An event that has fired no longer counts, so the one that fires last knows how long the intro runs.
            Out.WriteLine("intro " + Bits.Of(intro.GetComponentsInChildren<TimeEvent>(true).Max(own => (float)counter.GetValue(own))));
        }

        internal static string TheUnscaledTime()
        {
            const int Unscaled = 0x70;
            return "unscaled " + Marshal.ReadInt64(Clock(), Unscaled).ToString("x16");
        }

        // Unity casts a ray for what lies under the mouse before every Update, but only while a camera shows that place.
        private void NoteTheMouse()
        {
            bool isOver = Camera.allCameras.Any(IsUnderTheMouse);
            if (isOver != _mouseIsOverTheWindow) Out.WriteLine("mouse " + (isOver ? "over" : "away"));
            _mouseIsOverTheWindow = isOver;
        }

        private static bool IsUnderTheMouse(Camera camera)
        {
            Vector3 mouse = Display.RelativeMouseAt(Input.mousePosition);
            if (camera.eventMask == 0) return false;
            if (mouse == Vector3.zero) return camera.pixelRect.Contains(Input.mousePosition);
            return (int)mouse.z == camera.targetDisplay && new Rect(0, 0, Screen.width, Screen.height).Contains(mouse);
        }

        private static IntPtr Clock()
        {
            const int Managers = 0x142e8e0, TimeManager = 7;
            return Marshal.ReadIntPtr(new IntPtr(GetModuleHandle(null).ToInt64() + Managers + IntPtr.Size * TimeManager));
        }

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        private static extern IntPtr GetModuleHandle(string name);

        public override IEnumerator NoteFrames()
        {
            while (Wants)
            {
                yield return null;
                NextFrame();
                Out.WriteLine(TheUnscaledTime());
                NoteTheMouse();
                Exposure exposure = _pictures.Contains(++_frames) ? new Exposure(null, _keepsParticles, Cameras()) : null;
                if (_showsOverlays) exposure?.ShowInTheWindow();
                yield return new WaitForEndOfFrame();
                NoteTheMatch();
                NoteTheGenerator();
                if (exposure != null) Keep(exposure);
            }
        }

        private static Camera[] Cameras()
        {
            Camera view = null;
            foreach (GameObject root in SceneManager.GetSceneAt(0).GetRootGameObjects())
            {
                if (root.name == "RigidCam") view = root.GetComponentInChildren<Camera>();
            }
            Camera menu = GameManager.Instance.transform.Find("Camera_Pause").GetComponent<Camera>();
            return new[] { view, menu };
        }

        private void Keep(Exposure exposure)
        {
            exposure.Save(_output + "-" + _frames + ".png");
            for (int i = 1; i < SceneManager.sceneCount; i++)
            {
                Scene map = SceneManager.GetSceneAt(i);
                if (map.rootCount == 0) continue;
                RuntimeNumbers.Write(_output + "-" + map.buildIndex + "-numbers.tsv", map);
                string copy = SceneManager.GetSceneAt(i - 1).buildIndex == map.buildIndex ? "-next" : "";
                RuntimeNumbers.WritePlaces(_output + "-" + map.buildIndex + "-places-" + _frames + copy + ".tsv", map);
            }
            File.WriteAllLines(_output + "-hands-places-" + _frames + ".tsv", PlacesInHands().ToArray());
        }

        private static IEnumerable<string> PlacesInHands()
        {
            foreach (Controller player in ControllerHandler.Instance.players)
            {
                foreach (Transform weapon in player.transform.Find("Weapons"))
                {
                    if (!weapon.gameObject.activeInHierarchy) continue;
                    Transform[] parts = weapon.GetComponentsInChildren<Transform>(true);
                    for (int i = 0; i < parts.Length; i++)
                    {
                        Renderer part = parts[i].GetComponent<Renderer>();
                        bool isDrawnWithTheWeapon = part is MeshRenderer || part is SpriteRenderer;
                        if (isDrawnWithTheWeapon) yield return weapon.GetSiblingIndex() + "\t" + i + "\t" + RuntimeNumbers.Place(part);
                    }
                }
            }
        }

        public override void Step()
        {
            Players.Clear();
            Players.AddRange(ControllerHandler.Instance.players);
            for (int i = 1; i < SceneManager.sceneCount; i++) RuntimeNumbers.Note(SceneManager.GetSceneAt(i));
            CountTheStep();
        }

        private void NoteTheBar(Controller player)
        {
            BossHealth bar = player.GetComponent<SetMovementAbility>().bossHealth;
            var timer = player.GetComponentInChildren<BossTimer>(true);
            Out.WriteLine("bar " + player.playerID + " " + Bits.Of(bar.red.fillAmount) + " " + Bits.Of(bar.white.fillAmount)
                + " " + Bits.Of(timer.phaseRing.fillAmount) + " " + timer.text.text);
            Weapon weapon = player.GetComponent<Fighting>().weapon;
            CodeAnimation shown = weapon ? weapon.GetComponentInChildren<CodeAnimation>(true) : null;
            if (shown) Out.WriteLine("gun " + player.playerID + " " + (shown.gameObject.activeSelf ? 1 : 0) + " " + Bits.Of(shown.transform.localScale));
        }

        private void NoteTheMatch()
        {
            NoteThePlayers();
            NoteThings();
            GameManager manager = GameManager.Instance;
            string map = NameOf(manager.lastMapNumber);
            Out.WriteLine("match " + Bits.Of(TimeHandler.managerTime) + " " + Bits.Of(Time.timeScale)
                + " " + (GameManager.inFight ? 1 : 0) + " " + (GameManager.stillInMenu ? 1 : 0) + " " + map + " " + Bits.Of(manager.matchTime)
                + " " + Bits.Of((float)Counter.GetValue(manager)) + " " + Bits.Of(manager.mapAnimation.transform.position.z)
                + " " + manager.playersAlive.Count);
            foreach (Controller player in ControllerHandler.Instance.players)
            {
                var stats = player.GetComponent<CharacterStats>();
                Out.WriteLine("stats " + player.playerID + " " + stats.wins + " " + stats.kills + " " + stats.deaths + " " + stats.suicides
                    + " " + stats.crownSteals);
                NoteTheBar(player);
            }
            if (manager.currentMapInfo == null) return;
            foreach (Transform part in manager.currentMapInfo.GetComponentsInChildren<Transform>(true))
            {
                if (!part.GetComponent<Rigidbody>()) continue;
                Out.WriteLine("part " + part.name.Replace(' ', '_') + " " + (part.gameObject.activeInHierarchy ? 1 : 0) + " " + Bits.Of(part.position)
                    + " " + Bits.Of(part.rotation));
            }
        }
    }
}
