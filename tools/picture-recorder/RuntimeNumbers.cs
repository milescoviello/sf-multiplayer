using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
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
            Note(level);
            File.WriteAllLines(path, Known[level].Values.ToArray());
        }

        // The place of an object in the engine's list changes whenever something before it goes.
        public static void WritePlaces(string path, Scene level)
        {
            Note(level);
            File.WriteAllLines(path, Known[level].Values.Select(line => line.Substring(line.LastIndexOf('\t') + 1)).ToArray());
        }

        private static readonly Dictionary<Scene, SortedDictionary<int, string>> Known =
            new Dictionary<Scene, SortedDictionary<int, string>>();

        // What a fight destroys keeps its line, so that the lines still fit the level's file.
        public static void Note(Scene level)
        {
            SortedDictionary<int, string> known;
            if (!Known.TryGetValue(level, out known)) Known[level] = known = new SortedDictionary<int, string>();
            foreach (GameObject root in level.GetRootGameObjects())
            {
                foreach (Renderer part in root.GetComponentsInChildren<Renderer>(true))
                {
                    bool isFromTheFile = part.GetInstanceID() > 0;
                    if (isFromTheFile && (part is MeshRenderer || part is SpriteRenderer)) known[part.GetInstanceID()] = NumbersOf(part);
                }
            }
        }

        private static string NumbersOf(Renderer part)
        {
            var sprite = part as SpriteRenderer;
            MeshFilter filter = part.GetComponent<MeshFilter>();
            Mesh mesh = filter == null ? null : filter.sharedMesh;
            string materials = string.Join(",", Array.ConvertAll(part.sharedMaterials,
                material => material == null ? "-" : material.shader.GetInstanceID() + " " + material.GetInstanceID()));
            return string.Join("\t", new[]
            {
                part.name, materials,
                mesh == null ? "-" : Marshal.ReadInt32(EngineObject(mesh), MeshNumber).ToString(),
                sprite == null || sprite.sprite == null ? "-\t-" : TextureNumber(sprite),
                Place(part).ToString()
            });
        }

        public static int Place(Renderer part)
        {
            return Marshal.ReadInt32(EngineObject(part), PlaceInTheList);
        }

        private const int MeshNumber = 0x174;
        private const int RendererProperties = 0x108;
        private const int PlaceInTheList = 0x168;
        private const int PropertyValues = 0x68;
        private const int PropertyHash = 0x88;

        public static IntPtr EngineObject(UnityEngine.Object of)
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
