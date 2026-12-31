using System;
using System.Linq;
using InControl;
using UnityEngine;

/// How a fighter is steered: where `Controller` aims with a mouse, a stick or keys, what players elsewhere send of their
/// movement, and the pushes of `Movement`.
static class Steering
{
    static Answers told;

    public static void Record(Answers answers)
    {
        told = answers;
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        Objects.TurnsAreReal = true;
        Objects.ChildrenTurnAlong = true;
        answers.Row("Controller.UserAim", 150, _ => Aim());
        Objects.ChildrenTurnAlong = false;
        Objects.LooksAlong = looks;
        answers.Row("Controller.Start", 40, _ => Begin());
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) => told.Say("pushes", Touching.Text(force), mode);
        answers.Row("Movement", 100, _ => Move());
        Moving.Pushed = pushed;
        Action[] undo =
        {
            Engine.Instead(typeof(Controller), new Action<Controller, bool, bool>(Jump).Method),
            Engine.Instead(typeof(Controller), new Action<Controller>(Left).Method),
            Engine.Instead(typeof(Controller), new Action<Controller>(Right).Method),
            Engine.Instead(typeof(Movement), new Action<Movement, float>(Move).Method),
            Engine.Instead(typeof(Animations), new Action<Animations>(Run).Method),
        };
        answers.Row("Controller.MovementState", 60, _ => Follow());
        answers.Row("Controller.Move", 20, _ => Run());
        foreach (Action one in undo) one();
    }

    static void Jump(Controller own, bool force, bool forceWallJump) => told.Say("jumps", force, forceWallJump);

    static void Left(Controller own) => told.Say("left");

    static void Right(Controller own) => told.Say("right");

    static void Move(Movement own, float direction) => told.Say("moves", direction);

    static void Run(Animations own) => told.Say("runs");

    static float Tilt() => Dice.Of(0f, 0f, 1f, -1f, (Dice.Roll(17) - 8) / 8f, (Dice.Roll(9) - 4) / 50f);

    static Transform Aimer<T>(GameObject fighter, string name, Vector3 at, float distance) where T : Component
    {
        GameObject aimer = Objects.In(fighter, name);
        aimer.transform.position = at;
        Transform target = Objects.In<T>(aimer, "target").transform;
        target.localPosition = new Vector3(0f, 0f, distance);
        return aimer.transform;
    }

    static CharacterActions Actions(int kind) => kind == 0 ? CharacterActions.CreateWithControllerBindings() : CharacterActions.CreateWithKeyBoardMouseBindings();

    static void Tilts(TwoAxisInputControl stick)
    {
        float x = Tilt(), y = Tilt();
        Answers.Set(stick, "thisValue", new Vector2(x, y));
        Answers.Set(stick, "<X>k__BackingField", x);
        Answers.Set(stick, "<Y>k__BackingField", y);
    }

    static void Aim()
    {
        Levels.Start();
        Objects.Tell = text => { };
        GameObject fighter = Objects.New("fighter");
        var own = (Controller)Objects.Part(fighter, typeof(Controller));
        var at = new Vector3(0f, Dice.Roll(40) / 7f - 2f, Dice.Roll(40) / 7f - 3f);
        float distance = 1f + Dice.Roll(9) / 3f;
        Transform aimer = Aimer<AimTarget>(fighter, "aimer", at, distance);
        Answers.Set(own, "aimer", aimer);
        Answers.Set(own, "helpAimer", Aimer<AimTargetHelper>(fighter, "helper", at, distance));
        var fighting = (Fighting)Objects.Part(fighter, typeof(Fighting));
        Answers.Set(own, "fighting", fighting);
        if (!Dice.Chance(3))
        {
            fighting.weapon = (Weapon)Objects.Part(fighter, typeof(Weapon));
            fighting.weapon.gradualRotationSpeed = Dice.Of(20000f, 100f, 57.3f, 300f);
        }
        CharacterActions actions = Actions(Dice.Roll(2));
        Answers.Set(own, "mPlayerActions", actions);
        Objects.New<Camera>("eye");
        var mouse = new Vector3();
        Func<Vector3, Vector3> before = Touching.InTheWorld;
        Touching.InTheWorld = _ => mouse;
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 1 / 60f, 0.1f), 0f);
            Tilts(actions.Movement);
            Tilts(actions.Aiming);
            Controller.allowMouse = Dice.Chance();
            mouse = new Vector3(3f, Dice.Roll(60) / 7f - 4f, Dice.Roll(60) / 7f - 4f);
            if (Dice.Chance(6)) own.SetNewLookRotation(new Vector2(Tilt(), Tilt()));
            else own.UserAim();
            told.Say(Touching.Text(aimer.forward), Touching.Text(own.LookRotation));
        }
        Touching.InTheWorld = before;
    }

    static void Begin()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        var own = (Controller)Objects.Part(fighter, typeof(Controller));
        var standing = (Standing)Objects.Part(fighter, typeof(Standing));
        var brain = (AI)Objects.Part(fighter, typeof(AI));
        brain.enabled = false;
        Aimer<AimTarget>(fighter, "aimer", Vector3.zero, 1f);
        Aimer<AimTargetHelper>(fighter, "helper", Vector3.zero, 1f);
        Objects.Part(Objects.In<JumpParticle>(fighter, "dust").gameObject, typeof(ParticleSystem));
        Objects.In<Torso>(fighter, "torso");
        own.isAI = Dice.Chance(4);
        own.inactive = Dice.Chance(5);
        var lobby = Objects.New<MatchmakingHandler>("lobby");
        Answers.Set(lobby, "m_Lobby", new Steamworks.CSteamID(Dice.Chance() ? Steam.Lobby : 0));
        Answers.Set(typeof(MatchmakingHandler), "_instance", lobby);
        Objects.Send(own, "Start");
        told.Say(own.HasControl, brain.enabled);
        CharacterActions actions = Actions(1);
        if (Dice.Chance()) own.TakeLocalControl(actions);
        told.Say(own.HasControl, Answers.Get<bool>(standing, "mHasControl"), own.PlayerActions == actions);
        Answers.Set(typeof(MatchmakingHandler), "_instance", null);
    }

    static void Move()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        var own = (Movement)Objects.Part(fighter, typeof(Movement));
        var controller = (Controller)Objects.Part(fighter, typeof(Controller));
        var fighting = (Fighting)Objects.Part(fighter, typeof(Fighting));
        var info = (CharacterInformation)Objects.Part(fighter, typeof(CharacterInformation));
        var grip = (GrabHandler)Objects.Part(fighter, typeof(GrabHandler));
        Objects.Part(fighter, typeof(Standing));
        Objects.In<AudioSource>(fighter, "voice");
        Rigidbody[] limbs = Enumerable.Range(0, 3).Select(at => Objects.In<Rigidbody>(fighter, "limb " + at)).ToArray();
        foreach (Rigidbody limb in limbs) Objects.Part(limb.gameObject, typeof(BodyPart));
        Objects.Part(limbs[1].gameObject, typeof(RightHand));
        Objects.Part(limbs[2].gameObject, typeof(LeftHand));
        own.forceMultiplier = Dice.Roll(900) / 7f;
        own.rigsToMove = new[] { new RigidbodyMovement { rigidbody = limbs[0], forceMultiplier = Dice.Roll(900) / 7f } };
        controller.isAI = Dice.Chance(3);
        CharacterActions actions = Actions(0);
        Answers.Set(controller, "mPlayerActions", actions);
        fighting.movementMultiplier = Dice.Of(1f, 0.7f, 1.3f);
        own.flyVelocity = new Vector3(0f, Tilt(), Tilt()) * 7f;
        Objects.Send(own, "Start");
        for (int i = 0; i < 8; i++)
        {
            bool runs = Dice.Chance();
            Objects.BeginAFrame(runs ? Dice.Of(1 / 64f, 1 / 60f, 0.1f) : 0.02f, 0f);
            info.sinceFallen = Dice.Chance(6) ? -1f : 1f;
            grip.isHoldingSomething = Dice.Chance(4);
            controller.canFly = Dice.Chance();
            Tilts(actions.Movement);
            if (runs) own.Move(Dice.Of(1f, -1f, Tilt()));
            else Objects.Send(own, "FixedUpdate");
            told.Say(Touching.Text(own.flyVelocity));
        }
    }

    static void Run()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        var own = (Controller)Objects.Part(fighter, typeof(Controller));
        var rotation = (Rotation)Objects.Part(fighter, typeof(Rotation));
        var info = (CharacterInformation)Objects.Part(fighter, typeof(CharacterInformation));
        foreach (string part in new[] { "movement", "animation" }) Answers.Set(own, part, Objects.Part(fighter, part == "movement" ? typeof(Movement) : typeof(Animations)));
        Answers.Set(own, "rotation", rotation);
        Answers.Set(own, "info", info);
        rotation.lookingRight = Dice.Chance();
        own.Move(Tilt());
        told.Say(rotation.lookingRight, info.paceState);
    }

    static void Follow()
    {
        Levels.Start();
        var own = Objects.New<Controller>("fighter");
        for (int i = 0; i < 6; i++)
        {
            own.SetNewMovementType((byte)Dice.Roll(32));
            Answers.Call(own, "ApplyMovementState");
            if (Dice.Chance()) told.Say(own.MovementState, own.MovementState);
        }
    }
}
