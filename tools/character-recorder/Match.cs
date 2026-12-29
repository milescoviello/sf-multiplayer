using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using HarmonyLib;
using InControl;
using UnityEngine;

namespace CharacterRecorder
{
    public class Match : Play
    {
        private const int Seed = 1;
        private const BindingFlags Hidden = BindingFlags.Instance | BindingFlags.NonPublic;
        private static readonly FieldInfo Counter = typeof(GameManager).GetField("randomWeaponCounter", Hidden);
        private static bool _isSmoothed = true;
        private static readonly List<string> Drawn = new List<string>();
        private static readonly Dictionary<WaitForSecondsRealtime, int> Until = new Dictionary<WaitForSecondsRealtime, int>();

        public Match(string file, string output) : base(file, output)
        {
            _isSmoothed = Array.IndexOf(File.ReadAllLines(file), "unsmoothed") < 0;
        }

        public static void Patch(Harmony harmony)
        {
            harmony.Patch(typeof(WaitForSecondsRealtime).GetConstructor(new[] { typeof(float) }), null, Own("CountInFrames"));
            harmony.Patch(typeof(WaitForSecondsRealtime).GetProperty("keepWaiting").GetGetMethod(), Own("KeepWaiting"));
            harmony.Patch(typeof(TimeHandler).GetMethod("Update", Hidden), Own("OnlySetTheTimeScale"));
            foreach (string name in new[] { "AllButOnePlayersDied", "SpawnRandomWeapon" })
            {
                harmony.Patch(typeof(GameManager).GetMethod(name, Hidden), Own("NoteTheDraw"));
            }
        }

        private static HarmonyMethod Own(string name)
        {
            return new HarmonyMethod(typeof(Match).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic));
        }

        private static bool OnlySetTheTimeScale()
        {
            if (!_isSmoothed) Time.timeScale = TimeHandler.pauseTime != 1f ? TimeHandler.pauseTime : TimeHandler.managerTime;
            return _isSmoothed;
        }

        // These waits follow the wall clock, while the recording runs as fast as it can: they last as long as at 60 frames a second.
        private static void CountInFrames(WaitForSecondsRealtime __instance, float time)
        {
            Until[__instance] = Time.frameCount + Mathf.CeilToInt(time * Recorder.FramesPerSecond - 0.01f);
        }

        private static bool KeepWaiting(WaitForSecondsRealtime __instance, ref bool __result)
        {
            __result = Time.frameCount < Until[__instance];
            return false;
        }

        private static void NoteTheDraw(MethodBase __originalMethod)
        {
            string state = JsonUtility.ToJson(UnityEngine.Random.state);
            foreach (string mark in new[] { "{", "}", "\"", "s0:", "s1:", "s2:", "s3:" }) state = state.Replace(mark, "");
            Drawn.Add("draws " + __originalMethod.Name + " " + state.Replace(',', ' '));
        }

        protected override void AddPlayer(string[] words)
        {
            var pad = new ScriptedPad();
            InputManager.AttachDevice(pad);
            Pads.Add(pad);
        }

        protected override void Prepare()
        {
            UnityEngine.Random.InitState(Seed);
            Out.WriteLine("ahead " + Bits.Of((Time.time - Time.fixedTime) / Time.fixedDeltaTime));
            // The game sets this right after it asks Steam for the player's number, which fails without Steam.
            typeof(GameManager).GetField("m_AnalyticsTrigger", BindingFlags.Static | BindingFlags.NonPublic).SetValue(null, AnalytcisTrigger.Instance);
        }

        public override IEnumerator NoteFrames()
        {
            while (Wants)
            {
                yield return null;
                NextFrame();
                yield return new WaitForEndOfFrame();
                NoteTheMatch();
            }
        }

        public override void Step()
        {
            Players.Clear();
            Players.AddRange(ControllerHandler.Instance.players);
            CountTheStep();
        }

        private void NoteTheMatch()
        {
            NoteThePlayers();
            NoteThings();
            foreach (string line in Drawn) Out.WriteLine(line);
            Drawn.Clear();
            GameManager manager = GameManager.Instance;
            var map = BitConverter.ToInt32(manager.lastMapNumber.MapData, 0);
            Out.WriteLine("match " + Bits.Of(TimeHandler.managerTime) + " " + Bits.Of(Time.timeScale)
                + " " + (GameManager.inFight ? 1 : 0) + " " + (GameManager.stillInMenu ? 1 : 0) + " " + map + " " + Bits.Of(manager.matchTime)
                + " " + Bits.Of((float)Counter.GetValue(manager)) + " " + Bits.Of(manager.mapAnimation.transform.position.z)
                + " " + manager.playersAlive.Count);
            foreach (Controller player in ControllerHandler.Instance.players)
            {
                var stats = player.GetComponent<CharacterStats>();
                Out.WriteLine("stats " + player.playerID + " " + stats.wins + " " + stats.kills + " " + stats.deaths + " " + stats.suicides
                    + " " + stats.crownSteals);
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
