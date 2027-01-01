using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using UnityEngine;

/// Objects inside each other. A place is where an object is in the world, without turns and sizes of those above it.
static partial class Objects
{
    class Place
    {
        public GameObject Of;
        public Transform Own;
        public Place Above;
        public readonly List<Place> Below = new List<Place>();
        public bool IsOn = true;
        public int Layer;
        public Quaternion Turned = Quaternion.identity;
        public Vector3 Local;
        public Vector3 Scale = Vector3.one;
        public Vector2 Size, Pivot = new Vector2(0.5f, 0.5f);

        public Vector3 At
        {
            get => Above == null ? Local : ChildrenTurnAlong ? PointInTheWorld(Above, Local) : Above.At + Local;
            set => Local = Above == null ? value : ParentsTurn ? PointInside(Above, value) : value - Above.At;
        }

        public bool IsActive => IsOn && (Above == null || Above.IsActive);

        public IEnumerable<Place> All => new[] { this }.Concat(Below.SelectMany(own => own.All));
    }

    public static bool SelectablesAreAlive, ChildrenTurnAlong, ParentsTurn;

    /// The dialogs of the level editor write on buttons that are off, so the engine finds the first text below one all the same.
    public static bool LooksIntoWhatIsOff;

    public static Action<GameObject> Cloned = made => { };

    static readonly Dictionary<IntPtr, Place> Places = new Dictionary<IntPtr, Place>();

    delegate int Count(IntPtr own);
    delegate IntPtr Named(IntPtr own, IntPtr name);
    delegate IntPtr Numbered(IntPtr own, int index);
    delegate byte Asked(IntPtr own);
    delegate void Move(IntPtr own, IntPtr value);
    delegate void Bring(IntPtr own, IntPtr at, IntPtr value);
    delegate void Hang(IntPtr own, IntPtr parent, byte stays);
    delegate IntPtr FindIn(IntPtr own, IntPtr type, byte withInactive);
    delegate IntPtr FindAbove(IntPtr own, IntPtr type);
    delegate IntPtr FindMany(IntPtr own, IntPtr type, byte asItsArray, byte below, byte withInactive, byte reverse, IntPtr list);
    delegate void FillList(IntPtr own, IntPtr type, IntPtr list);
    delegate IntPtr CloneIn(IntPtr own, IntPtr parent, byte stays);
    delegate IntPtr CloneAt(IntPtr own, IntPtr place, IntPtr turn);
    delegate IntPtr CloneAtUnder(IntPtr own, IntPtr parent, IntPtr place, IntPtr turn);

    public static void BeginTheTree()
    {
        TakeOut = TakeOutOfTheTree;
        Engine.On("Object::FindObjectsOfType", new Get(FindTheNewestFirst));
        Engine.On("Object::DestroyImmediate", new Switch((own, assets) => { Remove((UnityEngine.Object)Engine.At(own)); EndTheFrame(); }));
        Engine.On("Object::set_name", new Move((own, name) => Rename(own, (string)Engine.At(name))));
        Engine.On("Component::get_transform", new Get(own => Engine.Address(PlaceOf(Holders[own]).Own)));
        Engine.On("GameObject::get_transform", new Get(own => Engine.Address(PlaceOf(StillThere(own)).Own)));
        Engine.On("Object::get_name", new Get(own => Engine.Address(string.Copy(NameOf(Holders.TryGetValue(own, out GameObject on) ? on : Engine.At(own))))));
        Engine.On("Transform::get_parentInternal", new Get(own => Engine.Address(Under(own).Above?.Own)));
        Engine.On("Transform::set_parentInternal", new Move((own, parent) => HangUnder(Under(own), parent, 1)));
        Engine.On("Transform::SetParent", new Hang((own, parent, stays) => HangUnder(Under(own), parent, stays)));
        Engine.On("Transform::get_root", new Get(own => Engine.Address(Root(Under(own)).Own)));
        Engine.On("Transform::get_childCount", new Count(own => Under(own).Below.Count));
        Engine.On("Transform::GetChild", new Numbered((own, index) => Engine.Address(Under(own).Below[index].Own)));
        Engine.On("Transform::Find", new Named((own, name) => Engine.Address(FindBelow(Under(own), (string)Engine.At(name))?.Own)));
        Engine.On("Transform::INTERNAL_get_position", new Move((own, value) => Write(value, Under(own).At)));
        Engine.On("Transform::INTERNAL_set_position", new Move((own, value) => Under(own).At = Read(value)));
        Engine.On("Quaternion::INTERNAL_CALL_Inverse", new Move((turn, value) => TurnBack(value, Numbers(turn, 4))));
        Engine.On("Transform::INTERNAL_get_localPosition", new Move((own, value) => Write(value, Under(own).Local)));
        Engine.On("Transform::INTERNAL_set_localPosition", new Move((own, value) => Under(own).Local = Read(value)));
        Engine.On("Transform::INTERNAL_get_localScale", new Move((own, value) => Write(value, Under(own).Scale)));
        Engine.On("Transform::INTERNAL_set_localScale", new Move((own, value) => Under(own).Scale = Read(value)));
        Engine.On("Transform::INTERNAL_get_lossyScale", new Move((own, value) => Write(value, ScaleInTheWorld(Under(own)))));
        Engine.On("RectTransform::INTERNAL_get_rect", new Move((own, value) => WriteRect(value, Under(own))));
        Engine.On("RectTransform::INTERNAL_get_sizeDelta", new Move((own, value) => Write(value, Under(own).Size)));
        Engine.On("RectTransform::INTERNAL_set_sizeDelta", new Move((own, value) => Under(own).Size = Read(value, 2)));
        Engine.On("RectTransform::INTERNAL_get_pivot", new Move((own, value) => Write(value, Under(own).Pivot)));
        Engine.On("RectTransform::INTERNAL_set_pivot", new Move((own, value) => Under(own).Pivot = Read(value, 2)));
        Engine.On("RectTransform::INTERNAL_get_anchoredPosition", new Move((own, value) => Write(value, Under(own).At)));
        Engine.On("RectTransform::INTERNAL_set_anchoredPosition", new Move((own, value) => Under(own).At = Read(value, 2) + Vector3.forward * Under(own).At.z));
        Engine.On("GameObject::SetActive", new Switch((own, on) => PlaceOf(own).IsOn = on != 0));
        Engine.On("GameObject::get_activeSelf", new Asked(own => Flag(PlaceOf(own).IsOn)));
        Engine.On("GameObject::get_active", new Asked(own => Flag(PlaceOf(own).IsActive)));
        Engine.On("GameObject::get_activeInHierarchy", new Asked(own => Flag(PlaceOf(own).IsActive)));
        Engine.On("Behaviour::get_isActiveAndEnabled", new Asked(own => Flag(!IsDrawn(Engine.At(own)) && PlaceOf(Holders[own]).IsActive)));
        Engine.On("GameObject::GetComponentInChildren", new FindIn((own, type, all) => Engine.Address(InTheTree(PlaceOf(own), type, LooksIntoWhatIsOff ? (byte)1 : all).FirstOrDefault())));
        Engine.On("GameObject::GetComponentInParent", new FindAbove((own, type) => Engine.Address(OverIt(PlaceOf(own), type))));
        Engine.On("GameObject::GetComponentsInternal", new FindMany(FindParts));
        Engine.On("Component::GetComponentsForListInternal", new FillList((own, type, list) => Fill(PlaceOf(Holders[own]), type, list)));
        Engine.On("Object::Internal_CloneSingle", new Get(own => Engine.Address(CloneOf(Engine.At(own)))));
        Engine.On("Object::Internal_CloneSingleWithParent", new CloneIn((own, parent, stays) => CloneUnder(own, parent, stays)));
        Engine.On("Object::INTERNAL_CALL_Internal_InstantiateSingleWithParent", new CloneAtUnder((own, parent, place, turn) =>
        {
            IntPtr made = ClonedTo(own, Read(place), ReadTurn(turn));
            HangUnder(PlaceOf(made), parent, 1);
            return made;
        }));
        Engine.On("Object::INTERNAL_CALL_Internal_InstantiateSingle", new CloneAt((own, place, turn) => ClonedTo(own, Read(place), ReadTurn(turn))));
    }

    public static void ClearTheTree()
    {
        Clear();
        ClearTheRoutines();
        Places.Clear();
    }

    static GameObject[] TakeOutOfTheTree(GameObject own)
    {
        Place place = PlaceOf(own);
        place.Above?.Below.Remove(place);
        return place.All.Select(below => below.Of).ToArray();
    }

    public static GameObject In(GameObject parent, string name)
    {
        GameObject own = New(name);
        HangUnder(PlaceOf(Engine.Address(own)), Engine.Address(parent.transform), 1);
        return own;
    }

    /// What only lies in a file is not found among the objects of a scene.
    public static void Shelve(GameObject own)
    {
        foreach (Component part in Parts[Engine.Address(own)]) All.Remove(part);
        All.Remove(own);
    }

    public static T In<T>(GameObject parent, string name) where T : Component => (T)Part(In(parent, name), typeof(T));

    public static void Put(GameObject own, Vector3 at, Vector2 size)
    {
        Place place = PlaceOf(Engine.Address(own));
        place.At = at;
        place.Size = size;
    }

    /// The engine lists objects by their numbers, and what a running game makes later gets a lower one.
    static IntPtr FindTheNewestFirst(IntPtr type)
    {
        var kind = (Type)Engine.At(type);
        UnityEngine.Object[] found = All.Where(own => kind.IsInstanceOfType(own)).Reverse().ToArray();
        Array all = Array.CreateInstance(kind, found.Length);
        found.CopyTo(all, 0);
        return Engine.Address(all);
    }

    static void TurnBack(IntPtr to, float[] turn) => WriteTurn(to, turn.Take(3).Select(part => 0f - part).ToArray(), turn[3]);

    static IntPtr StillThere(IntPtr own)
    {
        if ((IntPtr)Native.GetValue(Engine.At(own)) == IntPtr.Zero) throw new MissingReferenceException(NameOf(Engine.At(own)));
        return own;
    }

    static void Rename(IntPtr own, string name)
    {
        Names[own] = name;
        if (Holders.TryGetValue(own, out GameObject on)) Names[Engine.Address(on)] = name;
    }

    static byte Flag(bool on) => (byte)(on ? 1 : 0);

    /// Pictures and texts would ask for much more of the engine to be drawn; what can be selected only does so in its own steps.
    static bool IsDrawn(object own) => own is UnityEngine.UI.Graphic || own is UnityEngine.UI.Selectable && !SelectablesAreAlive;

    static Place Under(IntPtr transform) => Places[Engine.Address(Holders[transform])];

    static Place PlaceOf(GameObject own) => PlaceOf(Engine.Address(own));

    static Place PlaceOf(IntPtr own)
    {
        if (Places.TryGetValue(own, out Place known)) return known;
        var on = (GameObject)Engine.At(own);
        var transform = (RectTransform)FormatterServices.GetUninitializedObject(typeof(RectTransform));
        Enter(transform, NameOf(on));
        Holders[Engine.Address(transform)] = on;
        Parts[own].Insert(0, transform);
        return Places[own] = new Place { Of = on, Own = transform, Layer = 0 };
    }

    static Vector3 ScaleInTheWorld(Place own) => own.Above == null ? own.Scale : Vector3.Scale(ScaleInTheWorld(own.Above), own.Scale);

    static Place Root(Place own) => own.Above == null ? own : Root(own.Above);

    static void HangUnder(Place own, IntPtr parent, byte stays)
    {
        Vector3 at = own.At;
        Quaternion turned = TurnedInTheWorld(own);
        own.Above?.Below.Remove(own);
        own.Above = parent == IntPtr.Zero ? null : Under(parent);
        own.Above?.Below.Add(own);
        if (stays != 0) own.At = at;
        if (stays != 0 && ParentsTurn) own.Turned = Stored(InsideTheParent(own, turned));
    }

    static Place FindBelow(Place own, string path)
    {
        foreach (string name in path.Split('/')) own = own?.Below.FirstOrDefault(below => NameOf(below.Of) == name);
        return own;
    }

    static IEnumerable<Component> InTheTree(Place own, IntPtr type, byte withInactive)
    {
        var kind = (Type)Engine.At(type);
        foreach (Place place in own.All.ToArray())
        {
            PlaceOf(place.Of);
            if (withInactive == 0 && !place.IsActive) continue;
            foreach (Component part in Parts[Engine.Address(place.Of)].Where(part => kind.IsInstanceOfType(part)).ToArray()) yield return part;
        }
    }

    static Component OverIt(Place own, IntPtr type)
    {
        var kind = (Type)Engine.At(type);
        for (; own != null; own = own.Above)
        {
            Component found = Parts[Engine.Address(own.Of)].FirstOrDefault(part => kind.IsInstanceOfType(part));
            if (!ReferenceEquals(found, null)) return found;
        }
        return null;
    }

    static IntPtr FindParts(IntPtr own, IntPtr type, byte asItsArray, byte below, byte withInactive, byte reverse, IntPtr list)
    {
        var kind = (Type)Engine.At(type);
        Component[] found = below != 0 ? InTheTree(PlaceOf(own), type, withInactive).ToArray() : Here(own, kind);
        if (list != IntPtr.Zero) { FillWith(list, found); return IntPtr.Zero; }
        Array all = Array.CreateInstance(asItsArray != 0 ? kind : typeof(Component), found.Length);
        Array.Copy(found, all, found.Length);
        return Engine.Address(all);
    }

    static Component[] Here(IntPtr own, Type kind) => Parts[own].Where(part => kind.IsInstanceOfType(part)).ToArray();

    static void Fill(Place own, IntPtr type, IntPtr list) => FillWith(list, Here(Engine.Address(own.Of), (Type)Engine.At(type)));

    static void FillWith(IntPtr list, Component[] found)
    {
        var all = (IList)Engine.At(list);
        all.Clear();
        foreach (Component part in found) all.Add(part);
    }

    static IntPtr CloneUnder(IntPtr own, IntPtr parent, byte stays)
    {
        GameObject made = Clone((GameObject)Engine.At(own));
        HangUnder(PlaceOf(made), parent, stays);
        return Engine.Address(made);
    }

    static IntPtr ClonedTo(IntPtr own, Vector3 at, Quaternion turned)
    {
        GameObject made = Clone((GameObject)Engine.At(own));
        Place place = PlaceOf(made);
        place.At = at;
        place.Turned = turned;
        Cloned(made);
        return Engine.Address(made);
    }

    public static Func<Mesh, Mesh> CopiesMesh;

    static object CloneOf(object own)
    {
        if (own is GameObject alone) return Clone(alone);
        if (own is Mesh mesh) return CopiesMesh(mesh);
        var part = (Component)own;
        GameObject made = Clone(part.gameObject);
        return part is Transform ? PlaceOf(made).Own : Here(Engine.Address(made), part.GetType()).First();
    }

    /// An object has one transform, also when a script adds another kind of it.
    public static Component InsteadOf(Component transform)
    {
        Parts[Engine.Address(Holders[Engine.Address(transform)])].Remove(transform);
        All.Remove(transform);
        return PlaceOf(Holders[Engine.Address(transform)]).Own;
    }

    static GameObject Clone(GameObject own)
    {
        var twins = new Dictionary<object, object>();
        GameObject made = Twin(PlaceOf(own), null, twins);
        Names[Engine.Address(made)] = NameOf(own) + "(Clone)";
        foreach (KeyValuePair<object, object> twin in twins.Where(twin => twin.Key is MonoBehaviour).ToArray())
            CopyFields(twin.Key, twin.Value, twins);
        return made;
    }

    static GameObject Twin(Place own, Place above, Dictionary<object, object> twins)
    {
        GameObject made = New(NameOf(own.Of));
        Place place = PlaceOf(made);
        place.Local = above == null ? own.At : own.Local;
        place.Scale = own.Scale;
        place.Turned = own.Turned;
        place.Size = own.Size;
        place.Pivot = own.Pivot;
        place.IsOn = own.IsOn;
        place.Above = above;
        above?.Below.Add(place);
        twins[own.Of] = made;
        twins[own.Own] = place.Own;
        foreach (Component part in Parts[Engine.Address(own.Of)].Where(part => !(part is Transform)).ToArray()) twins[part] = Part(made, part.GetType());
        foreach (Place below in own.Below) Twin(below, place, twins);
        return made;
    }

    static void CopyFields(object from, object to, Dictionary<object, object> twins)
    {
        for (Type type = from.GetType(); type != typeof(MonoBehaviour) && type != typeof(object); type = type.BaseType)
            foreach (FieldInfo field in type.GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
                if (IsKept(field)) field.SetValue(to, TwinOf(field.GetValue(from), twins));
    }

    static bool IsKept(FieldInfo field) =>
        (field.IsPublic ? !field.IsNotSerialized : field.IsDefined(typeof(SerializeField), false))
        && !typeof(Delegate).IsAssignableFrom(field.FieldType) && !typeof(UnityEngine.Events.UnityEventBase).IsAssignableFrom(field.FieldType);

    static object TwinOf(object value, Dictionary<object, object> twins)
    {
        if (value is UnityEngine.Object) return twins.TryGetValue(value, out object twin) ? twin : value;
        if (!(value is Array list)) return value;
        Array copy = (Array)list.Clone();
        for (int i = 0; i < copy.Length; i++) copy.SetValue(TwinOf(list.GetValue(i), twins), i);
        return copy;
    }

    public static Vector3 Read(IntPtr at, int numbers = 3)
    {
        var values = new float[3];
        Marshal.Copy(at, values, 0, numbers);
        return new Vector3(values[0], values[1], values[2]);
    }

    public static void Write(IntPtr to, Vector3 value) => Marshal.Copy(new[] { value.x, value.y, value.z }, 0, to, 3);

    public static void Write(IntPtr to, Vector2 value) => Marshal.Copy(new[] { value.x, value.y }, 0, to, 2);

    static void WriteRect(IntPtr to, Place own) =>
        Marshal.Copy(new[] { -own.Pivot.x * own.Size.x, -own.Pivot.y * own.Size.y, own.Size.x, own.Size.y }, 0, to, 4);
}
