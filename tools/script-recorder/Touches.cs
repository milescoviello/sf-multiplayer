using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;

/// Small scripts that push what a ray meets, tie bodies together, act on a touch and let particles fly.
static class Touches
{
    static readonly Dictionary<Rigidbody, float> Breaks = new Dictionary<Rigidbody, float>();
    static Answers told;
    const int ConstantOfACurve = 28;
    static Func<IntPtr, byte> casts = into => 0;

    delegate byte Cast(IntPtr from, IntPtr to, float radius, IntPtr along, IntPtr into, float far, int layers, int triggers);
    delegate void SetNumber(IntPtr own, float value);
    delegate void Give(IntPtr own, IntPtr value);
    delegate void Place(IntPtr own, int index, IntPtr at);
    delegate void Turn(IntPtr own, IntPtr curve);
    delegate void Hurt(BodyPart own, float damage, Vector3 at, Vector3 toward, Controller damager, DamageType type);

    public static void Begin()
    {
        Engine.On("Physics::INTERNAL_CALL_Internal_CapsuleCast", new Cast((from, to, radius, along, into, far, layers, triggers) => casts(into)));
        Engine.On("Joint::set_breakForce", new SetNumber((own, value) => told.Say("breaks at", value)));
        Engine.On("Joint::set_breakTorque", new SetNumber((own, value) => told.Say("tears at", value)));
        Engine.On("ConfigurableJoint::INTERNAL_get_linearLimit", new Give((own, value) => Clear(value, 3)));
        Engine.On("ConfigurableJoint::INTERNAL_set_linearLimit", new Give((own, value) => told.Say("limit", Numbers(value, 3))));
        Engine.On("ConfigurableJoint::INTERNAL_get_linearLimitSpring", new Give((own, value) => Clear(value, 2)));
        Engine.On("ConfigurableJoint::INTERNAL_set_linearLimitSpring", new Give((own, value) => told.Say("spring", Numbers(value, 2))));
        Engine.On("LineRenderer::INTERNAL_CALL_SetPosition", new Place((own, index, at) => told.Say("line", index, MapScripts.In(Objects.Read(at)))));
        Engine.On("ParticleSystem/MainModule::SetStartRotationXMultiplier", new SetNumber((own, value) => told.Say("turns by", value)));
        Engine.On("ParticleSystem/MainModule::SetStartRotationX", new Turn((own, curve) => told.Say("turned", Numbers(new IntPtr(curve.ToInt64() + ConstantOfACurve), 1)[0])));
    }

    static void Clear(IntPtr value, int count) => System.Runtime.InteropServices.Marshal.Copy(new float[count], 0, value, count);

    static float[] Numbers(IntPtr value, int count)
    {
        var read = new float[count];
        System.Runtime.InteropServices.Marshal.Copy(value, read, 0, count);
        return read;
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Action<object> played = Screens.Played;
        Func<IntPtr, Vector3, Vector3> directed = Moving.Directed;
        Moving.Directed = Objects.DirectionInTheWorld;
        Moving.Pushed = (own, force, mode) => told.Say("pushes", own.name, MapScripts.In(force), (int)mode);
        Objects.TurnsAreReal = true;
        Screens.Played = Screens.TellWhatPlays;
        Action[] undo =
        {
            Engine.Instead(typeof(MatchmakingHandler), new Action<MatchmakingHandler>(JoinRandomServer).Method),
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(BodyPart), new Hurt(TakeDamageWithParticle).Method),
        };
        answers.Row("AddForceByRay", 200, _ => Ray());
        answers.Row("AddJoints", 30, _ => TieAll());
        answers.Row("AttachObject", 100, _ => Attach());
        answers.Row("BluntCollision", 100, _ => Strike());
        answers.Row("CollisionParticle", 100, _ => Sprinkle());
        answers.Row("GoOnlineWhenTouched", 60, _ => GoOnline());
        answers.Row("PlayParticles", 60, _ => PlayAll());
        answers.Row("PlayParticlesFromAnimation", 30, _ => PlayEvents());
        answers.Row("SetPArticlesFree", 50, _ => SetFree());
        answers.Row("IsBeingThrown", 100, _ => Hit());
        answers.Row("AddShake", 200, _ => Shake());
        foreach (Action one in undo) one();
        Screens.Played = played;
        Objects.TurnsAreReal = false;
        Moving.Directed = directed;
        Moving.Pushed = pushed;
    }

    static void JoinRandomServer(MatchmakingHandler own) => told.Say("joins");

    static void AddShake(ScreenshakeHandler own, Vector3 direction) => told.Say("shakes", MapScripts.In(direction));

    static void TakeDamageWithParticle(BodyPart own, float damage, Vector3 at, Vector3 toward, Controller damager, DamageType type) =>
        told.Say("hurts", damage, MapScripts.In(at), MapScripts.In(toward), damager == null ? "nobody" : damager.name);

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Spot() => new Vector3(0f, (Dice.Roll(33) - 16) / 8f, (Dice.Roll(33) - 16) / 4f);

    static void Stand(GameObject own) => Objects.Stand(own, Spot(), Dice.Roll(1440) / 4f, Vector3.one);

    static void Ray()
    {
        Levels.Start();
        Stand(Objects.New("nobody"));
        GameObject fighter = Objects.New("fighter");
        bool stands = Dice.Chance(), isCarried = !stands || Dice.Chance();
        if (stands) On<Standing>(fighter);
        if (isCarried) On<Rigidbody>(fighter);
        On<Rigidbody>(Objects.In<Torso>(fighter, "torso").gameObject);
        GameObject on = Objects.In(fighter, "stream");
        var own = On<AddForceByRay>(on);
        own.range = 1f + Share(4f);
        own.force = Dice.Roll(900) / 7f;
        GameObject wall = Objects.New("wall");
        var met = On<BoxCollider>(wall);
        Objects.Send(own, "Start");
        for (int i = 0; i < 20; i++)
        {
            Stand(on);
            var standing = fighter.GetComponent<Standing>();
            if (stands) standing.gravity = Share(4f);
            bool isMet = !Dice.Chance(3);
            Vector3 at = Spot();
            casts = into =>
            {
                Texts.Hand(into, isMet ? met : null, 0f, at);
                return (byte)(isMet ? 1 : 0);
            };
            Objects.Send(own, "Update");
            told.Say(stands ? standing.gravity : 0f);
        }
    }

    static void TieAll()
    {
        Levels.Start();
        GameObject root = Objects.New("root");
        var own = On<AddJoints>(root);
        own.breakForce = Dice.Of(100f, Share(0.3f));
        Rigidbody[] rigs = Dice.Some(0, 4, at => On<Rigidbody>(Objects.In(root, "part " + at)));
        Objects.Send(own, "Start");
        told.Say(rigs.Select(rig => rig.GetComponent<ConfigurableJoint>()).Select(joint => joint == null ? "free" : joint.connectedBody.name).ToArray());
    }

    static void Attach()
    {
        Levels.Start();
        GameObject ball = Objects.New("ball");
        On<Rigidbody>(ball);
        bool hasALine = Dice.Chance();
        if (hasALine) Objects.In<LineRenderer>(ball, "chain");
        var own = On<AttachObject>(ball);
        own.limit = Share(8f);
        own.spring = Share(2f);
        Rigidbody[] others = { On<Rigidbody>(Objects.New("one")), On<Rigidbody>(Objects.New("two")) };
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            ball.transform.position = Spot();
            foreach (Rigidbody one in others) one.transform.position = Spot();
            if (Dice.Chance(4)) Answers.Call(own, "Attach", Dice.Of(others));
            Objects.Send(own, "Update");
            var joint = ball.GetComponent<ConfigurableJoint>();
            told.Say(joint == null ? "free" : joint.connectedBody.name, ball.GetComponents<ConfigurableJoint>().Length);
        }
    }

    public static Collision With(Collider shape, Rigidbody rig, Vector3 at)
    {
        var collision = new Collision();
        Answers.Set(collision, "m_Rigidbody", rig);
        Answers.Set(collision, "m_Collider", shape);
        object contact = new ContactPoint();
        Answers.Set(contact, "m_Point", at);
        Answers.Set(collision, "m_Contacts", new[] { (ContactPoint)contact });
        return collision;
    }

    static void Strike()
    {
        Levels.Start();
        GameObject ball = Objects.New("ball");
        var own = On<BluntCollision>(ball);
        own.specialEffect = Dice.Of("", "Attach");
        On<TeamHolder>(ball).team = Dice.Of(99, 0, 1);
        Objects.Send(own, "Start");
        Action<string, object> sends = Objects.Sends;
        Objects.Sends = (name, value) => told.Say(name, ((Component)value).name);
        for (int i = 0; i < 8; i++)
        {
            GameObject met = Objects.New("met " + i);
            bool isSolid = Dice.Chance(), isAPlayer = Dice.Chance();
            if (isAPlayer) On<Controller>(met).playerID = Dice.Roll(2);
            Rigidbody rig = isSolid ? On<Rigidbody>(met) : null;
            Answers.Call(own, "OnCollisionEnter", With(On<BoxCollider>(met), rig, Vector3.zero));
        }
        Objects.Sends = sends;
    }

    static void Sprinkle()
    {
        Levels.Start();
        GameObject wall = Objects.New("wall");
        var own = On<CollisionParticle>(wall);
        Objects.In<ParticleSystem>(wall, "dust");
        var shape = On<BoxCollider>(Objects.New("met"));
        Objects.Send(own, "Start");
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.1f), 0f);
            Objects.Send(own, "Update");
            if (Dice.Chance()) Answers.Call(own, "OnCollisionStay", With(shape, null, Spot()));
            Objects.EndAFrame();
        }
    }

    static void GoOnline()
    {
        Levels.Start();
        Answers.Set(typeof(MatchmakingHandler), "_instance", Objects.New<MatchmakingHandler>("lobby"));
        var own = Objects.New<GoOnlineWhenTouched>("door");
        GameObject player = Objects.New("player");
        On<Controller>(player);
        var hand = Objects.In<BoxCollider>(player, "hand");
        var crate = On<BoxCollider>(Objects.New("crate"));
        for (int i = 0; i < 10; i++)
        {
            int what = Dice.Roll(4);
            told.Say(what);
            if (what == 0) own.ConnectionFailed();
            else own.OnCollisionEnter(With(what == 1 ? crate : hand, null, Vector3.zero));
        }
        Answers.Set(typeof(MatchmakingHandler), "_instance", null);
    }

    static void PlayAll()
    {
        Levels.Start();
        GameObject root = Objects.New("root");
        if (Dice.Chance()) On<ParticleSystem>(root);
        foreach (int at in Dice.Some(0, 3, at => at)) Objects.In<ParticleSystem>(root, "part " + at);
        var own = On<PlayParticles>(root);
        Objects.Send(own, "Start");
        for (int i = 0; i < 6; i++)
        {
            if (Dice.Chance()) own.MoveAndGo(Spot());
            else own.GO();
            told.Say(MapScripts.In(root.transform.position));
        }
    }

    static UnityEvent Event(string text)
    {
        var made = new UnityEvent();
        made.AddListener(() => told.Say(text));
        return made;
    }

    static void PlayEvents()
    {
        Levels.Start();
        var own = Objects.New<PlayParticlesFromAnimation>("animated");
        own.event1 = Event("one");
        own.event2 = Event("two");
        for (int i = 0; i < 6; i++)
        {
            if (Dice.Chance()) own.Play1();
            else own.Play2();
        }
    }

    static void SetFree()
    {
        Levels.Start();
        GameObject root = Objects.New("root");
        GameObject[] parts = Dice.Some(0, 4, at =>
        {
            GameObject part = Objects.In<ParticleSystem>(root, "part " + at).gameObject;
            if (Dice.Chance(3)) On<RemovePart>(part);
            return part;
        });
        var own = On<SetPArticlesFree>(root);
        own.GO();
        foreach (GameObject part in parts) told.Say(part.name, part.transform.parent == null, part.GetComponents<RemoveAfterSeconds>().Select(one => one.time).ToArray());
    }

    static void Hit()
    {
        Levels.Start();
        Answers.Set(typeof(ScreenshakeHandler), "_instance", Objects.New<ScreenshakeHandler>("shakes"));
        GameObject[] players = { Objects.New("one"), Objects.New("two") };
        BodyPart[] limbs = players.Select(player =>
        {
            On<Controller>(player);
            On<CharacterInformation>(player);
            var limb = Objects.In<BodyPart>(player, "limb");
            On<Rigidbody>(limb.gameObject);
            On<BoxCollider>(limb.gameObject);
            return limb;
        }).ToArray();
        var crate = Objects.In<BoxCollider>(Objects.New("map"), "crate");
        var loose = On<BoxCollider>(Objects.New("loose"));
        GameObject thrown = Objects.New("thrown");
        On<Rigidbody>(thrown);
        var own = On<IsBeingThrown>(thrown);
        own.owner = players[0].GetComponent<Controller>();
        Objects.Send(own, "Start");
        for (int i = 0; i < 8; i++)
        {
            thrown.transform.position = Spot();
            Sounds.Speed = Spot();
            int what = Dice.Roll(4);
            Collider met = what < 2 ? limbs[what].GetComponent<BoxCollider>() : what == 2 ? crate : loose;
            met.gameObject.layer = Dice.Of(0, 0, 26, 27);
            Answers.Call(own, "OnCollisionEnter", With(met, met.GetComponent<Rigidbody>(), Vector3.zero));
            told.Say(players.Select(player => player.GetComponent<CharacterInformation>().sinceFallen).ToArray());
        }
        Objects.EndTheFrame();
        told.Say(own == null);
        Answers.Set(typeof(ScreenshakeHandler), "_instance", null);
    }

    static void Shake()
    {
        Levels.Start();
        Answers.Set(typeof(ScreenshakeHandler), "_instance", Objects.New<ScreenshakeHandler>("shakes"));
        Objects.New<Camera>("camera").transform.position = Spot();
        GameObject on = Objects.New("bullet");
        var own = On<AddShake>(on);
        own.directionToCamera = Share(8f);
        own.multiplier = Share(4f);
        own.secondsRequired = Share(20f);
        own.auto = Dice.Chance();
        own.worldDirection = Spot();
        own.localDirection = Spot();
        for (int i = 0; i < 20; i++)
        {
            Stand(on);
            if (i == 0) Objects.Send(own, "Start");
            else
            {
                float seconds = Dice.Of(1 / 64f, 1 / 60f, 1 / 30f);
                Objects.BeginAFrame(seconds, seconds);
                Objects.Send(own, "Update");
                own.Shake();
            }
        }
        Answers.Set(typeof(ScreenshakeHandler), "_instance", null);
    }
}
