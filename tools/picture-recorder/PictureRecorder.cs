using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using BepInEx;
using HarmonyLib;
using LevelEditor;
using UnityEngine;
using UnityEngine.PostProcessing;
using UnityEngine.SceneManagement;

namespace PictureRecorder
{
    [BepInPlugin("sf-multiplayer.picture-recorder", "PictureRecorder", "1.0.0")]
    public class Recorder : BaseUnityPlugin
    {
        private const float BackgroundDepth = 15f;

        private string folder;
        private StreamWriter facts;

        private void Start()
        {
            string maps = Environment.GetEnvironmentVariable("SF_PICTURE_MAPS");
            folder = Environment.GetEnvironmentVariable("SF_PICTURE_OUT");
            if (string.IsNullOrEmpty(maps) || string.IsNullOrEmpty(folder)) return;
            DontDestroyOnLoad(gameObject);
            facts = new StreamWriter(Path.Combine(folder, "facts.txt")) { AutoFlush = true };
            StartCoroutine(RecordAll(maps.Split(',')));
        }

        private IEnumerator RecordAll(string[] maps)
        {
            for (int i = 0; i < 120; i++) yield return null;
            var view = FindObjectOfType<FollowTransform>().transform.root.gameObject.scene;
            Camera shown = null;
            foreach (GameObject root in view.GetRootGameObjects())
            {
                if (root.name == "RigidCam") shown = root.GetComponentInChildren<Camera>();
                foreach (Canvas canvas in root.GetComponentsInChildren<Canvas>(true)) canvas.enabled = false;
                foreach (Renderer part in root.GetComponentsInChildren<Renderer>(true)) part.enabled = false;
            }
            var effects = shown.GetComponent<PostProcessingBehaviour>();
            Camera menu = GameManager.Instance.transform.Find("Camera_Pause").GetComponent<Camera>();
            WriteFacts(shown, effects);
            WriteGradingFacts("main", effects);
            WriteGradingFacts("menu", menu.GetComponent<PostProcessingBehaviour>());
            HoldBack(typeof(DestructionGroup));
            HoldBack(typeof(RandomScale));
            // A physics step writes the places of the bodies back with other last bits.
            Time.timeScale = 0f;
            Camera.onPreCull += view =>
            {
                if (view != shown) return;
                view.orthographicSize = Shot.HalfHeight;
                view.transform.position = new Vector3(view.transform.position.x, 0f, 0f);
            };
            Screen.SetResolution(Shot.Width, Shot.Height, false);
            for (int i = 0; i < 10; i++) yield return null;
            SceneManager.sceneLoaded += Freeze;
            foreach (string map in maps)
            {
                int level;
                bool isALevel = int.TryParse(map, out level);
                string name = isALevel ? map : Path.GetFileName(map);
                GameObject built = null;
                if (isALevel)
                {
                    yield return SceneManager.LoadSceneAsync(level, LoadSceneMode.Additive);
                    RuntimeNumbers.Write(Path.Combine(folder, name + "-numbers.tsv"), SceneManager.GetSceneByBuildIndex(level));
                }
                else
                {
                    built = Build(map);
                    RuntimeNumbers.Write(Path.Combine(folder, name + "-numbers.tsv"), built);
                }
                effects.enabled = false;
                Shot.Save(Path.Combine(folder, name + "-plain.png"), shown);
                effects.enabled = true;
                // The first picture after a level loads ends in other last bits on two levels. In play the effects run in
                // every frame, so a later one counts.
                yield return null;
                var exposure = new Exposure(Shot.Seed, false, shown, menu);
                yield return new WaitForEndOfFrame();
                exposure.Save(Path.Combine(folder, name + "-screen.png"));
                if (map == maps[0])
                {
                    SaveGrading(effects, "grading.rgba16f");
                    SaveGrading(menu.GetComponent<PostProcessingBehaviour>(), "menu-grading.rgba16f");
                }
                if (built) Destroy(built);
                yield return isALevel ? SceneManager.UnloadSceneAsync(level) : null;
            }
            File.WriteAllText(Path.Combine(folder, "done"), "");
            Application.Quit();
        }

        private static GameObject Build(string savedMap)
        {
            WorkshopLevelManager.SetNewLoadedLevel(new WorkshopMapsLoader().GetWorkshopMapOnDisk(savedMap), new MapWrapper());
            WorkshopLevelManager.InitCurrentLoadedLevel();
            GameObject built = GameObject.Find("Map_Custom Hej");
            Freeze(built);
            return built;
        }

        // These two change places and sizes while the level loads, before anything can freeze it.
        private static void HoldBack(Type script)
        {
            var never = new HarmonyMethod(typeof(Recorder).GetMethod("Never", BindingFlags.NonPublic | BindingFlags.Static));
            new Harmony("sf-multiplayer.picture-recorder").Patch(AccessTools.Method(script, "Awake"), never);
        }

        private static bool Never() { return false; }

        // Runs before any script of the level starts, so the picture shows the level as it is stored.
        private static void Freeze(Scene level, LoadSceneMode mode)
        {
            foreach (GameObject root in level.GetRootGameObjects()) Freeze(root);
        }

        private static void Freeze(GameObject root)
        {
            // Particles are random even in the first frame. Their renderers stay on: the engine fills the place of one
            // that is turned off with the last renderer, which changes what lies on top at equal depth.
            foreach (ParticleSystem particles in root.GetComponentsInChildren<ParticleSystem>(true))
            {
                ParticleSystem.EmissionModule emission = particles.emission;
                emission.enabled = false;
                particles.Stop(false, ParticleSystemStopBehavior.StopEmittingAndClear);
            }
            foreach (Animator animator in root.GetComponentsInChildren<Animator>(true)) animator.enabled = false;
            foreach (Animation animation in root.GetComponentsInChildren<Animation>(true)) animation.enabled = false;
            foreach (Rigidbody body in root.GetComponentsInChildren<Rigidbody>(true)) body.isKinematic = true;
            foreach (MonoBehaviour script in root.GetComponentsInChildren<MonoBehaviour>(true))
            {
                if (script == null) continue;
                script.enabled = false;
                script.StopAllCoroutines();
                if (script is MapInfo) script.transform.position = Vector3.zero;
            }
            foreach (BackGround background in root.GetComponentsInChildren<BackGround>(true))
            {
                background.transform.position = Vector3.right * BackgroundDepth;
            }
        }

        private void SaveGrading(PostProcessingBehaviour effects, string name)
        {
            RenderTexture table = effects.profile.colorGrading.bakedLut;
            Texture2D pixels = Shot.Read(table, TextureFormat.RGBAHalf);
            File.WriteAllBytes(Path.Combine(folder, name), pixels.GetRawTextureData());
        }

        private void WriteFacts(Camera view, PostProcessingBehaviour effects)
        {
            Fact("device", SystemInfo.graphicsDeviceVersion);
            Fact("color space", QualitySettings.activeColorSpace);
            Fact("quality", QualitySettings.names[QualitySettings.GetQualityLevel()]);
            Fact("shader detail", Graphics.activeTier);
            Fact("texture filtering", QualitySettings.anisotropicFiltering);
            Fact("camera hdr", view.allowHDR);
            Fact("camera at", view.transform.position.ToString("R"));
            Fact("camera size", view.orthographicSize);
            view.aspect = (float)Shot.Width / Shot.Height;
            view.orthographicSize = Shot.HalfHeight;
            for (int cell = 0; cell < 16; cell++) Fact("camera from world " + cell, view.worldToCameraMatrix[cell]);
            Matrix4x4 clip = GL.GetGPUProjectionMatrix(view.projectionMatrix, true);
            for (int cell = 0; cell < 16; cell++) Fact("clip from camera " + cell, clip[cell]);
            Fact("camera background", view.backgroundColor.ToString("R"));
            Fact("rendering path", view.actualRenderingPath);
            Fact("profile", effects.profile.name);
            Fact("bloom threshold", effects.profile.bloom.settings.bloom.thresholdLinear);
            Fact("ambient mode", RenderSettings.ambientMode);
            Fact("ambient intensity", RenderSettings.ambientIntensity);
            Fact("reflection intensity", RenderSettings.reflectionIntensity);
            Fact("reflection mode", RenderSettings.defaultReflectionMode);
            for (int color = 0; color < 3; color++)
            {
                for (int part = 0; part < 9; part++) Fact("ambient " + color + " " + part, RenderSettings.ambientProbe[color, part]);
            }
        }

        private void WriteGradingFacts(string camera, PostProcessingBehaviour effects)
        {
            const BindingFlags hidden = BindingFlags.NonPublic | BindingFlags.Instance;
            var component = typeof(PostProcessingBehaviour).GetField("m_ColorGrading", hidden).GetValue(effects);
            var balance = typeof(ColorGradingComponent).GetMethod("CalculateColorBalance", hidden);
            var settings = effects.profile.colorGrading.settings;
            var basic = settings.basic;
            var wheels = settings.colorWheels;
            Fact(camera + " balance", (Vector3)balance.Invoke(component, new object[] { basic.temperature, basic.tint }));
            Fact(camera + " lift", ColorGradingComponent.GetLiftValue(wheels.linear.lift));
            Fact(camera + " inverse gamma", ColorGradingComponent.GetGammaValue(wheels.linear.gamma));
            Fact(camera + " gain", ColorGradingComponent.GetGainValue(wheels.linear.gain));
            Fact(camera + " slope", ColorGradingComponent.GetSlopeValue(wheels.log.slope));
            Fact(camera + " power", ColorGradingComponent.GetPowerValue(wheels.log.power));
            Fact(camera + " offset", ColorGradingComponent.GetOffsetValue(wheels.log.offset));
        }

        private void Fact(string name, Vector3 value)
        {
            for (int axis = 0; axis < 3; axis++) Fact(name + " " + axis, value[axis]);
        }

        private void Fact(string name, object value)
        {
            string text = value is float number ? number.ToString("R", CultureInfo.InvariantCulture) : value.ToString();
            facts.WriteLine(name + ": " + text);
        }
    }
}
