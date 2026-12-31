using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// Fighters without a player: how `AI` moves, aims and attacks, how `HoardHandler` sends them in, and how they go.
static class Computers
{
    static Answers told;

    delegate void Give(IntPtr own, IntPtr value);

    public static void Begin()
    {
        Engine.On("Rigidbody::INTERNAL_get_position", new Give((own, value) => Objects.Write(value, ((Rigidbody)Engine.At(own)).transform.position)));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        Action[] undo =
        {
            Engine.Instead(typeof(Controller), new Action<Controller, float>(Move).Method),
            Engine.Instead(typeof(Controller), new Action<Controller, bool, bool>(Jump).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting>(Attack).Method),
            Engine.Instead(typeof(Controller), new Action<Controller, bool>(SetCollision).Method),
        };
        answers.Row("AI", 150, _ => Think());
        answers.Row("HoardHandler", 80, _ => SendIn());
        answers.Row("RemoveAI", 10, _ => Go());
        foreach (Action one in undo) one();
        Objects.LooksAlong = looks;
    }

    static void Move(Controller own, float direction) => told.Say("moves", direction);

    static void Jump(Controller own, bool force, bool forceWallJump) => told.Say("jumps");

    static void Attack(Fighting own) => told.Say("attacks");

    static void SetCollision(Controller own, bool isOn) => told.Say("collides with others", isOn);

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Somewhere() => new Vector3(0f, Share(2f) - 4f, Share(1f) - 8f);

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static void Think()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        var own = On<AI>(fighter);
        Answers.Set(On<Controller>(fighter), "fighting", On<Fighting>(fighter));
        var info = On<CharacterInformation>(fighter);
        var movement = On<Movement>(fighter);
        var fighting = fighter.GetComponent<Fighting>();
        Transform head = Objects.In<Head>(fighter, "head").transform;
        Transform aimer = Objects.In(fighter, "aimer").transform;
        Objects.In<AimTarget>(aimer.gameObject, "target");
        var handler = Objects.New<ControllerHandler>("players");
        Answers.Set(typeof(ControllerHandler), "_instance", handler);
        Rigidbody[] torsos = Dice.Some(0, 3, at =>
        {
            var player = Objects.New<Controller>("player " + at);
            On<CharacterInformation>(player.gameObject);
            handler.players.Add(player);
            var torso = Objects.In<Torso>(player.gameObject, "torso");
            return On<Rigidbody>(torso.gameObject);
        });
        Transform somewhere = Objects.New("somewhere").transform;
        movement.forceMultiplier = Dice.Roll(900) / 7f;
        own.range = Share(4f);
        own.canAttack = !Dice.Chance(5);
        own.heightRange = Dice.Chance() ? float.PositiveInfinity : Share(8f);
        own.preferredRange = Dice.Of(0f, Share(8f));
        own.jumpOffset = Share(8f);
        own.targetingSmoothing = Dice.Of(0f, Share(4f));
        own.velocitySmoothnes = Dice.Of(0f, 2f, Share(4f));
        own.goForGuns = Dice.Chance();
        own.dontAimWhenAttacking = Dice.Chance();
        own.startAttackDelay = Dice.Of(0f, Share(16f));
        Objects.Send(own, "Start");
        told.Say(movement.forceMultiplier);
        WeaponPickUp gun = null;
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.1f), 0f);
            if (Dice.Chance(4)) head.position = Somewhere();
            foreach (Rigidbody torso in torsos)
            {
                if (Dice.Chance(4)) torso.transform.position = Somewhere();
                if (Dice.Chance(20))
                {
                    var one = torso.transform.root.GetComponent<CharacterInformation>();
                    one.isDead = !one.isDead;
                }
            }
            if (Dice.Chance(12))
            {
                if (gun == null)
                {
                    gun = Objects.New<WeaponPickUp>("gun");
                    On<Rigidbody>(gun.gameObject);
                    gun.transform.position = Dice.Chance(4) ? new Vector3(0f, 12f, 0f) : Somewhere();
                }
                else UnityEngine.Object.Destroy(gun.gameObject);
            }
            Objects.EndTheFrame();
            if (Dice.Chance(12)) own.behaviourTarget = own.behaviourTarget == null ? somewhere : null;
            if (Dice.Chance(8)) somewhere.position = Dice.Chance(4) ? Vector3.zero : Somewhere();
            fighting.isSwinging = Dice.Chance(4);
            if (Dice.Chance(12))
            {
                fighting.weapon = fighting.weapon == null ? On<Weapon>(Objects.New("weapon")) : null;
                if (fighting.weapon != null) fighting.weapon.isGun = Dice.Chance();
            }
            info.paceState = Dice.Roll(3);
            Objects.Send(own, "Update");
            told.Say(Touching.Text(aimer.forward), info.paceState, own.attacking, own.reactionTime, own.startAttackDelay, Answers.Get<float>(own, "velocity"),
                Answers.Get<float>(own, "counter"), Answers.Get<float>(own, "reactionCounter"),
                own.target == null ? "nobody" : own.target.transform.root.name);
        }
        Answers.Set(typeof(ControllerHandler), "_instance", null);
    }

    static GameObject Unit(string name)
    {
        GameObject unit = Objects.New(name);
        On<Controller>(unit);
        On<CharacterInformation>(unit);
        Objects.In<LineRenderer>(unit, "line");
        Objects.In<SpriteRenderer>(unit, "face");
        Objects.Shelve(unit);
        return unit;
    }

    static void SendIn()
    {
        Levels.Start();
        Objects.Tell = text => { };
        var own = Objects.New<HoardHandler>("spawner");
        own.mat = Objects.Bare<Material>("paint");
        Menus.Paints[own.mat] = new[] { Share(16f), Share(16f), Share(16f), 1f };
        own.character = Unit("character");
        own.waves = Dice.Chance(3);
        own.waveUnits = Dice.Roll(4);
        own.spawn = Somewhere();
        own.randomSpawn = new Vector3(Share(8f), Share(8f), Share(2f));
        own.unitWaves = Dice.Some(1, 3, wave => new HoardHandler.Wave { units = Dice.Some(1, 3, at => Unit("unit " + wave + at)) });
        MapInfo.canSpawnBots = !Dice.Chance(3);
        Objects.Send(own, "Start");
        for (int i = 0; i < 30; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.1f), 0f);
            own.specificNumber = Dice.Roll(4);
            if (Dice.Chance(12)) told.Try("sends a wave", own.Spawn);
            var alive = Answers.Get<List<Controller>>(own, "charactersAlive");
            if (alive.Count > 0 && Dice.Chance(5)) own.RemoveAI(alive[Dice.Roll(alive.Count)]);
            Objects.Send(own, "Update");
            Objects.GoOnWithTheRoutines();
            told.Say(alive.Count, Answers.Get<int>(own, "CurrentWave"), Objects.HowManyWait);
            if (alive.Count > 0)
            {
                Controller last = alive[alive.Count - 1];
                told.Say(last.name, Touching.Text(last.transform.position), last.isAI, last.playerID, last.GetComponent<CharacterInformation>().myMaterial.name,
                    Menus.Drawn[last.GetComponentInChildren<LineRenderer>()].name, last.GetComponentInChildren<SpriteRenderer>().color.b);
            }
            Objects.EndAFrame();
        }
    }

    static void Go()
    {
        Levels.Start();
        Objects.Tell = text => told.Say(text);
        GameObject fighter = Objects.New("fighter");
        var own = On<RemoveAI>(fighter);
        BoxCollider[] limbs = Dice.Some(0, 2, at => Objects.In<BoxCollider>(fighter, "limb " + at));
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            Objects.BeginAFrame(Dice.Of(0.3f, 0.5f), 0f);
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(fighter != null, Objects.HowManyWait, limbs.Where(limb => limb != null).Select(limb => MapScripts.IsOn(limb)));
        }
        Objects.Tell = text => { };
    }
}
