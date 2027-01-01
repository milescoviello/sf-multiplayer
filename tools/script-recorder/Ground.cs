using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// What a limb stands on, leans against or dies of: `CheckForGroundCollision` on the limbs of the fighters.
static partial class Fighters
{
    static readonly List<string> Shakes = new List<string>();
    static string tagOfTheGround;

    delegate IntPtr AskTag(IntPtr own);

    static void RecordTheGround(Answers answers)
    {
        Engine.On("GameObject::get_tag", new AskTag(own => Engine.Address(string.Copy(tagOfTheGround))));
        Action<object> played = Screens.Played;
        Screens.Played = particles =>
        {
            Transform at = ((ParticleSystem)particles).transform;
            if (at.name == "fall") told.Say("falls", In(at.position), Told(at.rotation));
        };
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        Action[] undo =
        {
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AtTheEnd.AddShake).Method),
            Engine.Instead(typeof(NetworkPlayer), new Action<NetworkPlayer, Quaternion, Vector3>(FallOut).Method),
            Engine.Instead(typeof(Controller), new Action<Controller>(OnFallOut).Method),
        };
        answers.Row("CheckForGroundCollision", 300, _ => TouchTheGround());
        foreach (Action one in undo) one();
        Objects.LooksAlong = looks;
        Screens.Played = played;
    }

    static class AtTheEnd
    {
        public static void AddShake(ScreenshakeHandler own, Vector3 direction) => Shakes.Add("shakes " + In(direction));
    }

    static void FallOut(NetworkPlayer own, Quaternion turn, Vector3 at) => told.Say("tells of the fall", Index(own));

    static void OnFallOut(Controller own) { }

    static Vector3 Slope() => Dice.Of(Vector3.up, Vector3.down, Vector3.forward, new Vector3(0f, 0.6f, 0.8f), new Vector3(0f, 0.25f, -0.968f), new Vector3(0f, 0.26f, 0.966f), new Vector3(0f, -0.08f, 0.997f), new Vector3(0f, -0.09f, -0.996f));

    static void TouchTheGround()
    {
        Levels.Start();
        BringTheFighters(Dice.Chance());
        foreach (GameObject own in All)
        {
            Give<CharacterStats>(own);
            GameObject fall = Objects.In(own, "fall");
            foreach (Type part in new[] { typeof(FallOutPart), typeof(ParticleSystem) }) Objects.Part(fall, part);
            for (int part = 0; part < Parts.Length; part++) Answers.Call(Objects.Part(PartOf(own, part).gameObject, typeof(CheckForGroundCollision)), "Start");
        }
        for (int i = 0; i < 12; i++)
        {
            GameObject own = All[Dice.Roll(2)];
            int part = Dice.Roll(Parts.Length);
            var limb = PartOf(own, part).GetComponent<CheckForGroundCollision>();
            limb.transform.position = Way();
            own.GetComponent<HealthHandler>().sinceSpawn = 1f;
            Meet(limb, own == All[0] ? All[1] : All[0]);
            var info = own.GetComponent<CharacterInformation>();
            told.Say(own.GetComponent<HealthHandler>().health, info.isDead, limb.isGrounded, In(limb.collisionPosition), info.sinceWall, In(info.wallNormal), own.GetComponent<CharacterStats>().falls, Shakes.ToArray());
            Shakes.Clear();
            if (Dice.Chance()) Answers.Call(limb, "FixedUpdate");
            told.Say(limb.isGrounded);
            if (Dice.Chance(3)) info.isDead = false;
        }
    }

    static void Meet(CheckForGroundCollision limb, GameObject other)
    {
        tagOfTheGround = Dice.Of("Untagged", "Untagged", "Lava", "Kill", "Kill");
        GameObject met = Dice.Chance(4) ? PartOf(other, 0).gameObject : Objects.New(tagOfTheGround == "Kill" && Dice.Chance() ? "Death" : "rock");
        met.layer = Dice.Of(0, 0, 0, 0, 26, 27);
        var collision = new Collision();
        Answers.Set(collision, "m_Collider", met.GetComponent<BoxCollider>() ?? (BoxCollider)Objects.Part(met, typeof(BoxCollider)));
        object contact = new ContactPoint();
        Answers.Set(contact, "m_Point", Spread());
        Answers.Set(contact, "m_Normal", Slope());
        Answers.Set(collision, "m_Contacts", new[] { (ContactPoint)contact });
        Answers.Call(limb, Dice.Chance() ? "OnCollisionEnter" : "OnCollisionStay", collision);
    }
}
