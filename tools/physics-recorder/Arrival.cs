using System;
using System.Collections;
using System.Reflection;
using UnityEngine;

namespace PhysicsRecorder
{
    /// A round starts with a map that was loaded beside the screen, hidden, slid in and held still until the countdown
    /// ends. The game's own scripts do all of it here, from the menu's sliding object to the clock.
    public class Arrival
    {
        private const float HiddenForSeconds = 1.1f;
        private const float WaitsForPlayersForSeconds = 0.5f;
        private const float CountdownSeconds = 1f;
        private const BindingFlags Any =
            BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;

        private static Component _slide;

        private readonly Component _manager;
        private readonly Component _map;

        public static void KeepTheSlide(Transform keeper)
        {
            Component slide = (Component)UnityEngine.Object.FindObjectOfType(Script("Maps"));
            slide.transform.SetParent(keeper, true);
            _slide = slide;
        }

        public Arrival()
        {
            var switchedOff = new GameObject("manager");
            switchedOff.SetActive(false);
            _manager = switchedOff.AddComponent(Script("GameManager"));
            Set(_manager, "mapAnimation", _slide.GetComponent("CodeStateAnimation"));
            new GameObject("clock").AddComponent(Script("TimeHandler"));
            _map = (Component)UnityEngine.Object.FindObjectOfType(Script("MapInfo"));
        }

        public IEnumerator Run()
        {
            yield return null;
            yield return null;
            _map.gameObject.SetActive(false);
            MapObjects.Note("map off");
            yield return new WaitForSecondsRealtime(HiddenForSeconds);
            Set(_slide.GetComponent("CodeStateAnimation"), "state1", false);
            Set(_map, "dontFollowTheSwoosher", false);
            _map.gameObject.SetActive(true);
            MapObjects.Note("map on");
            var travel = (IEnumerator)_manager.GetType().GetMethod("PrepareMapForTravel", Any)
                .Invoke(_manager, new object[] { _map.gameObject, true });
            for (int waits = 0; travel.MoveNext(); )
            {
                if (travel.Current is WaitForSecondsRealtime && ++waits == 2) break;
                yield return travel.Current;
            }
            MapObjects.Note("map free");
            SetClock(0f);
            yield return new WaitForSecondsRealtime(WaitsForPlayersForSeconds);
            yield return new WaitForSecondsRealtime(CountdownSeconds);
            Script("GameManager").GetField("inFight", Any).SetValue(null, true);
            MapObjects.Note("fight");
            SetClock(1f);
        }

        public static void SetClock(float speed)
        {
            Script("TimeHandler").GetField("managerTime", Any).SetValue(null, speed);
        }

        private static Type Script(string name)
        {
            return Type.GetType(name + ", Assembly-CSharp", true);
        }

        private static void Set(Component script, string field, object value)
        {
            script.GetType().GetField(field, Any).SetValue(script, value);
        }
    }
}
