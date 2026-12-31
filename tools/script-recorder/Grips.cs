using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// How a fighter takes hold of things, carries and throws them: `GrabHandler` with its two hands, the `Grabber`s.
static class Grips
{
    static readonly Dictionary<Joint, Rigidbody> Connected = new Dictionary<Joint, Rigidbody>();
    static readonly Dictionary<Rigidbody, Vector3[]> Thrusts = new Dictionary<Rigidbody, Vector3[]>();
    static readonly string[] Names = { "torso", "someone", "limp", "middle", "arm", "thing" };
    static Answers told;
    static Rigidbody[] rigs;

    delegate void Give(IntPtr own, IntPtr value);
    delegate IntPtr Get(IntPtr own);
    delegate void SetNumber(IntPtr own, int value);

    public static void Begin()
    {
        foreach (string motion in new[] { "xMotion", "yMotion", "zMotion", "angularXMotion", "angularYMotion", "angularZMotion", "projectionMode" })
            Engine.On("ConfigurableJoint::set_" + motion, new SetNumber((own, value) => told.Say(motion, value)));
        Engine.On("Joint::INTERNAL_set_anchor", new Give((own, value) => told.Say("anchor", Touching.Text(Objects.Read(value)))));
        Engine.On("Joint::set_connectedBody", new Give((own, value) => Connected[(Joint)Engine.At(own)] = (Rigidbody)Engine.At(value)));
        Engine.On("Joint::get_connectedBody", new Get(own => Engine.Address(Connected.TryGetValue((Joint)Engine.At(own), out Rigidbody known) ? known : null)));
        Engine.On("Rigidbody::INTERNAL_set_velocity", new Give((own, value) => Sounds.Speed = Objects.Read(value)));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = Gather;
        Objects.TurnsAreReal = true;
        Action[] undo =
        {
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(AudioSource), new Action<AudioSource, AudioClip, float>(PlayOneShot).Method),
        };
        answers.Row("GrabHandler", 400, _ => Hold());
        foreach (Action one in undo) one();
        Objects.TurnsAreReal = false;
        Moving.Pushed = pushed;
    }

    static void AddShake(ScreenshakeHandler own, Vector3 direction) => told.Say("shakes", Touching.Text(direction));

    static void PlayOneShot(AudioSource own, AudioClip clip, float volume) => told.Say("plays", clip.name, volume);

    static void Gather(Rigidbody own, Vector3 force, ForceMode mode)
    {
        if (!Thrusts.TryGetValue(own, out Vector3[] known)) Thrusts[own] = known = new Vector3[2];
        known[mode == ForceMode.Acceleration || mode == ForceMode.Force ? 0 : 1] += force;
    }

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static Vector3 Spot() => new Vector3(0f, (Dice.Roll(33) - 16) / 8f, (Dice.Roll(33) - 16) / 4f);

    static Rigidbody Limp()
    {
        GameObject limp = Objects.New("limp");
        var info = On<CharacterInformation>(limp);
        info.mainRig = Objects.In<Rigidbody>(limp, "middle");
        Objects.In<Rigidbody>(limp, "arm");
        On<RigidbodySettings>(limp).dragHandlers = limp.GetComponentsInChildren<Rigidbody>().Select(rig => On<DragHandler>(rig.gameObject)).ToArray();
        foreach (DragHandler own in limp.GetComponentsInChildren<DragHandler>()) Objects.Send(own, "Start");
        return On<Rigidbody>(limp);
    }

    static void Hold()
    {
        Levels.Start();
        Connected.Clear();
        Thrusts.Clear();
        GameObject fighter = Objects.New("fighter");
        var info = On<CharacterInformation>(fighter);
        On<Controller>(fighter);
        var own = On<GrabHandler>(fighter);
        Rigidbody torso = On<Rigidbody>(Objects.In<Torso>(fighter, "torso").gameObject);
        Transform aim = Objects.In<AimTarget>(fighter, "aim").transform;
        Objects.In<AudioSource>(fighter, "voice");
        Grabber[] hands = Enumerable.Range(0, 2).Select(at => { var hand = Objects.In<Grabber>(fighter, "hand " + at); On<Rigidbody>(hand.gameObject); return hand; }).ToArray();
        own.collidersToDisable = Dice.Some(1, 2, at => On<BoxCollider>(Objects.In(fighter, "shape " + at)));
        own.animationLength = Dice.Of(0.4f, 0.1f);
        own.animationCurve = Moving.Curve();
        own.grabClips = Enumerable.Range(0, Dice.Roll(4)).Select(at => Objects.Bare<AudioClip>("clip" + at)).ToArray();
        Answers.Set(typeof(ScreenshakeHandler), "_instance", Objects.New<ScreenshakeHandler>("camera"));
        GameObject someone = Objects.New("someone");
        On<Controller>(someone);
        Rigidbody limp = Limp();
        rigs = new[] { torso, On<Rigidbody>(someone), limp, limp.GetComponent<CharacterInformation>().mainRig, limp.GetComponentsInChildren<Rigidbody>().Last(), On<Rigidbody>(Objects.New("thing")) };
        foreach (Grabber hand in hands) Objects.Send(hand, "Start");
        Objects.Send(own, "Start");
        own.isGrabbing = Dice.Chance();
        for (int i = 0; i < 50; i++)
        {
            Objects.BeginAFrame(0.02f, 0f);
            Objects.Stand(aim.gameObject, Vector3.zero, Dice.Roll(360), Vector3.one);
            Sounds.Speed = Spot();
            foreach (Rigidbody rig in rigs) rig.transform.position = Spot();
            int what = Dice.Roll(12);
            told.Say(what);
            switch (what)
            {
                case 0: own.StartNewGrab(); break;
                case 1: own.StopGrabbing(); break;
                case 2: case 3: case 4: Touch(hands[Dice.Roll(2)]); break;
                case 5: hands[Dice.Roll(2)].LetItGo(); break;
                case 6: case 7: own.heldRig = rigs[1 + Dice.Roll(5)]; break;
                case 8: own.isCarryingSomething = own.heldRig != null; break;
                case 9: own.Throw(); break;
                case 10: own.grabStrength = Dice.Of(-0.1f, 0.2f, 1f, 1f); break;
                default: limp.GetComponent<CharacterInformation>().isBeingGrabbed = true; break;
            }
            Objects.Send(own, "FixedUpdate");
            foreach (Grabber hand in hands) Objects.Send(hand, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            Tell(own, hands, info, limp.GetComponent<CharacterInformation>());
        }
    }

    static void Touch(Grabber hand)
    {
        Objects.Stand(hand.gameObject, Spot(), Dice.Roll(360), Vector3.one);
        int struck = Dice.Roll(7);
        GameObject met = struck < 5 ? rigs[1 + struck].gameObject : Objects.New("wall");
        met.layer = Dice.Of(0, 0, 0, 0, 26, 27);
        Collider shape = met.GetComponent<BoxCollider>() ?? On<BoxCollider>(met);
        var collision = new Collision();
        Answers.Set(collision, "m_Rigidbody", struck < 5 ? rigs[1 + struck] : null);
        Answers.Set(collision, "m_Collider", shape);
        object contact = new ContactPoint();
        Answers.Set(contact, "m_Point", Spot());
        Answers.Set(collision, "m_Contacts", new[] { (ContactPoint)contact });
        Answers.Call(hand, "OnCollisionEnter", collision);
    }

    static int Index(Rigidbody rig) => rig == null ? -1 : Array.IndexOf(rigs, rig);

    static void Tell(GrabHandler own, Grabber[] hands, CharacterInformation info, CharacterInformation limp)
    {
        told.Say(own.isGrabbing, own.isHoldingSomething, own.isHoldingSomethingAnchored, own.isCarryingSomething, own.grabStrength, Answers.Get<float>(own, "counter"),
            Answers.Get<CharacterInformation>(own, "info") == null ? "nobody" : "limp", Index(own.heldRig), MapScripts.IsOn(own.collidersToDisable[0]), Objects.HowManyWait);
        told.Say(hands.Select(hand => hand.joint == null ? "free" : "holds " + Index(hand.joint.connectedBody)).ToArray(), info.sinceWall, limp.isBeingGrabbed, limp.sinceFallen, limp.sinceThrown, Touching.Text(Sounds.Speed));
        told.Say(rigs.Select(rig => (Thrusts.TryGetValue(rig, out Vector3[] known) ? known : new Vector3[2]).Select(one => Touching.Text(one + Vector3.zero)).Aggregate((a, b) => a + " " + b)).ToArray());
        told.Say(rigs.Skip(2).Take(3).Select(rig => FighterScripts.DragsOf(Engine.Address(rig))[0]).ToArray(), rigs.Select(rig => rig.GetComponents<IsBeingThrown>().Length).ToArray());
    }
}
