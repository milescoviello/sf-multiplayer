using System;
using System.Collections;
using System.Globalization;
using System.IO;
using BepInEx;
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
            WriteFacts(shown, effects);
            SceneManager.sceneLoaded += Freeze;
            foreach (int map in maps)
            {
                yield return SceneManager.LoadSceneAsync(map, LoadSceneMode.Additive);
                effects.enabled = false;
                Shoot(shown, map + "-plain.png");
                effects.enabled = true;
                UnityEngine.Random.InitState(1234);
                Shoot(shown, map + "-final.png");
                if (map == maps[0]) SaveGrading(effects);
                yield return SceneManager.UnloadSceneAsync(map);
            }
            File.WriteAllText(Path.Combine(folder, "done"), "");
            Application.Quit();
        }

        // Runs before any script of the level starts, so the picture shows the level as it is stored.
        private static void Freeze(Scene level, LoadSceneMode mode)
        {
            foreach (GameObject root in level.GetRootGameObjects())
            {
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

        private void Shoot(Camera view, string name)
        {
            var target = new RenderTexture(Width, Height, 24, RenderTextureFormat.ARGB32);
            view.targetTexture = target;
            view.aspect = (float)Width / Height;
            view.orthographicSize = WidestAspect * HalfHeight / view.aspect;
            view.transform.position = new Vector3(view.transform.position.x, 0f, 0f);
            view.Render();
            File.WriteAllBytes(Path.Combine(folder, name), Read(target, TextureFormat.RGB24).EncodeToPNG());
            view.targetTexture = null;
            Destroy(target);
        }

        private void SaveGrading(PostProcessingBehaviour effects)
        {
            RenderTexture table = effects.profile.colorGrading.bakedLut;
            Texture2D pixels = Read(table, TextureFormat.RGBAHalf);
            File.WriteAllBytes(Path.Combine(folder, "grading.rgba16f"), pixels.GetRawTextureData());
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

        private void Fact(string name, object value)
        {
            string text = value is float number ? number.ToString("R", CultureInfo.InvariantCulture) : value.ToString();
            facts.WriteLine(name + ": " + text);
        }
    }
}
