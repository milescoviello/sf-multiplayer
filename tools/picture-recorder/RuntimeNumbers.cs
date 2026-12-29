using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PictureRecorder
{
    public static class RuntimeNumbers
    {
        // The engine draws objects at equal depth in the order of numbers it hands out while it runs, so they differ
        // from run to run. Objects get theirs in the order of the level's file.
        public static void Write(string path, Scene level)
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
            using (var numbers = new StreamWriter(path))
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
    }
}
