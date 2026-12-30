using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Events;

/// `CodeAnimation` and `CodeStateAnimation`: what they do to a place, a size and a frame while they are played, switched off
/// and paused. The curves are steps, the engine's own curves have tests of their own.
static class Moving
{
    class Steps
    {
        public float[] Times, Values;

        public float At(float time)
        {
            if (time <= Times[0]) return Values[0];
            if (time >= Times[Times.Length - 1]) return Values[Values.Length - 1];
            return Values[Times.TakeWhile(own => own <= time).Count() - 1];
        }
    }

    static readonly Dictionary<AnimationCurve, Steps> Curves = new Dictionary<AnimationCurve, Steps>();
    static Answers told;

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.Instead(typeof(AnimationCurve), new Action<AnimationCurve, Keyframe[]>(Init).Method);
        Engine.Instead(typeof(AnimationCurve), new Action<AnimationCurve>(Cleanup).Method);
        Engine.Instead(typeof(AnimationCurve), new Func<AnimationCurve, float, float>(Evaluate).Method);
        Engine.Instead(typeof(MultiplayerManager), new Action<MultiplayerManager, byte[]>(SendMapInfo).Method);
        answers.Row("CodeAnimation", 300, _ => Animate());
        answers.Row("CodeStateAnimation", 300, _ => Switch());
    }

    static void Init(AnimationCurve own, Keyframe[] keys) { }

    static void Cleanup(AnimationCurve own) { }

    static float Evaluate(AnimationCurve own, float time) => Curves[own].At(time);

    static void SendMapInfo(MultiplayerManager own, byte[] data) => told.Say("tells", data);

    static AnimationCurve Curve()
    {
        float[] pauses = Dice.Some(1, 3, _ => Dice.Of(0.25f, 0.5f));
        var steps = new Steps { Times = new float[pauses.Length + 1], Values = new float[pauses.Length + 1] };
        for (int i = 0; i < pauses.Length; i++) steps.Times[i + 1] = steps.Times[i] + pauses[i];
        for (int i = 0; i < steps.Values.Length; i++) steps.Values[i] = Dice.Of(-2f, -0.5f, 0f, 0.3f, 1f, 1.7f);
        var curve = new AnimationCurve();
        Curves[curve] = steps;
        return curve;
    }

    static T Place<T>(out GameObject parent, bool isOn) where T : Component
    {
        Levels.Start();
        Steam.Tell = text => { };
        Curves.Clear();
        parent = Objects.New("parent");
        GameObject on = Objects.In(parent, Dice.Of("a", "moving", "platform"));
        if (!isOn) on.SetActive(false);
        T own = (T)Objects.Part(on, typeof(T));
        Objects.Put(own.gameObject, new Vector3(Dice.Roll(9) - 4, Dice.Roll(9) / 3f, Dice.Roll(9) / 7f), new Vector2(Dice.Roll(9), Dice.Roll(9) / 3f));
        own.transform.localScale = new Vector3(Dice.Of(1f, 0.7f), Dice.Of(1f, 1.3f), Dice.Of(1f, 0.1f));
        return own;
    }

    static void Animate()
    {
        bool isAwake = !Dice.Chance(4);
        var own = Place<CodeAnimation>(out GameObject parent, isAwake);
        bool hosts = Dice.Chance();
        Options.Network(online: Dice.Chance(3), hosts: hosts, isPublic: false);
        own.animationType = Dice.Of(CodeAnimation.AnimationType.Scale, CodeAnimation.AnimationType.Position);
        own.looping = Dice.Chance(4);
        own.playOnAwake = Dice.Chance();
        own.disableObjectAfterAnimation = Dice.Chance(4);
        own.ignoreTimeScale = Dice.Chance();
        own.useX = Dice.Chance();
        own.useY = Dice.Chance();
        own.useZ = Dice.Chance();
        own.curve = Curve();
        own.duration = Dice.Of(own.looping ? 0.05f : 0f, 0.05f, 0.1f, 0.3f);
        own.aditionalRandomDuration = Dice.Of(0f, 0f, 0.2f);
        own.multiplier = Dice.Of(1f, 1f, -0.7f);
        own.firstDelay = Dice.Of(0f, 0f, 0.05f);
        own.loops = Dice.Roll(3);
        own.EndEvent = new UnityEvent();
        own.EndEvent.AddListener(() => told.Say("ends"));
        Answers.Set(own, "m_ShallSync", Dice.Chance());
        if (Dice.Chance(4)) ((RandomValue)Objects.Part(own.gameObject, typeof(RandomValue))).value = Dice.Of(0.8f, 1.1f);
        if (isAwake)
        {
            Answers.Call(own, "Awake");
            Answers.Call(own, "OnEnable");
        }
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 3) / 64f, Dice.Of(1, 2, 20) / 64f);
            TimeHandler.pauseTime = Dice.Of(0f, 1f, 1f);
            switch (Dice.Roll(8))
            {
                case 0: own.Play(); break;
                case 1:
                    if (!isAwake && parent.activeSelf && !own.gameObject.activeSelf)
                    {
                        isAwake = true;
                        Answers.Call(own, "Awake");
                    }
                    if (isAwake) own.gameObject.SetActive(!own.gameObject.activeSelf);
                    break;
                case 2:
                    if (isAwake) parent.SetActive(!parent.activeSelf);
                    break;
                case 3:
                    byte length = (byte)Dice.Of(own.name.Length, 5);
                    own.RecieveMapInfo(new[] { length }.Concat(BitConverter.GetBytes(Dice.Of(0.02f, 0.2f))).ToArray());
                    break;
            }
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            Tell(own.gameObject);
            told.Say(own.duration, own.firstDelay, own.IsPlaying, Answers.Get<int>(own, "currentLoops"), own.gameObject.activeSelf);
        }
        TimeHandler.pauseTime = 1f;
    }

    static void Switch()
    {
        var own = Place<CodeStateAnimation>(out GameObject parent, true);
        own.animationType = Dice.Of(CodeStateAnimation.AnimationType.Scale, CodeStateAnimation.AnimationType.Position);
        own.state1 = Dice.Chance();
        own.rectScale = Dice.Chance();
        own.scaleWithTimeScale = Dice.Chance();
        own.useX = Dice.Chance();
        own.useY = Dice.Chance();
        own.useZ = Dice.Chance();
        own.curve = Curve();
        own.duration = Dice.Of(0f, 0.05f, 0.1f);
        own.multiplier = Dice.Of(1f, 1f, -0.7f);
        own.curve2 = Curve();
        own.duration2 = Dice.Of(0f, 0.05f, 0.1f);
        own.multiplier2 = Dice.Of(1f, 1f, 3f);
        own.dontPlayFor = Dice.Of(0f, 0f, 0.05f);
        Answers.Call(own, "Start");
        for (int i = 0; i < 40; i++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 3) / 64f, Dice.Of(1, 2, 20) / 64f);
            switch (Dice.Roll(8))
            {
                case 0: own.Switch(); break;
                case 1: own.state1 = Dice.Chance(); break;
                case 2: parent.SetActive(!parent.activeSelf); break;
                case 3: own.dontPlayFor = Dice.Of(0f, 0.05f); break;
            }
            if (parent.activeSelf) Answers.Call(own, "Update");
            Objects.GoOnWithTheRoutines();
            Objects.EndAFrame();
            Tell(own.gameObject);
            told.Say(own.state1, own.isAnimating, Answers.Get<bool>(own, "isState1"), own.dontPlayFor);
        }
    }

    static void Tell(GameObject own)
    {
        Vector3 at = own.transform.localPosition, scale = own.transform.localScale;
        Vector2 size = ((RectTransform)own.transform).sizeDelta;
        told.Say(at.x, at.y, at.z, scale.x, scale.y, scale.z, size.x, size.y);
    }
}
