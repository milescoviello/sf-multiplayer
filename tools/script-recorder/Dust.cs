using System;
using System.Linq;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using UnityEngine;

/// Scripts that let particles fly, color and turn them, and the weapons that look different while nobody can take them.
static class Dust
{
    static readonly Material[] Paints = new Material[4];
    static Answers told;
    static string tinted;

    delegate bool Hurt(HealthHandler own, float damage, Controller damager, DamageType type, bool playParticles, Vector3 at, Vector3 toward);
    delegate void SetColor(IntPtr own, IntPtr color);

    public static void Begin()
    {
        Engine.On("ParticleSystem::INTERNAL_set_startColor", new SetColor((own, color) =>
        {
            var parts = new float[4];
            Marshal.Copy(color, parts, 0, parts.Length);
            tinted = string.Join(",", parts.Select(MapScripts.Word).ToArray());
        }));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        for (int i = 0; i < Paints.Length; i++)
        {
            Paints[i] = (Material)FormatterServices.GetUninitializedObject(typeof(Material));
            Menus.Paints[Paints[i]] = new[] { i / 4f, 0.5f, 1f - i / 4f, 1f };
        }
        Action<object> played = Screens.Played;
        Action<object[]> heard = Sounds.Told;
        Screens.Played = Screens.TellWhatPlays;
        Sounds.Told = words => told.Say("plays", ((AudioClip)words[2]).name, (float)words[3]);
        Objects.TurnsAreReal = true;
        var looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        answers.Row("FootDust", 150, _ => Step());
        answers.Row("ParticleTrigger", 150, _ => Rustle());
        answers.Row("EnableParticleIfActive", 60, _ => Glow());
        answers.Row("SetParticleColor", 100, _ => Tint());
        answers.Row("MimicRotationParticle", 60, _ => Turn());
        answers.Row("GhostGun", 100, _ => Haunt());
        Action undo = Engine.Instead(typeof(HealthHandler), new Hurt(TakeDamage).Method);
        answers.Row("BombSpawn", 100, _ => Explode());
        undo();
        Objects.LooksAlong = looks;
        Objects.TurnsAreReal = false;
        Sounds.Told = heard;
        Screens.Played = played;
    }

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static Vector3 Spot() => new Vector3(0f, (Dice.Roll(33) - 16) / 8f, (Dice.Roll(33) - 16) / 4f);

    static Collision With(GameObject met, bool isSolid)
    {
        var collision = new Collision();
        Answers.Set(collision, "m_Rigidbody", isSolid ? On<Rigidbody>(met) : null);
        Answers.Set(collision, "m_Collider", On<BoxCollider>(met));
        object contact = new ContactPoint();
        Answers.Set(contact, "m_Normal", Spot());
        Answers.Set(contact, "m_Point", Spot());
        Answers.Set(collision, "m_Contacts", new[] { (ContactPoint)contact });
        return collision;
    }

    static void Step()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter"), other = Objects.New("other");
        foreach (GameObject one in new[] { fighter, other }) On<Controller>(one);
        ParticleSystem dust = On<ParticleSystem>(Objects.In<FootParticle>(fighter, "dust").gameObject);
        var own = On<FootDust>(Objects.In(fighter, "knee"));
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            int what = Dice.Roll(4);
            GameObject met = what == 0 ? Objects.In(fighter, "arm " + i) : what == 1 ? Objects.In(other, "arm " + i) : Objects.New("ground " + i);
            dust.transform.position = Vector3.zero;
            Screens.ForgetWhatPlays();
            Answers.Call(own, "OnCollisionEnter", With(met, isSolid: what != 2));
            if (dust.transform.position != Vector3.zero) told.Say(MapScripts.In(dust.transform.position));
        }
    }

    static string TurnOf(Quaternion turn) => string.Join(",", new[] { turn.x, turn.y, turn.z, turn.w }.Select(MapScripts.Word).ToArray());

    static void Rustle()
    {
        Levels.Start();
        GameObject bush = Objects.New("bush");
        var own = On<ParticleTrigger>(bush);
        On<AudioSource>(bush);
        own.part = Objects.In<ParticleSystem>(bush, "leaves");
        own.multiplier = Dice.Roll(17) / 80f;
        own.cap = Dice.Roll(7);
        own.clips = Dice.Some(0, 2, at => Sounds.Clip("rustle " + at));
        Objects.Send(own, "Start");
        var stone = On<BoxCollider>(Objects.New("stone"));
        GameObject body = Objects.New("body");
        On<Rigidbody>(body);
        var limb = On<BoxCollider>(body);
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.3f), 0f);
            Objects.Send(own, "Update");
            Sounds.Speed = Dice.Chance(4) ? Vector3.zero : Spot() * Dice.Of(1f, 5f);
            Answers.Call(own, "OnTriggerStay", Dice.Chance(5) ? stone : limb);
            told.Say(TurnOf(own.part.transform.rotation));
            Objects.EndAFrame();
        }
        Sounds.Speed = Vector3.zero;
    }

    static void Glow()
    {
        Levels.Start();
        GameObject weapon = Objects.New("weapon");
        var held = On<Weapon>(weapon);
        var own = On<EnableParticleIfActive>(Objects.In(weapon, "flames"));
        own.parts = Dice.Some(0, 3, at => Objects.In<ParticleSystem>(weapon, "flame " + at));
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            bool isPutAway = Dice.Chance(4);
            held.isActive = Dice.Chance();
            Objects.Send(own, isPutAway ? "OnDisable" : "Update");
            told.Say(own.parts.Select(part => MapScripts.IsOn(part)));
        }
    }

    static void Tint()
    {
        Levels.Start();
        GameObject root = Objects.New("root");
        GameObject on = Objects.In<ParticleSystem>(root, "drops").gameObject;
        var own = On<SetParticleColor>(on);
        own.setMaterialInstead = Dice.Chance();
        ParticleSystemRenderer drawn = Dice.Chance(4) ? null : On<ParticleSystemRenderer>(on);
        CharacterInformation information = Dice.Chance() ? On<CharacterInformation>(root) : null;
        LineRenderer line = Dice.Chance(4) ? null : Objects.In<LineRenderer>(root, "line");
        Material mine = Paints[Dice.Roll(4)], ofTheLine = Paints[Dice.Roll(4)];
        if (information != null) information.myMaterial = mine;
        if (line != null) Menus.Drawn[line] = ofTheLine;
        tinted = null;
        if (drawn != null) Menus.Drawn[drawn] = null;
        Objects.Send(own, "Start");
        Material taken = drawn == null ? null : Menus.Drawn[drawn];
        told.Say(tinted != null ? tinted : (object)taken != null ? "paint " + Array.IndexOf(Paints, taken) : "stays");
    }

    static void Turn()
    {
        Levels.Start();
        GameObject on = Objects.New("bullet");
        On<ParticleSystem>(on);
        var own = On<MimicRotationParticle>(on);
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            Objects.Stand(on, Vector3.zero, Dice.Roll(1440) / 4f, Vector3.one);
            Objects.Send(own, "Update");
        }
    }

    static void Haunt()
    {
        Levels.Start();
        GameObject gun = Objects.New("gun");
        var pickUp = On<WeaponPickUp>(gun);
        var own = On<GhostGun>(gun);
        Renderer[] parts = Dice.Some(1, 3, at => (Renderer)Objects.In<MeshRenderer>(gun, "part " + at));
        foreach (Renderer part in parts) Menus.Drawn[part] = Paints[0];
        own.on = Paints[1];
        own.off = Paints[2];
        Objects.Send(own, "Start");
        for (int i = 0; i < 20; i++)
        {
            pickUp.cantBePickledUpFor = Dice.Of(0f, 0.5f, -0.1f);
            Objects.Send(own, "Update");
            told.Say(parts.Select(part => Array.IndexOf(Paints, Menus.Drawn[part])));
        }
    }

    static bool TakeDamage(HealthHandler own, float damage, Controller damager, DamageType type, bool playParticles, Vector3 at, Vector3 toward)
    {
        told.Say("hurts", own.name, damage);
        return true;
    }

    static float Along() => (Dice.Roll(33) - 16) / 4f;

    static void Explode()
    {
        Levels.Start();
        GameObject bomb = Objects.New("bomb");
        var counts = On<SpawnObjectAfterDelay>(bomb);
        var own = On<BombSpawn>(bomb);
        var number = Objects.In<TMPro.TextMeshPro>(bomb, "number");
        counts.secondsBeforeSpawn = Dice.Roll(200) / 9f;
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            counts.secondsBeforeSpawn -= Dice.Of(0.1f, 0.5f, 1f);
            Objects.Send(own, "Update");
            told.Say("shows", number.text);
        }
        bomb.transform.position = new Vector3(0f, 5f, Along());
        foreach (int player in Dice.Some(1, 4, at => at))
        {
            GameObject fighter = Objects.New("player " + player);
            On<HealthHandler>(fighter);
            Objects.In<Head>(fighter, "head").transform.position = new Vector3(0f, 1f, Along());
        }
        Answers.Call(own, "OnDestroy");
    }
}
