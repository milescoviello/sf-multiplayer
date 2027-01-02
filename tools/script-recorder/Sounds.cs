using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using UnityEngine;
using UnityEngine.Audio;

/// What plays music and sounds: sources that keep what they are told and say what they play.
static class Sounds
{
    class Source
    {
        public float Volume = 1f, Pitch = 1f, Pan;
        public IntPtr Clip;
        public bool IsPlaying;
    }

    public static Action<object[]> Told = words => { };

    static readonly Dictionary<IntPtr, Source> Sources = new Dictionary<IntPtr, Source>();
    static readonly Dictionary<string, float> Mixed = new Dictionary<string, float>();
    static readonly List<UnityEngine.Object> KeptAlive = new List<UnityEngine.Object>();
    static float cutoff;
    public static Vector3 Speed;
    static Answers told;

    delegate void SetNumber(IntPtr own, float value);
    delegate float Number(IntPtr own);
    delegate byte Flag(IntPtr own);
    delegate void SetClip(IntPtr own, IntPtr clip);
    delegate IntPtr GetClip(IntPtr own);
    delegate void Play(IntPtr own, ulong delay);
    delegate void PlayOneShot(IntPtr own, IntPtr clip, float volume);
    delegate void Give(IntPtr own, IntPtr value);
    delegate byte SetMixed(IntPtr own, IntPtr name, float value);
    delegate byte GetMixed(IntPtr own, IntPtr name, IntPtr value);

    public static void Begin()
    {
        Engine.On("AudioSource::get_volume", new Number(own => Of(own).Volume));
        Engine.On("AudioSource::set_volume", new SetNumber((own, value) => Of(own).Volume = Mathf.Clamp01(value)));
        Engine.On("AudioSource::get_pitch", new Number(own => Of(own).Pitch));
        Engine.On("AudioSource::set_pitch", new SetNumber((own, value) => Of(own).Pitch = value));
        Engine.On("AudioSource::set_panStereo", new SetNumber((own, value) => Of(own).Pan = value));
        Engine.On("AudioSource::get_clip", new GetClip(own => Of(own).Clip));
        Engine.On("AudioSource::set_clip", new SetClip((own, clip) => Of(own).Clip = clip));
        Engine.On("AudioSource::get_isPlaying", new Flag(own => (byte)(Of(own).IsPlaying ? 1 : 0)));
        Engine.On("AudioSource::Play", new Play((own, delay) =>
        {
            Of(own).IsPlaying = true;
            Told(new object[] { "plays", Engine.At(own), Engine.At(Of(own).Clip) });
        }));
        Engine.On("AudioSource::PlayOneShot", new PlayOneShot((own, clip, volume) => Told(new[] { "plays", Engine.At(own), Engine.At(clip), volume })));
        Engine.On("AudioLowPassFilter::get_cutoffFrequency", new Number(own => cutoff));
        Engine.On("AudioLowPassFilter::set_cutoffFrequency", new SetNumber((own, value) => cutoff = value));
        Engine.On("Rigidbody::INTERNAL_get_velocity", new Give((own, value) => Objects.Write(value, Speed)));
        Engine.On("Audio.AudioMixer::SetFloat", new SetMixed((own, name, value) => { Mixed[(string)Engine.At(name)] = value; return 1; }));
        Engine.On("Audio.AudioMixer::GetFloat", new GetMixed((own, name, value) => { Marshal.Copy(new[] { Mixed[(string)Engine.At(name)] }, 0, value, 1); return 1; }));
    }

    static Source Of(IntPtr own)
    {
        if (!Sources.ContainsKey(own)) Sources[own] = new Source();
        return Sources[own];
    }

    static Source Of(AudioSource own) => Of(Engine.Address(own));

    static float Share() => Dice.Roll(17) / 16f;

    static void Clear()
    {
        Levels.Start();
        Sources.Clear();
        KeptAlive.Clear();
        Curves.Clear();
    }

    public static void Record(Answers answers)
    {
        told = answers;
        Told = answers.Say;
        answers.Row("MusicHandler", 200, _ => Music());
        answers.Row("AudioManager", 100, _ => Mix());
        answers.Row("OptionsHolder.Start", 60, _ => StartWithTheOptions());
        answers.Row("ChainSounds", 100, _ => Chain());
        answers.Row("FlameAudioHandler", 100, _ => Flame());
        answers.Row("LaserAudioHandler", 100, _ => Laser());
        answers.Row("SoundsOfTheMap", 200, _ => OfTheMap());
        Told = words => { };
    }

    public static AudioClip Clip(string name)
    {
        var own = Objects.Bare<AudioClip>(name);
        KeptAlive.Add(own);
        return own;
    }

    static AudioSource On(GameObject on)
    {
        var own = (AudioSource)Objects.Part(on, typeof(AudioSource));
        Of(own).Volume = Share();
        Of(own).Pitch = 0.5f + Share();
        return own;
    }

    static void Say(string name, AudioSource own) => told.Say(name, Of(own).Volume, Of(own).Pitch, Of(own).Pan);

    static void Music()
    {
        Clear();
        GameObject on = Objects.New("music");
        AudioSource au = On(on), first = On(Objects.New("first")), second = On(Objects.New("second"));
        Objects.Part(on, typeof(AudioLowPassFilter));
        cutoff = Dice.Of(600f, 5000f, 22000f);
        var own = (MusicHandler)Objects.Part(on, typeof(MusicHandler));
        own.specialAu = first;
        own.specialAu2 = second;
        own.myMusic = Dice.Some(1, 7, i => new MusicClip { clip = Clip("song" + i), volume = Share() });
        AudioClip[] special = { Clip("boss"), Clip("end") };
        Answers.Call(own, "Awake");
        Answers.Call(own, "Start");
        told.Say("same", ReferenceEquals(MusicHandler.Instance, own));
        for (int frame = 0; frame < 30; frame++)
        {
            Objects.BeginAFrame(Dice.Of(0, 1, 2, 8) / 64f, Dice.Of(1, 2, 8) / 64f);
            if (Dice.Chance(4)) own.StartMusic();
            if (Dice.Chance(6)) Of(au).IsPlaying = false;
            GameManager.stillInMenu = Dice.Chance(3);
            PauseManager.isPaused = Dice.Chance(3);
            if (Dice.Chance(6)) own.PlaySpecialSong(Dice.Of(special), Dice.Roll(2), Dice.Roll(3));
            if (Dice.Chance(6))
            {
                AudioClip song = Dice.Chance() ? special[0] : null;
                var map = Objects.New<MapInfo>("map");
                map.mapMusic = song;
                map.dontSpawnBots = Dice.Chance();
                Answers.Call(map, "Start");
                told.Say("bots may come", MapInfo.canSpawnBots);
                UnityEngine.Object.Destroy(map.gameObject);
            }
            if (Dice.Chance(8))
            {
                var weapon = Objects.New<WeaponPickUp>("weapon");
                weapon.sendTheMovementAbility = Dice.Chance() ? 2 : -1;
                weapon.specialMusic = Dice.Chance() ? special[1] : null;
                weapon.soundEffect = Dice.Chance() ? special[0] : null;
                Answers.Call(weapon, "OnDestroy");
            }
            Answers.Call(own, "Update");
            if (Dice.Chance(8)) told.Say("silent", own.FadeOutVolume());
            Say("song", au);
            Say("first", first);
            Say("second", second);
            told.Say(cutoff);
            Objects.EndAFrame();
        }
    }

    static void Mix()
    {
        Clear();
        var own = Objects.New<AudioManager>("mixer");
        own.masterMixer = Objects.Bare<AudioMixer>("master");
        KeptAlive.Add(own.masterMixer);
        own.curve = new AnimationCurve(new Keyframe(0f, -80f), new Keyframe(25f, -20f), new Keyframe(50f, -10f), new Keyframe(75f, 0f));
        foreach (string name in new[] { "master", "music", "sfx", "blackHole" }) Mixed[name] = -Dice.Roll(81);
        Answers.Call(own, "Start");
        for (int frame = 0; frame < 10; frame++)
        {
            Objects.BeginAFrame(0f, Dice.Of(0, 1, 2, 8) / 64f);
            if (Dice.Chance(3))
            {
                OptionsHolder.masterVolume = Dice.Roll(101);
                OptionsHolder.musicVolume = Dice.Roll(101);
                OptionsHolder.SFXVolume = Dice.Roll(101);
                own.SetMixers();
            }
            Answers.Call(own, "Update");
            told.Say(Mixed["master"], Mixed["music"], Mixed["sfx"], Mixed["blackHole"]);
            Objects.EndAFrame();
        }
    }

    static void StartWithTheOptions()
    {
        Clear();
        Objects.BeginAFrame(0f, 0f);
        GameObject on = Objects.New("options");
        OptionsHolder own = Options.On(on);
        var audio = (AudioManager)Objects.Part(on, typeof(AudioManager));
        audio.masterMixer = Objects.Bare<AudioMixer>("master");
        KeptAlive.Add(audio.masterMixer);
        audio.curve = new AnimationCurve(new Keyframe(0f, -80f), new Keyframe(25f, -20f), new Keyframe(50f, -10f), new Keyframe(75f, 0f));
        foreach (string name in new[] { "master", "music", "sfx", "blackHole" }) Mixed[name] = -Dice.Roll(81);
        foreach (string name in new[] { "Master", "Music", "SFX" }) PlayerPrefs.SetInt(name, Dice.Roll(11));
        Objects.Send(own, "Start");
        Objects.EndAFrame();
        Objects.BeginAFrame(0f, 0.125f);
        Answers.Call(audio, "Update");
        told.Say(OptionsHolder.masterVolume, OptionsHolder.musicVolume, OptionsHolder.SFXVolume);
        told.Say(Mixed["master"], Mixed["music"], Mixed["sfx"], Mixed["blackHole"]);
        Objects.EndAFrame();
    }

    static void Chain()
    {
        Clear();
        GameObject on = Objects.New("chain");
        AudioSource au = On(on);
        Objects.Part(on, typeof(Rigidbody));
        var own = (ChainSounds)Objects.Part(on, typeof(ChainSounds));
        own.multiplier = 1f + Dice.Roll(4);
        own.lerpSpeed = Dice.Of(0f, 0.5f, 10f);
        Answers.Call(own, "Start");
        for (int frame = 0; frame < 10; frame++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 8) / 64f, 1 / 64f);
            Speed = new Vector3(Dice.Roll(9) - 4, Dice.Roll(9) / 3f, Dice.Roll(9) / 7f);
            Answers.Call(own, "Update");
            Say("chain", au);
            Objects.EndAFrame();
        }
    }

    static void Flame()
    {
        Clear();
        GameObject on = Objects.New("flame");
        AudioSource au = On(on);
        var own = (FlameAudioHandler)Objects.Part(on, typeof(FlameAudioHandler));
        Answers.Call(own, "Start");
        for (int frame = 0; frame < 20; frame++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 16) / 64f, 1 / 64f);
            if (Dice.Chance(5)) Answers.Call(Objects.New<AddFire>("fire"), "Start");
            Answers.Call(own, "Update");
            Say("flame", au);
            told.Say(FlameAudioHandler.fireTime);
            Objects.EndAFrame();
        }
    }

    static void Laser()
    {
        Clear();
        GameObject on = Objects.New("laser");
        AudioSource au = On(on), hit = On(Objects.New("hit"));
        var ray = (RayCast)Objects.Part(Objects.In(on, "ray"), typeof(RayCast));
        var own = (LaserAudioHandler)Objects.Part(on, typeof(LaserAudioHandler));
        own.hitSource = hit;
        Answers.Call(own, "Start");
        for (int frame = 0; frame < 10; frame++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 8) / 64f, 1 / 64f);
            ray.hitSomething = !Dice.Chance(3);
            ray.distanceToHit = ray.hitSomething ? Dice.Roll(200) / 4f : 50f;
            Answers.Call(own, "Update");
            Say("laser", au);
            Say("hit", hit);
            Objects.EndAFrame();
        }
    }

    static void OfTheMap()
    {
        Clear();
        GameObject on = Objects.New("crate");
        AudioSource au = On(on);
        var pitch = (RandomPitch)Objects.Part(on, typeof(RandomPitch));
        pitch.min = 0.9f + Share() / 8f;
        pitch.max = 1f + Share();
        Answers.Call(pitch, "Awake");
        var pan = (SoundPan)Objects.Part(on, typeof(SoundPan));
        Objects.Put(on, new Vector3(0f, 0f, Dice.Roll(41) - 20 + Share()), new Vector2(0f, 0f));
        Answers.Call(pan, "Start");
        Answers.Call(pan, "Update");
        Say("crate", au);
        var clips = (PlayRandomClip)Objects.Part(on, typeof(PlayRandomClip));
        clips.clips = Dice.Some(1, 5, i => Clip("laugh" + i));
        Answers.Call(clips, "Start");
        var ghost = (GhostPlatformSound)Objects.Part(on, typeof(GhostPlatformSound));
        au.clip = Clip("ghost");
        Answers.Call(ghost, "Awake");
        told.Say("same", ReferenceEquals(GhostPlatformSound.Instance, ghost));
        var ice = (IceDestructionAudio)Objects.Part(on, typeof(IceDestructionAudio));
        ice.clips = Dice.Some(0, 3, i => Clip("ice" + i));
        Answers.Call(ice, "Awake");
        for (int frame = 0; frame < 10; frame++)
        {
            Objects.BeginAFrame(Dice.Of(1, 4, 8, 20) / 64f, 1 / 64f);
            Answers.Call(ghost, "Update");
            Answers.Call(ice, "Update");
            if (Dice.Chance()) ghost.PlaySound();
            if (Dice.Chance()) ice.PlayDestruction();
            Objects.EndAFrame();
        }
    }
}
