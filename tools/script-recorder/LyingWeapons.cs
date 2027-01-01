using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// Weapons that lie around: how `WeaponPickUp` hovers, strikes and stays locked, and when a `BodyPart` takes one.
static partial class Fighters
{
    const int Hollow = 20;
    static readonly string[] Parts = { "flesh", "gun", "torso" };
    static readonly Dictionary<Rigidbody, Vector3[]> Thrusts = new Dictionary<Rigidbody, Vector3[]>();
    static readonly HashSet<DestructiblePiece> Dented = new HashSet<DestructiblePiece>();
    static WeaponPickUp lying;
    static BoxCollider bar, ground;
    static bool isAboveTheGround, registers;
    static Collider met;
    static Vector3 metAt;

    delegate void Move(IntPtr own, IntPtr to);
    delegate void Switch(IntPtr own, byte on);

    static void RecordWhatLies(Answers answers)
    {
        Func<IntPtr, IntPtr, IntPtr, byte> meets = Texts.Meets;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Func<Vector3> sphere = Chat.InsideTheSphere;
        Chat.InsideTheSphere = Objects.InsideTheSphere;
        Engine.On("Rigidbody::INTERNAL_CALL_MovePosition", new Move((own, to) => ((Rigidbody)Engine.At(own)).transform.position = Objects.Read(to)));
        Objects.StandsStill = (own, on) => told.Say("stands still", on);
        Texts.Meets = (from, along, into) => MeetTheGround(Objects.Read(from), into);
        Moving.Pushed = Gather;
        Action[] undo =
        {
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, byte, Vector3, ForceMode>(WithTheLimb.SendAddedForce).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager, Vector2, WeaponPickUp>(AddPreSpawnedWeapon).Method),
            Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager, ushort, byte>(RequestWeaponPickUp).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting, int, GameObject>(PickUpWeapon).Method),
            Engine.Instead(typeof(SetMovementAbility), new Action<SetMovementAbility, int>(SetAbility).Method),
            Engine.Instead(typeof(Blink), new Action<Blink, GameObject>(LeaveTrail).Method),
            Engine.Instead(typeof(DestructiblePiece), new Action<DestructiblePiece, Vector3, float, bool>(Collide).Method),
        };
        answers.Row("WeaponPickUp", 300, _ => Lie());
        answers.Row("InitWeaponPickUpOnAwake", 200, _ => Register());
        answers.Row("BodyPart.OnCollisionEnter", 1500, _ => Take());
        Texts.BodyOf = own => own.GetComponent<Rigidbody>();
        Drawing.Finds = path => path == "GunPart" ? Objects.New(path) : null;
        Texts.Meets = (from, along, into) => MeetWhatIsThere(Objects.Read(from), Objects.Read(along), into);
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        Objects.TurnsAreReal = true;
        answers.Row("ThrownWeapon", 600, _ => Throw());
        Objects.TurnsAreReal = false;
        Texts.BodyOf = own => null;
        Drawing.Finds = path => null;
        Objects.LooksAlong = looks;
        Chat.InsideTheSphere = sphere;
        foreach (Action one in undo) one();
        OptionsHolder.pickup = 0;
        Moving.Pushed = pushed;
        Texts.Meets = meets;
    }

    static byte MeetTheGround(Vector3 from, IntPtr into)
    {
        if (!isAboveTheGround) return 0;
        Texts.Hand(into, ground, from.y, new Vector3(0f, 0f, from.z));
        return 1;
    }

    static byte MeetWhatIsThere(Vector3 from, Vector3 along, IntPtr into)
    {
        told.Say("looks", In(from), In(along + Vector3.zero));
        if (met == null) return 0;
        Texts.Hand(into, met, 0f, metAt);
        return 1;
    }

    static void Gather(Rigidbody own, Vector3 force, ForceMode mode)
    {
        if (!Thrusts.TryGetValue(own, out Vector3[] known)) Thrusts[own] = known = new Vector3[2];
        known[mode == ForceMode.Acceleration ? 0 : 1] += force;
    }

    static string Thrust(Rigidbody own)
    {
        Vector3[] known = Thrusts.TryGetValue(own, out Vector3[] found) ? found : new Vector3[2];
        return string.Join(" ", known.Select(one => In(one + Vector3.zero)).ToArray());
    }

    static void AddShake(ScreenshakeHandler own, Vector3 direction) => told.Say("shakes", In(direction));

    static class WithTheLimb
    {
        public static void SendAddedForce(NetworkPlayer own, byte index, Vector3 force, ForceMode mode) => told.Say("tells of a push", Index(own), index, In(force), mode);
    }

    static void AddPreSpawnedWeapon(MultiplayerManager own, Vector2 at, WeaponPickUp weapon)
    {
        if (registers) told.Say("registers", weapon.name);
        else told.Say("lies at", at.x, at.y);
    }

    static void Register()
    {
        Levels.Start();
        Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", true);
        Objects.New<MultiplayerManager>("network");
        var all = new List<GameObject> { Objects.New("0") };
        for (int i = 0, count = 1 + Dice.Roll(4); i < count; i++)
        {
            int parent = Dice.Roll(all.Count);
            GameObject own = Objects.In(all[parent == all.Count - 1 ? parent : 0], all.Count.ToString());
            own.SetActive(Dice.Chance());
            if (Dice.Chance()) ((WeaponPickUp)Objects.Part(own, typeof(WeaponPickUp))).flyUpAfter = Dice.Of(5f, float.PositiveInfinity);
            all.Add(own);
        }
        registers = true;
        told.Try("it", () => Answers.Call(Objects.Part(all[0], typeof(InitWeaponPickUpOnAwake)), "Awake"));
        registers = false;
    }

    static void RequestWeaponPickUp(MultiplayerManager own, ushort index, byte player) => told.Say("asks for", index);

    static void PickUpWeapon(Fighting own, int id, GameObject weapon) => told.Say("picks up", id);

    static void SetAbility(SetMovementAbility own, int ability) => told.Say("gets the ability", ability);

    static void LeaveTrail(Blink own, GameObject owner) => told.Say("leaves a trail", Array.IndexOf(All, owner));

    static void Collide(DestructiblePiece own, Vector3 force, float multiplier, bool networkForce)
    {
        if (MatchmakingHandler.IsNetworkMatch && Dented.Add(own)) told.Say("dents", In(force), multiplier, Index(own.damager));
    }

    static float Rush() => (Dice.Roll(90) - 45) / 3f;

    static void BringTheFighters(bool isOnline)
    {
        Prepare(isOnline);
        foreach (GameObject own in All)
        {
            GameObject torso = Objects.In<Torso>(own, "torso").gameObject;
            foreach (Type part in new[] { typeof(Rigidbody), typeof(BodyPart) }) Objects.Part(torso, part);
            BodyPart flesh = torso.GetComponent<BodyPart>();
            flesh.multiplier = (1 + Dice.Roll(8)) / 3f;
            Answers.Call(flesh, "Start");
            Answers.Call(flesh, "OnEnable");
            for (byte i = 0; i < Parts.Length; i++) ((RigidBodyIndexHolder)Objects.Part(PartOf(own, i).gameObject, typeof(RigidBodyIndexHolder))).InitIndex(i);
        }
        Thrusts.Clear();
        Dented.Clear();
        Answers.Set(typeof(ScreenshakeHandler), "_instance", Objects.New<ScreenshakeHandler>("camera"));
        ground = Objects.New<BoxCollider>("ground");
    }

    static Rigidbody PartOf(GameObject own, int part) => own.GetComponentsInChildren<Rigidbody>().First(body => body.gameObject.name == Parts[part]);

    static WeaponPickUp Lay(Vector3 at)
    {
        GameObject own = Objects.New("weapon");
        own.transform.position = at;
        foreach (Type part in new[] { typeof(Rigidbody), typeof(RemoveAfterSeconds) }) Objects.Part(own, part);
        bar = Objects.In<BoxCollider>(own, "bar");
        bar.enabled = false;
        return (WeaponPickUp)Objects.Part(own, typeof(WeaponPickUp));
    }

    static void Lie()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        lying = Lay(new Vector3(0f, (1 + Dice.Roll(7)) / 8f, 0f));
        lying.upForce = Dice.Of(0f, 5f, 33.3f);
        lying.unEnding = Dice.Chance(3);
        lying.flyUpAfter = Dice.Of(7f, float.PositiveInfinity);
        if (Dice.Chance()) lying.InitGroundWeapon();
        else Objects.Send(lying, "Awake");
        Objects.Send(lying, "Start");
        told.Say(lying.GetComponent<RemoveAfterSeconds>().enabled);
        for (int i = 0; i < 40; i++)
        {
            int what = Dice.Roll(14);
            told.Say(what);
            if (what < 7) PassAbove();
            else if (what < 12) Strike();
            else if (what == 12) lying.Throw(All[Dice.Roll(2)].GetComponent<Controller>());
            else if (Dice.Chance())
            {
                lying.wasDroppped = true;
                lying.sinceDropCounter = 0.3f;
            }
            else lying.DelayBy(0.5f);
            TellOfTheWeapon();
        }
    }

    static void PassAbove()
    {
        Objects.BeginAFrame((1 + Dice.Roll(8)) / 60f, 0f);
        bool isHollow = Dice.Chance(4);
        isAboveTheGround = !Dice.Chance(4);
        ground.gameObject.layer = isHollow ? Hollow : 0;
        lying.transform.position = new Vector3(0f, (1 + Dice.Roll(7)) / 8f + (isAboveTheGround ? 0f : 10f), isHollow ? 40f : 0f);
        Sounds.Speed = new Vector3(0f, Rush(), Rush());
        Objects.Send(lying, "Update");
    }

    static void Strike()
    {
        GameObject own = All[Dice.Roll(2)];
        int part = Dice.Roll(Parts.Length + 1);
        Rigidbody struck = part == Parts.Length ? null : PartOf(own, part);
        var collision = new Collision();
        Answers.Set(collision, "m_Rigidbody", struck);
        Answers.Set(collision, "m_RelativeVelocity", new Vector3(0f, Rush(), Rush()));
        Answers.Call(lying, "OnCollisionEnter", collision);
        foreach (GameObject one in All) TellOfTheBlow(one);
    }

    static void TellOfTheBlow(GameObject own)
    {
        var health = own.GetComponent<HealthHandler>();
        told.Say(health.health, own.GetComponent<CharacterInformation>().isDead, Index(own.GetComponent<Controller>().damager), Answers.Get<float>(PartOf(own, 1).GetComponent<BodyPart>(), "currentGunHp"));
        told.Say(Parts.Select((_, part) => Thrust(PartOf(own, part))).ToArray());
    }

    static void TellOfTheWeapon()
    {
        string[] numbers = { "counter", "cantBePickledUpFor", "sinceDropCounter", "sinceThrow", "mCurrentDeadTime" };
        told.Say(numbers.Select(name => Answers.Get<float>(lying, name)).ToArray());
        string[] flags = { "wasDroppped", "isThrown", "canDealDamage", "activeColliders" };
        told.Say(flags.Select(name => Answers.Get<bool>(lying, name)).ToArray(), bar.gameObject.layer, MapScripts.IsOn(bar), Thrust(lying.GetComponent<Rigidbody>()));
    }

    static void Give<T>(GameObject own) where T : Component
    {
        if (own.GetComponent<T>() == null) Objects.Part(own, typeof(T));
    }

    static void Take()
    {
        Levels.Start();
        bool isOnline = Dice.Chance();
        BringTheFighters(isOnline);
        GameObject own = All[Dice.Roll(2)];
        lying = Lay(Vector3.up);
        lying.id = Dice.Roll(2);
        lying.unEnding = Dice.Chance(4);
        lying.sendTheMovementAbility = Dice.Of(-1, -1, 0);
        lying.counter = Dice.Of(0.3f, 0.4f, 0.4f, 0.4f);
        lying.cantBePickledUpFor = Dice.Of(0f, -0.1f, -0.1f, -0.1f);
        lying.InitNetwork((ushort)(Dice.Roll(9) * 100));
        if (Dice.Chance()) lying.DelayBy(Dice.Of(-0.5f, 0.5f));
        OptionsHolder.pickup = Dice.Roll(2);
        var controller = own.GetComponent<Controller>();
        own.GetComponent<CharacterInformation>().isDead = Dice.Chance(8);
        controller.canFly = Dice.Chance(8);
        if (Dice.Chance()) own.GetComponent<Fighting>().weapon = (Weapon)Objects.Part(Objects.New("sword"), typeof(Weapon));
        Answers.Set(own.GetComponent<NetworkPlayer>(), "mNetworkSpawnID", (ushort)Index(controller));
        Give<AI>(own);
        Give<SetMovementAbility>(own);
        Give<CharacterStats>(own);
        var brain = own.GetComponent<AI>();
        brain.goForGuns = Dice.Chance();
        brain.enabled = controller.isAI;
        var flesh = PartOf(own, 0).GetComponent<BodyPart>();
        Answers.Call(flesh, "Start");
        var collision = new Collision();
        Answers.Set(collision, "m_Rigidbody", lying.GetComponent<Rigidbody>());
        Answers.Call(flesh, "OnCollisionEnter", collision);
        told.Say(Objects.IsDoomed(lying.gameObject), Answers.Get<float>(lying, "mCurrentDeadTime"), own.GetComponent<CharacterStats>().weaponsPickedUp);
    }

    static Vector3 Spot() => new Vector3(0f, (Dice.Roll(33) - 16) / 2f, (Dice.Roll(33) - 16) / 4f);

    static void Throw()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        foreach (GameObject one in All)
        {
            for (int part = 0; part < Parts.Length; part++) PartOf(one, part).transform.position = Spot();
            var blocks = one.GetComponent<BlockHandler>();
            blocks.isBlocking = Dice.Chance();
            blocks.blockForce = Dice.Roll(9) / 2f;
            blocks.blockAngle = new Vector3(0f, Rush(), Rush());
            Give<CharacterStats>(one);
            for (int part = 0; part < Parts.Length; part++) Objects.Part(PartOf(one, part).gameObject, typeof(BoxCollider));
        }
        GameObject wall = Objects.New("wall"), breaks = Objects.New("piece");
        wall.transform.position = Spot();
        Objects.Part(wall, typeof(BoxCollider));
        foreach (Type part in new[] { typeof(Rigidbody), typeof(BoxCollider), typeof(DestructiblePiece) }) Objects.Part(breaks, part);
        lying = Lay(Vector3.zero);
        GameObject own = lying.gameObject;
        if (Dice.Chance(4)) Objects.Part(own, typeof(Blink));
        var thrown = (ThrownWeapon)Objects.Part(own, typeof(ThrownWeapon));
        thrown.pierce = !Dice.Chance(4);
        thrown.weaponID = Dice.Roll(2);
        int thrower = Dice.Roll(2);
        if (own.GetComponent<Blink>() != null || Dice.Chance()) thrown.damager = All[thrower].GetComponent<Controller>();
        Objects.Send(thrown, "Start");
        for (int i = 0; i < 12 && !Objects.IsDoomed(own); i++)
        {
            Objects.BeginAFrame(1f / 60f, 0f);
            Objects.Stand(own, Spot() + new Vector3(Dice.Roll(3) / 2f, Dice.Of(0f, 5f), Dice.Of(0f, 20f)), Dice.Roll(360), Vector3.one);
            Sounds.Speed = new Vector3(0f, Rush(), Rush());
            int struck = Dice.Roll(12);
            met = struck < 5 ? null : struck < 8 ? wall.GetComponent<BoxCollider>() : struck < 9 ? breaks.GetComponent<BoxCollider>() : PartOf(All[Dice.Roll(2)], struck - 9).GetComponent<BoxCollider>();
            metAt = Spot();
            if (Dice.Chance(3)) wall.transform.position = Spot();
            if (Dice.Chance(6)) wall.SetActive(!wall.activeSelf);
            for (int part = 0; part < Parts.Length; part++) if (Dice.Chance(3)) PartOf(All[0], part).transform.position = Spot();
            Objects.Send(thrown, "LateUpdate");
            told.Say(Objects.IsDoomed(own), own.GetComponents<RemoveOnLevelChange>().Length > 0, bar.gameObject.layer, MapScripts.IsOn(bar), Placed(own));
            foreach (GameObject one in All)
            {
                TellOfTheBlow(one);
                told.Say(one.GetComponent<CharacterStats>().weaponsThrown, Parts.Select((_, part) => In(PartOf(one, part).transform.position)).ToArray());
            }
            told.Say(Thrust(breaks.GetComponent<Rigidbody>()), Objects.Every<GameObject>().Where(one => one.name == "GunPart(Clone)").Select(one => In(one.transform.position)).ToArray());
        }
    }

    static string Placed(GameObject own)
    {
        Quaternion turn = own.transform.rotation;
        return In(own.transform.position) + " " + Touching.Text(turn.x, turn.y, turn.z, turn.w);
    }
}
