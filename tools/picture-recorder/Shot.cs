using System.IO;
using UnityEngine;
using UnityEngine.PostProcessing;

namespace PictureRecorder
{
    public static class Shot
    {
        public const int Width = 1920;
        public const int Height = 1080;
        public const float HalfHeight = 1.78f * 10f * Height / Width;

        public static void StartNoiseAgain(params PostProcessingBehaviour[] cameras)
        {
            foreach (PostProcessingBehaviour effects in cameras)
            {
                effects.enabled = false;
                effects.enabled = true;
            }
            Random.InitState(1234);
        }

        public static void Save(string path, params Camera[] cameras)
        {
            var target = new RenderTexture(Width, Height, 24, RenderTextureFormat.ARGB32);
            foreach (Camera view in cameras) Render(view, target);
            File.WriteAllBytes(path, Read(target, TextureFormat.RGB24).EncodeToPNG());
            Object.Destroy(target);
        }

        private static void Render(Camera view, RenderTexture target)
        {
            view.targetTexture = target;
            view.aspect = (float)Width / Height;
            view.Render();
            view.targetTexture = null;
        }

        public static Texture2D Read(RenderTexture from, TextureFormat format)
        {
            RenderTexture before = RenderTexture.active;
            RenderTexture.active = from;
            var pixels = new Texture2D(from.width, from.height, format, false, true);
            pixels.ReadPixels(new Rect(0, 0, from.width, from.height), 0, 0);
            pixels.Apply();
            RenderTexture.active = before;
            return pixels;
        }
    }
}
