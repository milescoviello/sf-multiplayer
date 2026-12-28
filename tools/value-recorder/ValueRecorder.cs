using System;
using System.IO;
using System.Text;
using BepInEx;
using UnityEngine;

namespace ValueRecorder
{
    [BepInPlugin("sf-multiplayer.value-recorder", "ValueRecorder", "1.0.0")]
    public class Recorder : BaseUnityPlugin
    {
        private const int Samples = 2000;

        private readonly System.Random _random = new System.Random(5);
        private readonly StringBuilder _line = new StringBuilder();
        private StreamWriter _out;
        private int _sample;

        private void Start()
        {
            string output = Environment.GetEnvironmentVariable("SF_VALUES_OUT");
            if (string.IsNullOrEmpty(output)) return;
            using (_out = new StreamWriter(output))
            {
                for (_sample = 0; _sample < Samples; _sample++)
                {
                    Numbers();
                    Vectors();
                    Turns();
                    Places();
                    Curves();
                }
            }
            File.WriteAllText(output + ".done", "");
            Application.Quit();
        }

        private void Numbers()
        {
            float a = Number(10f), b = Number(10f), t = Number(1.2f);
            Note("cos", a).Gives(Mathf.Cos(a));
            Note("pow", Mathf.Abs(a), b).Gives(Mathf.Pow(Mathf.Abs(a), b));
            Note("lerp", a, b, t).Gives(Mathf.Lerp(a, b, t));
            var from = new Color(a, b, t, 1f);
            var to = new Color(Number(1f), Number(1f), Number(1f), 0f);
            Color mixed = Color.Lerp(from, to, t);
            Note("color_lerp", from.r, to.r, t).Gives(mixed.r);
        }

        private void Vectors()
        {
            Vector3 a = Vector(20f), b = Vector(20f);
            float t = Number(1.2f);
            Note("length", a).Gives(a.magnitude);
            Note("direction", a).Gives(a.normalized);
            Note("angle", a, b).Gives(Vector3.Angle(a, b));
            Note("dot", a, b).Gives(Vector3.Dot(a, b));
            Note("cross", a, b).Gives(Vector3.Cross(a, b));
            Note("distance", a, b).Gives(Vector3.Distance(a, b));
            Note("vector_lerp", a, b, t).Gives(Vector3.Lerp(a, b, t));
            Note("reflect", a, b.normalized).Gives(Vector3.Reflect(a, b.normalized));
            Note("rotate_towards", a, b, Mathf.Abs(t), 0f).Gives(Vector3.RotateTowards(a, b, Mathf.Abs(t), 0f));
        }

        private void Turns()
        {
            Quaternion a = Turn(), b = Turn();
            Vector3 v = Vector(20f), up = Vector(1f);
            float t = Number(1.2f);
            Vector3 degrees = Vector(360f);
            Note("euler", degrees).Gives(Quaternion.Euler(degrees));
            Note("euler_angles", a).Gives(a.eulerAngles);
            Note("look_along", v).Gives(Quaternion.LookRotation(v));
            Note("look_with_up", v, up).Gives(Quaternion.LookRotation(v, up));
            Note("turn_turn", a, b).Gives(a * b);
            Note("turn_vector", a, v).Gives(a * v);
            Note("turn_lerp", a, b, t).Gives(Quaternion.Lerp(a, b, t));
            Note("turn_slerp", a, b, t).Gives(Quaternion.Slerp(a, b, t));
            Note("angle_axis", t * 100f, v).Gives(Quaternion.AngleAxis(t * 100f, v));
        }

        private void Places()
        {
            var parent = new GameObject("parent").transform;
            var child = new GameObject("child").transform;
            child.parent = parent;
            Vector3 at = Vector(20f), own = Vector(5f), world = Vector(20f), scale = Scale(), ownScale = Scale();
            Quaternion turn = Turn(), ownTurn = Turn();
            parent.localPosition = at;
            parent.localRotation = turn;
            parent.localScale = scale;
            child.localPosition = own;
            child.localRotation = ownTurn;
            child.localScale = ownScale;
            Note("stored_turn", turn).Gives(parent.localRotation);
            turn = parent.localRotation;
            ownTurn = child.localRotation;
            Note("to_local_alone", at, turn, scale, world).Gives(parent.InverseTransformPoint(world));
            Note("to_world_alone", at, turn, scale, own).Gives(parent.TransformPoint(own));
            Note("direction_to_local_alone", turn, world).Gives(parent.InverseTransformDirection(world));
            Note("direction_to_world_alone", turn, world).Gives(parent.TransformDirection(world));
            Note("up", turn).Gives(parent.up);
            Note("right", turn).Gives(parent.right);
            Note("forward", turn).Gives(parent.forward);
            Family(at, turn, scale, own, ownTurn, ownScale, "position").Gives(child.position);
            Family(at, turn, scale, own, ownTurn, ownScale, "rotation").Gives(child.rotation);
            Family(at, turn, scale, own, ownTurn, ownScale, "lossy_scale").Gives(child.lossyScale);
            Family(at, turn, scale, own, ownTurn, ownScale, "to_local").Add(world).Gives(child.InverseTransformPoint(world));
            Family(at, turn, scale, own, ownTurn, ownScale, "to_world").Add(world).Gives(child.TransformPoint(world));
            Family(at, turn, scale, own, ownTurn, ownScale, "direction_to_local").Add(world).Gives(child.InverseTransformDirection(world));
            Family(at, turn, scale, own, ownTurn, ownScale, "direction_to_world").Add(world).Gives(child.TransformDirection(world));
            child.position = world;
            Note("put_position", at, turn, scale, world).Gives(child.localPosition);
            Quaternion wanted = Turn();
            child.rotation = wanted;
            Note("put_rotation", turn, scale, wanted).Gives(child.localRotation);
            parent.Rotate(own * 20f);
            Note("rotate", turn, own * 20f).Gives(parent.localRotation);
            DestroyImmediate(parent.gameObject);
        }

        private void Curves()
        {
            int count = 1 + _random.Next(4);
            var keys = new Keyframe[count];
            float time = Number(1f);
            for (int i = 0; i < count; i++)
            {
                keys[i] = new Keyframe(time, Number(5f), Number(5f), Number(5f));
                time += 0.05f + (float)_random.NextDouble();
            }
            float at = keys[0].time + ((float)_random.NextDouble() * 1.4f - 0.2f) * (time - keys[0].time);
            Note("curve", at);
            foreach (Keyframe key in keys) Add(key.time).Add(key.value).Add(key.inTangent).Add(key.outTangent);
            Gives(new AnimationCurve(keys).Evaluate(at));
        }

        private float Number(float most)
        {
            switch (_random.Next(12))
            {
                case 0: return 0f;
                case 1: return most;
                case 2: return (float)(_random.NextDouble() * 1e-4);
                default: return (float)((_random.NextDouble() * 2 - 1) * most);
            }
        }

        private Vector3 Vector(float most) { return new Vector3(Number(most), Number(most), Number(most)); }

        private Vector3 Scale()
        {
            if (_random.Next(4) == 0) return Vector3.one;
            float all = 0.05f + (float)_random.NextDouble() * 3f;
            if (_random.Next(3) == 0) return new Vector3(all, all, all);
            return new Vector3(all, 0.05f + (float)_random.NextDouble() * 3f, 0.05f + (float)_random.NextDouble() * 3f);
        }

        private Quaternion Turn()
        {
            if (_random.Next(6) == 0) return Quaternion.identity;
            if (_random.Next(3) == 0) return Quaternion.Euler(Number(180f), 0f, 0f);
            var turn = new Vector4(Number(1f), Number(1f), Number(1f), Number(1f) + 0.01f).normalized;
            return new Quaternion(turn.x, turn.y, turn.z, turn.w);
        }

        private Recorder Note(string name, params object[] given)
        {
            _line.Length = 0;
            _line.Append(name);
            foreach (object value in given)
            {
                if (value is Vector3) Add((Vector3)value);
                else if (value is Quaternion) Add((Quaternion)value);
                else Add((float)value);
            }
            return this;
        }

        private Recorder Family(Vector3 at, Quaternion turn, Vector3 scale, Vector3 own, Quaternion ownTurn, Vector3 ownScale, string name)
        {
            return Note(name, at, turn, scale, own, ownTurn, ownScale);
        }

        private Recorder Add(float value)
        {
            _line.Append(' ').Append(BitConverter.ToUInt32(BitConverter.GetBytes(value), 0).ToString("x8"));
            return this;
        }

        private Recorder Add(Vector3 value) { return Add(value.x).Add(value.y).Add(value.z); }

        private Recorder Add(Quaternion value) { return Add(value.x).Add(value.y).Add(value.z).Add(value.w); }

        private void Gives(float value) { Arrow().Add(value).End(); }

        private void Gives(Vector3 value) { Arrow().Add(value).End(); }

        private void Gives(Quaternion value) { Arrow().Add(value).End(); }

        private Recorder Arrow()
        {
            _line.Append(" >");
            return this;
        }

        private void End() { _out.WriteLine(_line.ToString()); }
    }
}
