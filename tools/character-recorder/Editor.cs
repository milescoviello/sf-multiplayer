using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using HarmonyLib;
using LevelEditor;
using PictureRecorder;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.SceneManagement;
using UnityEngine.UI;
using Random = UnityEngine.Random;

namespace CharacterRecorder
{
    public class Editor : Play
    {
        private const int Seed = 1;
        private static readonly string[] Inputs = { "mouse", "wheel", "press", "release", "type" };
        private static readonly Dictionary<string, KeyCode[]> Buttons = new Dictionary<string, KeyCode[]>
        {
            { "Horizontal", new[] { KeyCode.LeftArrow, KeyCode.A, KeyCode.RightArrow, KeyCode.D } },
            { "Vertical", new[] { KeyCode.DownArrow, KeyCode.S, KeyCode.UpArrow, KeyCode.W } },
            { "Submit", new[] { KeyCode.Return, KeyCode.KeypadEnter, KeyCode.Space } },
            { "Cancel", new[] { KeyCode.Escape } },
        };
        private static Editor _current;

        private readonly ILookup<string, string[]> _inputs;
        private readonly HashSet<int> _pictures;
        private readonly string _output;
        private readonly int[] _size;
        private int _opened;

        public Editor(string file, string output) : base(file, output)
        {
            _current = this;
            _output = Path.ChangeExtension(output, null);
            string[][] lines = File.ReadAllLines(file).Select(line => line.Split(' ')).ToArray();
            _inputs = lines.Where(words => Inputs.Contains(words[0])).ToLookup(words => words[0]);
            _size = lines.Where(words => words[0] == "size").Select(words => words.Skip(1).Select(int.Parse).ToArray())
                .DefaultIfEmpty(new[] { Shot.Width, Shot.Height }).Last();
            _pictures = new HashSet<int>(lines.Where(words => words[0] == "pictures").SelectMany(words => words.Skip(1)).Select(int.Parse));
        }

        private int Now { get { return Time.frameCount - _opened; } }

        protected override void Prepare()
        {
            TakeOverTheInputs(new Harmony("sf-multiplayer.editor-recorder"));
            AccessTools.Field(typeof(EditorLoadSave), "m_SavePath").SetValue(null, Recorder.Levels + "/");
            Screen.SetResolution(_size[0], _size[1], false);
            Random.InitState(Seed);
            Out.WriteLine(Match.TheClock());
            _opened = Time.frameCount;
            Recorder.FramesSoFar = () => Now;
            SceneManager.LoadScene("LevelEditor");
        }

        private static void TakeOverTheInputs(Harmony harmony)
        {
            harmony.Patch(typeof(Input).GetProperty("mousePosition").GetGetMethod(), Own("MousePosition"));
            harmony.Patch(typeof(Input).GetMethod("GetAxis"), Own("GetAxis"));
            harmony.Patch(typeof(Input).GetMethod("GetAxisRaw"), Own("GetAxisRaw"));
            harmony.Patch(typeof(Input).GetMethod("GetButtonDown"), Own("GetButtonDown"));
            harmony.Patch(typeof(Input).GetProperty("mouseScrollDelta").GetGetMethod(), Own("MouseScrollDelta"));
            harmony.Patch(typeof(Input).GetMethod("GetMouseButton"), Own("GetMouseButton"));
            harmony.Patch(typeof(Input).GetMethod("GetMouseButtonDown"), Own("GetMouseButtonDown"));
            harmony.Patch(typeof(Input).GetMethod("GetMouseButtonUp"), Own("GetMouseButtonUp"));
            harmony.Patch(typeof(Input).GetMethod("GetKey", new[] { typeof(KeyCode) }), Own("GetKey"));
            harmony.Patch(typeof(Input).GetMethod("GetKeyDown", new[] { typeof(KeyCode) }), Own("GetKeyDown"));
            harmony.Patch(typeof(EventSystem).GetProperty("isFocused").GetGetMethod(), null, Own("StayFocused"));
            harmony.Patch(typeof(Display).GetMethod("RelativeMouseAt"), Own("RelativeMouseAt"));
        }

        private static HarmonyMethod Own(string name)
        {
            return new HarmonyMethod(typeof(Editor).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic));
        }

        private static IEnumerable<string[]> At(string kind, int frame)
        {
            return _current._inputs[kind].Where(words => int.Parse(words[1]) == frame);
        }

        private static bool MousePosition(ref Vector3 __result)
        {
            string[] place = _current._inputs["mouse"].LastOrDefault(words => int.Parse(words[1]) <= _current.Now);
            __result = place == null ? Vector3.zero : new Vector3(float.Parse(place[2]), float.Parse(place[3]), 0f);
            return false;
        }

        private static bool GetAxis(string axisName, ref float __result)
        {
            __result = axisName == "Mouse ScrollWheel" ? At("wheel", _current.Now).Sum(words => float.Parse(words[2])) : 0f;
            return false;
        }

        private static bool GetAxisRaw(string axisName, ref float __result)
        {
            KeyCode[] keys;
            if (!Buttons.TryGetValue(axisName, out keys)) return true;
            __result = (IsHeld(keys[2]) || IsHeld(keys[3]) ? 1f : 0f) - (IsHeld(keys[0]) || IsHeld(keys[1]) ? 1f : 0f);
            return false;
        }

        private static bool GetButtonDown(string buttonName, ref bool __result)
        {
            KeyCode[] keys;
            if (!Buttons.TryGetValue(buttonName, out keys)) return true;
            __result = keys.Any(key => Turned("press", key));
            return false;
        }

        private static bool MouseScrollDelta(ref Vector2 __result)
        {
            const float TurnsInTheAxis = 10f;
            __result = new Vector2(0f, At("wheel", _current.Now).Sum(words => float.Parse(words[2])) * TurnsInTheAxis);
            return false;
        }

        private static bool Turned(string kind, KeyCode key)
        {
            return At(kind, _current.Now).Any(words => words[2] == key.ToString());
        }

        private static bool IsHeld(KeyCode key)
        {
            int[] last = new[] { "press", "release" }.Select(kind => _current._inputs[kind]
                .Where(words => words[2] == key.ToString()).Select(words => int.Parse(words[1]))
                .Where(frame => frame <= _current.Now).DefaultIfEmpty(-1).Max()).ToArray();
            return last[0] > last[1];
        }

        private static bool GetMouseButton(int button, ref bool __result)
        {
            __result = IsHeld(KeyCode.Mouse0 + button);
            return false;
        }

        private static bool GetMouseButtonDown(int button, ref bool __result)
        {
            __result = Turned("press", KeyCode.Mouse0 + button);
            return false;
        }

        private static bool GetMouseButtonUp(int button, ref bool __result)
        {
            __result = Turned("release", KeyCode.Mouse0 + button);
            return false;
        }

        private static bool GetKey(KeyCode key, ref bool __result)
        {
            __result = IsHeld(key);
            return false;
        }

        private static bool GetKeyDown(KeyCode key, ref bool __result)
        {
            __result = Turned("press", key);
            return false;
        }

        // EventSystem.isFocused is true while the window does not have the focus.
        private static void StayFocused(ref bool __result)
        {
            __result = false;
        }

        // Windows answers with the real mouse. Without an answer the interface takes the place that it was asked for.
        private static bool RelativeMouseAt(ref Vector3 __result)
        {
            __result = Vector3.zero;
            return false;
        }

        public override System.Collections.IEnumerator NoteFrames()
        {
            while (Wants)
            {
                yield return null;
                if (!Wants) break;
                NextFrame();
                Out.WriteLine(Match.TheUnscaledTime());
                foreach (string[] words in At("type", Now)) Type(words[2]);
                bool isWanted = _pictures.Contains(Now);
                if (isWanted) NoteTheScene();
                yield return new WaitForEndOfFrame();
                if (!Wants) break;
                Out.WriteLine("random " + Match.Generator());
                if (isWanted) File.WriteAllBytes(_output + "-" + Now + ".png", Shot.Read(null, TextureFormat.RGB24).EncodeToPNG());
            }
        }

        private static void Type(string text)
        {
            EventSystem.current.currentSelectedGameObject.GetComponent<TMP_InputField>().text += text;
        }

        public override void Step()
        {
            CountTheStep();
        }

        private void NoteTheScene()
        {
            using (var things = new StreamWriter(_output + "-" + Now + ".tsv"))
            {
                foreach (GameObject root in SceneManager.GetActiveScene().GetRootGameObjects()) Note(root.transform, root.name, things);
            }
            foreach (Camera view in Camera.allCameras)
            {
                Out.WriteLine("camera " + view.name.Replace(' ', '_') + " " + Bits.Of(view.orthographicSize) + " " + Bits.Of(view.aspect)
                    + " " + Bits.Of(new Vector3(view.pixelRect.x, view.pixelRect.width, view.pixelRect.height)) + " " + Bits.Of(view.transform.position));
            }
        }

        private static void Note(Transform part, string path, StreamWriter things)
        {
            var graphic = part.GetComponent<Graphic>();
            var text = part.GetComponent<TMP_Text>();
            things.WriteLine(path + "\t" + (part.gameObject.activeSelf ? 1 : 0) + "\t" + Bits.Of(part.position) + "\t" + Bits.Of(part.rotation)
                + "\t" + Bits.Of(part.lossyScale) + "\t" + (graphic ? graphic.canvasRenderer.GetColor() * graphic.color : Color.clear)
                + "\t" + (text ? text.text : "").Replace('\n', ' '));
            for (int i = 0; i < part.childCount; i++)
            {
                Transform child = part.GetChild(i);
                Note(child, path + "/" + i + " " + child.name, things);
            }
        }
    }
}
