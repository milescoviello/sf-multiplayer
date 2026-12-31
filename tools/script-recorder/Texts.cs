using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using TMPro;
using UnityEngine;

/// Texts whose letters lie anywhere: what the text library would lay out, find under the pointer and show.
static class Texts
{
    class Shape
    {
        public Vector3[] Points = new Vector3[0], Bounds;
        public Vector2[] First = new Vector2[0], Second = new Vector2[0];
        public Color32[] Colors = new Color32[0];
    }

    class Old
    {
        public string Text = "";
        public object Font;
        public int Size, Anchor;
        public Color Color = Color.white;
    }

    const string Rolled = "rolled";

    static readonly Dictionary<Mesh, Shape> Shapes = new Dictionary<Mesh, Shape>();
    static readonly Dictionary<IntPtr, Old> Olds = new Dictionary<IntPtr, Old>();
    static readonly Dictionary<IntPtr, Material> OfFonts = new Dictionary<IntPtr, Material>();
    static readonly Dictionary<IntPtr, float[]> Anchors = new Dictionary<IntPtr, float[]>();
    static readonly Dictionary<TMP_Text, Bounds> Around = new Dictionary<TMP_Text, Bounds>();
    static Action[] undo = new Action[0];

    public static readonly Dictionary<string, float> Axes = new Dictionary<string, float>();
    public static readonly HashSet<string> Missing = new HashSet<string>();
    public static bool AreUsed, TouchesAreTheMouse;
    public static float Tall;
    public static Color Lamp;
    public static GameObject UnderTheMouse;
    public static Camera Seen;

    delegate void Give(IntPtr own, IntPtr value);
    delegate IntPtr Get(IntPtr own);
    delegate int Count(IntPtr own);
    delegate int Nothing();
    delegate void SetFlag(byte on);
    delegate void SetNumber(IntPtr own, int value);
    delegate void SetShare(IntPtr own, float value);
    delegate float Ask(IntPtr name);
    delegate void Between(IntPtr from, IntPtr to, float share, IntPtr into);
    delegate void Place(IntPtr position, IntPtr turn, IntPtr size, IntPtr into);
    delegate void Look(IntPtr own, IntPtr at, IntPtr up);
    delegate void Bring(IntPtr own, IntPtr from, IntPtr to);
    delegate byte Hit(IntPtr from, IntPtr along, IntPtr into, float far, int layers, int triggers);

    public static void Begin()
    {
        Engine.On("Matrix4x4::INTERNAL_CALL_TRS", new Place(PlaceIn));
        Engine.On("Quaternion::INTERNAL_CALL_Lerp", new Between(TurnBetween));
        Engine.On("Transform::INTERNAL_CALL_LookAt", new Look((own, at, up) => LookAt(own, at)));
        Engine.On("RectTransform::INTERNAL_set_anchorMin", new Give((own, value) => Marshal.Copy(value, AnchorsOf(own), 0, 2)));
        Engine.On("RectTransform::INTERNAL_set_anchorMax", new Give((own, value) => Marshal.Copy(value, AnchorsOf(own), 2, 2)));
        Engine.On("Transform::set_hasChanged", new SetNumber((own, on) => { }));
        Engine.On("TextMesh::set_text", new Give((own, text) => Olds[own].Text = (string)Engine.At(text)));
        Engine.On("TextMesh::set_font", new Give((own, font) => Olds[own].Font = Engine.At(font)));
        Engine.On("TextMesh::get_font", new Get(own => Engine.Address(Olds[own].Font)));
        Engine.On("TextMesh::set_fontSize", new SetNumber((own, size) => Olds[own].Size = size));
        Engine.On("TextMesh::set_anchor", new SetNumber((own, anchor) => Olds[own].Anchor = anchor));
        Engine.On("TextMesh::INTERNAL_set_color", new Give((own, color) => Olds[own].Color = ReadColor(color)));
        Engine.On("TextMesh::INTERNAL_get_color", new Give((own, color) => WriteColor(color, Olds[own].Color)));
        Engine.On("Font::get_material", new Get(own => Engine.Address(OfFonts[own])));
        Engine.On("Light::INTERNAL_get_color", new Give((own, color) => WriteColor(color, Lamp)));
        Engine.On("Camera::set_orthographicSize", new SetShare((own, size) => Tall = size));
        Engine.On("Camera::INTERNAL_CALL_WorldToScreenPoint", new Bring((own, from, to) => Objects.Write(to, ToTheScreen(Objects.Read(from)))));
        Engine.On("Camera::INTERNAL_CALL_ScreenPointToRay", new Bring((own, from, to) => Marshal.Copy(RayThrough(Objects.Read(from)), 0, to, 6)));
        Engine.On("Canvas::set_worldCamera", new Give((own, camera) => Seen = (Camera)Engine.At(camera)));
        Engine.On("Canvas::get_worldCamera", new Get(own => Engine.Address(Seen)));
        Engine.On("Canvas::get_renderMode", new Count(own => (int)(Seen == null ? RenderMode.ScreenSpaceOverlay : RenderMode.ScreenSpaceCamera)));
        Engine.On("CanvasRenderer::SetMesh", new Give((own, mesh) => { }));
        Engine.On("Input::set_simulateMouseWithTouches", new SetFlag(on => TouchesAreTheMouse = on != 0));
        Engine.On("Input::GetAxis", new Ask(name => Axes.TryGetValue((string)Engine.At(name), out float value) ? value : 0f));
        Engine.On("Physics::INTERNAL_CALL_Internal_Raycast", new Hit((from, along, into, far, layers, triggers) => Meets(from, along, into)));
        Engine.On("QualitySettings::get_vSyncCount", new Nothing(() => 0));
        Engine.On("AnimationCurve::set_preWrapMode", new SetNumber((own, mode) => { }));
        Engine.On("AnimationCurve::set_postWrapMode", new SetNumber((own, mode) => { }));
        Engine.On("Collider::get_attachedRigidbody", new Get(own => Engine.Address(BodyOf((Collider)Engine.At(own)))));
    }

    public static Func<Collider, Rigidbody> BodyOf = own => null;

    public static Func<Vector3, Vector3> ToTheScreen = at => at;
    public static Func<Vector3, float[]> RayThrough = at => new float[6];
    public static Func<IntPtr, IntPtr, IntPtr, byte> Meets = (from, along, into) => FindUnderTheMouse(into);

    public static void Use()
    {
        AreUsed = Objects.TurnsAreReal = true;
        Objects.Added = Complete;
        undo = new[] { typeof(TextMeshPro), typeof(TextMeshProUGUI) }.SelectMany(type => new[]
        {
            Engine.Instead(type, new Action<TMP_Text>(ForceMeshUpdate).Method), Engine.Instead(type, new Action<TMP_Text>(LoadFontAsset).Method),
            Engine.Instead(type, new Action<TMP_Text, Material>(SetSharedMaterial).Method), Engine.Instead(type, new Action<TMP_Text>(UpdateMeshPadding).Method),
            Engine.Instead(type, new Action<TMP_Text>(SetShaderDepth).Method), Engine.Instead(type, new Action<TMP_Text>(UpdateMaterial).Method),
            Engine.Instead(type, new Func<TMP_Text, Bounds>(GetCompoundBounds).Method),
        }).Concat(new[]
        {
            Engine.Instead(typeof(TMP_Text), new Func<TMP_Text, float, float, Vector2>(GetPreferredValues).Method),
            Engine.Instead(typeof(TextContainer), new Action<TextContainer>(OnContainerChanged).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh, Vector3[]>(set_vertices).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, Vector2[]>(set_uv).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh, Vector2[]>(set_uv2).Method), Engine.Instead(typeof(Mesh), new Action<Mesh, Color32[]>(set_colors32).Method),
            Engine.Instead(typeof(Mesh), new Action<Mesh>(RecalculateBounds).Method),
        }).ToArray();
    }

    public static void Leave()
    {
        foreach (Action one in undo.Reverse()) one();
        AreUsed = Objects.TurnsAreReal = false;
        Objects.Added = own => own;
    }

    public static void Clear()
    {
        Shapes.Clear();
        Olds.Clear();
        OfFonts.Clear();
        Anchors.Clear();
        Around.Clear();
        Axes.Clear();
        Missing.Clear();
        UnderTheMouse = null;
        Seen = null;
        Tall = 0f;
        TouchesAreTheMouse = true;
    }

    static float[] AnchorsOf(IntPtr own)
    {
        if (!Anchors.TryGetValue(own, out float[] found)) Anchors[own] = found = new float[4];
        return found;
    }

    public static float[] AnchorsOf(Transform own) => AnchorsOf(Engine.Address(own));

    static Color ReadColor(IntPtr at)
    {
        var parts = new float[4];
        Marshal.Copy(at, parts, 0, 4);
        return new Color(parts[0], parts[1], parts[2], parts[3]);
    }

    static void WriteColor(IntPtr to, Color color) => Marshal.Copy(new[] { color.r, color.g, color.b, color.a }, 0, to, 4);

    static byte FindUnderTheMouse(IntPtr into)
    {
        if (UnderTheMouse == null) return 0;
        Hand(into, UnderTheMouse.GetComponent<Collider>(), 0f, Vector3.zero);
        return 1;
    }

    public static void Hand(IntPtr into, Collider met, float distance, Vector3 at)
    {
        const int DistanceAt = 28, ColliderAt = 40;
        Objects.Write(into, at);
        Marshal.Copy(new[] { distance }, 0, new IntPtr(into.ToInt64() + DistanceAt), 1);
        Marshal.WriteIntPtr(into, ColliderAt, Engine.Address(met));
    }

    /// The engine works in 32 bits, the runtime of the scripts would keep 64 until it stores.
    static float Times(float a, float b) => (float)(a * b);

    static float Plus(float a, float b) => (float)(a + b);

    static void PlaceIn(IntPtr position, IntPtr turn, IntPtr size, IntPtr into)
    {
        var p = new float[3];
        var q = new float[4];
        var s = new float[3];
        Marshal.Copy(position, p, 0, 3);
        Marshal.Copy(turn, q, 0, 4);
        Marshal.Copy(size, s, 0, 3);
        float x = Times(q[0], 2f), y = Times(q[1], 2f), z = Times(q[2], 2f);
        float xx = Times(q[0], x), yy = Times(q[1], y), zz = Times(q[2], z), xy = Times(q[0], y), xz = Times(q[0], z), yz = Times(q[1], z);
        float wx = Times(q[3], x), wy = Times(q[3], y), wz = Times(q[3], z);
        float[] all =
        {
            Times(Plus(1f, -Plus(yy, zz)), s[0]), Times(Plus(xy, wz), s[0]), Times(Plus(xz, -wy), s[0]), 0f,
            Times(Plus(xy, -wz), s[1]), Times(Plus(1f, -Plus(xx, zz)), s[1]), Times(Plus(yz, wx), s[1]), 0f,
            Times(Plus(xz, wy), s[2]), Times(Plus(yz, -wx), s[2]), Times(Plus(1f, -Plus(xx, yy)), s[2]), 0f,
            p[0], p[1], p[2], 1f,
        };
        Marshal.Copy(all, 0, into, 16);
    }

    static void TurnBetween(IntPtr from, IntPtr to, float share, IntPtr into)
    {
        var a = new float[4];
        var b = new float[4];
        Marshal.Copy(from, a, 0, 4);
        Marshal.Copy(to, b, 0, 4);
        share = Mathf.Clamp01(share);
        if (Dot(b, a) < 0f) b = b.Select(part => -part).ToArray();
        float[] found = a.Zip(b).Select(both => Plus(Times(Plus(both[1], -both[0]), share), both[0])).ToArray();
        float length = (float)Math.Sqrt(Dot(found, found));
        Marshal.Copy(found.Select(part => part / length).ToArray(), 0, into, 4);
    }

    static IEnumerable<float[]> Zip(this float[] one, float[] other) => one.Select((part, i) => new[] { part, other[i] });

    static float Dot(float[] a, float[] b) => Plus(Plus(Plus(Times(a[0], b[0]), Times(a[1], b[1])), Times(a[2], b[2])), Times(a[3], b[3]));

    static void LookAt(IntPtr own, IntPtr at)
    {
        Vector3 toward = Objects.Read(at) - ((Transform)Engine.At(own)).position;
        ((Transform)Engine.At(own)).rotation = new Quaternion(toward.x, toward.y, toward.z, 2f);
    }

    static Component Complete(Component own)
    {
        if (own is RectTransform) return Objects.InsteadOf(own);
        if (own is TMP_Text text) Fit(text);
        if (own is TextMeshPro) Objects.Part(own.gameObject, typeof(TextContainer));
        if (own is TextMesh)
        {
            Olds[Engine.Address(own)] = new Old();
            Objects.Part(own.gameObject, typeof(MeshRenderer));
        }
        if (own is TMPro.Examples.TextMeshProFloatingText floating) Objects.Send(floating, "Awake");
        return own;
    }

    static void Fit(TMP_Text own)
    {
        Answers.Set(own, "m_textInfo", new TMP_TextInfo { meshInfo = new TMP_MeshInfo[0] });
        Answers.Set(own, "m_rectTransform", own.gameObject.transform);
        Answers.Set(own, "m_text", "");
        TMP_FontAsset font = AnAsset(Rolled + " font");
        Answers.Set(own, "m_fontAsset", font);
        Answers.Set(own, "m_sharedMaterial", font.material);
    }

    public static T Text<T>(string name) where T : TMP_Text
    {
        GameObject on = Objects.New(name);
        T own = (T)Objects.Part(on, typeof(T));
        Fit(own);
        Answers.Set(own, "m_mesh", AMesh());
        if (own is TextMeshPro)
        {
            var below = (TMP_SubMesh)Objects.Part(Objects.In(on, "below"), typeof(TMP_SubMesh));
            below.mesh = AMesh();
            Answers.Get<TMP_SubMesh[]>(own, "m_subTextObjects")[1] = below;
        }
        else
        {
            Answers.Set(own, "m_canvasRenderer", Objects.Part(on, typeof(CanvasRenderer)));
            GameObject under = Objects.In(on, "below");
            Objects.Part(under, typeof(CanvasRenderer));
            var below = (TMP_SubMeshUI)Objects.Part(under, typeof(TMP_SubMeshUI));
            below.mesh = AMesh();
            Answers.Get<TMP_SubMeshUI[]>(own, "m_subTextObjects")[1] = below;
        }
        return own;
    }

    static Mesh AMesh()
    {
        Mesh own = Objects.Bare<Mesh>("a mesh");
        Shapes[own] = new Shape();
        return own;
    }

    public static TMP_FontAsset AnAsset(string name)
    {
        var own = Objects.Bare<TMP_FontAsset>(name);
        own.material = Objects.Bare<Material>(name + "'s material");
        return own;
    }

    public static Font AFont(string name)
    {
        var own = Objects.Bare<Font>(name);
        OfFonts[Engine.Address(own)] = Objects.Bare<Material>(name + "'s material");
        return own;
    }

    public static UnityEngine.Object Load(string path, Type type)
    {
        if (Missing.Contains(path)) return null;
        if (type == typeof(Font)) return AFont(path);
        if (type == typeof(TMP_FontAsset)) return AnAsset(path);
        if (type == typeof(Material)) return Objects.Bare<Material>(path);
        throw new NotSupportedException("a text asks for a " + type);
    }

    static float Any() => (Dice.Roll(4001) - 2000) / 7f;

    public static Vector3 Spot()
    {
        float x = Any(), y = Any();
        return new Vector3(x, y, Any());
    }

    static Vector2 Flat()
    {
        float x = Any();
        return new Vector2(x, Any());
    }

    public static Color32 Paint()
    {
        byte r = (byte)Dice.Roll(256), g = (byte)Dice.Roll(256), b = (byte)Dice.Roll(256);
        return new Color32(r, g, b, (byte)Dice.Roll(256));
    }

    static KeyValuePair<int, int>[] Cut(int letters, int most)
    {
        int parts = letters == 0 ? 0 : 1 + Dice.Roll(Math.Min(letters, most));
        return Enumerable.Range(0, parts).Select(i => new KeyValuePair<int, int>(i * letters / parts, (i + 1) * letters / parts - 1)).ToArray();
    }

    public static void LayOut(TMP_Text own)
    {
        TMP_TextInfo info = own.textInfo;
        int materials = 1 + Dice.Roll(2), letters = Dice.Chance(6) ? 0 : 1 + Dice.Roll(9);
        var quads = new int[materials];
        info.characterInfo = new TMP_CharacterInfo[letters + 2];
        for (int i = 0; i < letters + 2; i++)
        {
            int material = Dice.Roll(materials);
            char letter = (char)('a' + Dice.Roll(26));
            info.characterInfo[i] = new TMP_CharacterInfo
            {
                character = letter, isVisible = !Dice.Chance(4), materialReferenceIndex = material, vertexIndex = 4 * quads[material]++,
                baseLine = Any(), bottomLeft = Spot(), bottomRight = Spot(), topRight = Spot(),
            };
        }
        info.characterCount = letters;
        info.materialCount = materials;
        KeyValuePair<int, int>[] lines = Cut(letters, 3), words = Cut(letters, 4);
        info.lineCount = lines.Length;
        info.lineInfo = lines.Select(part => new TMP_LineInfo { firstCharacterIndex = part.Key, lastCharacterIndex = part.Value, characterCount = part.Value - part.Key + 1 }).ToArray();
        info.wordCount = words.Length;
        info.wordInfo = words.Select(part => new TMP_WordInfo { textComponent = own, firstCharacterIndex = part.Key, lastCharacterIndex = part.Value, characterCount = part.Value - part.Key + 1 }).ToArray();
        info.linkInfo = letters == 0 ? new TMP_LinkInfo[0] : Dice.Some(0, 3, _ => ALink(own, letters));
        info.linkCount = info.linkInfo.Length;
        if (materials == 1) Shapes[MeshBelow(own)] = new Shape();
        info.meshInfo = quads.Select((count, i) => AMeshInfo(count, i == 0 ? Answers.Get<Mesh>(own, "m_mesh") : MeshBelow(own))).ToArray();
        Vector3 center = Spot();
        Around[own] = new Bounds { center = center, extents = Spot() };
        Answers.Set(own, "m_havePropertiesChanged", false);
    }

    static Mesh MeshBelow(TMP_Text own) =>
        own is TextMeshPro ? Answers.Get<TMP_SubMesh[]>(own, "m_subTextObjects")[1].mesh : Answers.Get<TMP_SubMeshUI[]>(own, "m_subTextObjects")[1].mesh;

    static TMP_LinkInfo ALink(TMP_Text own, int letters)
    {
        string id = Dice.Of("id_01", "id_02", "other");
        int first = Dice.Roll(letters);
        object link = new TMP_LinkInfo { textComponent = own, linkIdLength = id.Length, linkTextfirstCharacterIndex = first, linkTextLength = 1 + Dice.Roll(letters - first) };
        Answers.Set(link, "linkID", id.ToCharArray());
        return (TMP_LinkInfo)link;
    }

    static TMP_MeshInfo AMeshInfo(int quads, Mesh mesh)
    {
        int size = 4 * (quads + 1 + Dice.Roll(2));
        var own = new TMP_MeshInfo { mesh = mesh, vertexCount = 4 * quads, vertices = new Vector3[size], uvs0 = new Vector2[size], uvs2 = new Vector2[size], colors32 = new Color32[size] };
        for (int i = 0; i < size; i++)
        {
            own.vertices[i] = Spot();
            own.uvs0[i] = Flat();
            own.uvs2[i] = Flat();
            own.colors32[i] = Paint();
        }
        return own;
    }

    static void ForceMeshUpdate(TMP_Text own) => LayOut(own);

    static void LoadFontAsset(TMP_Text own)
    {
        if (own.font != null) Answers.Set(own, "m_sharedMaterial", own.font.material);
    }

    static void SetSharedMaterial(TMP_Text own, Material material) => Answers.Set(own, "m_sharedMaterial", material);

    static void UpdateMeshPadding(TMP_Text own) { }

    static void SetShaderDepth(TMP_Text own) { }

    static void UpdateMaterial(TMP_Text own) { }

    static Bounds GetCompoundBounds(TMP_Text own) => Around[own];

    static Vector2 GetPreferredValues(TMP_Text own, float width, float height) => new Vector2(own.text.Length * 7.3f, own.fontSize * 1.1f);

    static void OnContainerChanged(TextContainer own) { }

    static void set_vertices(Mesh own, Vector3[] points) => Shapes[own].Points = (Vector3[])points.Clone();

    static void set_uv(Mesh own, Vector2[] places) => Shapes[own].First = (Vector2[])places.Clone();

    static void set_uv2(Mesh own, Vector2[] places) => Shapes[own].Second = (Vector2[])places.Clone();

    static void set_colors32(Mesh own, Color32[] colors) => Shapes[own].Colors = (Color32[])colors.Clone();

    static void RecalculateBounds(Mesh own)
    {
        Vector3[] points = Shapes[own].Points;
        Shapes[own].Bounds = points.Length == 0 ? null : new[] { points.Aggregate(Vector3.Min), points.Aggregate(Vector3.Max) };
    }

    static float[] Numbers(IEnumerable<Vector3> all) => all.SelectMany(at => new[] { at.x, at.y, at.z }).ToArray();

    static float[] Numbers(IEnumerable<Vector2> all) => all.SelectMany(at => new[] { at.x, at.y }).ToArray();

    static byte[] Bytes(IEnumerable<Color32> all) => all.SelectMany(own => new[] { own.r, own.g, own.b, own.a }).ToArray();

    public static void TellTheShapes(Answers told, TMP_Text own)
    {
        foreach (TMP_MeshInfo info in own.textInfo.meshInfo)
        {
            Shape shown = Shapes[info.mesh];
            told.Say(Numbers(info.vertices), Numbers(info.uvs0), Numbers(info.uvs2), Bytes(info.colors32));
            told.Say(Numbers(shown.Points), Numbers(shown.First), Numbers(shown.Second), Bytes(shown.Colors), shown.Bounds == null ? null : Numbers(shown.Bounds));
        }
    }

    public static string Shown(TMP_Text own) =>
        Convert.ToInt32(Answers.Get<object>(own, "m_inputSource")) == 1 ? new string(Answers.Get<char[]>(own, "m_input_CharArray"), 0, Answers.Get<int>(own, "m_charArray_Length")) : own.text;

    public static void TellTheText(Answers told, TMP_Text own)
    {
        Color color = own.color;
        told.Say(Shown(own), own.font, own.fontSharedMaterial, own.fontSize, own.alignment, new[] { color.r, color.g, color.b, color.a });
        told.Say(own.enableWordWrapping, own.extraPadding, own.isOverlay, own.isOrthographic, own.autoSizeTextContainer, own.maxVisibleCharacters);
        told.Say(new[] { own.margin.x, own.margin.y, own.margin.z, own.margin.w }, new[] { own.rectTransform.pivot.x, own.rectTransform.pivot.y }, new[] { own.rectTransform.sizeDelta.x, own.rectTransform.sizeDelta.y });
    }

    public static void TellTheOldText(Answers told, TextMesh own)
    {
        Old kept = Olds[Engine.Address(own)];
        Material shown;
        Menus.Drawn.TryGetValue(own.GetComponent<Renderer>(), out shown);
        told.Say(kept.Text, kept.Font, shown, kept.Size, (TextAnchor)kept.Anchor, new[] { kept.Color.r, kept.Color.g, kept.Color.b, kept.Color.a });
    }
}
