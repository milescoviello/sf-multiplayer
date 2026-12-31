using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using UnityEngine;

/// Arms that reach for a player, things that hurt whoever they strike, and small scripts of the camera, of particles and of
/// what is switched off in the game.
static class Rest
{
    static Answers told;
    static Color background;

    delegate void Give(IntPtr own, IntPtr value);
    delegate bool Hurt(HealthHandler own, float damage, Controller damager, DamageType type, bool playParticles, Vector3 at, Vector3 toward);

    public static void Begin()
    {
        Engine.On("Camera::INTERNAL_get_backgroundColor", new Give((own, value) => Marshal.Copy(new[] { background.r, background.g, background.b, background.a }, 0, value, 4)));
        Engine.On("Camera::INTERNAL_set_backgroundColor", new Give((own, value) => background = (Color)Marshal.PtrToStructure(value, typeof(Color))));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) => told.Say("pushes", own.name, MapScripts.In(force), (int)mode);
        Objects.TurnsAreReal = true;
        Func<IntPtr, IntPtr, IntPtr, byte> meets = Texts.Meets;
        Action[] undo =
        {
            Engine.Instead(typeof(HealthHandler), new Hurt(TakeDamage).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, byte, Vector3, ForceMode>(SendAddedForce).Method),
            Engine.Instead(typeof(MusicHandler), new Action<MusicHandler>(StartMusic).Method),
        };
        answers.Row("ReachForPlayer", 200, _ => Reach());
        answers.Row("CollisionDamage", 100, _ => Ram());
        answers.Row("LaserSpecialBehaviour", 100, _ => Shine());
        answers.Row("ScaleRandomGameObjects", 60, _ => ScaleThem());
        answers.Row("DisableIfPlayed", 10, _ => Skip());
        answers.Row("SetTargetFrameRate", 20, _ => SetTheRate());
        answers.Row("CameraColor", 60, _ => Paint());
        foreach (Action one in undo) one();
        Texts.Meets = meets;
        Objects.TurnsAreReal = false;
        Moving.Pushed = pushed;
    }

    static bool TakeDamage(HealthHandler own, float damage, Controller damager, DamageType type, bool playParticles, Vector3 at, Vector3 toward)
    {
        told.Say("hurts", own.name, damage);
        return true;
    }

    static void SendAddedForce(NetworkPlayer own, byte index, Vector3 force, ForceMode mode) => told.Say("sends", index, MapScripts.In(force), (int)mode);

    static void StartMusic(MusicHandler own) => told.Say("music");

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Spot() => new Vector3(0f, (Dice.Roll(33) - 16) / 8f, (Dice.Roll(33) - 16) / 8f);

    static void Reach()
    {
        Levels.Start();
        GameObject zombie = Objects.New("zombie"), player = Objects.New("player");
        var ai = On<AI>(zombie);
        var info = On<CharacterInformation>(zombie);
        On<HealthHandler>(player);
        var target = Objects.In<Rigidbody>(player, "torso");
        GameObject hand = Objects.In(zombie, "hand");
        On<Rigidbody>(hand);
        var own = On<ReachForPlayer>(hand);
        own.force = Dice.Roll(900) / 7f;
        own.selfForce = Dice.Roll(900) / 7f;
        own.damage = Dice.Of(0f, Share(8f));
        own.range = Share(8f);
        Objects.Send(own, "Start");
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(0.02f, 0.02f);
            if (Dice.Chance(4)) hand.transform.position = Spot();
            if (Dice.Chance(6)) target.transform.position = Spot();
            if (Dice.Chance(12)) ai.target = ai.target == null ? target : null;
            info.isDead = Dice.Chance(12);
            Objects.Send(own, "FixedUpdate");
            told.Say(Answers.Get<float>(own, "dmgCounter"));
        }
    }

    static void Ram()
    {
        Levels.Start();
        bool isOnline = Dice.Chance();
        Options.Network(isOnline, Dice.Chance(), isPublic: false);
        GameObject rocket = Objects.New("rocket"), player = Objects.New("player"), crate = Objects.New("crate");
        On<Rigidbody>(rocket);
        On<HealthHandler>(player);
        On<NetworkPlayer>(player);
        GameObject torso = Objects.In<Torso>(player, "torso").gameObject;
        On<Rigidbody>(torso);
        Answers.Set(On<RigidBodyIndexHolder>(torso), "mIndex", (byte)4);
        var limb = On<BoxCollider>(torso);
        var wall = On<BoxCollider>(crate);
        var own = On<CollisionDamage>(rocket);
        own.damage = Share(0.3f);
        own.force = Share(0.7f);
        own.selfForce = Share(0.7f);
        Objects.Send(own, "Start");
        for (int i = 0; i < 6; i++)
        {
            rocket.transform.position = Spot();
            torso.transform.position = Spot();
            Collider met = Dice.Of<Collider>(limb, limb, wall);
            var collision = new Collision();
            Answers.Set(collision, "m_Collider", met);
            Answers.Set(collision, "m_Rigidbody", met.GetComponent<Rigidbody>());
            Answers.Call(own, "OnCollisionEnter", collision);
        }
    }

    static void Shine()
    {
        Levels.Start();
        GameObject laser = Objects.New("laser");
        var own = On<LaserSpecialBehaviour>(laser);
        var wall = On<BoxCollider>(Objects.New("wall"));
        Transform target = Objects.New("sparks").transform;
        if (!Dice.Chance(3)) own.targetToPosition = target;
        for (int i = 0; i < 10; i++)
        {
            Objects.Stand(laser, Spot(), Dice.Roll(1440) / 4f, new Vector3(Share(4f), Share(4f), 1f));
            bool isMet = !Dice.Chance(3);
            Vector3 at = Spot();
            Texts.Meets = (from, along, into) =>
            {
                Texts.Hand(into, isMet ? wall : null, 0f, at);
                return (byte)(isMet ? 1 : 0);
            };
            Objects.Send(own, "LateUpdate");
            told.Say(MapScripts.In(laser.transform.localScale), MapScripts.In(target.position));
        }
    }

    static void ScaleThem()
    {
        Levels.Start();
        var manager = Objects.New<GameManager>("game");
        Answers.Set(typeof(GameManager), "_instance", manager);
        GameObject map = Objects.New("map");
        manager.currentMapInfo = Dice.Chance(6) ? null : On<MapInfo>(map);
        for (int i = 0; i < 4; i++) Objects.In(map, "part " + i).SetActive(!Dice.Chance(4));
        var known = new HashSet<Scaler>();
        var own = Objects.New<ScaleRandomGameObjects>("scaler");
        Objects.Send(own, "Start");
        for (int i = 0; i < 20; i++)
        {
            float seconds = Dice.Of(1 / 64f, 0.125f, 0.25f);
            Objects.BeginAFrame(seconds, seconds);
            manager.matchTime = Dice.Of(1f, 3f, 3f, 3f);
            Objects.Send(own, "Update");
            foreach (Scaler made in Objects.Every<Scaler>().Where(known.Add).ToArray())
                told.Say(made.name, made.GetComponents<Spin>().Last().spinVector.x, made.speed);
            told.Say(Answers.Get<float>(own, "counter"));
        }
        Answers.Set(typeof(GameManager), "_instance", null);
    }

    static void Skip()
    {
        Levels.Start();
        Objects.New<MusicHandler>("music");
        var own = Objects.New<DisableIfPlayed>("intro");
        DisableIfPlayed.hasPlayed = Dice.Chance();
        Objects.Send(own, "Start");
        told.Say(own.gameObject.activeSelf);
        DisableIfPlayed.hasPlayed = false;
    }

    static void SetTheRate()
    {
        Levels.Start();
        PlayerPrefs.DeleteKey("Framerate");
        if (!Dice.Chance(4)) PlayerPrefs.SetInt("Framerate", Dice.Roll(9) - 1);
        Options.rate = "none";
        Objects.Send(Objects.New<SetTargetFrameRate>("game"), "Start");
        told.Say(Options.rate);
        PlayerPrefs.DeleteKey("Framerate");
    }

    static Color Hue() => new Color(Share(16f), Share(16f), Share(16f), Share(16f));

    static void Paint()
    {
        Levels.Start();
        var camera = Objects.New<Camera>("camera");
        var own = On<CameraColor>(camera.gameObject);
        own.colors = new[] { Hue(), Hue() };
        background = Hue();
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            float seconds = Dice.Of(1 / 64f, 1 / 60f, 0.25f);
            Objects.BeginAFrame(seconds, seconds);
            own.currentColor = Dice.Roll(2);
            Objects.Send(own, "Update");
            told.Say(background.r, background.g, background.b, background.a);
        }
    }
}
