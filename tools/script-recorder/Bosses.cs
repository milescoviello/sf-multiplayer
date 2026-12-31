using System;
using System.Linq;
using TMPro;
using UnityEngine;
using UnityEngine.Events;

/// The bosses that nothing in the game brings on: `BossBehaviour` goes from one behaviour to the next, and `God` greets the
/// players and hands them a weapon.
static class Bosses
{
    static Answers told;

    delegate void Size(IntPtr own, float value);

    public static void Begin()
    {
        Engine.On("ParticleSystem::set_startSize", new Size((own, size) => told.Say("starts at", size)));
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Action[] undo =
        {
            Engine.Instead(typeof(BossHealth), new Action<BossHealth, HealthHandler>(AttachBoss).Method),
            Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method),
            Engine.Instead(typeof(CodeAnimation), new Action<CodeAnimation>(Play).Method),
        };
        answers.Row("BossBehaviour", 200, _ => Behave());
        Action<object> played = Screens.Played;
        Screens.Played = Screens.TellWhatPlays;
        Action<object[]> heard = Sounds.Told;
        Sounds.Told = words => told.Say(words);
        Action<object, bool> falls = Objects.LetsFall;
        Objects.LetsFall = (body, on) => told.Say("falls", on);
        answers.Row("God", 100, _ => Greet());
        Objects.LetsFall = falls;
        Sounds.Told = heard;
        Screens.Played = played;
        foreach (Action one in undo) one();
    }

    static void AttachBoss(BossHealth own, HealthHandler boss) => told.Say("attaches", boss.name);

    static void AddShake(ScreenshakeHandler own, Vector3 shake) => told.Say("shakes", MapScripts.In(shake));

    static void Play(CodeAnimation own) => told.Say("animates");

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static float Share(float parts) => Dice.Roll(17) / parts;

    static Vector3 Somewhere() => new Vector3(0f, Dice.Roll(17) / 8f, Dice.Roll(17) / 4f);

    static UnityEvent Event(string text)
    {
        var made = new UnityEvent();
        made.AddListener(() => told.Say(text));
        return made;
    }

    static void Behave()
    {
        Levels.Start();
        Objects.New<BossHealth>("bar");
        GameObject boss = Objects.New("boss");
        On<HealthHandler>(boss);
        var ai = On<AI>(boss);
        Transform torso = Objects.In<Torso>(boss, "torso").transform;
        Transform[] places = { Objects.New("here").transform, Objects.New("there").transform };
        var own = On<BossBehaviour>(boss);
        own.behaviours = Dice.Some(1, 4, at => new BossBehaviour.Behaviour
        {
            timeNeededToComplete = Share(16f),
            targetPosition = Dice.Of(null, places[0], places[1]),
            distanceToPointAllowed = Share(4f),
            loops = Dice.Roll(3),
            events = Dice.Some(0, 3, number => new BossBehaviour.BehaviourEvents
            {
                eventDelayType = (BossBehaviour.BehaviourEvents.EventDelayType)Dice.Roll(3),
                eventDelay = Share(16f),
                behaviourEvent = Event("event " + at + number),
            }),
        });
        Objects.Send(own, "Start");
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 0.125f, 0.25f), 0f);
            foreach (Transform one in new[] { torso, places[0], places[1] })
                if (Dice.Chance(4)) one.position = Somewhere();
            Objects.Send(own, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(Answers.Get<int>(own, "currentBehaviour"), Answers.Get<float>(own, "timeNeededToCompleteCounter"), ai.behaviourTarget == null ? "nowhere" : ai.behaviourTarget.name,
                own.behaviours.Select(one => one.loopPoints).ToArray());
        }
    }

    static void Greet()
    {
        Levels.Start();
        Objects.New<ScreenshakeHandler>("shakes");
        Answers.Set(typeof(ScreenshakeHandler), "_instance", Objects.FirstOf<ScreenshakeHandler>());
        GameObject god = Objects.New("god");
        On<AudioSource>(god);
        var own = On<God>(god);
        own.startLevelEvent = Event("the level starts");
        own.playerNames = Dice.Some(0, 4, at => "name " + at);
        own.godText1 = Dice.Some(0, 3, at => new GodText { texts = "text " + at, importance = Share(8f), delay = Share(4f) });
        own.item1 = Objects.New("item");
        On<WeaponPickUp>(own.item1);
        On<Rigidbody>(own.item1);
        On<ConstantForce>(own.item1);
        own.text = Objects.New<TextMeshPro>("text");
        own.text.text = "";
        own.text.color = new Color(Share(16f), Share(16f), Share(16f), 1f);
        own.burst = Objects.In<ParticleSystem>(god, "burst");
        own.ringBurst = Objects.In<ParticleSystem>(god, "ring");
        own.ringBurstSmall = Objects.In<ParticleSystem>(god, "small ring");
        own.weaponSpawnPart = Objects.In<ParticleSystem>(god, "weapon");
        own.anim = Objects.New<CodeAnimation>("animation");
        own.battleAu = Objects.New<AudioSource>("battle");
        own.calmAu = Objects.New<AudioSource>("calm");
        own.battleAu.volume = own.calmAu.volume = 0f;
        own.voices = Dice.Some(1, 4, at => Objects.Bare<AudioClip>("voice " + at));
        MapScripts.constantForce = Somewhere();
        Objects.Send(own, "Start");
        for (int i = 0; i < 60; i++)
        {
            Objects.BeginAFrame(Dice.Of(1 / 64f, 0.125f, 0.5f), 0f);
            Objects.Send(own, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            told.Say(own.text.text, own.text.color.r, own.text.color.a, own.battleAu.volume, own.calmAu.volume);
        }
        foreach (WeaponPickUp made in Objects.Every<WeaponPickUp>().Skip(1))
            told.Say(made.name, made.flyUpAfter, MapScripts.In(MapScripts.constantForce));
        Answers.Set(typeof(ScreenshakeHandler), "_instance", null);
    }
}
