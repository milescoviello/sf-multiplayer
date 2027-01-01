using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using BepInEx;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace PhysicsRecorder
{
    [BepInPlugin("sf-multiplayer.physics-recorder", "PhysicsRecorder", "1.0.0")]
    public class Recorder : BaseUnityPlugin
    {
        private void Update()
        {
            MapObjects.NoteFrame();
        }

        private void Start()
        {
            string scenes = Environment.GetEnvironmentVariable("SF_PHYSICS_SCENES");
            string output = Environment.GetEnvironmentVariable("SF_PHYSICS_OUT");
            if (string.IsNullOrEmpty(scenes) || string.IsNullOrEmpty(output)) return;
            DontDestroyOnLoad(gameObject);
            StartCoroutine(RecordAll(Directory.GetFiles(scenes, "*.scene"), output));
        }

        private IEnumerator RecordAll(string[] files, string output)
        {
            Application.targetFrameRate = -1;
            QualitySettings.vSyncCount = 0;
            for (int i = 0; i < 30; i++) yield return null;
            Array.Sort(files);
            int leftOver = 0;
            foreach (Component part in Resources.FindObjectsOfTypeAll<Component>())
            {
                if ((part is Collider || part is Rigidbody) && part.gameObject.scene.IsValid()) leftOver++;
            }
            Arrival.KeepTheSlide(transform);
            yield return Empty("start");
            int fillers = UseUpFreeIds(leftOver + 32);
            for (int i = 0; i < 60; i++) yield return new WaitForFixedUpdate();
            foreach (string file in files)
            {
                yield return Empty(Path.GetFileNameWithoutExtension(file));
                UseUpFreeShapes();
                int map = MapOf(file);
                if (map >= 0)
                {
                    Time.timeScale = 0f;
                    StandIns.Make();
                    UnityEngine.Random.InitState(map);
                    yield return SceneManager.LoadSceneAsync(map, LoadSceneMode.Single);
                    yield return null;
                    Application.targetFrameRate = 60;
                }
                else yield return new WaitForFixedUpdate();
                using (var recording = new Recording(file, Path.Combine(output, Path.GetFileNameWithoutExtension(file) + ".steps"), fillers))
                {
                    Time.timeScale = 1f;
                    if (File.ReadAllLines(file).Contains("arrives")) StartCoroutine(new Arrival().Run());
                    while (recording.Wants)
                    {
                        yield return new WaitForFixedUpdate();
                        recording.Step();
                    }
                }
                Logger.LogInfo("recorded " + file);
            }
            File.WriteAllText(Path.Combine(output, "done"), "");
            Application.Quit();
        }

        // PhysX hands out the last freed id first and solves contacts in id order, so what the menu left behind would
        // decide the order in every scene. These bodies fall asleep together and give their groups' ids back in order,
        // and the spare shapes take the ids that emptying the scene gave back.
        private const int SpareShapes = 200;

        private int UseUpFreeIds(int count)
        {
            for (int i = 0; i < count; i++)
            {
                var filler = new GameObject("filler " + i);
                filler.transform.parent = transform;
                filler.transform.position = new Vector3(10000 + 4 * i, -10000, 0);
                filler.AddComponent<BoxCollider>();
                var body = filler.AddComponent<Rigidbody>();
                body.useGravity = false;
            }
            return count;
        }

        private void UseUpFreeShapes()
        {
            for (int i = 0; i < SpareShapes; i++)
            {
                var filler = new GameObject("spare " + i);
                filler.transform.parent = transform;
                filler.transform.position = new Vector3(10000 + 4 * i, -20000, 0);
                filler.AddComponent<BoxCollider>();
            }
        }

        private static int MapOf(string file)
        {
            foreach (string line in File.ReadAllLines(file))
            {
                if (line.StartsWith("map ")) return int.Parse(line.Substring(4), CultureInfo.InvariantCulture);
            }
            return -1;
        }

        private IEnumerator Empty(string name)
        {
            Scene fresh = SceneManager.CreateScene("physics " + name);
            SceneManager.SetActiveScene(fresh);
            foreach (GameObject thing in Resources.FindObjectsOfTypeAll<GameObject>())
            {
                bool placed = thing.scene.IsValid() && thing.transform.parent == null;
                if (placed && thing != gameObject && thing.hideFlags == HideFlags.None) Destroy(thing);
            }
            yield return null;
            for (int i = SceneManager.sceneCount - 1; i >= 0; i--)
            {
                Scene scene = SceneManager.GetSceneAt(i);
                if (scene != fresh) SceneManager.UnloadSceneAsync(scene);
            }
            yield return null;
            Time.timeScale = 1f;
        }
    }

    public class Touches : MonoBehaviour
    {
        public readonly List<string> Seen = new List<string>();
        public static readonly List<string> Order = new List<string>();
        public static bool Listening;

        private void OnCollisionEnter(Collision collision)
        {
            if (Listening) Order.Add(name + " " + collision.collider.name);
            Note(collision);
        }

        private void OnCollisionStay(Collision collision) { Note(collision); }

        private void Note(Collision collision)
        {
            foreach (ContactPoint contact in collision.contacts)
            {
                Seen.Add("contact " + name + " " + contact.otherCollider.name + " " + Bits.Of(contact.point) + " "
                    + Bits.Of(contact.normal) + " " + Bits.Of(contact.separation));
            }
        }
    }

    public class Zone : MonoBehaviour
    {
        public static readonly List<string> Inside = new List<string>();

        private void OnTriggerStay(Collider other) { Inside.Add(name + " " + other.name); }
    }

    public static class Bits
    {
        public static string Of(float value)
        {
            return BitConverter.ToUInt32(BitConverter.GetBytes(value), 0).ToString("x8");
        }

        public static string Of(Vector3 value) { return Of(value.x) + " " + Of(value.y) + " " + Of(value.z); }

        public static string Of(Quaternion value)
        {
            return Of(value.x) + " " + Of(value.y) + " " + Of(value.z) + " " + Of(value.w);
        }
    }

    public class Recording : IDisposable
    {
        private readonly StreamWriter _out;
        private readonly Dictionary<string, GameObject> _bodies = new Dictionary<string, GameObject>();
        private readonly Dictionary<string, PhysicMaterial> _materials = new Dictionary<string, PhysicMaterial>();
        private readonly List<GameObject> _made = new List<GameObject>();
        private readonly List<Rigidbody> _moving = new List<Rigidbody>();
        private readonly List<ConfigurableJoint> _joints = new List<ConfigurableJoint>();
        private readonly List<Aim> _aims = new List<Aim>();
        private readonly List<KeyValuePair<int, Words>> _later = new List<KeyValuePair<int, Words>>();
        private MapObjects _objects;
        private int _steps;
        private bool _quiet;
        private bool _loaded;
        private int _done;

        public bool Wants { get { return _done < _steps; } }

        public Recording(string scene, string output, int fillers)
        {
            _out = new StreamWriter(output);
            string gravity = Array.Find(File.ReadAllLines(scene), line => line.StartsWith("gravity "));
            if (gravity != null) Physics.gravity = new Words(gravity.Substring(8).Split(' ')).Vector();
            _out.WriteLine("engine " + Application.unityVersion + " " + IntPtr.Size * 8 + "-bit, "
                + (SystemInfo.processorType.Contains("Intel") ? "Intel" : "AMD"));
            _out.WriteLine("settings step " + Bits.Of(Time.fixedDeltaTime) + " gravity " + Bits.Of(Physics.gravity)
                + " bounce " + Bits.Of(Physics.bounceThreshold) + " sleep " + Bits.Of(Physics.sleepThreshold)
                + " offset " + Bits.Of(Physics.defaultContactOffset) + " iterations " + Physics.defaultSolverIterations
                + " " + Physics.defaultSolverVelocityIterations + " hit-triggers " + Physics.queriesHitTriggers + " fillers " + fillers);
            foreach (string line in File.ReadAllLines(scene))
            {
                string[] words = line.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
                if (words.Length > 0 && !words[0].StartsWith("#")) Build(new Words(words));
            }
            foreach (GameObject thing in _made) thing.SetActive(true);
            foreach (Rigidbody body in _moving) Describe(body);
            foreach (ConfigurableJoint joint in _joints)
            {
                _out.WriteLine("joint " + joint.name + " connected-anchor " + Bits.Of(joint.connectedAnchor));
            }
            Write();
        }

        private void Describe(Rigidbody body)
        {
            _out.WriteLine("body " + body.name + " mass " + Bits.Of(body.mass) + " center " + Bits.Of(body.centerOfMass)
                + " inertia " + Bits.Of(body.inertiaTensor) + " " + Bits.Of(body.inertiaTensorRotation)
                + " limits " + Bits.Of(body.maxAngularVelocity) + " " + Bits.Of(body.maxDepenetrationVelocity)
                + (body.isKinematic ? " kinematic" : " dynamic"));
        }

        public void Step()
        {
            _done++;
            Write();
            if (!Wants) foreach (Aim aim in _aims) _out.WriteLine(aim.Shoot());
            int known = _moving.Count;
            foreach (KeyValuePair<int, Words> line in _later)
            {
                if (line.Key == _done) Build(line.Value);
            }
            for (int i = known; i < _moving.Count; i++) Describe(_moving[i]);
        }

        private void Write()
        {
            _out.WriteLine("step " + _done);
            foreach (Rigidbody body in _moving)
            {
                if (body == null || !body.gameObject.activeInHierarchy) continue;
                _out.WriteLine(body.name + " " + Bits.Of(body.position) + " " + Bits.Of(body.rotation) + " " + Bits.Of(body.velocity)
                    + " " + Bits.Of(body.angularVelocity) + (body.IsSleeping() ? " asleep" : " awake"));
                Touches touches = body.GetComponent<Touches>();
                if (!_quiet) foreach (string contact in touches.Seen) _out.WriteLine(contact);
                touches.Seen.Clear();
            }
            if (_objects != null) _objects.Write();
            foreach (string pair in Touches.Order) _out.WriteLine("event " + pair);
            foreach (string pair in Zone.Inside) _out.WriteLine("inside " + pair);
            Zone.Inside.Clear();
            Touches.Order.Clear();
        }

        private void Build(Words words)
        {
            string kind = words.Text();
            if (kind == "steps") _steps = (int)words.Number();
            else if (kind == "gravity" || kind == "arrives") return;
            else if (kind == "quiet") _quiet = true;
            else if (kind == "loaded") _loaded = true;
            else if (kind == "objects") _objects = new MapObjects(_out);
            else if (kind == "events") Touches.Listening = true;
            else if (kind == "frames") Time.captureFramerate = (int)words.Number();
            else if (kind == "at") _later.Add(new KeyValuePair<int, Words>((int)words.Number(), words));
            else if (kind == "remove") _bodies[words.Text()].SetActive(false);
            else if (kind == "show") _bodies[words.Text()].SetActive(true);
            else if (kind == "kinematic") _bodies[words.Text()].GetComponent<Rigidbody>().isKinematic = words.Text() == "on";
            else if (kind == "continuous") _bodies[words.Text()].GetComponent<Rigidbody>().collisionDetectionMode = CollisionDetectionMode.ContinuousDynamic;
            else if (kind == "part") UnityEngine.Object.DestroyImmediate(_bodies[words.Text()].GetComponent<ConfigurableJoint>());
            else if (kind == "material") AddMaterial(words);
            else if (kind == "body") AddBody(words);
            else if (kind == "velocity") SetVelocity(words);
            else if (kind == "map") AddMap();
            else if (kind == "joint") AddJoint(words);
            else if (kind == "parent") AddParent(words);
            else if (kind == "inside") _bodies[words.Text()].transform.SetParent(_bodies[words.Text()].transform, false);
            else if (kind == "drive") AddDrive(words);
            else if (kind == "project") Project(words);
            else if (kind == "ray" || kind == "thick-ray") _aims.Add(new Aim(kind, words));
            else if (kind == "force") AddForce(words);
            else if (kind == "shove" || kind == "twist") Shove(kind, words);
            else if (kind == "blast") Blast(words);
            else if (kind == "zone") AddZone(words);
            else AddShape(kind, words);
        }

        private void AddMaterial(Words words)
        {
            _materials[words.Text()] = new PhysicMaterial
            {
                dynamicFriction = words.Number(),
                staticFriction = words.Number(),
                bounciness = words.Number(),
                frictionCombine = Rule(words.Text()),
                bounceCombine = Rule(words.Text()),
            };
        }

        private static PhysicMaterialCombine Rule(string name)
        {
            return (PhysicMaterialCombine)Enum.Parse(typeof(PhysicMaterialCombine), name, true);
        }

        private void AddBody(Words words)
        {
            var thing = new GameObject(words.Text());
            thing.SetActive(!_loaded);
            _bodies[thing.name] = thing;
            _made.Add(thing);
            string kind = words.Text();
            thing.transform.position = words.Vector();
            thing.transform.rotation = words.Rotation();
            if (kind == "static") return;
            var body = thing.AddComponent<Rigidbody>();
            body.isKinematic = kind == "kinematic";
            body.mass = words.Number();
            body.drag = words.Number();
            body.angularDrag = words.Number();
            body.constraints = (RigidbodyConstraints)(int)words.Number();
            thing.AddComponent<Touches>();
            _moving.Add(body);
        }

        private void AddMap()
        {
            foreach (GameObject root in SceneManager.GetActiveScene().GetRootGameObjects())
            {
                foreach (Rigidbody body in root.GetComponentsInChildren<Rigidbody>())
                {
                    body.name = "b" + _moving.Count + "-" + body.name.Replace(' ', '_');
                    body.gameObject.AddComponent<Touches>();
                    _moving.Add(body);
                }
            }
        }

        private void AddParent(Words words)
        {
            var thing = new GameObject(words.Text());
            _bodies[thing.name] = thing;
            _made.Add(thing);
            thing.transform.localPosition = words.Vector();
            thing.transform.localRotation = words.Rotation();
            thing.transform.localScale = words.Vector();
        }

        private void AddJoint(Words words)
        {
            var joint = _bodies[words.Text()].AddComponent<ConfigurableJoint>();
            string other = words.Text();
            if (other != "world") joint.connectedBody = _bodies[other].GetComponent<Rigidbody>();
            joint.anchor = words.Vector();
            joint.axis = words.Vector();
            joint.secondaryAxis = words.Vector();
            joint.xMotion = Freedom(words.Text());
            joint.yMotion = Freedom(words.Text());
            joint.zMotion = Freedom(words.Text());
            joint.angularXMotion = Freedom(words.Text());
            joint.angularYMotion = Freedom(words.Text());
            joint.angularZMotion = Freedom(words.Text());
            joint.linearLimit = new SoftJointLimit { limit = words.Number() };
            joint.lowAngularXLimit = new SoftJointLimit { limit = words.Number() };
            joint.highAngularXLimit = new SoftJointLimit { limit = words.Number() };
            joint.angularYLimit = new SoftJointLimit { limit = words.Number() };
            joint.angularZLimit = new SoftJointLimit { limit = words.Number() };
            _joints.Add(joint);
        }

        private void Shove(string kind, Words words)
        {
            Rigidbody body = _bodies[words.Text()].GetComponent<Rigidbody>();
            var mode = (ForceMode)Enum.Parse(typeof(ForceMode), words.Text());
            if (kind == "shove") body.AddForce(words.Vector(), mode);
            else body.AddTorque(words.Vector(), mode);
        }

        private void Blast(Words words)
        {
            Rigidbody body = _bodies[words.Text()].GetComponent<Rigidbody>();
            var mode = (ForceMode)Enum.Parse(typeof(ForceMode), words.Text());
            float strength = words.Number();
            Vector3 at = words.Vector();
            float radius = words.Number();
            body.AddExplosionForce(strength, at, radius, words.Number(), mode);
        }

        private void AddForce(Words words)
        {
            var force = _bodies[words.Text()].AddComponent<ConstantForce>();
            force.force = words.Vector();
            force.relativeForce = words.Vector();
        }

        private void AddDrive(Words words)
        {
            ConfigurableJoint joint = _joints[_joints.Count - 1];
            joint.targetRotation = words.Rotation();
            var drive = new JointDrive { positionSpring = words.Number(), positionDamper = words.Number(), maximumForce = words.Number() };
            joint.angularXDrive = drive;
            joint.angularYZDrive = drive;
        }

        private void Project(Words words)
        {
            ConfigurableJoint joint = _joints[_joints.Count - 1];
            joint.projectionMode = JointProjectionMode.PositionAndRotation;
            joint.projectionDistance = words.Number();
        }

        private static ConfigurableJointMotion Freedom(string name)
        {
            return (ConfigurableJointMotion)Enum.Parse(typeof(ConfigurableJointMotion), name, true);
        }

        private void SetVelocity(Words words)
        {
            var body = _bodies[words.Text()].GetComponent<Rigidbody>();
            body.velocity = words.Vector();
            body.angularVelocity = words.Vector();
        }

        private static Mesh Mesh(Vector3 first, Words words)
        {
            var corners = new List<Vector3> { first };
            while (words.HasMore) corners.Add(words.Vector());
            var triangles = new List<int>();
            for (int i = 2; i < corners.Count; i++) triangles.AddRange(new[] { 0, i - 1, i });
            return new Mesh { vertices = corners.ToArray(), triangles = triangles.ToArray() };
        }

        private void AddZone(Words words)
        {
            GameObject owner = _bodies[words.Text()];
            var box = owner.GetComponent<BoxCollider>();
            if (box == null) box = owner.AddComponent<BoxCollider>();
            box.isTrigger = true;
            box.center = words.Vector();
            box.size = words.Vector();
            if (owner.GetComponent<Zone>() == null) owner.AddComponent<Zone>();
        }

        private void AddShape(string kind, Words words)
        {
            GameObject owner = _bodies[words.Text()];
            PhysicMaterial material = _materials[words.Text()];
            Vector3 center = words.Vector();
            Collider made;
            if (kind == "box")
            {
                var box = owner.AddComponent<BoxCollider>();
                box.center = center;
                box.size = words.Vector();
                made = box;
            }
            else if (kind == "sphere")
            {
                var sphere = owner.AddComponent<SphereCollider>();
                sphere.center = center;
                sphere.radius = words.Number();
                made = sphere;
            }
            else if (kind == "capsule")
            {
                var capsule = owner.AddComponent<CapsuleCollider>();
                capsule.center = center;
                capsule.radius = words.Number();
                capsule.height = words.Number();
                capsule.direction = (int)words.Number();
                made = capsule;
            }
            else if (kind == "hull")
            {
                var hull = owner.AddComponent<MeshCollider>();
                hull.convex = true;
                hull.sharedMesh = Mesh(center, words);
                made = hull;
            }
            else throw new FormatException("unknown line: " + kind);
            made.sharedMaterial = material;
        }

        public void Dispose()
        {
            for (int i = _made.Count - 1; i >= 0; i--) UnityEngine.Object.DestroyImmediate(_made[i]);
            _out.Dispose();
        }
    }

    public class Aim
    {
        private readonly string _kind;
        private readonly Ray _ray;
        private readonly float _reach;
        private readonly float _radius;

        public Aim(string kind, Words words)
        {
            _kind = kind;
            _ray = new Ray(words.Vector(), words.Vector());
            _reach = words.Number();
            if (kind == "thick-ray") _radius = words.Number();
        }

        public string Shoot()
        {
            RaycastHit hit;
            bool found = _kind == "ray" ? Physics.Raycast(_ray, out hit, _reach) : Physics.SphereCast(_ray, _radius, out hit, _reach);
            string line = _kind + " along " + Bits.Of(_ray.direction);
            if (!found) return line + " miss";
            return line + " " + hit.collider.name + " " + Bits.Of(hit.distance) + " " + Bits.Of(hit.point) + " " + Bits.Of(hit.normal);
        }
    }

    public class Words
    {
        private readonly string[] _words;
        private int _next;

        public bool HasMore { get { return _next < _words.Length; } }

        public Words(string[] words) { _words = words; }

        public string Text() { return _words[_next++]; }

        public float Number() { return float.Parse(Text(), CultureInfo.InvariantCulture); }

        public Vector3 Vector() { return new Vector3(Number(), Number(), Number()); }

        public Quaternion Rotation() { return new Quaternion(Number(), Number(), Number(), Number()); }
    }
}
