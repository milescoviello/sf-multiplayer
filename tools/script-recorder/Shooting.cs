using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;

/// How a `Weapon` shoots: by itself and as a message says, with its reload, its spread, its push and what it makes.
static partial class Fighters
{
    static readonly HashSet<RayCastForward> Flown = new HashSet<RayCastForward>();
    static readonly List<Vector3> Shaken = new List<Vector3>();
    static bool isLost;
    static int taken;

    static void RecordTheShots(Answers answers)
    {
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Func<Vector3> sphere = Chat.InsideTheSphere;
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Moving.Pushed = Gather;
        Chat.InsideTheSphere = Objects.InsideTheSphere;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        Objects.TurnsAreReal = Objects.ChildrenTurnAlong = true;
        Action[] undo =
        {
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(Losing.AddShake).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting>(Losing.Dissarm).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting, int, GameObject>(Losing.PickUpWeapon).Method),
        };
        answers.Row("Weapon.Shoot", 400, _ => Shoot());
        foreach (Action one in undo) one();
        Objects.TurnsAreReal = Objects.ChildrenTurnAlong = false;
        Objects.LooksAlong = looks;
        Chat.InsideTheSphere = sphere;
        Moving.Pushed = pushed;
    }

    static class Losing
    {
        public static void AddShake(ScreenshakeHandler own, Vector3 direction) => Shaken.Add(direction);

        public static void Dissarm(Fighting own) => isLost = true;

        public static void PickUpWeapon(Fighting own, int id, GameObject weapon) => taken = id;
    }

    static GameObject Projectile()
    {
        GameObject shot = Objects.New("shot");
        var forward = (RayCastForward)Objects.Part(shot, typeof(RayCastForward));
        forward.speed = 80f;
        forward.mask = Dice.Of(-1, 255);
        forward.dontChangeMask = Dice.Chance(4);
        var collision = (ProjectileCollision)Objects.Part(shot, typeof(ProjectileCollision));
        collision.damage = 1 + Dice.Roll(90);
        collision.force = 500f;
        Objects.Shelve(shot);
        return shot;
    }

    static Weapon Rifle(GameObject fighter)
    {
        GameObject rifle = Objects.In(fighter, "rifle");
        Objects.Part(rifle, typeof(Rigidbody));
        Objects.In<Shoot>(rifle, "muzzle").transform.localPosition = new Vector3(0f, 0f, 1.2f);
        var own = (Weapon)Objects.Part(rifle, typeof(Weapon));
        own.swingEvent = new UnityEvent();
        own.readyToShootEvent = new UnityEvent();
        own.projectile = Projectile();
        own.cd = Dice.Of(0.05f, 0.1f);
        own.spread = Dice.Of(0f, 0.1f, 0.35f);
        own.screenShakeAmount = Dice.Of(0.2f, 0f, 1.7f);
        own.recoil = Dice.Of(0f, 5f, 33.3f);
        own.torsoRecoil = Dice.Of(0f, 5f, 700f);
        own.shotsBeforeReload = Dice.Of(0, 0, 2, 3);
        own.reloadTime = Dice.Of(0.3f, 1.7f);
        own.shootAllBullets = Dice.Chance(3);
        own.shoodDelay = Dice.Of(0f, 0f, 0.05f);
        own.fixAim = Dice.Chance(4);
        own.isCharged = Dice.Chance(3);
        own.maxChargeTime = Dice.Of(1f, 0.7f);
        own.currentCharge = Dice.Of(0.3f, 1f);
        own.isBossOnly = Dice.Chance(3);
        own.canNoChangePitch = Dice.Chance(3);
        own.pitchFix = Dice.Of(1f, 0.8f);
        own.volumeFix = Dice.Of(1f, 0.6f);
        own.clips = Clips(Dice.Roll(4));
        own.loseWeaponAfter = Dice.Of(0f, 0f, 0f, 0.4f);
        own.loseWeaponOnReload = Dice.Chance(3);
        own.cantShootNextFor = Dice.Of(0f, 2f);
        own.switchToWeaponOnDisable = Dice.Of(-1, 1);
        return own;
    }

    static void Shoot()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        Flown.Clear();
        isLost = false;
        taken = -1;
        GameObject fighter = All[0];
        Give<Standing>(fighter);
        fighter.GetComponent<Controller>().playerID = 0;
        GameManager.Instance.playersAlive = new List<Controller> { fighter.GetComponent<Controller>(), All[1].GetComponent<Controller>() };
        All[1].GetComponent<Controller>().canFly = Dice.Chance();
        All[1].GetComponent<CharacterInformation>().isDead = Dice.Chance(4);
        Weapon own = Rifle(fighter);
        own.gameObject.layer = 8;
        Objects.Send(own, "Awake");
        Answers.Set(own, "isSpamming", false);
        var fighting = fighter.GetComponent<Fighting>();
        var stand = fighter.GetComponent<Standing>();
        Transform aim = fighter.GetComponentInChildren<AimTarget>().transform;
        stand.gravity = Dice.Of(0f, 2f, 900f);
        AudioSource voice = fighter.GetComponentInChildren<AudioSource>();
        voice.pitch = voice.volume = 1f;
        for (int i = 0; i < 25 && !isLost; i++)
        {
            Objects.BeginAFrame(1 / 64f, 0f);
            Objects.Stand(own.gameObject, Spread(), Dice.Roll(360), Vector3.one);
            Objects.Stand(aim.gameObject, Vector3.zero, Dice.Roll(360), Vector3.one);
            fighting.counter = Dice.Of(0.07f, 0.2f, -0.1f);
            own.isActive = Dice.Chance(6);
            int what = Dice.Roll(4);
            told.Say(what);
            if (what == 0) own.Shoot(Heard);
            else if (what == 1) own.Shoot(Heard, true, Turned(), Spread());
            TellOfTheShots(own);
            if (isLost) break;
            Objects.Send(own, "Update");
            if (!isLost) Objects.GoOnWithTheRoutines();
            TellOfTheShots(own);
            if (isLost) break;
            Objects.EndAFrame();
            told.Say(fighting.counter, own.sinceShot, Answers.Get<int>(own, "currentShots"), Answers.Get<bool>(own, "isSpamming"), Answers.Get<bool>(own, "canShoot"), own.loseWeaponCurrentTime, own.secondsOfUseLeft, stand.gravity);
            told.Say(Thrust(own.GetComponent<Rigidbody>()), Thrust(PartOf(fighter, 2)), voice.pitch, voice.volume);
        }
    }

    static void Heard(Vector3 from, Vector3 toward, ushort syncIndex) => told.Say("sends", from.y, from.z, In(toward));

    static void TellOfTheShots(Weapon own)
    {
        foreach (RayCastForward one in Objects.Every<RayCastForward>().Where(one => one.gameObject.name == "shot(Clone)" && Flown.Add(one)).ToArray())
        {
            var collision = one.GetComponent<ProjectileCollision>();
            told.Say("flies", In(one.transform.position), Told(one.transform.rotation), (int)one.mask, one.speed, one.onlyBosses, collision.damage, collision.force, Index(collision.damager), one.GetComponent<TeamHolder>().team);
        }
        foreach (Vector3 shake in Shaken) told.Say("shakes", In(shake));
        Shaken.Clear();
        if (isLost) told.Say("disarms");
        if (taken != -1) told.Say("picks up", taken);
    }

    static int[] Told(Quaternion turn) => new[] { turn.x, turn.y, turn.z, turn.w }.Select(part => (int)Math.Floor(part * 4096.0 + 0.5)).ToArray();
}
