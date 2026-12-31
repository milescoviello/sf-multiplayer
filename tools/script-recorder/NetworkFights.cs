using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// What a player elsewhere does with fists and weapons: the functions of `Fighting` that messages call, and the packages
/// of shots.
static partial class Fighters
{
    static readonly Dictionary<object, Vector3> Spins = new Dictionary<object, Vector3>();
    static readonly Dictionary<object, string> Kept = new Dictionary<object, string>();

    static Transform held;
    static Rigidbody tossed;
    static List<string> late;

    delegate void Spawns(MultiplayerManager own, WeaponPickUp weapon, ushort spawnIndex, ushort syncIndex, bool initSyncableObject);
    delegate void SetNumber(IntPtr own, int value);
    delegate IEnumerator Punches(Fighting own, Rigidbody hand, float multiplier, float time, AnimationCurve curve);
    delegate void Shoots(Weapon own, Fighting.ProjectilePackageDelegate callBackMethod, bool networkForce, Vector3 toward, Vector3 from, ushort syncIndex);

    static void RecordTheNetwork(Answers answers)
    {
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Action<object, Vector3, ForceMode> spun = Objects.Spun;
        Moving.Pushed = Gather;
        Objects.Spun = (own, turn, mode) => Spins[own] = (Spins.TryGetValue(own, out Vector3 known) ? known : Vector3.zero) + turn;
        Action<object, float> spins = Objects.LetsSpin;
        Objects.LetsSpin = (own, value) => Keep((Rigidbody)own, "fastest", value);
        Action<object, bool> falls = Objects.LetsFall;
        Objects.LetsFall = (own, on) => Keep((Rigidbody)own, "falls", on);
        Engine.On("Rigidbody::set_constraints", new SetNumber((own, flags) => Keep((Rigidbody)Engine.At(own), "locked", flags)));
        Action[] undo =
        {
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(SetMovementAbility), new Action<SetMovementAbility, int>(SetAbility).Method),
            Engine.Instead(typeof(MultiplayerManager), new Spawns(OnWeaponSpawned).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting, int, GameObject>(Hands.PickUpWeapon).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting>(Hands.Dissarm).Method),
            Engine.Instead(typeof(Fighting), new Action<Fighting>(Hands.Attack).Method),
            Engine.Instead(typeof(Fighting), new Punches(Hands.DoPunch).Method),
            Engine.Instead(typeof(Weapon), new Shoots(Hands.Shoot).Method),
        };
        Objects.TurnsAreReal = true;
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        answers.Row("Fighting.Network", 400, _ => Hear());
        answers.Row("Fighting.ProjectilePackages", 100, _ => Pack());
        Objects.LooksAlong = looks;
        Objects.TurnsAreReal = false;
        foreach (Action one in undo) one();
        Objects.LetsSpin = spins;
        Objects.LetsFall = falls;
        Objects.Spun = spun;
        Moving.Pushed = pushed;
    }

    static void Keep(Rigidbody own, string what, object value)
    {
        tossed = own;
        Kept[tossed] = (Kept.TryGetValue(tossed, out string known) ? known + " " : "") + what + " " + (value is float number ? Touching.Text(number) : value);
    }

    static void OnWeaponSpawned(MultiplayerManager own, WeaponPickUp weapon, ushort spawnIndex, ushort syncIndex, bool initSyncableObject) => told.Say("spawned", spawnIndex, syncIndex);

    static class Hands
    {
        public static void PickUpWeapon(Fighting own, int i, GameObject go)
        {
            if (late == null) told.Say("picks up", i);
            own.weapon = held.GetChild(i).GetComponent<Weapon>();
            Answers.Set(own, "m_WeaponIndex", (byte)(i + 1));
        }

        public static void Dissarm(Fighting own)
        {
            if (late == null) told.Say("disarms");
            own.weapon = null;
            Answers.Set(own, "m_WeaponIndex", (byte)0);
        }

        public static void Attack(Fighting own)
        {
            told.Say("attacks");
            Answers.Set(own, "mJustAttacked", true);
        }

        public static IEnumerator DoPunch(Fighting own, Rigidbody hand, float multiplier, float time, AnimationCurve curve)
        {
            told.Say("punches", multiplier);
            return new object[0].GetEnumerator();
        }

        public static void Shoot(Weapon own, Fighting.ProjectilePackageDelegate callBackMethod, bool networkForce, Vector3 toward, Vector3 from, ushort syncIndex)
        {
            string shot = "shoots " + In(from) + " " + In(toward) + " " + syncIndex;
            if (late == null) told.Say(shot);
            else late.Add(shot);
        }
    }

    static void Held(GameObject on, int number)
    {
        GameObject own = Objects.In(on, "weapon " + number);
        foreach (Type part in new[] { typeof(Rigidbody), typeof(PunchForce), typeof(BodyPart) }) Objects.Part(own, part);
        if (Dice.Chance()) Objects.Part(own, typeof(AudioSource));
        Objects.In<BoxCollider>(own, "bar");
        var weapon = (Weapon)Objects.Part(own, typeof(Weapon));
        weapon.isEnergyBased = Dice.Chance();
        weapon.spinWhenThrown = Dice.Chance();
        GameObject drop = Objects.New("drop " + number);
        foreach (Type part in new[] { typeof(Rigidbody), typeof(ConstantForce), typeof(WeaponPickUp) }) Objects.Part(drop, part);
        Objects.In<BoxCollider>(drop, "bar");
        Objects.Shelve(drop);
        weapon.weaponDrop = drop;
    }

    static Vector3 Turned() => new Vector3(0f, Dice.Roll(201) / 100f - 1f, Dice.Roll(201) / 100f - 1f);

    static Vector3 Spread() => new Vector3(0f, Rush(), Rush());

    static void Hear()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        Spins.Clear();
        Kept.Clear();
        GameObject fighter = All[0];
        fighter.layer = 8;
        Give<SetMovementAbility>(fighter);
        var own = fighter.GetComponent<Fighting>();
        var blocks = fighter.GetComponent<BlockHandler>();
        held = Objects.In<Weapons>(fighter, "weapons").transform;
        for (int i = 0; i < 2; i++) Held(held.gameObject, i);
        Answers.Set(own, "weapons", held.GetComponent<Weapons>());
        Transform aim = fighter.GetComponentInChildren<AimTarget>().transform;
        Answers.Set(own, "aimPosition", aim);
        Answers.Set(own, "blockHandler", blocks);
        Answers.Set(own, "controller", fighter.GetComponent<Controller>());
        Answers.Set(own, "screenShake", ScreenshakeHandler.Instance);
        Answers.Set(own, "m_MovementAbility", fighter.GetComponent<SetMovementAbility>());
        Answers.Set(own, "au", fighter.GetComponentInChildren<AudioSource>());
        own.throws = Clips(Dice.Roll(3));
        blocks.clips = Clips(2);
        Answers.Set(blocks, "screenShake", ScreenshakeHandler.Instance);
        Answers.Set(fighter.GetComponent<Controller>(), "mHasControl", Dice.Chance());
        for (int i = 0; i < 30; i++)
        {
            Objects.BeginAFrame(1 / 64f, 0f);
            Objects.Stand(aim.gameObject, Vector3.zero, Dice.Roll(360), Vector3.one);
            Answers.Set(own, "mJustAttacked", Dice.Chance(3));
            Answers.Set(blocks, "c", 1f);
            int what = Dice.Roll(9);
            told.Say(what);
            Do(own, what);
            EndTheFrame(own);
            Weapon taken = own.weapon;
            told.Say(blocks.isBlocking, Answers.Get<bool>(own, "mJustAttacked"), own.CurrentWeaponIndex, taken != null && taken.isActive, own.counter);
        }
    }

    static void EndTheFrame(Fighting own)
    {
        int before = own.CurrentWeaponIndex;
        late = new List<string>();
        Objects.EndAFrame();
        foreach (string shot in late) told.Say(shot);
        late = null;
        if (own.CurrentWeaponIndex == 0 && before != 0) told.Say("disarms");
        else if (own.CurrentWeaponIndex != before) told.Say("picks up", own.CurrentWeaponIndex - 1);
    }

    static void Do(Fighting own, int what)
    {
        switch (what)
        {
            case 0: case 1: own.SetFightState((byte)Dice.Roll(4)); break;
            case 2: told.Say("state", own.FightState); break;
            case 3: case 4: own.NetworkPickUpWeapon((byte)Dice.Roll(3)); break;
            case 5:
                own.NetworkThrowWeapon(false, (byte)(1 + Dice.Roll(2)), Spread(), Turned(), Turned(), (ushort)Dice.Roll(900), (ushort)Dice.Roll(900));
                TellOfTheDrop(tossed.gameObject, true);
                break;
            case 6:
                own.NetworkThrowWeapon(true, (byte)(1 + Dice.Roll(2)), Spread(), new Vector3(0f, Dice.Roll(360), Dice.Roll(360)), Vector3.zero, 0, 0);
                TellOfTheDrop(tossed.gameObject, false);
                break;
            case 7: own.FirePackages(Dice.Some(0, 3, _ => new ProjectilePackageStruct { shootPosition = new ShortVector2((short)(Dice.Roll(3000) - 1500), (short)(Dice.Roll(3000) - 1500)), shootVector = new ByteVector2((sbyte)(Dice.Roll(201) - 100), (sbyte)(Dice.Roll(201) - 100)), syncIndex = (ushort)Dice.Roll(900) }), (byte)Dice.Roll(3)); break;
            default: own.SetMovementAbility(Dice.Roll(2)); break;
        }
    }

    static void Pack()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        var controller = (Controller)Objects.Part(fighter, typeof(Controller));
        var own = (Fighting)Objects.Part(fighter, typeof(Fighting));
        Answers.Set(own, "controller", controller);
        for (int i = 0; i < 20; i++)
        {
            if (Dice.Chance(6)) Answers.Set(controller, "mHasControl", Dice.Chance());
            if (Dice.Chance(4)) told.Say("sends", own.GetProjectilePackages().Select(Told).ToArray());
            else own.AddNewProjectilePackage(Spread(), Turned(), (ushort)Dice.Roll(900));
        }
    }

    static string Told(ProjectilePackageStruct own) => own.shootPosition.X + "," + own.shootPosition.Y + "," + own.shootVector.X + "," + own.shootVector.Y + "," + own.syncIndex;

    static void TellOfTheDrop(GameObject drop, bool flies)
    {
        var body = drop.GetComponent<Rigidbody>();
        Quaternion turn = drop.transform.rotation;
        told.Say(In(drop.transform.position), Told(turn), Kept[body], FighterScripts.DragsOf(Engine.Address(body)), Thrust(body), In(Spins.TryGetValue(body, out Vector3 spin) ? spin : Vector3.zero));
        BoxCollider shape = drop.GetComponentInChildren<BoxCollider>();
        if (!flies)
        {
            told.Say(MapScripts.IsOn(shape), drop.GetComponents<RemoveOnLevelChange>().Length);
            return;
        }
        lying = drop.GetComponent<WeaponPickUp>();
        told.Say(drop.GetComponent<ConstantForce>().enabled, shape.gameObject.layer, lying.cantBePickledUpFor, Answers.Get<float>(lying, "sinceThrow"), Answers.Get<bool>(lying, "canDealDamage"), Index(Answers.Get<Controller>(lying, "damager")));
    }
}
