using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using InControl;
using LevelEditor;
using UnityEngine;
using UnityEngine.Events;
using UnityEngine.EventSystems;

/// Small scripts that switch something with a weapon, a ray or a computer player, the functions the game adds to its types,
/// and values that classes start with.
static class Followers
{
    static Answers told;
    static bool isAnyKeyDown;

    delegate byte Flag();

    public static void Record(Answers answers)
    {
        told = answers;
        answers.Row("EnableScriptIfActive", 30, _ => FollowAWeapon());
        answers.Row("EnableIfAttacking", 30, _ => FollowAnAttack());
        answers.Row("EnableParticlesByRaycast", 50, _ => FollowARay());
        Engine.On("Input::get_anyKey", new Flag(() => (byte)(isAnyKeyDown ? 1 : 0)));
        answers.Row("AnyInputEvent", 60, _ => HearAnyInput());
        answers.Row("DirectoryExtensions.Merge", 20, _ => Merge());
        answers.Row("ObjectExtensions.SetRectWidth", 100, _ => Widen());
        answers.Row("ObjectExtensions.FetchComponent", 10, _ => Fetch());
        answers.Row("ByteFloat", 300, _ => Shorten());
        answers.Row("ConstrainSelectionToChildren", 60, _ => Constrain());
        answers.Row("Values.Started", 1, _ => TellTheValues());
    }

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static void HearAnyInput()
    {
        Levels.Start();
        InputDevice[] pads = Dice.Some(0, 3, at =>
        {
            var pad = new InputDevice("pad" + at);
            pad.AddControl(InputControlType.Action1, "A");
            return pad;
        });
        InputManager.Devices = pads.ToList().AsReadOnly();
        var own = Objects.New<AnyInputEvent>("own");
        own.anyInputEvent = new UnityEvent();
        own.anyInputEvent.AddListener(() => told.Say("invoked"));
        for (ulong tick = 1; tick <= 12; tick++)
        {
            foreach (InputDevice pad in pads)
            {
                pad.GetControl(InputControlType.Action1).UpdateWithState(Dice.Chance(6), tick, 1f / 64f);
                pad.GetControl(InputControlType.Action1).Commit();
            }
            isAnyKeyDown = Dice.Chance(8);
            if (own.enabled) Objects.Send(own, "Update");
            told.Say(own.enabled);
        }
        isAnyKeyDown = false;
        InputManager.Devices = new List<InputDevice>().AsReadOnly();
    }

    static void FollowAWeapon()
    {
        Levels.Start();
        GameObject gun = Objects.New("gun");
        var weapon = On<Weapon>(gun);
        var own = On<EnableScriptIfActive>(gun);
        own.scriptToEnable = Objects.New<MoveObject>("other");
        Objects.Send(own, "Start");
        for (int i = 0; i < 10; i++)
        {
            weapon.isActive = Dice.Chance();
            Objects.Send(own, "Update");
            told.Say(own.scriptToEnable.enabled);
        }
    }

    static void FollowAnAttack()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        var ai = On<AI>(fighter);
        var own = Objects.In<EnableIfAttacking>(fighter, "sign");
        own.obj = Objects.New("obj");
        Objects.Send(own, "Start");
        for (int i = 0; i < 10; i++)
        {
            ai.attacking = Dice.Chance();
            Objects.Send(own, "Update");
            told.Say(own.obj.activeSelf);
        }
    }

    static void FollowARay()
    {
        Levels.Start();
        GameObject sparks = Objects.New("sparks");
        ParticleSystem[] parts = Dice.Some(1, 3, at => Objects.In<ParticleSystem>(sparks, "part " + at));
        var own = On<EnableParticlesByRaycast>(sparks);
        own.rayCaster = Objects.New<RayCast>("ray");
        Objects.Send(own, "Start");
        for (int i = 0; i < 12; i++)
        {
            own.rayCaster.hitSomething = Dice.Chance();
            own.rayCaster.gameObject.SetActive(!Dice.Chance(3));
            Objects.Send(own, "Update");
            told.Say(Answers.Get<bool>(own, "isOn"), parts.Select(part => MapScripts.IsOn(part)).ToArray());
        }
    }

    static void Merge()
    {
        Dice.Roll(1000000);
        Func<string, DirectoryInfo[]> some = kind => Dice.Some(0, 3, at => new DirectoryInfo(kind + at));
        told.Say(some("a").Merge(some("b")).Select(one => one.Name).ToArray().Cast<object>().ToArray());
    }

    static void Widen()
    {
        Levels.Start();
        var own = (RectTransform)Objects.New<UnityEngine.UI.Image>("panel").transform;
        Objects.Put(own.gameObject, new Vector3(Dice.Roll(33) - 16, Dice.Roll(33) / 3f, 0f), new Vector2(Dice.Roll(90) / 7f, Dice.Roll(90) / 3f));
        own.SetRectWidth(new Vector2(Dice.Roll(90) / 7f, Dice.Roll(90) / 3f));
        told.Say(own.anchoredPosition.x, own.anchoredPosition.y, own.sizeDelta.x, own.sizeDelta.y);
    }

    static void Fetch()
    {
        Levels.Start();
        GameObject on = Objects.New("on");
        MoveObject known = Dice.Chance() ? On<MoveObject>(on) : null;
        for (int i = 0; i < 3; i++)
        {
            var found = on.FetchComponent<MoveObject>();
            told.Say(known == null, ReferenceEquals(found, known), on.GetComponents<MoveObject>().Length);
            known = found;
        }
    }

    static void Shorten() => told.Say(new ByteFloat(Dice.Of((Dice.Roll(40001) - 20000) / 100f, (Dice.Roll(2001) - 960) / 64f)).Value);

    static void Constrain()
    {
        Levels.Start();
        var events = Objects.New<EventSystem>("events");
        EventSystem.current = events;
        GameObject panel = Objects.New("panel");
        var own = On<ConstrainSelectionToChildren>(panel);
        GameObject[] buttons = { Objects.In(panel, "inside"), Objects.In(panel, "also inside"), Objects.New("outside") };
        for (int i = 0; i < 20; i++)
        {
            Objects.BeginAFrame(1 / 64f, 1 / 64f);
            own.isActive = !Dice.Chance(4);
            if (Dice.Chance()) events.SetSelectedGameObject(Dice.Of(null, buttons[0], buttons[1], buttons[2]));
            Objects.Send(own, "Update");
            told.Say(NameOf(events.currentSelectedGameObject));
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(NameOf(events.currentSelectedGameObject));
        }
        EventSystem.current = null;
    }

    static string NameOf(GameObject own) => own == null ? "nothing" : own.name;

    static void TellTheValues()
    {
        Levels.Start();
        var ice = Objects.New<DestructibleObject>("ice");
        told.Say(ice.forceThreshold, ice.simpleDestruction, ice.shouldDisableAllRigidBodiesOnInit);
        told.Say(Objects.New<TeamHolder>("shot").team);
    }
}
