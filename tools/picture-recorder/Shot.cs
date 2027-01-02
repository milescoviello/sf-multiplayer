using System.IO;
using UnityEngine;
using UnityEngine.PostProcessing;

namespace PictureRecorder
{
    public static class Shot
    {
        public const int Width = 1920;
        public const int Height = 1080;
        public const int Seed = 1234;
        public const float HalfHeight = 1.78f * 10f * Height / Width;


        public static void Save(string path, Camera view)
        {
            var target = new RenderTexture(Width, Height, 24, RenderTextureFormat.ARGB32);
            view.targetTexture = target;
            view.aspect = (float)Width / Height;
            view.Render();
            view.targetTexture = null;
            File.WriteAllBytes(path, Read(target, TextureFormat.RGB24).EncodeToPNG());
            Object.Destroy(target);
        }

        public static Texture2D Read(RenderTexture from, TextureFormat format)
        {
            RenderTexture before = RenderTexture.active;
            RenderTexture.active = from;
            int width = from ? from.width : Screen.width, height = from ? from.height : Screen.height;
            var pixels = new Texture2D(width, height, format, false, true);
            pixels.ReadPixels(new Rect(0, 0, width, height), 0, 0);
            pixels.Apply();
            RenderTexture.active = before;
            return pixels;
        }
    }
}
