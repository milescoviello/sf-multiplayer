using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;

/// What a bullet does where it hits: `ProjectileCollision` and `ProjectileBounce` with fighters, pieces, things and walls.
static partial class Fighters
{
    const int Skull = 3;
    static readonly Vector3[] Normals = { Vector3.up, Vector3.down, Vector3.forward, Vector3.back, new Vector3(0f, 0.6f, 0.8f) };
    static bool hasWon;
    static int frozen;

    static void RecordTheHits(Answers answers)
    {
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Moving.Pushed = Gather;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        Objects.TurnsAreReal = Objects.ChildrenTurnAlong = true;
        Texts.BodyOf = own => own.GetComponent<Rigidbody>();
        Action<string, object> sends = Objects.Sends;
        Objects.Sends = (message, value) => frozen = message == "IceSpecial" ? 1 : 2;
        Action[] undo =
        {
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, byte, Vector3, ForceMode>(WithTheLimb.SendAddedForce).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer>(WonWithRicochet).Method),
            Engine.Instead(typeof(NetworkSyncableObject), new Action<NetworkSyncableObject, byte, Vector3, ForceMode>(ForceAdded).Method),
            Engine.Instead(typeof(DestructiblePiece), new Action<DestructiblePiece, Vector3, float, bool>(Collide).Method),
        };
        answers.Row("ProjectileCollision", 1500, _ => Hit());
        answers.Row("SpawnObject", 200, _ => LeaveSomething());
        foreach (Action one in undo) one();
        Objects.Sends = sends;
        Texts.BodyOf = own => null;
        Objects.TurnsAreReal = Objects.ChildrenTurnAlong = false;
        Objects.LooksAlong = looks;
        Moving.Pushed = pushed;
    }

    static void WonWithRicochet(NetworkPlayer own) => hasWon = true;

    static void ForceAdded(NetworkSyncableObject own, byte index, Vector3 force, ForceMode mode) => told.Say("adds a force", index, In(force), mode);

    static void LeaveSomething()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        for (int i = 0; i < All.Length; i++) All[i].GetComponent<Controller>().playerID = i;
        GameObject leaves = Objects.New("leaves");
        int count = 1 + Dice.Roll(3);
        for (int i = 0; i < count; i++)
        {
            var flies = Objects.In<RayCastForward>(leaves, "bullet");
            flies.mask = Dice.Of(-1, 255);
            flies.dontChangeMask = Dice.Chance(3);
        }
        GameObject shot = Objects.New("shot");
        var own = (SpawnObject)Objects.Part(shot, typeof(SpawnObject));
        own.obj = leaves;
        own.canOnlyBeCalledOnce = Dice.Chance();
        own.identityRotation = Dice.Chance();
        own.mirrorLayers = Dice.Chance();
        ((DamagerHolder)Objects.Part(shot, typeof(DamagerHolder))).damager = All[Dice.Roll(2)].GetComponent<Controller>();
        Objects.Send(own, "Start");
        var all = new List<GameObject>();
        Action<GameObject> cloned = Objects.Cloned;
        Objects.Cloned = all.Add;
        for (int i = 0; i < 3; i++)
        {
            Objects.Stand(shot, Spread(), Dice.Roll(360), Vector3.one);
            own.GO();
            foreach (GameObject one in all) told.Say("makes", In(one.transform.position), Told(one.transform.rotation), one.GetComponentsInChildren<RayCastForward>().Select(flies => (int)flies.mask).ToArray());
            told.Say(all.Count);
            all.Clear();
        }
        Objects.Cloned = cloned;
    }

    static ProjectileCollision Bullet()
    {
        GameObject bullet = Objects.New(Dice.Chance(4) ? "BulletSniper" : "Bullet");
        Objects.In<ParticleSystem>(bullet, "sparks");
        Objects.Part(bullet, typeof(AudioSource));
        var forward = (RayCastForward)Objects.Part(bullet, typeof(RayCastForward));
        forward.speed = Dice.Of(80f, 33.3f);
        forward.mask = 255;
        var own = (ProjectileCollision)Objects.Part(bullet, typeof(ProjectileCollision));
        own.hitEvent = new UnityEvent();
        own.force = Dice.Of(500f, 21.7f);
        own.torsoForce = Dice.Of(0f, 0f, 55.5f);
        own.damage = Dice.Of(5f, 33.3f, 90f);
        own.secondsToReachFullDamage = Dice.Of(0f, 0f, 0.07f);
        own.hardDamageScale = Dice.Chance();
        own.neverStop = Dice.Chance(4);
        own.stopMovingWhenHitSomething = Dice.Chance(10);
        Answers.Set(own, "m_GiveLocalDamageOnly", Dice.Chance(5));
        own.secondsToDestroyAfterCollision = float.PositiveInfinity;
        own.SpecialEffect = Dice.Chance(4) ? "IceSpecial" : string.Empty;
        own.clips = Clips(1 + Dice.Roll(3));
        own.clips2 = Clips(Dice.Roll(3));
        if (Dice.Chance(3)) ((Gravity)Objects.Part(bullet, typeof(Gravity))).force = Dice.Roll(90) / 7f;
        if (Dice.Chance(4))
        {
            var bounce = (ProjectileBounce)Objects.Part(bullet, typeof(ProjectileBounce));
            bounce.bounceEvent = new UnityEvent();
            bounce.bounces = Dice.Of(0, 1, 5);
            bounce.loseTeamOnBounce = Dice.Chance();
            Objects.Send(bounce, "Start");
        }
        int damager = Dice.Roll(3);
        if (damager < 2) own.damager = All[damager].GetComponent<Controller>();
        Objects.Send(own, "Start");
        return own;
    }

    static Rigidbody Struck(string name, Type part)
    {
        GameObject own = Objects.New(name);
        foreach (Type one in new[] { typeof(Rigidbody), typeof(BoxCollider), typeof(RigidBodyIndexHolder), part }) Objects.Part(own, one);
        own.GetComponent<RigidBodyIndexHolder>().InitIndex(9);
        return own.GetComponent<Rigidbody>();
    }

    static void GiveASkull(GameObject own)
    {
        GameObject skull = Objects.In<Head>(own, "skull").gameObject;
        foreach (Type part in new[] { typeof(Rigidbody), typeof(BodyPart), typeof(RigidBodyIndexHolder) }) Objects.Part(skull, part);
        skull.GetComponent<RigidBodyIndexHolder>().InitIndex(Skull);
        var flesh = skull.GetComponent<BodyPart>();
        flesh.multiplier = (1 + Dice.Roll(8)) / 3f;
        Answers.Call(flesh, "Start");
        Answers.Call(flesh, "OnEnable");
        foreach (Rigidbody rig in own.GetComponentsInChildren<Rigidbody>())
        {
            Objects.Part(rig.gameObject, typeof(BoxCollider));
            rig.gameObject.layer = 8 + Array.IndexOf(All, own);
        }
        Give<CharacterStats>(own);
        var blocks = own.GetComponent<BlockHandler>();
        blocks.isBlocking = Dice.Chance();
        blocks.blockForce = Dice.Roll(9) / 2f;
        blocks.blockAngle = new Vector3(0f, Rush(), Rush());
        blocks.sinceBlockStart = Dice.Of(0.1f, 0.1f, 0.4f);
    }

    static Rigidbody LimbOf(GameObject own, int part) => part == Skull ? own.GetComponentInChildren<Head>().GetComponent<Rigidbody>() : PartOf(own, part);

    static void Hit()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        Answers.Set(typeof(SteamStatsAndAchievements), "PersistentMemory", new MemoryBucket());
        Answers.Set(typeof(MultiplayerManager), "mMatchmakingHandler", null);
        foreach (GameObject one in All) GiveASkull(one);
        hasWon = false;
        Rigidbody box = Struck("box", typeof(NetworkSyncableObject)), breaks = Struck("piece", typeof(DestructiblePiece));
        GameObject wall = Objects.New("wall");
        Objects.Part(wall, typeof(BoxCollider));
        ProjectileCollision own = Bullet();
        for (int i = 0; i < 3; i++)
        {
            Objects.BeginAFrame(1 / 64f, 0f);
            Objects.Send(own, "Update");
            Objects.Stand(own.gameObject, Spread(), Dice.Roll(360), Vector3.one);
            Thrusts.Clear();
            frozen = 0;
            hasWon = false;
            int struck = Dice.Roll(11);
            GameObject who = All[Dice.Roll(2)];
            Rigidbody met = struck < 8 ? LimbOf(who, struck % 4) : struck == 8 ? box : struck == 9 ? breaks : null;
            mass = Dice.Of(1f, 2f, 8f, 64f, 128f);
            isKinematic = struck >= 8 && Dice.Chance(3);
            object hit = new RaycastHit();
            Answers.Set(hit, "m_Point", Spread());
            Answers.Set(hit, "m_Normal", Dice.Of(Normals));
            Answers.Set(hit, "m_Collider", met == null ? wall.GetComponent<BoxCollider>() : met.GetComponent<BoxCollider>());
            bool turnsBack = own.HitObject((RaycastHit)hit);
            isKinematic = false;
            TellOfTheHit(own, turnsBack, met);
            foreach (GameObject one in All)
            {
                TellOfTheBlow(one);
                told.Say(Thrust(LimbOf(one, Skull)), one.GetComponent<CharacterStats>().bulletsHit, one.GetComponent<CharacterStats>().bulletsMissed);
            }
            Objects.EndAFrame();
        }
    }

    static void TellOfTheHit(ProjectileCollision own, bool turnsBack, Rigidbody met)
    {
        var forward = own.GetComponent<RayCastForward>();
        var bounce = own.GetComponent<ProjectileBounce>();
        told.Say(turnsBack, In(own.transform.position), Told(own.transform.rotation), (int)forward.mask, forward.enabled, Answers.Get<bool>(own, "done"), bounce == null || Objects.IsDoomed(bounce) ? "flies" : "bounces " + bounce.bounces);
        told.Say(met == null ? "nothing" : Thrust(met), hasWon, SteamStatsAndAchievements.PersistentMemory.Copy<int>("STAT_SniperKills").GetValue(0), frozen, Unlocked.OrderBy(one => one).Select(one => one.ToString()).ToArray());
    }
}
