using System;
using UnityEngine;

namespace PhysicsRecorder
{
    /// Scripts of a map stop halfway when the menu's camera shake or platform sound is missing.
    public static class StandIns
    {
        public static void Make()
        {
            var things = new GameObject("stand-ins");
            UnityEngine.Object.DontDestroyOnLoad(things);
            things.AddComponent<Rigidbody>().isKinematic = true;
            things.AddComponent<AudioSource>();
            foreach (string script in new[] { "ScreenshakeHandler", "GhostPlatformSound" })
            {
                things.AddComponent(Type.GetType(script + ", Assembly-CSharp", true));
            }
        }
    }
}
