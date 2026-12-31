using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using UnityEngine;
using UnityEngine.Rendering;

/// Stands in for what the engine draws with: materials, textures, command buffers, a camera and the graphics card. It draws
/// nothing and says every call it gets.
static class Drawing
{
    class Texture
    {
        public int Number, Width, Height, Depth, Filter, Wrap, Kind;
        public RenderTextureFormat Format;
        public UnityEngine.Object KeptAlive;
        public bool IsSRGB, IsThere = true;
    }

    public class Eye
    {
        public float FieldOfView, Near, Far, Size, Aspect;
        public int Width, Height, Path, Flags;
        public bool IsHdr, IsOrthographic;
        public float[] Projection = new float[16], View = new float[16], Rect = new float[4], PixelRect = new float[4];
    }

    public static Action<object[]> Told = words => { };
    public static readonly HashSet<int> Formats = new HashSet<int>();
    public static bool Computes, HasMotionVectors, IsMobile, IsLinear, HasFog, IsRepainted;
    public static int Targets, Device, ShaderLevel, ScreenWidth, ScreenHeight, FogMode;
    public static float FogDensity, FogStart, FogEnd;
    public static float[] FogColor = new float[4];
    public static Eye Sees;

    static readonly Dictionary<IntPtr, Texture> Textures = new Dictionary<IntPtr, Texture>();
    static readonly Dictionary<int, Texture> ByInstance = new Dictionary<int, Texture>();
    static readonly Dictionary<IntPtr, string> Shaders = new Dictionary<IntPtr, string>();
    static readonly List<string> Properties = new List<string>();
    static readonly List<IntPtr> Free = new List<IntPtr>();
    static readonly int OwnThread = System.Threading.Thread.CurrentThread.ManagedThreadId;
    static IntPtr active;

    delegate int Named(IntPtr name);
    delegate IntPtr Find(IntPtr name);
    delegate void Make(IntPtr own, IntPtr from);
    delegate void One(IntPtr own);
    delegate void Two(IntPtr own, int number);
    delegate void SetFloat(IntPtr own, int name, float value);
    delegate void SetInt(IntPtr own, int name, int value);
    delegate void SetMany(IntPtr own, int name, IntPtr value);
    delegate void SetText(IntPtr own, IntPtr text);
    delegate byte Pass(IntPtr own, int pass);
    delegate void MakePicture(IntPtr own, int width, int height, int format, byte mipmap, byte linear, IntPtr native);
    delegate void PaintOne(IntPtr own, int x, int y, IntPtr color);
    delegate void PaintMany(IntPtr own, int x, int y, int width, int height, IntPtr colors, int level);
    delegate void Apply(IntPtr own, byte mipmaps, byte locks);
    delegate IntPtr Temporary(int width, int height, int depth, int format, int kind, int samples, int usage);
    delegate int Size(IntPtr own);
    delegate byte Ask(IntPtr own);
    delegate void Copy(IntPtr from, IntPtr to);
    delegate void Draw(IntPtr from, IntPtr to, IntPtr material, int pass, byte sets);
    delegate void Do();
    delegate void Flat(float x, float y);
    delegate void Point(float x, float y, float z);
    delegate void Mode(int mode);
    delegate void Clean(byte depth, byte color, IntPtr background, float far);
    delegate void TakeRoom(IntPtr own, int name, int width, int height, int depth, int filter, int format, int kind, int samples, byte random);
    delegate void CopyInto(IntPtr own, IntPtr from, IntPtr to, IntPtr material, int pass);
    delegate void Aim(IntPtr own, IntPtr colors, IntPtr depth);
    delegate void DrawShape(IntPtr own, IntPtr mesh, IntPtr matrix, IntPtr material, int part, int pass, IntPtr more);
    delegate float GiveFloat(IntPtr own);
    delegate void GiveMany(IntPtr own, IntPtr value);
    delegate void Hang(IntPtr own, int when, IntPtr buffer);
    delegate byte Flag();
    delegate int Number();
    delegate float Share();
    delegate void Fill(IntPtr value);
    delegate byte Knows(int format);
    delegate float Curve(float value);
    delegate void Turn(IntPtr from, IntPtr to);
    delegate void Flatten(float left, float right, float bottom, float top, float near, float far, IntPtr to);
    delegate IntPtr Load(IntPtr path, IntPtr type);
    delegate int Kernel(IntPtr own, IntPtr name);
    delegate void Bind(IntPtr own, int kernel, int name, IntPtr what);
    delegate void Run(IntPtr own, int kernel, int x, int y, int z);
    delegate void Reserve(IntPtr own, int count, int stride, int type);
    delegate void SetData(IntPtr own, IntPtr data, int size);

    static void Say(params object[] words) => Told(words);

    /// The runtime gives buffers back that nobody uses any more, on a thread of its own and whenever it likes.
    static bool IsCleaningUp => System.Threading.Thread.CurrentThread.ManagedThreadId != OwnThread;

    static float[] Numbers(IntPtr at, int count)
    {
        var numbers = new float[count];
        Marshal.Copy(at, numbers, 0, count);
        return numbers;
    }

    static string Name(int id) => Properties[id];

    public static Func<float[], float[]> Inverted = own => own.Reverse().ToArray();

    static string NameOf(IntPtr texture) => texture == IntPtr.Zero ? "nothing" : "#" + Textures[texture].Number;

    static string Target(object own)
    {
        Type type = typeof(RenderTargetIdentifier);
        Func<string, object> field = name => type.GetField(name, BindingFlags.Instance | BindingFlags.NonPublic).GetValue(own);
        var kind = (BuiltinRenderTextureType)field("m_Type");
        int name1 = (int)field("m_NameID"), instance = (int)field("m_InstanceID");
        if (name1 >= 0) return Name(name1);
        if (instance != 0) return "#" + ByInstance[instance].Number;
        return kind == BuiltinRenderTextureType.None ? "nothing" : kind.ToString();
    }

    static string TargetAt(IntPtr at) => Target(Marshal.PtrToStructure(at, typeof(RenderTargetIdentifier)));

    static string MaterialName(IntPtr material) => material == IntPtr.Zero ? "nothing" : Shaders[material];

    static Texture Enter(IntPtr own, int width = 0, int height = 0)
    {
        var made = new Texture { Number = Textures.Count + 1, Width = width, Height = height };
        var texture = (UnityEngine.Object)Engine.At(own);
        Objects.Alive(texture, "a texture");
        made.KeptAlive = texture;
        ByInstance[texture.GetInstanceID()] = Textures[own] = made;
        return made;
    }

    public static T Picture<T>(int width, int height) where T : UnityEngine.Object
    {
        var own = (T)FormatterServices.GetUninitializedObject(typeof(T));
        Enter(Engine.Address(own), width, height);
        return own;
    }

    public static ulong Fingerprint(IEnumerable<float> numbers) =>
        Answers.Fingerprint(string.Join(" ", numbers.Select(own => BitConverter.ToUInt32(BitConverter.GetBytes(own), 0).ToString("x8")).ToArray()));

    public static void Clear()
    {
        Textures.Clear();
        ByInstance.Clear();
        Free.Clear();
        Shaders.Clear();
        active = IntPtr.Zero;
    }

    /// A graphics card can lose what was drawn, and then every texture has to be made again.
    public static void LoseEverything()
    {
        foreach (Texture own in Textures.Values) own.IsThere = false;
    }

    public static void Begin()
    {
        Engine.On("Shader::PropertyToID", new Named(name =>
        {
            var text = (string)Engine.At(name);
            if (!Properties.Contains(text)) Properties.Add(text);
            return Properties.IndexOf(text);
        }));
        Engine.On("Object::set_hideFlags", new Two((own, flags) => { }));
        BeginTheMaterials();
        BeginTheTextures();
        BeginTheCommands();
        BeginTheCamera();
        BeginTheCard();
        BeginTheMeshes();
        BeginTheComputing();
    }

    static void BeginTheMaterials()
    {
        Engine.On("Shader::Find", new Find(name =>
        {
            var shader = (Shader)FormatterServices.GetUninitializedObject(typeof(Shader));
            Objects.Alive(shader, "a shader");
            Shaders[Engine.Address(shader)] = ((string)Engine.At(name)).Split('/').Last().Replace(' ', '_');
            return Engine.Address(shader);
        }));
        Engine.On("Material::Internal_CreateWithShader", new Make((own, shader) =>
        {
            Objects.Alive((UnityEngine.Object)Engine.At(own), "a material");
            Shaders[own] = Shaders[shader];
            Say("makes", Shaders[own]);
        }));
        Engine.On("Material::SetFloatImpl", new SetFloat((own, name, value) => Say(Shaders[own], Name(name), value)));
        Engine.On("Material::SetIntImpl", new SetInt((own, name, value) => Say(Shaders[own], Name(name), value)));
        Engine.On("Material::INTERNAL_CALL_SetColorImpl", new SetMany((own, name, value) => Say(Shaders[own], Name(name), Numbers(value, 4))));
        Engine.On("Material::INTERNAL_CALL_SetVectorImpl", new SetMany((own, name, value) => Say(Shaders[own], Name(name), Numbers(value, 4))));
        Engine.On("Material::INTERNAL_CALL_SetMatrixImpl", new SetMany((own, name, value) => Say(Shaders[own], Name(name), Numbers(value, 16))));
        Engine.On("Material::SetTextureImpl", new SetMany((own, name, value) => Say(Shaders[own], Name(name), NameOf(value))));
        Engine.On("Material::SetBufferImpl", new SetMany((own, name, value) => Say(Shaders[own], Name(name), "buffer")));
        Engine.On("Material::EnableKeyword", new SetText((own, keyword) => Say(Shaders[own], "+" + Engine.At(keyword))));
        Engine.On("Material::set_shaderKeywords", new SetText((own, keywords) => Say(Shaders[own], "clears", keywords == IntPtr.Zero)));
        Engine.On("Material::SetPass", new Pass((own, pass) => { Say(Shaders[own], "pass", pass); return 1; }));
    }

    static void BeginTheTextures()
    {
        Engine.On("Texture2D::Internal_Create", new MakePicture((own, width, height, format, mipmap, linear, native) =>
        {
            Texture made = Enter(own, width, height);
            Say("makes", "#" + made.Number, width, height, format, mipmap != 0, linear != 0);
        }));
        Engine.On("Texture2D::INTERNAL_CALL_SetPixel", new PaintOne((own, x, y, color) => Say("paints", NameOf(own), x, y, Numbers(color, 4))));
        Engine.On("Texture2D::SetPixels", new PaintMany((own, x, y, width, height, colors, level) =>
            Say("paints", NameOf(own), width, height, Fingerprint(((Color[])Engine.At(colors)).SelectMany(own1 => new[] { own1.r, own1.g, own1.b, own1.a })))));
        Engine.On("Texture2D::Apply", new Apply((own, mipmaps, locks) => Say("applies", NameOf(own), mipmaps != 0, locks != 0)));
        Engine.On("Texture::Internal_GetWidth", new Size(own => Textures[own].Width));
        Engine.On("Texture::Internal_GetHeight", new Size(own => Textures[own].Height));
        Engine.On("Texture::get_filterMode", new Size(own => Textures[own].Filter));
        Engine.On("Texture::get_wrapMode", new Size(own => Textures[own].Wrap));
        Engine.On("Texture::set_filterMode", new Two((own, mode) => { Textures[own].Filter = mode; Say("filters", NameOf(own), mode); }));
        Engine.On("Texture::set_wrapMode", new Two((own, mode) => { Textures[own].Wrap = mode; Say("wraps", NameOf(own), mode); }));
        Engine.On("Texture::set_anisoLevel", new Two((own, level) => Say("sharpens", NameOf(own), level)));
        Engine.On("RenderTexture::Internal_CreateRenderTexture", new One(own => Enter(own)));
        Engine.On("RenderTexture::Internal_GetWidth", new Size(own => Textures[own].Width));
        Engine.On("RenderTexture::Internal_GetHeight", new Size(own => Textures[own].Height));
        Engine.On("RenderTexture::Internal_SetWidth", new Two((own, width) => Textures[own].Width = width));
        Engine.On("RenderTexture::Internal_SetHeight", new Two((own, height) => Textures[own].Height = height));
        Engine.On("RenderTexture::get_depth", new Size(own => Textures[own].Depth));
        Engine.On("RenderTexture::set_depth", new Two((own, depth) => Textures[own].Depth = depth));
        Engine.On("RenderTexture::get_format", new Size(own => (int)Textures[own].Format));
        Engine.On("RenderTexture::set_format", new Two((own, format) => Textures[own].Format = (RenderTextureFormat)format));
        Engine.On("RenderTexture::get_sRGB", new Ask(own => (byte)(Textures[own].IsSRGB ? 1 : 0)));
        Engine.On("RenderTexture::Internal_SetSRGBReadWrite", new Two((own, isSRGB) =>
        {
            Texture made = Textures[own];
            made.IsSRGB = (byte)isSRGB != 0;
            Say("makes", "#" + made.Number, made.Width, made.Height, made.Depth, (int)made.Format, made.IsSRGB);
        }));
        Engine.On("RenderTexture::GetTemporary", new Temporary((width, height, depth, format, kind, samples, usage) =>
        {
            IntPtr own = Free.FirstOrDefault(known => Fits(Textures[known], width, height, depth, format, kind));
            if (!Free.Remove(own))
            {
                object fresh = FormatterServices.GetUninitializedObject(typeof(RenderTexture));
                own = Engine.Address(fresh);
                Texture made = Enter(own, width, height);
                made.Depth = depth;
                made.Format = (RenderTextureFormat)format;
                made.Kind = kind;
            }
            Say("takes", NameOf(own), width, height, depth, format, kind);
            return own;
        }));
        Engine.On("RenderTexture::ReleaseTemporary", new One(own => { Free.Add(own); Say("gives back", NameOf(own)); }));
        Engine.On("RenderTexture::INTERNAL_CALL_Create", new Ask(own => { Say("creates", NameOf(own)); return 1; }));
        Engine.On("RenderTexture::INTERNAL_CALL_Release", new One(own => Say("empties", NameOf(own))));
        Engine.On("RenderTexture::INTERNAL_CALL_IsCreated", new Ask(own => (byte)(Textures[own].IsThere ? 1 : 0)));
        Engine.On("RenderTexture::GetColorBuffer", new GiveMany((own, buffer) => Marshal.WriteInt32(buffer, Textures[own].Number)));
        Engine.On("RenderTexture::GetDepthBuffer", new GiveMany((own, buffer) => Marshal.WriteInt32(buffer, -Textures[own].Number)));
        Engine.On("RenderTexture::get_active", new Find(own => active));
        Engine.On("RenderTexture::set_active", new One(own => { active = own; Say("draws into", NameOf(own)); }));
        Engine.On("Graphics::Blit", new Copy((from, to) => Say("copies", NameOf(from), NameOf(to))));
        Engine.On("Graphics::Internal_BlitMaterial", new Draw((from, to, material, pass, sets) => Say("draws", NameOf(from), NameOf(to), MaterialName(material), pass)));
        Engine.On("Graphics::Internal_GetMaxDrawMeshInstanceCount", new Number(() => 1023));
        Engine.Instead(typeof(Graphics), new Action<RenderBuffer[], RenderBuffer>(SetRenderTarget).Method);
        Engine.Instead(typeof(GUI), new Action<Rect, UnityEngine.Texture>(DrawTexture).Method);
        Engine.On("GL::PushMatrix", new Do(() => Say("pushes the matrix")));
        Engine.On("GL::PopMatrix", new Do(() => Say("pops the matrix")));
        Engine.On("GL::LoadOrtho", new Do(() => Say("looks flat")));
        Engine.On("GL::BeginInternal", new Mode(mode => Say("begins", mode)));
        Engine.On("GL::End", new Do(() => Say("ends")));
        Engine.On("GL::TexCoord2", new Flat((x, y) => Say("on the picture", x, y)));
        Engine.On("GL::Vertex3", new Point((x, y, z) => Say("point", x, y, z)));
        Engine.On("GL::INTERNAL_CALL_Internal_Clear", new Clean((depth, color, background, far) => Say("cleans", depth != 0, color != 0, Numbers(background, 4), far)));
    }

    /// The engine keeps what was given back and hands it out again to whoever asks for the same kind.
    static bool Fits(Texture own, int width, int height, int depth, int format, int kind) =>
        own.Width == width && own.Height == height && own.Depth == depth && (int)own.Format == format && own.Kind == kind;

    static void SetRenderTarget(RenderBuffer[] colors, RenderBuffer depth)
    {
        FieldInfo number = typeof(RenderBuffer).GetField("m_RenderTextureInstanceID", BindingFlags.Instance | BindingFlags.NonPublic);
        Say("aims at", colors.Select(own => (int)number.GetValue(own)).ToArray(), (int)number.GetValue(depth));
    }

    static void DrawTexture(Rect at, UnityEngine.Texture picture) => Say("shows", NameOf(Engine.Address(picture)), at.x, at.y, at.width, at.height);

    static void BeginTheCommands()
    {
        Engine.On("Rendering.CommandBuffer::InitBuffer", new One(own => { }));
        Engine.On("Rendering.CommandBuffer::ReleaseBuffer", new One(own => { if (!IsCleaningUp) Say("later: is gone"); }));
        Engine.On("Rendering.CommandBuffer::Clear", new One(own => Say("later: clears")));
        Engine.On("Rendering.CommandBuffer::set_name", new SetText((own, name) => Say("later:", Engine.At(name))));
        Engine.On("Rendering.CommandBuffer::Blit_Identifier", new CopyInto((own, from, to, material, pass) => Say("later: draws", TargetAt(from), TargetAt(to), MaterialName(material), pass)));
        Engine.On("Rendering.CommandBuffer::Blit_Texture", new CopyInto((own, from, to, material, pass) => Say("later: draws", NameOf(from), TargetAt(to), MaterialName(material), pass)));
        Engine.On("Rendering.CommandBuffer::GetTemporaryRT", new TakeRoom((own, name, width, height, depth, filter, format, kind, samples, random) =>
            Say("later: takes", Name(name), width, height, depth, filter, format, kind)));
        Engine.On("Rendering.CommandBuffer::ReleaseTemporaryRT", new Two((own, name) => Say("later: gives back", Name(name))));
        Engine.On("Rendering.CommandBuffer::SetGlobalFloat", new SetFloat((own, name, value) => Say("later:", Name(name), value)));
        Engine.On("Rendering.CommandBuffer::INTERNAL_CALL_SetGlobalVector", new SetMany((own, name, value) => Say("later:", Name(name), Numbers(value, 4))));
        Engine.On("Rendering.CommandBuffer::SetGlobalTexture_Impl", new SetMany((own, name, value) => Say("later:", Name(name), TargetAt(value))));
        Engine.On("Rendering.CommandBuffer::SetRenderTarget_Multiple", new Aim((own, colors, depth) =>
            Say("later: aims at", ((RenderTargetIdentifier[])Engine.At(colors)).Select(color => Target(color)).ToArray(), TargetAt(depth))));
        Engine.On("Rendering.CommandBuffer::INTERNAL_CALL_Internal_DrawMesh", new DrawShape((own, mesh, matrix, material, part, pass, more) =>
            Say("later: draws a shape", MaterialName(material), part, pass, Numbers(matrix, 16).Sum())));
    }

    static void BeginTheCamera()
    {
        Engine.On("Camera::get_fieldOfView", new GiveFloat(own => Sees.FieldOfView));
        Engine.On("Camera::get_nearClipPlane", new GiveFloat(own => Sees.Near));
        Engine.On("Camera::get_farClipPlane", new GiveFloat(own => Sees.Far));
        Engine.On("Camera::get_orthographicSize", new GiveFloat(own => Sees.Size));
        Engine.On("Camera::get_aspect", new GiveFloat(own => Sees.Aspect));
        Engine.On("Camera::get_orthographic", new Ask(own => (byte)(Sees.IsOrthographic ? 1 : 0)));
        Engine.On("Camera::get_allowHDR", new Ask(own => (byte)(Sees.IsHdr ? 1 : 0)));
        Engine.On("Camera::get_actualRenderingPath", new Size(own => Sees.Path));
        Engine.On("Camera::get_pixelWidth", new Size(own => Sees.Width));
        Engine.On("Camera::get_pixelHeight", new Size(own => Sees.Height));
        Engine.On("Camera::INTERNAL_get_rect", new GiveMany((own, value) => Marshal.Copy(Sees.Rect, 0, value, 4)));
        Engine.On("Camera::INTERNAL_get_pixelRect", new GiveMany((own, value) => Marshal.Copy(Sees.PixelRect, 0, value, 4)));
        Engine.On("Camera::INTERNAL_get_projectionMatrix", new GiveMany((own, value) => Marshal.Copy(Sees.Projection, 0, value, 16)));
        Engine.On("Camera::INTERNAL_get_worldToCameraMatrix", new GiveMany((own, value) => Marshal.Copy(Sees.View, 0, value, 16)));
        Engine.On("Camera::INTERNAL_set_projectionMatrix", new GiveMany((own, value) => { Sees.Projection = Numbers(value, 16); Say("sees through", Sees.Projection); }));
        Engine.On("Camera::INTERNAL_set_nonJitteredProjectionMatrix", new GiveMany((own, value) => Say("would see through", Numbers(value, 16))));
        Engine.On("Camera::set_useJitteredProjectionMatrixForTransparentRendering", new Two((own, on) => Say("shakes what can be seen through", (byte)on != 0)));
        Engine.On("Camera::INTERNAL_CALL_ResetProjectionMatrix", new One(own => Say("sees as before")));
        Engine.On("Camera::get_depthTextureMode", new Size(own => Sees.Flags));
        Engine.On("Camera::set_depthTextureMode", new Two((own, flags) => { Sees.Flags = flags; Say("keeps", flags); }));
        Engine.On("Camera::AddCommandBuffer", new Hang((own, when, buffer) => Say("hangs up", when)));
        Engine.On("Camera::RemoveCommandBuffer", new Hang((own, when, buffer) => Say("takes down", when)));
    }

    static void BeginTheCard()
    {
        Engine.On("RenderSettings::get_fog", new Flag(() => (byte)(HasFog ? 1 : 0)));
        Engine.On("RenderSettings::get_fogMode", new Number(() => FogMode));
        Engine.On("RenderSettings::get_fogDensity", new Share(() => FogDensity));
        Engine.On("RenderSettings::get_fogStartDistance", new Share(() => FogStart));
        Engine.On("RenderSettings::get_fogEndDistance", new Share(() => FogEnd));
        Engine.On("RenderSettings::INTERNAL_get_fogColor", new Fill(value => Marshal.Copy(FogColor, 0, value, 4)));
        Engine.On("SystemInfo::get_graphicsDeviceType", new Number(() => Device));
        Engine.On("SystemInfo::get_graphicsShaderLevel", new Number(() => ShaderLevel));
        Engine.On("SystemInfo::get_supportsMotionVectors", new Flag(() => (byte)(HasMotionVectors ? 1 : 0)));
        Engine.On("SystemInfo::get_supportsComputeShaders", new Flag(() => (byte)(Computes ? 1 : 0)));
        Engine.On("SystemInfo::get_supportedRenderTargetCount", new Number(() => Targets));
        Engine.On("SystemInfo::SupportsRenderTextureFormat", new Knows(format => (byte)(Formats.Contains(format) ? 1 : 0)));
        Engine.On("QualitySettings::get_activeColorSpace", new Number(() => (int)(IsLinear ? ColorSpace.Linear : ColorSpace.Gamma)));
        Engine.On("Application::get_platform", new Number(() => (int)(IsMobile ? RuntimePlatform.Android : RuntimePlatform.WindowsPlayer)));
        Engine.On("Screen::get_width", new Number(() => ScreenWidth));
        Engine.On("Screen::get_height", new Number(() => ScreenHeight));
        Engine.On("Mathf::GammaToLinearSpace", new Curve(value => value * value));
        Engine.On("Mathf::LinearToGammaSpace", new Curve(value => value * 0.5f));
        Engine.On("Matrix4x4::INTERNAL_CALL_Inverse", new Turn((from, to) => Marshal.Copy(Inverted(Numbers(from, 16)), 0, to, 16)));
        Engine.On("Matrix4x4::INTERNAL_CALL_Ortho", new Flatten((left, right, bottom, top, near, far, to) =>
            Marshal.Copy(new[] { left, right, bottom, top, near, far, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f }, 0, to, 16)));
        Engine.On("Event::get_type", new Size(own => (int)(IsRepainted ? EventType.Repaint : EventType.Layout)));
        Engine.On("MonoBehaviour::set_useGUILayout", new Two((own, on) => { }));
    }

    static void BeginTheMeshes()
    {
        Engine.On("Mesh::Internal_Create", new One(own => { Objects.Alive((UnityEngine.Object)Engine.At(own), "a shape"); Say("makes a shape"); }));
        Engine.Instead(typeof(Mesh), new Action<Mesh, Vector3[]>(set_vertices).Method);
        Engine.Instead(typeof(Mesh), new Action<Mesh, Vector2[]>(set_uv).Method);
        Engine.Instead(typeof(Mesh), new Action<Mesh, int[]>(set_triangles).Method);
        Engine.Instead(typeof(Mesh), new Action<Mesh, List<Vector3>>(SetVertices).Method);
        Engine.Instead(typeof(Mesh), new Action<Mesh, int, List<Vector2>>(SetUVs).Method);
        Engine.Instead(typeof(Mesh), new Action<Mesh, int[], MeshTopology, int>(SetIndices).Method);
        Engine.On("Mesh::get_subMeshCount", new Size(own => 1));
        Engine.On("Mesh::RecalculateNormals", new One(own => Say("shape: normals")));
        Engine.On("Mesh::RecalculateBounds", new One(own => Say("shape: bounds")));
        Engine.On("Mesh::UploadMeshData", new Two((own, locks) => Say("shape: uploads", (byte)locks != 0)));
    }

    static void set_vertices(Mesh own, Vector3[] points) => SetVertices(own, points.ToList());

    static void set_uv(Mesh own, Vector2[] places) => SetUVs(own, 0, places.ToList());

    static void set_triangles(Mesh own, int[] corners) => Say("shape: triangles", corners);

    static void SetVertices(Mesh own, List<Vector3> points) => Say("shape: points", points.Count, Fingerprint(points.SelectMany(at => new[] { at.x, at.y, at.z })));

    static void SetUVs(Mesh own, int channel, List<Vector2> places) => Say("shape: places", channel, places.Count, Fingerprint(places.SelectMany(at => new[] { at.x, at.y })));

    static void SetIndices(Mesh own, int[] indices, MeshTopology topology, int part) => Say("shape: indices", indices.Length, indices.LastOrDefault(), (int)topology, part);

    public static Func<string, GameObject> Finds = path => null;

    static void BeginTheComputing()
    {
        Engine.On("Resources::Load", new Load((path, type) =>
        {
            if (Finds((string)Engine.At(path)) is GameObject found) return Engine.Address(found);
            Say("loads", Engine.At(path));
            var kind = (Type)Engine.At(type);
            if (Texts.AreUsed) return Engine.Address(Texts.Load((string)Engine.At(path), kind));
            if (kind == typeof(GameObject)) return Engine.Address(Library.Prefab());
            if (kind == typeof(Texture2D)) return Engine.Address(Picture<Texture2D>(64, 64));
            var other = (UnityEngine.Object)FormatterServices.GetUninitializedObject(kind);
            Objects.Alive(other, "a program");
            return Engine.Address(other);
        }));
        Engine.On("ComputeShader::FindKernel", new Kernel((own, name) => { Say("program: finds", Engine.At(name)); return 3; }));
        Engine.On("ComputeShader::SetBuffer", new Bind((own, kernel, name, buffer) => Say("program:", kernel, Name(name), "buffer")));
        Engine.On("ComputeShader::SetTexture", new Bind((own, kernel, name, texture) => Say("program:", kernel, Name(name), NameOf(texture))));
        Engine.On("ComputeShader::INTERNAL_CALL_SetVector", new SetMany((own, name, value) => Say("program:", Name(name), Numbers(value, 4))));
        Engine.On("ComputeShader::Dispatch", new Run((own, kernel, x, y, z) => Say("program: runs", kernel, x, y, z)));
        Engine.On("ComputeBuffer::InitBuffer", new Reserve((own, count, stride, type) => Say("makes a buffer", count, stride, type)));
        Engine.On("ComputeBuffer::DestroyBuffer", new One(own => Say("drops the buffer")));
        Engine.On("ComputeBuffer::InternalSetData", new SetData((own, data, size) => Say("fills the buffer", ((Array)Engine.At(data)).Length, size)));
    }
}
