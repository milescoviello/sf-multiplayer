using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using BepInEx;
using HarmonyLib;
using InControl;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace CharacterRecorder
{
    [BepInPlugin("sf-multiplayer.character-recorder", "CharacterRecorder", "1.0.0")]
    public class Recorder : BaseUnityPlugin
    {
        public const int FramesPerSecond = 60;
        private const int SpareIds = 400;

        private static string PlaysFolder { get { return Environment.GetEnvironmentVariable("SF_CHARACTER_PLAYS"); } }

        public static string Levels { get { return Path.Combine(PlaysFolder, "levels"); } }

        private static readonly DateTime Opened = new DateTime(2018, 1, 1);
        public static Func<int> FramesSoFar = () => 0;

        // The level editor and every saved level start the random numbers from the clock.
        private static bool StopTheClock(ref DateTime __result)
        {
            __result = Opened.AddTicks(FramesSoFar());
            return false;
        }

        // The game looks for saved levels when its first scene wakes, before any Start.
        private void Awake()
        {
            if (string.IsNullOrEmpty(PlaysFolder)) return;
            var harmony = new Harmony("sf-multiplayer.levels-of-the-plays");
            var inOwnFolder = new HarmonyMethod(AccessTools.Method(typeof(Recorder), "SearchTheLevels"));
            foreach (string search in new[] { "LoadAllLocalMaps", "LoadAllLocalCustomLevels" })
                harmony.Patch(AccessTools.Method(typeof(WorkshopMapsLoader), search), inOwnFolder);
            var clock = new HarmonyMethod(AccessTools.Method(typeof(Recorder), "StopTheClock"));
            harmony.Patch(typeof(DateTime).GetProperty("Now").GetGetMethod(), clock);
        }

        private static void SearchTheLevels(ref string ___m_LocalSavePath)
        {
            Directory.CreateDirectory(Levels);
            ___m_LocalSavePath = Levels;
        }

        private void Start()
        {
            string plays = PlaysFolder;
            string output = Environment.GetEnvironmentVariable("SF_CHARACTER_OUT");
            if (string.IsNullOrEmpty(plays) || string.IsNullOrEmpty(output)) return;
            DontDestroyOnLoad(gameObject);
            var leaveTheRound = new HarmonyMethod(typeof(Recorder).GetMethod("LeaveTheRound", BindingFlags.Static | BindingFlags.NonPublic));
            var harmony = new Harmony("sf-multiplayer.character-recorder");
            harmony.Patch(typeof(GameManager).GetMethod("KillPlayer"), leaveTheRound);
            Match.Patch(harmony);
            StartCoroutine(RecordAll(Directory.GetFiles(plays, "*.play"), output));
        }

        // A death ends the round, which slows the clock and stops every body, and without a map the game fails halfway through.
        private static bool LeaveTheRound()
        {
            return _isMatch;
        }

        private static bool _isMatch;

        private IEnumerator RecordAll(string[] files, string output)
        {
            Application.targetFrameRate = -1;
            QualitySettings.vSyncCount = 0;
            for (int i = 0; i < 120; i++) yield return null;
            Array.Sort(files);
            foreach (string file in files)
            {
                string[] lines = File.ReadAllLines(file);
                _isMatch = Array.IndexOf(lines, "match") >= 0;
                bool isEditor = Array.IndexOf(lines, "editor") >= 0;
                if (!_isMatch && !isEditor) ClearTheMenu();
                for (int i = 0; i < 5; i++) yield return new WaitForFixedUpdate();
                UseUpFreeIds();
                Time.captureFramerate = FramesPerSecond;
                for (int i = 0; i < 60; i++) yield return null;
                string name = Path.GetFileNameWithoutExtension(file);
                string steps = Path.Combine(output, name + ".steps");
                using (Play play = _isMatch ? new Match(file, steps) : isEditor ? new Editor(file, steps) : new Play(file, steps))
                {
                    play.Begin();
                    StartCoroutine(play.NoteFrames());
                    while (play.Wants)
                    {
                        yield return new WaitForFixedUpdate();
                        play.Step();
                    }
                }
                Logger.LogInfo("recorded " + file);
            }
            File.WriteAllText(Path.Combine(output, "done"), "");
            Application.Quit();
        }

        private static void ClearTheMenu()
        {
            foreach (Collider part in Resources.FindObjectsOfTypeAll<Collider>())
            {
                if (part.gameObject.scene.IsValid()) part.enabled = false;
            }
            foreach (Rigidbody part in Resources.FindObjectsOfTypeAll<Rigidbody>())
            {
                if (part.gameObject.scene.IsValid() && part.GetComponent<ScreenshakeHandler>() == null) part.isKinematic = true;
            }
        }

        // PhysX hands out the last freed id first and solves contacts in id order, so what the menu left behind would
        // decide the order in every play.
        private void UseUpFreeIds()
        {
            for (int i = 0; i < SpareIds; i++)
            {
                var filler = new GameObject("filler " + i);
                filler.transform.parent = transform;
                filler.transform.position = new Vector3(10000 + 4 * i, -10000, 0);
                filler.AddComponent<BoxCollider>();
                filler.AddComponent<Rigidbody>().useGravity = false;
            }
        }
    }

    public class ScriptedPad : InputDevice
    {
        private static readonly InputControlType[] Used =
        {
            InputControlType.LeftStickLeft, InputControlType.LeftStickRight, InputControlType.LeftStickUp, InputControlType.LeftStickDown,
            InputControlType.RightStickLeft, InputControlType.RightStickRight, InputControlType.RightStickUp, InputControlType.RightStickDown,
            InputControlType.Action1, InputControlType.Action3, InputControlType.Action4, InputControlType.LeftTrigger,
        };

        public readonly Dictionary<InputControlType, float> Held = new Dictionary<InputControlType, float>();

        public ScriptedPad() : base("Scripted", true)
        {
            foreach (InputControlType control in Used) AddControl(control, control.ToString());
        }

        public override void Update(ulong tick, float seconds)
        {
            foreach (InputControlType control in Used)
            {
                float value;
                Held.TryGetValue(control, out value);
                UpdateWithValue(control, value, tick, seconds);
            }
        }

        public void Stick(bool left, float across, float up)
        {
            Held[left ? InputControlType.LeftStickLeft : InputControlType.RightStickLeft] = Mathf.Max(0f, -across);
            Held[left ? InputControlType.LeftStickRight : InputControlType.RightStickRight] = Mathf.Max(0f, across);
            Held[left ? InputControlType.LeftStickDown : InputControlType.RightStickDown] = Mathf.Max(0f, -up);
            Held[left ? InputControlType.LeftStickUp : InputControlType.RightStickUp] = Mathf.Max(0f, up);
        }

        public void Button(string name, bool down)
        {
            Held[ButtonOf(name)] = down ? 1f : 0f;
        }

        private static InputControlType ButtonOf(string name)
        {
            switch (name)
            {
                case "jump": return InputControlType.Action1;
                case "punch": return InputControlType.Action3;
                case "throw": return InputControlType.Action4;
                case "block": return InputControlType.LeftTrigger;
                default: throw new FormatException("unknown button " + name);
            }
        }
    }

    public class Play : IDisposable
    {
        protected readonly StreamWriter Out;
        private readonly List<string[]> _lines = new List<string[]>();
        private readonly List<GameObject> _made = new List<GameObject>();
        protected readonly List<ScriptedPad> Pads = new List<ScriptedPad>();
        protected readonly List<Controller> Players = new List<Controller>();
        private int _steps;
        private int _done;
        private int _frame;
        private string[] _only;

        public bool Wants { get { return _done < _steps; } }

        public Play(string file, string output)
        {
            Out = new StreamWriter(output);
            foreach (string line in File.ReadAllLines(file))
            {
                string[] words = line.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
                if (words.Length > 0 && !words[0].StartsWith("#")) _lines.Add(words);
            }
        }

        public void Begin()
        {
            Out.WriteLine("engine " + Application.unityVersion + " " + IntPtr.Size * 8 + "-bit, "
                + (SystemInfo.processorType.Contains("Intel") ? "Intel" : "AMD"));
            Out.WriteLine("settings step " + Bits.Of(Time.fixedDeltaTime) + " gravity " + Bits.Of(Physics.gravity));
            foreach (string[] words in _lines)
            {
                if (words[0] == "steps") _steps = int.Parse(words[1], CultureInfo.InvariantCulture);
                else if (words[0] == "only") _only = words;
                else if (words[0] == "ground") AddGround(words);
                else if (words[0] == "player") AddPlayer(words);
                else if (words[0] == "forces") Forces.NoteIn(Out);
            }
            Prepare();
            Act();
        }

        protected virtual void Prepare() { }

        private void AddGround(string[] words)
        {
            var ground = GameObject.CreatePrimitive(PrimitiveType.Cube);
            ground.transform.position = Vector(words, 1);
            ground.transform.localScale = Vector(words, 4);
            _made.Add(ground);
        }

        protected virtual void AddPlayer(string[] words)
        {
            var pad = new ScriptedPad();
            InputManager.AttachDevice(pad);
            Pads.Add(pad);
            const BindingFlags hidden = BindingFlags.Instance | BindingFlags.NonPublic;
            MethodInfo create = typeof(ControllerHandler).GetMethod("CreatePlayer", hidden);
            var player = (Controller)create.Invoke(ControllerHandler.Instance, new object[] { pad, false });
            if (_only != null)
            {
                foreach (Behaviour part in player.GetComponentsInChildren<Behaviour>(true))
                {
                    bool counts = part is MonoBehaviour || part is ConstantForce;
                    if (counts && Array.IndexOf(_only, part.GetType().Name) < 1) part.enabled = false;
                }
            }
            if (words.Length > 3) player.transform.position = new Vector3(0f, Number(words[2]), Number(words[3]));
            Players.Add(player);
            _made.Add(player.gameObject);
            foreach (Rigidbody body in Bodies(player)) Describe(body);
        }

        private static Rigidbody[] Bodies(Controller player)
        {
            return player.transform.GetChild(0).GetComponentsInChildren<Rigidbody>();
        }

        private void Describe(Rigidbody body)
        {
            Out.WriteLine("body " + body.name + " mass " + Bits.Of(body.mass) + " center " + Bits.Of(body.centerOfMass)
                + " inertia " + Bits.Of(body.inertiaTensor) + " " + Bits.Of(body.inertiaTensorRotation) + " limits "
                + Bits.Of(body.maxAngularVelocity) + " " + Bits.Of(body.maxDepenetrationVelocity) + " place "
                + Bits.Of(body.position) + " " + Bits.Of(body.rotation));
        }

        private void Act()
        {
            foreach (string[] words in _lines)
            {
                if (words[0] != "at" || int.Parse(words[1], CultureInfo.InvariantCulture) != _frame) continue;
                int player = int.Parse(words[2], CultureInfo.InvariantCulture);
                ScriptedPad pad = Pads[player];
                if (words[3] == "take") Take(Players[player].GetComponent<Fighting>(), int.Parse(words[4], CultureInfo.InvariantCulture));
                else if (words[3] == "fly") Fly(Players[player], int.Parse(words[4], CultureInfo.InvariantCulture));
                else if (words[3] == "hurt") Players[player].GetComponent<HealthHandler>().TakeDamage(Number(words[4]), words.Length > 5 ? Players[int.Parse(words[5], CultureInfo.InvariantCulture)] : null);
                else if (words[3] == "press" || words[3] == "release") pad.Button(words[4], words[3] == "press");
                else pad.Stick(words[3] == "move", Number(words[4]), Number(words[5]));
            }
        }

        private void Fly(Controller player, int ability)
        {
            if (ControllerHandler.Instance.players.Count == 0) ControllerHandler.Instance.players = Players;
            player.GetComponent<SetMovementAbility>().SetAbility(ability);
        }

        public virtual IEnumerator NoteFrames()
        {
            while (Wants)
            {
                yield return null;
                NextFrame();
            }
        }

        protected void NextFrame()
        {
            _frame++;
            KeepTheFillersOut();
            Act();
            Out.WriteLine("frame " + _frame + " " + Bits.Of(Time.deltaTime) + " " + Bits.Of(Time.unscaledDeltaTime) + " " + Bits.Of(Time.time));
        }

        private readonly List<SnakeAI> _calmed = new List<SnakeAI>();

        // A black hole wakes every body there is, and with the fillers awake the engine splits its work differently.
        private static void KeepTheFillersOut()
        {
            FieldInfo pulled = typeof(BlackHole).GetField("objects", BindingFlags.Instance | BindingFlags.NonPublic);
            foreach (BlackHole hole in UnityEngine.Object.FindObjectsOfType<BlackHole>())
            {
                var all = (Rigidbody[])pulled.GetValue(hole);
                if (all != null) pulled.SetValue(hole, Array.FindAll(all, body => body && !body.name.StartsWith("filler")));
            }
        }

        // Every snake draws its own rhythm and pace. Only a match follows the generator and draws the same.
        private void CalmTheSnakes()
        {
            foreach (SnakeAI snake in UnityEngine.Object.FindObjectsOfType<SnakeAI>())
            {
                if (_calmed.Contains(snake)) continue;
                _calmed.Add(snake);
                Set(snake, "randomOffset", 0f);
                Set(snake, "randomSpeed", 1f);
                snake.movementSpeed = Mathf.Round(snake.movementSpeed / 2000f) * 2000f;
            }
        }

        private static void Set(SnakeAI snake, string name, float value)
        {
            typeof(SnakeAI).GetField(name, BindingFlags.Instance | BindingFlags.NonPublic).SetValue(snake, value);
        }

        public virtual void Step()
        {
            CalmTheSnakes();
            CountTheStep();
            NoteThePlayers();
            NoteThings();
        }

        protected void CountTheStep()
        {
            _done++;
            Out.WriteLine("step " + _done);
        }

        protected void NoteThePlayers()
        {
            for (int i = 0; i < Players.Count; i++)
            {
                var info = Players[i].GetComponent<CharacterInformation>();
                Out.WriteLine("info " + i + " " + (info.isGrounded ? 1 : 0) + " " + (info.leftSideForward ? 1 : 0) + " " + info.paceState
                    + " " + Bits.Of(info.sinceGrounded) + " " + Bits.Of(info.sinceFallen) + " " + Bits.Of(info.sinceJumped) + " "
                    + Bits.Of(info.shortestDistanceFromHeadToGround) + " " + Bits.Of(Players[i].GetComponent<Standing>().gravity));
                NoteFight(i);
                foreach (Rigidbody body in Bodies(Players[i]))
                {
                    Out.WriteLine(body.name + " " + Bits.Of(body.position) + " " + Bits.Of(body.rotation) + " " + Bits.Of(body.velocity)
                        + " " + Bits.Of(body.angularVelocity) + " " + Bits.Of(body.drag) + " " + Bits.Of(body.angularDrag));
                }
            }
        }

        protected void NoteThings()
        {
            foreach (Rigidbody body in UnityEngine.Object.FindObjectsOfType<Rigidbody>())
            {
                GameObject root = body.transform.root.gameObject;
                var owner = root.GetComponent<Controller>();
                if ((owner && Players.Contains(owner)) || _made.Contains(root) || root.name == "BepInEx_Manager") continue;
                Out.WriteLine("thing " + body.name.Replace(' ', '_') + " " + body.transform.root.name.Replace(' ', '_') + " " + Bits.Of(body.position) + " "
                    + Bits.Of(body.rotation) + " " + Bits.Of(body.velocity) + " " + Bits.Of(body.angularVelocity));
            }
            foreach (RayCastForward bullet in UnityEngine.Object.FindObjectsOfType<RayCastForward>())
            {
                Out.WriteLine("shot " + bullet.name.Replace(' ', '_') + " " + Bits.Of(bullet.transform.position) + " " + Bits.Of(bullet.transform.forward)
                    + " " + Bits.Of(bullet.speed));
            }
            foreach (Explosion explosion in UnityEngine.Object.FindObjectsOfType<Explosion>())
            {
                Out.WriteLine("blast " + explosion.name.Replace(' ', '_') + " " + Bits.Of(explosion.transform.position) + " " + Bits.Of(explosion.radius));
            }
        }

        protected virtual void Take(Fighting fighting, int weapon)
        {
            fighting.PickUpWeapon(weapon, null);
            fighting.weapon.spread = 0f;
            if (fighting.weapon.isEnergyBased) fighting.weapon.screenShakeAmount = 0f;
            foreach (MutlipleRaycastParticles saw in fighting.GetComponentsInChildren<MutlipleRaycastParticles>(true)) saw.enabled = false;
            foreach (RayCastForward bullet in Resources.FindObjectsOfTypeAll<RayCastForward>()) bullet.spread = 0f;
        }

        private void NoteFight(int player)
        {
            var health = Players[player].GetComponent<HealthHandler>();
            var fighting = Players[player].GetComponent<Fighting>();
            var block = Players[player].GetComponent<BlockHandler>();
            Transform aim = Players[player].GetComponentInChildren<AimTarget>().transform;
            Out.WriteLine("fight " + player + " " + Bits.Of(health.health) + " " + (block.isBlocking ? 1 : 0) + " " + Bits.Of(block.sinceBlockStart)
                + " " + Bits.Of(block.blockForce) + " " + fighting.CurrentWeaponIndex + " " + Bits.Of(fighting.counter) + " " + Bits.Of(fighting.sincePunch)
                + " " + Bits.Of(aim.position) + " " + Bits.Of(aim.forward));
            if (!fighting.weapon) return;
            Rigidbody[] held = fighting.weapon.GetComponentsInChildren<Rigidbody>();
            for (int i = 0; i < held.Length; i++)
            {
                Out.WriteLine("weapon" + i + " " + Bits.Of(held[i].position) + " " + Bits.Of(held[i].rotation) + " " + Bits.Of(held[i].velocity) + " "
                    + Bits.Of(held[i].angularVelocity) + " " + Bits.Of(held[i].drag) + " " + Bits.Of(held[i].angularDrag));
            }
        }

        private static float Number(string word) { return float.Parse(word, CultureInfo.InvariantCulture); }

        private static Vector3 Vector(string[] words, int at)
        {
            return new Vector3(Number(words[at]), Number(words[at + 1]), Number(words[at + 2]));
        }

        public void Dispose()
        {
            foreach (ScriptedPad pad in Pads) InputManager.DetachDevice(pad);
            foreach (GameObject thing in _made)
            {
                if (thing != null) UnityEngine.Object.DestroyImmediate(thing);
            }
            Out.Dispose();
        }
    }

    public static class Bits
    {
        public static string Of(float value) { return BitConverter.ToUInt32(BitConverter.GetBytes(value), 0).ToString("x8"); }

        public static string Of(Vector3 value) { return Of(value.x) + " " + Of(value.y) + " " + Of(value.z); }

        public static string Of(Quaternion value)
        {
            return Of(value.x) + " " + Of(value.y) + " " + Of(value.z) + " " + Of(value.w);
        }
    }
}
