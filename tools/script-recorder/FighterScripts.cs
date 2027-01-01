using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

/// The small scripts of fighters, their weapons and what serves them, each on its own object, frame by frame.
static class FighterScripts
{
    static readonly Dictionary<object, float[]> Drags = new Dictionary<object, float[]>();
    static Answers told;
    static Color lineColor;
    static float seconds, framesASecond = 60f;

    delegate float AskShare(IntPtr own);
    delegate void SetShare(IntPtr own, float value);
    delegate float AskTime();

    /// Mono looks for a stand-in once, when it compiles the first method that asks for it, so they are there from the start.
    public static void Begin()
    {
        Engine.On("Rigidbody::get_drag", new AskShare(own => DragsOf(own)[0]));
        Engine.On("Rigidbody::set_drag", new SetShare((own, value) => DragsOf(own)[0] = value));
        Engine.On("Rigidbody::get_angularDrag", new AskShare(own => DragsOf(own)[1]));
        Engine.On("Rigidbody::set_angularDrag", new SetShare((own, value) => DragsOf(own)[1] = value));
        Engine.On("Time::get_fixedDeltaTime", new AskTime(() => seconds));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Objects.Spun = (own, turn, mode) => told.Say("turns", turn.x + 0f, turn.y + 0f, turn.z + 0f, (int)mode);
        Objects.TurnsAreReal = true;
        Action<Rigidbody, Vector3, ForceMode> pushed = Moving.Pushed;
        Moving.Pushed = (own, force, mode) => Moving.TellAPush(force + Vector3.zero, mode);
        answers.Row("Fighter.BlockAnimation", 100, _ => Shield());
        answers.Row("Fighter.KeepUpUsingDot", 400, _ => KeepUp());
        answers.Row("Fighter.Wobble", 100, _ => Wobble());
        answers.Row("Fighter.DragHandler", 100, _ => Drag());
        answers.Row("Fighter.BowHandler", 100, _ => Bend());
        answers.Row("Fighter.ForceRotation", 100, _ => Follow());
        answers.Row("Fighter.AddCircularForce", 100, _ => Circle());
        answers.Row("Fighter.AddForceWhenLookingDown", 100, _ => LookDown());
        answers.Row("Fighter.Hip", 50, _ => Matter());
        answers.Row("Fighter.Standing", 20, _ => StandUp());
        answers.Row("Fighter.Spin", 100, _ => Turn());
        answers.Row("Fighter.KeepLocalPosition", 50, _ => KeepInDimension());
        Action<IntPtr, IntPtr, IntPtr> looks = Objects.LooksAlong;
        Objects.LooksAlong = Objects.LookAlongAsTheEngineDoes;
        answers.Row("Fighter.RayCastForward.Start", 200, _ => Scatter());
        Objects.LooksAlong = looks;
        Action<object[]> heard = Sounds.Told;
        Sounds.Told = told.Say;
        framesASecond = 64f;
        answers.Row("Fighter.StepController", 100, _ => Walk());
        framesASecond = 60f;
        Sounds.Told = heard;
        Objects.TurnsAreReal = false;
        Objects.Spun = Objects.TellASpin;
        Moving.Pushed = pushed;
    }

    public static float[] DragsOf(IntPtr own)
    {
        object body = Engine.At(own);
        if (!Drags.ContainsKey(body)) Drags[body] = new float[2];
        return Drags[body];
    }

    static float Share(float parts) => Dice.Roll(9) / parts;

    static Vector3 At() => new Vector3(0f, (Dice.Roll(17) - 8) / 3f, (Dice.Roll(17) - 8) / 1.7f);

    static string In(Vector3 value) => MapScripts.In(value);

    static GameObject Begin(string name)
    {
        Levels.Start();
        Drags.Clear();
        seconds = 0f;
        GameObject own = Objects.New(name);
        Objects.Stand(own, At(), Dice.Roll(2880) / 4f - 360f, Vector3.one);
        return own;
    }

    static void Frames(int count, Action frame, params MonoBehaviour[] scripts)
    {
        foreach (string message in new[] { "Awake", "Start" })
            foreach (MonoBehaviour one in scripts) Objects.Send(one, message);
        for (int i = 0; i < count; i++)
        {
            seconds = (1 + Dice.Roll(6)) / framesASecond;
            Objects.BeginAFrame(seconds, seconds);
            frame();
        }
    }

    static void Shield()
    {
        GameObject root = Begin("fighter");
        lineColor = Dice.Of(Color.red, new Color(0.3f, 0.6f, 0.9f));
        var line = (LineRenderer)Objects.Part(root, typeof(LineRenderer));
        Material paint = Objects.Bare<Material>("paint");
        Menus.Drawn[line] = paint;
        Menus.Paints[paint] = new[] { lineColor.r, lineColor.g, lineColor.b, lineColor.a };
        GameObject own = Objects.In(root, "shield");
        var script = (BlockAnimation)Objects.Part(own, typeof(BlockAnimation));
        script.img1 = Objects.In<Image>(own, "one");
        script.img2 = Objects.In<Image>(own, "two");
        script.img1.color = script.img2.color = new Color(0.88f, 0.48f, 0.18f);
        script.img1.fillAmount = 0.125f;
        script.img2.fillAmount = 0.154f;
        var animation = Objects.In<CodeAnimation>(own, "rotation");
        Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(Play).Method);
        Frames(60, () =>
        {
            if (Dice.Chance(6)) script.isBlocking = !script.isBlocking;
            Objects.Send(script, "Update");
            told.Say(script.blockPower, script.img1.enabled, script.img2.enabled, script.img1.color == lineColor, script.img2.color == Color.white, script.img1.fillAmount, script.img2.fillAmount);
        }, script);
    }

    static void Play(CodeAnimation own) => told.Say("plays");

    static void KeepUp()
    {
        GameObject own = Begin("weapon");
        Objects.TurnTo(own, Quaternion.Euler(Dice.Roll(360), Dice.Roll(3) * 90f, Dice.Roll(3) * 60f));
        Objects.Part(own, typeof(Rigidbody));
        var script = (KeepUpUsingDot)Objects.Part(own, typeof(KeepUpUsingDot));
        Func<KeepUpUsingDot.torgueForceDir> way = () => Dice.Of(KeepUpUsingDot.torgueForceDir.Up, KeepUpUsingDot.torgueForceDir.Right, KeepUpUsingDot.torgueForceDir.Forward);
        script.localDirection = way();
        script.worldDirection = way();
        script.localTorgueDirection = way();
        script.force = (1 + Dice.Roll(9)) / 0.7f;
        script.dotThreshold = Dice.Of(-1f, Share(9f) - 0.5f);
        script.cap = Dice.Of(float.PositiveInfinity, 1 + Dice.Roll(180));
        told.Say(own.transform.rotation.x, own.transform.rotation.y, own.transform.rotation.z, own.transform.rotation.w);
        Objects.Send(script, "Start");
        Objects.Send(script, "FixedUpdate");
    }

    static void Wobble()
    {
        GameObject parent = Begin("wings"), own = Objects.In(parent, "wing");
        Objects.Stand(own, Vector3.zero, Dice.Roll(2880) / 4f - 360f, Vector3.one);
        var wobble = (Wobble)Objects.Part(parent, typeof(Wobble));
        wobble.friction = Dice.Of(0.9f, 0.8f, 0.97f);
        wobble.movementMultiplier = (1 + Dice.Roll(9)) / 3f;
        wobble.lerpBackSpeed = Dice.Of(0f, 0f, Share(20f));
        var rotation = (WobbleRotation)Objects.Part(own, typeof(WobbleRotation));
        rotation.rotationAmount = Dice.Of(90f, -60f, 10f, 33.3f);
        rotation.saveStartValue = Dice.Chance();
        rotation.speed = Dice.Of(0f, (1 + Dice.Roll(9)) / 0.7f);
        rotation.wobble = Dice.Chance() ? wobble : null;
        var trigger = (WobbleTrigger)Objects.Part(parent, typeof(WobbleTrigger));
        trigger.multiplier = Share(90f);
        var rigid = (RigidWobble)Objects.Part(parent, typeof(RigidWobble));
        GameObject other = Objects.New("other");
        rigid.rig = (Rigidbody)Objects.Part(other, typeof(Rigidbody));
        Component touching = Objects.Part(other, typeof(BoxCollider));
        Frames(30, () =>
        {
            Sounds.Speed = new Vector3(0f, Dice.Roll(9) - 4, (Dice.Roll(90) - 45) / 7f);
            if (Dice.Chance(5)) wobble.inputVelocity = Share(4f) - 1f;
            if (Dice.Chance(5)) Answers.Call(trigger, "OnTriggerStay", touching);
            Objects.Send(wobble, "FixedUpdate");
            if (Dice.Chance()) Objects.Send(rigid, "Update");
            Objects.Send(rotation, "Update");
            Quaternion turned = own.transform.localRotation;
            told.Say(wobble.inputVelocity, wobble.currentVelocity, wobble.currentValue, turned.x, turned.y + 0f, turned.z + 0f, turned.w);
        }, wobble, trigger, rigid, rotation);
        told.Say(Answers.Get<float>(rotation, "startValue"), Answers.Get<float>(rotation, "usedValue"), rotation.rotationAmount);
    }

    static void Drag()
    {
        GameObject own = Begin("limb");
        var body = (Rigidbody)Objects.Part(own, typeof(Rigidbody));
        var script = (DragHandler)Objects.Part(own, typeof(DragHandler));
        body.drag = script.startDrag = Share(3f);
        body.angularDrag = script.startAngularDrag = Share(0.7f);
        Frames(40, () =>
        {
            switch (Dice.Roll(12))
            {
                case 0: script.SetFallenDrag(); break;
                case 1: script.SetStandingDrag(); break;
                case 2: script.SetDrag(); break;
                case 3: script.SetFallenDragNow(); break;
                case 4: script.setDragNow(Share(3f)); break;
                case 5: script.extraDrag = Share(1.7f); break;
            }
            Objects.Send(script, "Update");
            told.Say(body.drag, body.angularDrag, script.extraDrag);
        }, script);
    }

    static void Bend()
    {
        GameObject own = Begin("bow");
        var weapon = (Weapon)Objects.Part(own, typeof(Weapon));
        weapon.maxChargeTime = (1 + Dice.Roll(9)) / 7f;
        var script = (BowHandler)Objects.Part(own, typeof(BowHandler));
        script.velocityIncrease = (1 + Dice.Roll(9)) / 3f;
        Transform[] parts = Enumerable.Range(0, 5).Select(at => Objects.In(own, "part" + at).transform).ToArray();
        script.top1 = parts[0];
        script.top2 = parts[1];
        script.bot1 = parts[2];
        script.bot2 = parts[3];
        script.stringPos = parts[4];
        Frames(30, () =>
        {
            if (Dice.Chance(4)) weapon.currentCharge = Share(7f);
            Objects.Send(script, "FixedUpdate");
            Objects.Send(script, "Update");
            foreach (Transform part in parts.Take(4)) told.Say(part.localRotation.x, part.localRotation.w);
            told.Say(script.drawAmount, script.stringPos.localPosition.z);
        }, script);
    }

    static void Follow()
    {
        GameObject own = Begin("tentacle"), target = Objects.New("target");
        var ai = (AI)Objects.Part(own, typeof(AI));
        var script = (ForceRotation)Objects.Part(own, typeof(ForceRotation));
        script.turnSpeed = Share(3f);
        script.friction = Dice.Of(0.95f, 0.8f);
        script.cap = Dice.Of(0.5f, Share(5f));
        script.aiTarget = Dice.Chance();
        Rigidbody aimed = (Rigidbody)Objects.Part(target, typeof(Rigidbody));
        Frames(30, () =>
        {
            Objects.Stand(target, At(), 0f, Vector3.one);
            if (Dice.Chance(5)) ai.target = Dice.Chance() ? aimed : null;
            if (Dice.Chance(9)) script.target = Dice.Chance() ? target.transform : null;
            if (Dice.Chance(9)) script.Disable();
            if (Dice.Chance(5)) script.Enable();
            Objects.Send(script, "FixedUpdate");
            Quaternion turned = own.transform.rotation;
            told.Say(turned.x, turned.y + 0f, turned.z + 0f, turned.w);
        }, script);
    }

    static void Circle()
    {
        GameObject own = Begin("spike"), center = Objects.New("center");
        Objects.Part(own, typeof(Rigidbody));
        var script = (AddCircularForce)Objects.Part(own, typeof(AddCircularForce));
        script.center = center.transform;
        script.amount = Share(0.07f);
        Frames(5, () =>
        {
            Objects.Stand(own, At(), 0f, Vector3.one);
            Objects.Stand(center, At(), 0f, Vector3.one);
            Objects.Send(script, "FixedUpdate");
        }, script);
    }

    static void LookDown()
    {
        GameObject own = Begin("head");
        Objects.Part(own, typeof(Rigidbody));
        var script = (AddForceWhenLookingDown)Objects.Part(own, typeof(AddForceWhenLookingDown));
        script.forceAmount = Share(0.07f);
        Frames(8, () =>
        {
            Objects.Stand(own, Vector3.zero, 60f + Dice.Roll(240) / 4f, Vector3.one);
            Objects.Send(script, "FixedUpdate");
        }, script);
    }

    static void Matter()
    {
        GameObject root = Begin("fighter"), own = Objects.In(root, "hip");
        var info = (CharacterInformation)Objects.Part(root, typeof(CharacterInformation));
        var script = (Hip)Objects.Part(own, typeof(Hip));
        script.cameraImportance = Share(8f);
        Frames(20, () =>
        {
            info.isDead = Dice.Chance();
            Objects.Send(script, "Update");
            told.Say(script.cameraImportance);
        }, script);
    }

    static void StandUp()
    {
        Dice.Roll(1000000);
        var script = (Standing)Objects.Part(new GameObject("standing"), typeof(Standing));
        for (int turn = 0; turn < 10; turn++)
        {
            if (Dice.Chance()) script.StartGravity();
            else script.StopGravity();
            script.SetNewLeftStickYValue(Share(8f));
            told.Say(Answers.Get<bool>(script, "useGravity"), script.LeftStickYValue);
        }
    }

    static void TellATurn(Quaternion turned) => told.Say(turned.x, turned.y + 0f, turned.z + 0f, turned.w);

    static void Turn()
    {
        GameObject fighter = Begin("fighter"), weapon = Objects.In(fighter, "weapon"), own = Objects.In(weapon, "spin");
        Fighting fighting = Dice.Chance(4) ? null : (Fighting)Objects.Part(fighter, typeof(Fighting));
        var gun = (Weapon)Objects.Part(weapon, typeof(Weapon));
        var script = (Spin)Objects.Part(own, typeof(Spin));
        script.spinVector = new Vector3(Dice.Roll(900) - 450, Dice.Of(0, 50000), Dice.Of(0, 100000));
        script.whenShoot = !Dice.Chance(3);
        Frames(30, () =>
        {
            float counter = Dice.Of(0.1f, 0.2f, 5f);
            if (fighting != null) fighting.counter = counter;
            gun.isActive = Dice.Chance(4);
            Objects.Send(script, "Update");
            TellATurn(own.transform.localRotation);
        }, script);
    }

    static void KeepInDimension()
    {
        GameObject parent = Begin("weapon"), own = Objects.In(parent, "sight");
        Objects.TurnTo(parent, Quaternion.Euler(Dice.Roll(360), Dice.Roll(4) * 90f, Dice.Roll(3) * 60f));
        own.transform.localPosition = new Vector3(Share(8f), Share(7f), Share(3f));
        var script = (KeepLocalPositionButStayInDimention)Objects.Part(own, typeof(KeepLocalPositionButStayInDimention));
        bool parentsTurn = Objects.ParentsTurn;
        Objects.ParentsTurn = true;
        Frames(4, () =>
        {
            Objects.Send(script, "LateUpdate");
            Vector3 at = own.transform.localPosition;
            told.Say(at.x + 0f, at.y + 0f, at.z + 0f);
        }, script);
        Objects.ParentsTurn = parentsTurn;
    }

    static void Scatter()
    {
        GameObject own = Begin("bullet");
        Objects.Part(own, typeof(ProjectileCollision));
        own.transform.position = new Vector3(Share(8f), Share(7f), Share(3f));
        own.transform.rotation = Quaternion.Euler(Dice.Roll(360), Dice.Roll(4) * 90f, Dice.Roll(3) * 60f);
        var script = (RayCastForward)Objects.Part(own, typeof(RayCastForward));
        script.spread = Dice.Of(0f, Share(2f));
        script.ignoreRotation = Dice.Chance(4);
        Objects.Send(script, "Start");
        Vector3 at = own.transform.position, last = Answers.Get<Vector3>(script, "lastPosition");
        told.Say(at.x, at.y, at.z, last.x, last.y, last.z);
        TellATurn(own.transform.rotation);
    }

    static void Walk()
    {
        GameObject fighter = Begin("fighter"), right = Objects.In(fighter, "right leg"), left = Objects.In(fighter, "left leg");
        Objects.Part(right, typeof(RightLeg));
        Objects.Part(left, typeof(LeftLeg));
        Objects.Part(fighter, typeof(AudioSource));
        var info = (CharacterInformation)Objects.Part(fighter, typeof(CharacterInformation));
        var controller = (Controller)Objects.Part(fighter, typeof(Controller));
        CharacterActions actions = Dice.Chance(4) ? null : (CharacterActions)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(CharacterActions));
        if (actions != null) actions.Movement = new InControl.TwoAxisInputControl();
        Answers.Set(controller, "mPlayerActions", actions);
        var script = (StepController)Objects.Part(fighter, typeof(StepController));
        script.steps = Enumerable.Range(0, 3).Select(at => Objects.Bare<AudioClip>("step" + at)).ToArray();
        script.legAngle = Dice.Of(70f, 30f);
        script.switchTime = Dice.Of(0.3f, 0.1f);
        Frames(30, () =>
        {
            Objects.TurnTo(right, Quaternion.Euler(Dice.Roll(4) * 45f, 0f, 0f));
            Objects.TurnTo(left, Quaternion.Euler(Dice.Roll(4) * 45f, 0f, 0f));
            info.sinceGrounded = Dice.Of(0f, 0f, 0.1f);
            info.paceState = Dice.Of(1, 1, 0);
            float along = Share(8f) - 0.5f;
            if (actions != null) Answers.Set(actions.Movement, "<X>k__BackingField", along);
            Objects.Send(script, "Update");
            Objects.GoOnWithTheRoutines();
            told.Say(info.leftSideForward);
        }, script);
    }
}
