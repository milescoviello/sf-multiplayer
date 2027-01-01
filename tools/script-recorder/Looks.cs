using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// How a fighter looks: the lines through its limbs, the red of a wound and a copy that fades.
static class Looks
{
    static readonly Dictionary<object, Vector3[]> Points = new Dictionary<object, Vector3[]>();
    static readonly Dictionary<object, bool> IsOn = new Dictionary<object, bool>();
    static Answers told;

    delegate void SetCount(IntPtr own, int count);
    delegate IntPtr Give(IntPtr own);
    delegate void Take(IntPtr own, IntPtr value);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("LineRenderer::set_positionCount", new SetCount((own, count) => Points[Engine.At(own)] = new Vector3[count]));
        Engine.On("Renderer::get_material", new Give(own => Engine.Address(Menus.Drawn[Engine.At(own)])));
        Engine.On("Renderer::set_sharedMaterial", new Take((own, material) => Menus.Drawn[Engine.At(own)] = (Material)Engine.At(material)));
        Action[] undo =
        {
            Engine.Instead(typeof(Material), new Action<Material, Color>(set_color).Method),
            Engine.Instead(typeof(Renderer), new Action<Renderer, bool>(set_enabled).Method),
            Engine.Instead(typeof(LineRenderer), new Action<LineRenderer, int, Vector3>(SetPosition).Method),
        };
        answers.Row("SetLinePositions", 200, _ => GoThroughTheLimbs());
        answers.Row("SetColorWhenDamaged", 200, _ => TurnRed());
        answers.Row("FadeSprite", 100, _ => Fade());
        Objects.TurnsAreReal = Objects.ChildrenTurnAlong = Objects.ParentsTurn = true;
        answers.Row("FollowRotation", 100, _ => TurnAlong());
        answers.Row("OrigoMeBro", 20, _ => StayAtTheOrigin());
        Objects.TurnsAreReal = Objects.ChildrenTurnAlong = Objects.ParentsTurn = false;
        foreach (Action one in undo) one();
    }

    static void set_color(Material own, Color color) => Menus.Paints[own] = new[] { color.r, color.g, color.b, color.a };

    static void set_enabled(Renderer own, bool on) => IsOn[own] = on;

    static void SetPosition(LineRenderer own, int index, Vector3 at) => Points[own][index] = at;

    static T On<T>(GameObject on) where T : Component => (T)Objects.Part(on, typeof(T));

    static Color AnyColor() => new Color(Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(5) / 4f, Dice.Roll(8) / 7f);

    static Material Paint()
    {
        var own = Objects.Bare<Material>("paint");
        Color color = AnyColor();
        Menus.Paints[own] = new[] { color.r, color.g, color.b, color.a };
        return own;
    }

    static float SinceDamage() => Dice.Of(0f, 0.05f, 0.099999994f, 0.1f, 0.10000001f, 5f);

    static string Text(Color color) => string.Join(",", new[] { color.r, color.g, color.b, color.a }.Select(part => BitConverter.ToUInt32(BitConverter.GetBytes(part), 0).ToString("x8")).ToArray());

    static void GoThroughTheLimbs()
    {
        Levels.Start();
        GameObject root = Objects.New("fighter");
        HealthHandler health = Dice.Chance(4) ? null : On<HealthHandler>(root);
        GameObject limb = Objects.In(root, "limb");
        var line = On<LineRenderer>(limb);
        Material[] paints = { Paint(), Paint() };
        Menus.Drawn[line] = paints[0];
        var own = On<SetLinePositions>(limb);
        own.dmgMat = paints[1];
        own.transforms = Enumerable.Range(0, 1 + Dice.Roll(4)).Select(at => Objects.In(root, "joint" + at).transform).ToArray();
        for (int i = 0; i < 5; i++)
        {
            foreach (Transform joint in own.transforms) joint.position = new Vector3(Dice.Roll(9) / 4f, (Dice.Roll(33) - 16) / 4f, (Dice.Roll(33) - 16) / 4f);
            if (health != null) health.sinceDamage = SinceDamage();
            IsOn[line] = false;
            Answers.Call(own, i == 0 ? "Start" : "Update");
            told.Say(Points[line].Select(MapScripts.In).ToArray(), Array.IndexOf(paints, Menus.Drawn[line]), IsOn[line]);
        }
    }

    static void TurnRed()
    {
        Levels.Start();
        GameObject root = Objects.New("fighter");
        var health = On<HealthHandler>(root);
        Material[] paints = { Paint(), Paint(), Paint() };
        On<CharacterInformation>(root).myMaterial = paints[1];
        GameObject head = Objects.In(root, "head");
        SpriteRenderer sprite = Dice.Chance() ? On<SpriteRenderer>(head) : null;
        MeshRenderer mesh = sprite == null || Dice.Chance() ? On<MeshRenderer>(head) : null;
        if (sprite != null) sprite.color = AnyColor();
        if (mesh != null) Menus.Drawn[mesh] = paints[0];
        var own = On<SetColorWhenDamaged>(head);
        own.red = paints[2];
        Answers.Call(own, "Start");
        for (int i = 0; i < 5; i++)
        {
            health.sinceDamage = SinceDamage();
            Answers.Call(own, "Update");
            told.Say(sprite == null ? "no sprite" : Text(sprite.color), mesh == null ? -1 : Array.IndexOf(paints, Menus.Drawn[mesh]));
        }
    }

    static Quaternion Turn() => Quaternion.Euler(Dice.Roll(360), Dice.Roll(360), Dice.Roll(360));

    static void TurnAlong()
    {
        Levels.Start();
        GameObject weapon = Objects.New("weapon");
        weapon.transform.rotation = Turn();
        var own = Objects.In<FollowRotation>(weapon, "aimer");
        own.target = Objects.New("aim").transform;
        for (int i = 0; i < 3; i++)
        {
            own.target.rotation = Turn();
            Answers.Call(own, "Update");
            Quaternion turned = own.transform.localRotation;
            told.Say(new[] { turned.x, turned.y, turned.z, turned.w }.Select(part => (int)Math.Floor(part * 4096.0 + 0.5)).ToArray());
        }
    }

    static Vector3 Spot() => new Vector3((Dice.Roll(33) - 16) / 4f, (Dice.Roll(33) - 16) / 4f, (Dice.Roll(33) - 16) / 4f);

    static void StayAtTheOrigin()
    {
        Levels.Start();
        GameObject fighter = Objects.New("fighter");
        fighter.transform.position = Spot();
        var own = Objects.In<OrigoMeBro>(fighter, "canvas");
        own.transform.localPosition = Spot();
        Answers.Call(own, "LateUpdate");
        Vector3 at = own.transform.position;
        told.Say(at.x, at.y, at.z);
    }

    static void Fade()
    {
        Levels.Start();
        GameObject copy = Objects.New("copy");
        SpriteRenderer sprite = Dice.Chance() ? On<SpriteRenderer>(copy) : null;
        LineRenderer line = sprite == null ? On<LineRenderer>(copy) : null;
        if (sprite != null) sprite.color = AnyColor();
        else Menus.Drawn[line] = Paint();
        var own = On<FadeSprite>(copy);
        Answers.Call(own, "Start");
        for (int i = 0; i < 40 && copy.activeSelf; i++)
        {
            Objects.BeginAFrame(Dice.Of(1, 3, 9) / 210f, 0f);
            Answers.Call(own, "Update");
            told.Say(Text(sprite != null ? sprite.color : line.material.color), copy.activeSelf);
        }
    }
}
