using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.Serialization;
using UnityEngine;
using UnityEngine.PostProcessing;

/// The effects on the finished picture: random profiles, cameras and graphics cards, and what is asked of the engine to
/// draw them.
static class Effects
{
    static readonly int[] AllFormats = { 0, 2, 4, 5, 6, 7, 8, 9, 13, 14, 15, 16 };

    static Camera camera;
    static PostProcessingProfile[] profiles;
    static RenderTexture source, target;

    public static void Record(Answers answers)
    {
        Drawing.Told = answers.Say;
        var drawn = (Event)FormatterServices.GetUninitializedObject(typeof(Event));
        GC.SuppressFinalize(drawn);
        Answers.Set(typeof(Event), "s_Current", drawn);
        answers.Row("PostProcessingBehaviour", 120, _ => Play(answers));
        answers.Row("GraphicsUtils", 60, _ => Help(answers));
        Drawing.Told = words => { };
    }

    static void Help(Answers answers)
    {
        Drawing.Clear();
        NewCard();
        NewCamera();
        answers.Say("dx11", GraphicsUtils.supportsDX11);
        if (Dice.Chance()) RenderTexture.active = source;
        var material = new MaterialFactory().Get("Hidden/Post FX/Blit");
        Texture from = Dice.Chance(3) ? null : source;
        GraphicsUtils.ClearAndBlit(from, target, material, Dice.Roll(4), Dice.Chance(), Dice.Chance());
        var bloom = new BloomModel.BloomSettings { threshold = Between(0f, 2f) };
        answers.Say("threshold", bloom.thresholdLinear);
        bloom.thresholdLinear = Between(0f, 2f);
        answers.Say("threshold", bloom.threshold);
        string name = Dice.Of("enabled", "GetLiftValue");
        answers.Say(new GetSetAttribute(name).name, new GetSetAttribute(name).dirty, new MinAttribute(Between(0f, 1f)).min, new TrackballAttribute(name).method, new TrackballGroupAttribute().order);
    }

    static float Share() => Dice.Roll(17) / 16f;

    static float Between(float low, float high) => low + (high - low) * Share();

    static void NewCard()
    {
        Drawing.Formats.Clear();
        foreach (int format in AllFormats) if (!Dice.Chance(4)) Drawing.Formats.Add(format);
        Drawing.Computes = !Dice.Chance(4);
        Drawing.HasMotionVectors = !Dice.Chance(4);
        Drawing.IsMobile = Dice.Chance(6);
        Drawing.Device = Dice.Chance(8) ? 8 : 2;
        Drawing.IsLinear = Dice.Chance();
        Drawing.Targets = Dice.Of(1, 2, 8);
        Drawing.ShaderLevel = Dice.Of(30, 50);
        Drawing.HasFog = Dice.Chance();
        Drawing.FogMode = 1 + Dice.Roll(3);
        Drawing.FogDensity = Share();
        Drawing.FogStart = Between(0f, 50f);
        Drawing.FogEnd = Between(50f, 300f);
        for (int i = 0; i < 4; i++) Drawing.FogColor[i] = Share();
    }

    static void NewSize()
    {
        Drawing.ScreenWidth = Drawing.Sees.Width = Dice.Of(640, 1280, 1921);
        Drawing.ScreenHeight = Drawing.Sees.Height = Dice.Of(360, 720, 1081);
        source = Drawing.Picture<RenderTexture>(Drawing.Sees.Width, Drawing.Sees.Height);
        target = Dice.Chance(3) ? null : Drawing.Picture<RenderTexture>(Drawing.Sees.Width, Drawing.Sees.Height);
    }

    static void NewCamera()
    {
        Drawing.Sees = new Drawing.Eye
        {
            FieldOfView = Between(30f, 90f), Near = Between(0.1f, 1f), Far = Dice.Chance(5) ? float.PositiveInfinity : Between(100f, 1000f),
            Size = Between(5f, 20f), Aspect = Between(1f, 2f), Path = Dice.Of(1, 3), IsHdr = Dice.Chance(), IsOrthographic = Dice.Chance()
        };
        for (int i = 0; i < 16; i++) Drawing.Sees.Projection[i] = Between(0.5f, 2f);
        for (int i = 0; i < 16; i++) Drawing.Sees.View[i] = Between(-2f, 2f);
        for (int i = 0; i < 4; i++) Drawing.Sees.Rect[i] = Share();
        NewSize();
    }

    static PostProcessingProfile NewProfile()
    {
        var own = Objects.Bare<PostProcessingProfile>("a profile");
        foreach (var field in typeof(PostProcessingProfile).GetFields()) field.SetValue(own, Activator.CreateInstance(field.FieldType));
        return own;
    }

    static Color NewColor() => new Color(Share(), Share(), Share(), Between(-1f, 1f));

    static AnimationCurve NewCurve()
    {
        var keys = new Keyframe[Dice.Roll(4)];
        for (int i = 0; i < keys.Length; i++) keys[i] = new Keyframe(i / 4f, Share());
        return new AnimationCurve(keys);
    }

    static ColorGradingCurve NewColorCurve(bool canLoop = false) => new ColorGradingCurve(NewCurve(), Share(), canLoop && Dice.Chance(), new Vector2(0f, Between(0.5f, 1f)));

    static T NewPicture<T>() where T : Texture
    {
        if (Dice.Chance()) return null;
        int side = Dice.Of(16, 32);
        return Drawing.Picture<T>(side * side, side);
    }

    static void ChangeTheCommands(PostProcessingProfile own)
    {
        own.debugViews.settings = new BuiltinDebugViewsModel.Settings
        {
            mode = Dice.Chance() ? 0 : (BuiltinDebugViewsModel.Mode)Dice.Roll(10),
            depth = new BuiltinDebugViewsModel.DepthSettings { scale = Between(0.1f, 1f) },
            motionVectors = new BuiltinDebugViewsModel.MotionVectorsSettings
            {
                sourceOpacity = Share(), motionImageOpacity = Dice.Of(0f, 0.5f), motionImageAmplitude = Dice.Of(0f, 16f),
                motionVectorsOpacity = Dice.Of(0f, 1f), motionVectorsResolution = 8 + Dice.Roll(5), motionVectorsAmplitude = Dice.Of(0f, 64f)
            }
        };
        own.ambientOcclusion.settings = new AmbientOcclusionModel.Settings
        {
            intensity = Between(0f, 4f), radius = Share(), sampleCount = Dice.Of(AmbientOcclusionModel.SampleCount.Low, AmbientOcclusionModel.SampleCount.High),
            downsampling = Dice.Chance(), forceForwardCompatibility = Dice.Chance(), ambientOnly = Dice.Chance(), highPrecision = Dice.Chance()
        };
        own.screenSpaceReflection.settings = new ScreenSpaceReflectionModel.Settings
        {
            reflection = new ScreenSpaceReflectionModel.ReflectionSettings
            {
                blendType = (ScreenSpaceReflectionModel.SSRReflectionBlendType)Dice.Roll(2),
                reflectionQuality = Dice.Chance() ? ScreenSpaceReflectionModel.SSRResolution.High : ScreenSpaceReflectionModel.SSRResolution.Low,
                maxDistance = Between(1f, 300f), iterationCount = 16 + Dice.Roll(100), stepSize = 1 + Dice.Roll(16),
                widthModifier = Between(0f, 10f), reflectionBlur = Between(0f, 8f), reflectBackfaces = Dice.Chance()
            },
            intensity = new ScreenSpaceReflectionModel.IntensitySettings
            {
                reflectionMultiplier = Between(0f, 2f), fadeDistance = Between(0f, 1000f), fresnelFade = Share(), fresnelFadePower = Between(0f, 10f)
            },
            screenEdgeMask = new ScreenSpaceReflectionModel.ScreenEdgeMask { intensity = Share() }
        };
        own.fog.settings = new FogModel.Settings { excludeSkybox = Dice.Chance() };
        own.motionBlur.settings = new MotionBlurModel.Settings
        {
            shutterAngle = Dice.Of(0f, 90f, 270f), sampleCount = 4 + Dice.Roll(29), frameBlending = Dice.Of(0f, 0.3f, 1f)
        };
    }

    static void ChangeThePicture(PostProcessingProfile own)
    {
        own.antialiasing.settings = new AntialiasingModel.Settings
        {
            method = (AntialiasingModel.Method)Dice.Roll(2),
            fxaaSettings = new AntialiasingModel.FxaaSettings { preset = (AntialiasingModel.FxaaPreset)Dice.Roll(5) },
            taaSettings = new AntialiasingModel.TaaSettings { jitterSpread = Share(), sharpen = Between(0f, 3f), stationaryBlending = Share(), motionBlending = Share() }
        };
        own.eyeAdaptation.settings = new EyeAdaptationModel.Settings
        {
            lowPercent = Between(0f, 110f), highPercent = Between(0f, 110f), minLuminance = Between(-8f, 0f), maxLuminance = Between(0f, 8f),
            keyValue = Share(), dynamicKeyValue = Dice.Chance(), adaptationType = (EyeAdaptationModel.EyeAdaptationType)Dice.Roll(2),
            speedUp = Between(0f, 4f), speedDown = Between(0f, 4f), logMin = -1 - Dice.Roll(16), logMax = 1 + Dice.Roll(16)
        };
        own.depthOfField.settings = new DepthOfFieldModel.Settings
        {
            focusDistance = Between(0.1f, 20f), aperture = Between(0.05f, 32f), focalLength = Between(1f, 300f),
            useCameraFov = Dice.Chance(), kernelSize = (DepthOfFieldModel.KernelSize)Dice.Roll(4)
        };
        own.bloom.settings = new BloomModel.Settings
        {
            bloom = new BloomModel.BloomSettings { intensity = Between(0f, 2f), threshold = Between(0f, 2f), softKnee = Share(), radius = Between(1f, 7f), antiFlicker = Dice.Chance() },
            lensDirt = new BloomModel.LensDirtSettings { texture = NewPicture<Texture2D>(), intensity = Dice.Of(0f, 3f) }
        };
        own.chromaticAberration.settings = new ChromaticAberrationModel.Settings { spectralTexture = NewPicture<Texture2D>(), intensity = Share() };
        own.userLut.settings = new UserLutModel.Settings { lut = NewPicture<Texture2D>(), contribution = Share() };
        own.grain.settings = new GrainModel.Settings { colored = Dice.Chance(), intensity = Share(), size = Between(0.3f, 3f), luminanceContribution = Share() };
        own.vignette.settings = new VignetteModel.Settings
        {
            mode = (VignetteModel.Mode)Dice.Roll(2), color = NewColor(), center = new Vector2(Share(), Share()), intensity = Share(), smoothness = Share(),
            roundness = Share(), mask = NewPicture<Texture2D>(), opacity = Share(), rounded = Dice.Chance()
        };
    }

    static void ChangeTheColors(PostProcessingProfile own)
    {
        own.colorGrading.settings = new ColorGradingModel.Settings
        {
            tonemapping = new ColorGradingModel.TonemappingSettings
            {
                tonemapper = (ColorGradingModel.Tonemapper)Dice.Roll(3), neutralBlackIn = Between(-0.1f, 0.1f), neutralWhiteIn = Between(1f, 20f),
                neutralBlackOut = Between(-0.09f, 0.1f), neutralWhiteOut = Between(1f, 19f), neutralWhiteLevel = Between(0.1f, 20f), neutralWhiteClip = Between(1f, 10f)
            },
            basic = new ColorGradingModel.BasicSettings
            {
                postExposure = Between(-3f, 3f), temperature = Between(-100f, 100f), tint = Between(-100f, 100f), hueShift = Between(-180f, 180f),
                saturation = Between(0f, 2f), contrast = Between(0f, 2f)
            },
            channelMixer = new ColorGradingModel.ChannelMixerSettings
            {
                red = new Vector3(Share(), Share(), Share()), green = new Vector3(Share(), Share(), Share()), blue = new Vector3(Share(), Share(), Share())
            },
            colorWheels = new ColorGradingModel.ColorWheelsSettings
            {
                log = new ColorGradingModel.LogWheelsSettings { slope = NewColor(), power = NewColor(), offset = NewColor() },
                linear = new ColorGradingModel.LinearWheelsSettings { lift = NewColor(), gamma = NewColor(), gain = NewColor() }
            },
            curves = new ColorGradingModel.CurvesSettings
            {
                master = NewColorCurve(), red = NewColorCurve(), green = NewColorCurve(), blue = NewColorCurve(),
                hueVShue = NewColorCurve(true), hueVSsat = NewColorCurve(true), satVSsat = NewColorCurve(), lumVSsat = NewColorCurve()
            }
        };
    }

    static PostProcessingModel[] ModelsOf(PostProcessingProfile own) =>
        typeof(PostProcessingProfile).GetFields().Select(field => (PostProcessingModel)field.GetValue(own)).ToArray();

    static void Change(PostProcessingProfile own)
    {
        int often = Dice.Of(2, 4);
        foreach (PostProcessingModel model in ModelsOf(own)) model.enabled = Dice.Chance(often);
        if (Dice.Chance(3)) ChangeTheCommands(own);
        if (Dice.Chance(3)) ChangeThePicture(own);
        if (Dice.Chance(3)) ChangeTheColors(own);
        if (Dice.Chance(6)) ModelsOf(own)[Dice.Roll(15)].Reset();
    }

    static Matrix4x4 Shake(Vector2 offset)
    {
        Matrix4x4 own = Matrix4x4.identity;
        own.m03 = offset.x;
        own.m13 = offset.y;
        return own;
    }

    static void Play(Answers answers)
    {
        Levels.Start();
        Drawing.Clear();
        Curves.Clear();
        foreach (string made in new[] { "s_Quad", "s_WhiteTexture" }) Answers.Set(typeof(GraphicsUtils), made, null);
        GameObject on = Objects.New("camera");
        camera = (Camera)Objects.Part(on, typeof(Camera));
        var own = (PostProcessingBehaviour)Objects.Part(on, typeof(PostProcessingBehaviour));
        NewCard();
        NewCamera();
        profiles = new[] { NewProfile(), NewProfile() };
        own.profile = profiles[0];
        Answers.Call(own, "OnEnable");
        for (int frame = 0; frame < 8; frame++)
        {
            Objects.BeginAFrame(Dice.Of(1, 2, 3) / 64f, 1 / 64f);
            Settings.Frame += Dice.Chance(5) ? 0 : 1;
            answers.Say("frame", frame);
            if (Dice.Chance(6)) own.profile = Dice.Of(null, profiles[0], profiles[1]);
            if (Dice.Chance() && own.profile != null) Change(own.profile);
            if (Dice.Chance(6)) NewSize();
            if (Dice.Chance(8)) Drawing.LoseEverything();
            if (Dice.Chance(8)) own.ResetTemporalEffects();
            if (Dice.Chance(8)) own.jitteredMatrixFunc = Dice.Chance() ? Shake : (Func<Vector2, Matrix4x4>)null;
            if (Dice.Chance(8))
            {
                answers.Try("OnDisable", () => Answers.Call(own, "OnDisable"));
                Answers.Call(own, "OnEnable");
            }
            answers.Try("OnPreCull", () => Answers.Call(own, "OnPreCull"));
            answers.Try("OnPreRender", () => Answers.Call(own, "OnPreRender"));
            answers.Try("OnRenderImage", () => own.GetType().GetMethod("OnRenderImage", (System.Reflection.BindingFlags)36).Invoke(own, new object[] { source, target }));
            answers.Try("OnPostRender", () => Answers.Call(own, "OnPostRender"));
            Drawing.IsRepainted = !Dice.Chance(4);
            answers.Try("OnGUI", () => Answers.Call(own, "OnGUI"));
            Objects.EndAFrame();
        }
    }
}
