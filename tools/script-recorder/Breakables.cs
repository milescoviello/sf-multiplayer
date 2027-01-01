using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;

/// Pieces of ice and other things that break: what a hit lets go, pushes, takes apart or tells the others.
static class Breakables
{
    static readonly Dictionary<Rigidbody, bool> Still = new Dictionary<Rigidbody, bool>();
    static readonly Dictionary<Rigidbody, float> Masses = new Dictionary<Rigidbody, float>();
    static readonly List<string> pushes = new List<string>(), shakes = new List<string>();
    static Answers told;
    static bool isHost;

    public static void Record(Answers answers)
    {
        told = answers;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) =>
        {
            if (force.x != 0f || force.y != 0f || force.z != 0f) pushes.Add("pushes " + own.name + " " + In(force));
        };
        Action[] undo =
        {
            Engine.Instead(typeof(MultiplayerManager), new Func<bool>(get_IsServer).Method),
            Engine.Instead(typeof(Rigidbody), new Func<Rigidbody, bool>(get_isKinematic).Method),
            Engine.Instead(typeof(Rigidbody), new Action<Rigidbody, bool>(set_isKinematic).Method),
            Engine.Instead(typeof(Rigidbody), new Func<Rigidbody, float>(get_mass).Method),
            Engine.Instead(typeof(Renderer), new Func<Renderer, Bounds>(get_bounds).Method),
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(DestructiblePiece), new Action<DestructiblePiece, Vector3, float>(SendDestructMessage).Method),
            Engine.Instead(typeof(IceDestructionAudio), new Action<IceDestructionAudio>(PlayDestruction).Method),
            Engine.Instead(typeof(Prop), new Action<Prop>(Destroy).Method),
        };
        answers.Row("Map.DestructiblePiece", 300, _ => Break());
        foreach (Action one in undo) one();
        Moving.Pushed = pushed;
    }

    static bool get_IsServer() => isHost;
    static bool get_isKinematic(Rigidbody own) => Still[own];
    static void set_isKinematic(Rigidbody own, bool on) => Still[own] = on;
    static float get_mass(Rigidbody own) => Masses[own];
    static Bounds get_bounds(Renderer own) => new Bounds(own.transform.position, Vector3.one);
    static void AddShake(ScreenshakeHandler own, Vector3 force) => shakes.Add("shakes " + In(force));
    static void PlayDestruction(IceDestructionAudio own) => told.Say("cracks");
    static void Destroy(Prop own) => UnityEngine.Object.Destroy(own.gameObject);

    static void SendDestructMessage(DestructiblePiece own, Vector3 force, float multiplier)
    {
        told.Say("tells", In(force), multiplier);
        if (isHost) own.NetworkForceDestruction(force, multiplier);
    }

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static string In(Vector3 value) => MapScripts.In(value);

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Force() => new Vector3(0f, (Dice.Roll(33) - 16) / 7f, (Dice.Roll(33) - 16) / 3f);

    static Rigidbody Body(GameObject on, bool isStill, float mass)
    {
        var body = On<Rigidbody>(on);
        Still[body] = isStill;
        Masses[body] = mass;
        return body;
    }

    static void Break()
    {
        Levels.Start();
        Still.Clear();
        Masses.Clear();
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", Dice.Chance());
        isHost = Dice.Chance();
        GameObject ice = Objects.New("ice");
        ice.transform.position = Force();
        int count = 2 + Dice.Roll(4);
        GameObject[] pieces = Enumerable.Range(0, count).Select(i =>
        {
            GameObject piece = Objects.In(ice, "piece" + i);
            piece.transform.localPosition = Force();
            On<MeshRenderer>(piece);
            Body(piece, !Dice.Chance(4), 1f);
            On<BoxCollider>(piece);
            return piece;
        }).ToArray();
        GameObject[] props = Enumerable.Range(0, Dice.Roll(3)).Select(_ =>
        {
            GameObject prop = Objects.In(ice, "prop");
            prop.transform.localPosition = Force();
            On<Prop>(prop);
            return prop;
        }).ToArray();
        var own = On<DestructiblePiece>(pieces[0]);
        own.forceThreshold = 0.5f + Share(4f);
        int kind = Dice.Roll(6);
        own.simpleDestruction = kind == 0;
        own.eventDestruction = kind == 1;
        own.destructionEvent = new UnityEvent();
        own.destructionEvent.AddListener(() => told.Say("calls"));
        if (Dice.Chance()) own.iceDestructionAudio = Objects.New<IceDestructionAudio>("audio");
        Answers.Set(own, "rig", pieces[0].GetComponent<Rigidbody>());
        Answers.Set(own, "screenshake", Objects.New<ScreenshakeHandler>("shake"));
        for (int i = 0; i < 4; i++)
        {
            Vector3 force = Force();
            float multiplier = Dice.Of(1f, 1f, 0.3f, 10f);
            int way = Dice.Roll(6);
            bool isMet = Dice.Chance();
            float mass = Dice.Of(50f, 250f, 400f, 1200f);
            bool isAPlayer = Dice.Chance(3), hasControl = Dice.Chance();
            told.Say("way", way);
            GameObject met = isMet ? Objects.New("met") : null;
            if (isMet && isAPlayer) Answers.Set(On<Controller>(met), "mHasControl", hasControl);
            if (way == 0) own.Collide(force, multiplier);
            else if (way == 1) own.NetworkForceDestruction(force, multiplier);
            else if (way == 2) own.NetworkForceEvent();
            else if (way == 3) own.NetworkForceSimpleDestruction();
            else Answers.Call(own, "OnCollisionEnter", Meeting(force * 4f, met, mass));
            foreach (string line in pushes.Concat(shakes)) told.Say(line);
            pushes.Clear();
            shakes.Clear();
            Objects.EndAFrame();
            told.Say(props.Count(prop => prop == null) + " props gone");
            told.Say("stands", pieces.Select(piece => piece.GetComponent<Rigidbody>().isKinematic), pieces[0].GetComponents<Collider>().Length);
        }
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
    }

    static Collision Meeting(Vector3 velocity, GameObject met, float mass)
    {
        var collision = new Collision();
        Answers.Set(collision, "m_RelativeVelocity", velocity);
        if (met != null) Answers.Set(collision, "m_Rigidbody", Body(met, false, mass));
        return collision;
    }
}
