using System;
using System.Collections;
using UnityEngine;

/// What a fist does beside the hit: the sound that another player's game asks for, and time that stands still.
static class Punches
{
    static Answers told;

    public static void Record(Answers answers)
    {
        told = answers;
        Action<object[]> heard = Sounds.Told;
        Func<IntPtr, Vector3, Vector3> directed = Moving.Directed;
        Moving.Directed = Objects.DirectionInTheWorld;
        Objects.TurnsAreReal = true;
        Sounds.Told = words => told.Say("plays", ((AudioClip)words[2]).name);
        Action undo = Engine.Instead(typeof(ScreenshakeHandler), new Action<ScreenshakeHandler, Vector3>(AddShake).Method);
        answers.Row("PunchForce.PlayPunchSound", 60, _ => Sound());
        answers.Row("PunchForce.HitStop", 60, _ => Stop());
        undo();
        Sounds.Told = heard;
        Objects.TurnsAreReal = false;
        Moving.Directed = directed;
        Time.timeScale = 1f;
    }

    static void AddShake(ScreenshakeHandler own, Vector3 direction) => told.Say("shakes", MapScripts.In(direction));

    static PunchForce Fist()
    {
        Levels.Start();
        return (PunchForce)Objects.Part(Objects.New("fist"), typeof(PunchForce));
    }

    static void Sound()
    {
        PunchForce own = Fist();
        Transform aim = Objects.New("aim").transform;
        Answers.Set(own, "aimDir", aim);
        Answers.Set(own, "au", Objects.New<AudioSource>("mouth"));
        Answers.Set(own, "screenShake", Objects.New<ScreenshakeHandler>("camera"));
        own.clips = Dice.Some(0, 3, at => Sounds.Clip("punch " + at));
        for (int i = 0; i < 6; i++)
        {
            Objects.Stand(aim.gameObject, Vector3.zero, Dice.Roll(1440) / 4f, Vector3.one);
            own.PlayPunchSound();
        }
    }

    static void Stop()
    {
        PunchForce own = Fist();
        Time.timeScale = Dice.Of(1f, 0.5f);
        own.StartCoroutine((IEnumerator)Answers.Call(own, "HitStop", Dice.Roll(17) / 80f));
        for (int i = 0; i < 20; i++)
        {
            told.Say(Time.timeScale);
            float seconds = Dice.Of(1 / 64f, 1 / 60f, 1 / 30f);
            Objects.EndAFrame();
            Objects.BeginAFrame(seconds * Time.timeScale, seconds);
            Objects.GoOnWithTheRoutines();
        }
    }
}
