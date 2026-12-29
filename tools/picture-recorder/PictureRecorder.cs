using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using BepInEx;
using HarmonyLib;
using UnityEngine;
using UnityEngine.PostProcessing;
using UnityEngine.SceneManagement;

namespace PictureRecorder
{
    [BepInPlugin("sf-multiplayer.picture-recorder", "PictureRecorder", "1.0.0")]
    public class Recorder : BaseUnityPlugin
    {
        private const int Width = 1920;
        private const int Height = 1080;
        private const float WidestAspect = 1.78f;
        private const float HalfHeight = 10f;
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
            StartCoroutine(RecordAll(Array.ConvertAll(maps.Split(','), int.Parse)));
        }

        private IEnumerator RecordAll(int[] maps)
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
            SceneManager.sceneLoaded += Freeze;
            foreach (int map in maps)
            {
                yield return SceneManager.LoadSceneAsync(map, LoadSceneMode.Additive);
                WriteNumbers(map, SceneManager.GetSceneByBuildIndex(map));
                effects.enabled = false;
                Shoot(map + "-plain.png", shown);
                StartNoiseAgain(effects);
                // The first picture after a level loads ends in other last bits on two levels. In play the effects run in
                // every frame, so a later one counts.
                Shoot(map + "-final.png", shown);
                StartNoiseAgain(effects);
                Shoot(map + "-final.png", shown);
                StartNoiseAgain(effects, menu.GetComponent<PostProcessingBehaviour>());
                Shoot(map + "-screen.png", shown, menu);
                if (map == maps[0])
                {
                    SaveGrading(effects, "grading.rgba16f");
                    SaveGrading(menu.GetComponent<PostProcessingBehaviour>(), "menu-grading.rgba16f");
                }
                yield return SceneManager.UnloadSceneAsync(map);
            }
            File.WriteAllText(Path.Combine(folder, "done"), "");
            Application.Quit();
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
            foreach (GameObject root in level.GetRootGameObjects())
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
                    if (script is MapInfo) script.transform.position = Vector3.zero;
                }
                foreach (BackGround background in root.GetComponentsInChildren<BackGround>(true))
                {
                    background.transform.position = Vector3.right * BackgroundDepth;
                }
            }
        }

        // The engine draws objects at equal depth in the order of numbers it hands out while it runs, so they differ
        // from run to run. Objects get theirs in the order of the level's file.
        private void WriteNumbers(int map, Scene level)
        {
            var renderers = new List<Renderer>();
            foreach (GameObject root in level.GetRootGameObjects())
            {
                foreach (Renderer part in root.GetComponentsInChildren<Renderer>(true))
                {
                    bool isFromTheFile = part.GetInstanceID() > 0;
                    if (isFromTheFile && (part is MeshRenderer || part is SpriteRenderer)) renderers.Add(part);
                }
            }
            renderers.Sort((a, b) => a.GetInstanceID().CompareTo(b.GetInstanceID()));
            using (var numbers = new StreamWriter(Path.Combine(folder, map + "-numbers.tsv")))
            {
                foreach (Renderer part in renderers)
                {
                    var sprite = part as SpriteRenderer;
                    MeshFilter filter = part.GetComponent<MeshFilter>();
                    Mesh mesh = filter == null ? null : filter.sharedMesh;
                    string materials = string.Join(",", Array.ConvertAll(part.sharedMaterials,
                        material => material == null ? "-" : material.shader.GetInstanceID() + " " + material.GetInstanceID()));
                    numbers.WriteLine(string.Join("\t", new[]
                    {
                        part.name, materials,
                        mesh == null ? "-" : Marshal.ReadInt32(EngineObject(mesh), MeshNumber).ToString(),
                        sprite == null || sprite.sprite == null ? "-\t-" : TextureNumber(sprite)
                    }));
                }
            }
        }

        private const int MeshNumber = 0x174;
        private const int RendererProperties = 0x108;
        private const int PropertyValues = 0x68;
        private const int PropertyHash = 0x88;

        private static IntPtr EngineObject(UnityEngine.Object of)
        {
            const BindingFlags hidden = BindingFlags.NonPublic | BindingFlags.Instance;
            return (IntPtr)typeof(UnityEngine.Object).GetField("m_CachedPtr", hidden).GetValue(of);
        }

        private static string TextureNumber(Renderer of)
        {
            IntPtr sheet = Marshal.ReadIntPtr(EngineObject(of), RendererProperties);
            if (sheet == IntPtr.Zero) return "-\t-";
            int number = Marshal.ReadInt32(Marshal.ReadIntPtr(sheet, PropertyValues));
            return number + "\t" + (uint)Marshal.ReadInt32(sheet, PropertyHash);
        }

        private static void StartNoiseAgain(params PostProcessingBehaviour[] cameras)
        {
            foreach (PostProcessingBehaviour effects in cameras)
            {
                effects.enabled = false;
                effects.enabled = true;
            }
            UnityEngine.Random.InitState(1234);
        }

        private void Shoot(string name, Camera view, Camera menu = null)
        {
            var target = new RenderTexture(Width, Height, 24, RenderTextureFormat.ARGB32);
            view.orthographicSize = WidestAspect * HalfHeight * Height / Width;
            view.transform.position = new Vector3(view.transform.position.x, 0f, 0f);
            Render(view, target);
            if (menu != null) Render(menu, target);
            File.WriteAllBytes(Path.Combine(folder, name), Read(target, TextureFormat.RGB24).EncodeToPNG());
            Destroy(target);
        }

        private static void Render(Camera view, RenderTexture target)
        {
            view.targetTexture = target;
            view.aspect = (float)Width / Height;
            view.Render();
            view.targetTexture = null;
        }

        private void SaveGrading(PostProcessingBehaviour effects, string name)
        {
            RenderTexture table = effects.profile.colorGrading.bakedLut;
            Texture2D pixels = Read(table, TextureFormat.RGBAHalf);
            File.WriteAllBytes(Path.Combine(folder, name), pixels.GetRawTextureData());
        }

        private static Texture2D Read(RenderTexture from, TextureFormat format)
        {
            RenderTexture before = RenderTexture.active;
            RenderTexture.active = from;
            var pixels = new Texture2D(from.width, from.height, format, false, true);
            pixels.ReadPixels(new Rect(0, 0, from.width, from.height), 0, 0);
            pixels.Apply();
            RenderTexture.active = before;
            return pixels;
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
            view.aspect = (float)Width / Height;
            view.orthographicSize = WidestAspect * HalfHeight * Height / Width;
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
