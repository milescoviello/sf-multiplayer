using System.Collections.Generic;
using System.IO;
using System.Reflection;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PhysicsRecorder
{
    public class MapObjects
    {
        private static readonly List<string> SinceTheLastStep = new List<string>();

        private static readonly string[][] DrawnNumbers =
        {
            new[] { "CodeAnimation", "duration" },
            new[] { "RandomValue", "value" },
        };

        private readonly StreamWriter _out;
        private readonly List<Transform> _things = new List<Transform>();
        private readonly List<string> _states = new List<string>();
        private readonly HashSet<GameObject> _roots = new HashSet<GameObject>();

        public MapObjects(StreamWriter output)
        {
            _out = output;
            SinceTheLastStep.Clear();
            AddNewRoots();
        }

        public static void Note(string happened) { SinceTheLastStep.Add(happened); }

        public static void NoteFrame()
        {
            float sinceTheStep = (Time.time - Time.fixedTime) / Time.fixedDeltaTime;
            Note("frame " + Bits.Of(Time.deltaTime) + " " + Bits.Of(Time.unscaledDeltaTime) + " " + Bits.Of(sinceTheStep));
        }

        private void AddNewRoots()
        {
            foreach (GameObject root in SceneManager.GetActiveScene().GetRootGameObjects())
            {
                if (!_roots.Add(root)) continue;
                foreach (Transform thing in root.GetComponentsInChildren<Transform>(true)) Add(thing);
            }
        }

        private void Add(Transform thing)
        {
            int index = _things.Count, above = thing.parent == null ? -1 : _things.IndexOf(thing.parent);
            _out.WriteLine("object " + index + " " + above + " " + thing.name.Replace(' ', '_'));
            _things.Add(thing);
            _states.Add("");
            foreach (string[] drawn in DrawnNumbers)
            {
                Component script = thing.GetComponent(drawn[0]);
                if (script == null) continue;
                FieldInfo field = script.GetType().GetField(drawn[1]);
                _out.WriteLine("drawn " + index + " " + drawn[0] + " " + Bits.Of((float)field.GetValue(script)));
            }
        }

        public void Write()
        {
            foreach (string happened in SinceTheLastStep) _out.WriteLine(happened);
            SinceTheLastStep.Clear();
            AddNewRoots();
            for (int i = 0; i < _things.Count; i++)
            {
                string state = StateOf(_things[i]);
                if (state == _states[i]) continue;
                _states[i] = state;
                _out.WriteLine("o " + i + " " + state);
            }
        }

        private static string StateOf(Transform thing)
        {
            if (thing == null) return "gone";
            string places = Bits.Of(thing.localPosition) + " " + Bits.Of(thing.localRotation) + " " + Bits.Of(thing.localScale);
            return (thing.gameObject.activeSelf ? "on " : "off ") + places;
        }
    }
}
