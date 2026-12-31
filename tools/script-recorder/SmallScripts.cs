using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

/// More small scripts, on the same objects as those of the maps: they switch, move, free and mark what they are on.
static partial class MapScripts
{
    static readonly Dictionary<object, string> TagsGiven = new Dictionary<object, string>();
    static GameObject[] below;
    static float mostSpin;

    delegate void Mark(IntPtr own, IntPtr tag);

    static void RecordSmallScripts()
    {
        Engine.On("GameObject::set_tag", new Mark((own, tag) => TagsGiven[Engine.At(own)] = (string)Engine.At(tag)));
        Engine.On("Component::set_tag", new Mark((own, tag) => TagsGiven[((Component)Engine.At(own)).gameObject] = (string)Engine.At(tag)));
        Row<SetWorldPosition>(50, script =>
        {
            script.worldPosition = At();
            before = () => own.transform.position = At();
        });
        Row<Scaler>(100, script => script.speed = Share(3f) - 1.3f);
        Row<EnableAll>(50, script =>
        {
            Below(3);
            foreach (GameObject one in below.Where(_ => Dice.Chance())) Objects.Part(one, typeof(EnableOnAwake));
        });
        Row<EnableObjectsOnAwake>(50, script =>
        {
            Below(3);
            script.objects = below.Where(_ => Dice.Chance()).ToArray();
        });
        Row<EnableObjectEvent>(100, script =>
        {
            script.obj = other;
            Maybe(script.Enable, script.Disable);
        });
        Row<EnableComponent>(100, script =>
        {
            script.component = Objects.New<MoveObject>("switched");
            Maybe(script.Enable, script.Disable);
            after = () => told.Say(script.component.enabled);
        });
        Row<DestroyObject>(50, script =>
        {
            script.obj = own;
            Calls(script.GO);
        });
        Row<DisableIfNetwork>(100, script =>
        {
            Answers.Set(script, "mDisableIfClientOnly", Dice.Chance());
            Maybe(() => own.SetActive(false), script.Check);
        });
        Action<object, float> spins = Objects.LetsSpin;
        Row<SetRigidbodySettings>(50, script =>
        {
            script.maxAngular = Share(0.03f);
            if (!Dice.Chance(4)) Objects.Part(own, typeof(Rigidbody));
            mostSpin = 0f;
            Objects.LetsSpin = (body, most) => mostSpin = most;
            after = () => told.Say(mostSpin);
        });
        Objects.LetsSpin = spins;
        Row<RandomMaterial>(50, script =>
        {
            var drawn = (Renderer)Objects.Part(own, typeof(MeshRenderer));
            Answers.Set(script, "PossibleMaterials", Dice.Some(1, 5, number => Objects.Bare<Material>("material" + number)).ToList());
            after = () => told.Say(Editor.Painted[drawn]);
        });
        told.Row("Map.AddRandomTorqueAndForce", 200, _ => PushAtRandom());
        Row<SetChildrenFree>(100, script =>
        {
            own.transform.localScale = Vector3.one;
            Below(3);
            whenGone = after;
            script.allowForParent = Dice.Chance();
            Maybe(script.SetFree);
        });
        Row<SetRandomEnabledObjects>(100, script =>
        {
            framesPerSecond = 6f;
            Below(4);
            Objects.In(below[0], "deeper");
        });
        Row<KillIfFast>(100, script =>
        {
            Objects.Part(own, typeof(Rigidbody));
            script.threshold = Share(3f);
            script.onlyDown = Dice.Chance();
            TagsGiven.Clear();
            after = () => told.Say(TagsGiven.TryGetValue(own, out string tag) ? tag : "none");
        });
        Row<MovePlayers>(50, script =>
        {
            GameObject[] players = { Objects.New("one"), Objects.New("two") };
            foreach (GameObject one in players)
            {
                Objects.Part(one, typeof(Controller));
                Objects.Stand(one, At(), 0f, Vector3.one);
            }
            before = () =>
            {
                own.transform.position = At();
                GameManager.inFight = Dice.Chance();
            };
            after = () => told.Say(In(players[0].transform.position), In(players[1].transform.position));
        });
        Row<Prop>(50, script =>
        {
            script.part = Objects.In<ParticleSystem>(own, "part");
            Maybe(script.Destroy);
            GameObject part = script.part.gameObject;
            framesPerSecond = 6f;
            before += () =>
            {
                if (part != null) Scripts.AddRange(part.GetComponents<RemoveAfterSeconds>().Where(one => !Scripts.Contains(one)).Cast<MonoBehaviour>());
            };
            after = whenGone = () => told.Say(part == null ? "gone" : part.transform.parent == null ? "free" : "held");
        });
    }

    static void PushAtRandom()
    {
        Levels.Start();
        GameObject pushed = Objects.New("pushed");
        Objects.Stand(pushed, At(), Dice.Roll(2880) / 4f - 360f, Vector3.one);
        Objects.Part(pushed, typeof(Rigidbody));
        var script = (AddRandomTorqueAndForce)Objects.Part(pushed, typeof(AddRandomTorqueAndForce));
        script.local = Dice.Chance();
        script.force = At();
        script.torque = At();
        script.random = Share(8f);
        Objects.Spun = (body, turn, mode) => told.Say("turns", In(turn), (int)mode);
        Objects.Send(script, "Start");
        Objects.Spun = Objects.TellASpin;
    }

    static void Maybe(params Action[] calls) => before = () =>
    {
        foreach (Action call in calls.Where(_ => own != null && Dice.Chance(6))) call();
    };

    static void Below(int count)
    {
        below = Enumerable.Range(0, count).Select(number => Objects.In(own, "below" + number)).ToArray();
        foreach (GameObject one in below)
        {
            one.transform.localPosition = Vector3.zero;
            one.SetActive(Dice.Chance());
        }
        after = () =>
        {
            foreach (GameObject one in below) told.Say(one.activeSelf, one.transform.parent == null, In(one.transform.position));
        };
    }
}
