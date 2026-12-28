using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using HarmonyLib;
using UnityEngine;

namespace CharacterRecorder
{
    public static class Forces
    {
        private static readonly string[] Watched =
        {
            "AddForce", "AddTorque", "AddRelativeTorque", "AddForceAtPosition", "AddExplosionForce", "set_velocity", "set_angularVelocity",
            "MovePosition", "MoveRotation", "set_position", "set_rotation",
        };

        private static StreamWriter _out;

        public static void NoteIn(StreamWriter output)
        {
            _out = output;
            var harmony = new Harmony("sf-multiplayer.character-recorder.forces");
            var note = new HarmonyMethod(typeof(Forces).GetMethod("Note", BindingFlags.Static | BindingFlags.NonPublic));
            foreach (MethodInfo method in typeof(Rigidbody).GetMethods(BindingFlags.Instance | BindingFlags.Public | BindingFlags.DeclaredOnly))
            {
                ParameterInfo[] given = method.GetParameters();
                bool direct = given.Length > 0 && given[0].ParameterType != typeof(float) || method.Name == "AddExplosionForce" && given.Length == 5;
                if (Array.IndexOf(Watched, method.Name) >= 0 && direct) harmony.Patch(method, note);
            }
        }

        private static void Note(Rigidbody __instance, object[] __args, MethodBase __originalMethod)
        {
            var owner = __instance.transform.root.GetComponent<Controller>();
            string player = owner ? owner.playerID.ToString() : "-";
            var words = new List<string> { "force", player, __instance.name.Replace(' ', '_'), __originalMethod.Name };
            foreach (object given in __args)
            {
                if (given is Vector3) words.Add(Bits.Of((Vector3)given));
                else if (given is Quaternion) words.Add(Bits.Of((Quaternion)given));
                else if (given is float) words.Add(Bits.Of((float)given));
                else words.Add(given.ToString());
            }
            words.Add(Script());
            _out.WriteLine(string.Join(" ", words.ToArray()));
        }

        private static string Script()
        {
            foreach (StackFrame frame in new StackTrace(false).GetFrames())
            {
                Type owner = frame.GetMethod() == null ? null : frame.GetMethod().DeclaringType;
                if (owner != null && owner.Assembly == typeof(Controller).Assembly) return owner.Name + "." + frame.GetMethod().Name;
            }
            return "engine";
        }
    }
}
