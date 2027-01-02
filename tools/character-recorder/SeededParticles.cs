using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace CharacterRecorder
{
    // The engine draws a new seed whenever particles begin to play. What is made from a prefab has the seed of the prefab.
    internal static class SeededParticles
    {
        private const uint Seed = 1;

        public static void Begin()
        {
            Give(Resources.FindObjectsOfTypeAll<ParticleSystem>());
            SceneManager.sceneLoaded += (scene, mode) => Give(scene.GetRootGameObjects().SelectMany(root => root.GetComponentsInChildren<ParticleSystem>(true)));
        }

        private static void Give(IEnumerable<ParticleSystem> all)
        {
            foreach (ParticleSystem particles in all)
            {
                bool isPlaying = particles.isPlaying;
                if (isPlaying) particles.Stop(false, ParticleSystemStopBehavior.StopEmittingAndClear);
                particles.useAutoRandomSeed = false;
                particles.randomSeed = Seed;
                if (isPlaying) particles.Play(false);
            }
        }
    }
}
