using System.Reflection;
using System.Text;

static class Matching
{
    static readonly string[] Platforms =
    [
        "WINDOWS 10 PRO 64BIT BUILD 19045", "WINDOWS 7 SERVICE PACK 1 64BIT BUILD 7601", "MAC OS X 10.12.6",
        "LINUX 4.15 UBUNTU 18.04 64BIT", "ANDROID OS 7.0 / API-24 SHIELD ANDROID TV", "ANDROID OS 5.1 AMAZON AFTS",
        "TVOS 11.0 APPLETV5,3",
    ];

    static readonly string[] OddNames =
    [
        "", "Wireless Controller", "wireless controller", "Unknown Gamepad", "XBOX something", "MadCatz pad 360",
        "My Controller", "PLAYSTATION(R)3 Controller", "PLAYSTATIONR3", "NVIDIA Controller v01.04",
        "Controller (XBOX 360 For Windows)",
    ];

    record struct Device(string Name, ushort Vendor, ushort Product, uint Version, ushort Driver);

    public static IEnumerable<string> Record(Library library)
    {
        PropertyInfo platform = library.Type("InputManager").GetProperty("Platform", Library.All);
        var unity = library.ProfilesOf("UnityInputDeviceProfileList").Select(name => (name, made: library.New(name))).ToList();
        var native = library.ProfilesOf("NativeInputDeviceProfileList").Select(name => (name, made: library.New(name))).ToList();
        string[] names = [.. JoystickNames(library, unity.Select(one => one.made))];
        Device[] devices = [.. Devices(library, native.Select(one => one.made)).Distinct()];
        foreach (string place in Platforms)
        {
            platform.SetValue(null, place);
            var here = unity.Where(one => IsForUnity(library, one.made) && IsSupported(library, one.made)).ToList();
            var answers = names.Select(name => $"{name}\t{Find(library, here, "UnityInputDeviceProfile", ["HasJoystickName", "HasLastResortRegex"], name)}\n");
            yield return $"unity\t{place}\t{here.Count}\t{Of(answers):x16}";
        }
        foreach (string place in Platforms.Take(3))
        {
            platform.SetValue(null, place);
            var here = native.Where(one => IsSupported(library, one.made)).ToList();
            var answers = devices.Select(own => $"{own.Name}\t{own.Vendor}\t{own.Product}\t{own.Version}\t{own.Driver}\t{Find(library, here, "NativeInputDeviceProfile", ["Matches", "LastResortMatches"], Info(library, own))}\n");
            yield return $"native\t{place}\t{here.Count}\t{Of(answers):x16}";
        }
    }

    static ulong Of(IEnumerable<string> answers) =>
        answers.Aggregate(Fingerprint.Start, (hash, answer) => Fingerprint.Of(Encoding.UTF8.GetBytes(answer), hash));

    static string Find(Library library, List<(string name, object made)> profiles, string type, string[] questions, object about)
    {
        foreach (string question in questions)
        {
            Type[] asks = [about.GetType()];
            MethodInfo method = library.Type(type).GetMethod(question, Library.All, asks);
            foreach (var (name, made) in profiles)
                if ((bool)method.Invoke(made, [about]))
                    return name;
        }
        return "-";
    }

    // Without the engine its version cannot be asked for, so that part of the overridden property is compared here.
    static bool IsSupported(Library library, object profile)
    {
        MethodInfo getter = library.Type("InputDeviceProfile").GetProperty("IsSupportedOnThisPlatform").GetGetMethod();
        return ((Func<bool>)Activator.CreateInstance(typeof(Func<bool>), profile, getter.MethodHandle.GetFunctionPointer()))();
    }

    static bool IsForUnity(Library library, object profile)
    {
        object unity = Activator.CreateInstance(library.Type("VersionInfo"), 5, 6, 7, 0);
        int Compared(string bound) => (int)library.Method("VersionInfo", "CompareTo").Invoke(unity, [profile.GetType().GetProperty(bound).GetValue(profile)]);
        return Compared("MinUnityVersion") >= 0 && Compared("MaxUnityVersion") <= 0;
    }

    static SortedSet<string> JoystickNames(Library library, IEnumerable<object> profiles)
    {
        var known = profiles.SelectMany(profile => (string[])library.Field("UnityInputDeviceProfile", "JoystickNames", profile) ?? []);
        var spelled = known.SelectMany(name => new[] { name, name.ToUpperInvariant(), name + " " });
        return new SortedSet<string>(OddNames.Concat(spelled), StringComparer.Ordinal);
    }

    static IEnumerable<Device> Devices(Library library, IEnumerable<object> profiles)
    {
        yield return new Device("", 0, 0, 0, 0);
        yield return new Device("Gamepad", 1, 2, 3, 1);
        yield return new Device("XInput Controller", 0, 0, 0, 4);
        yield return new Device("x", 0, 0, 0, 4);
        yield return new Device("x", 0x45e, 0x2d1, 0, 6);
        yield return new Device("x", ushort.MaxValue, ushort.MaxValue, 0, 1);
        foreach (object matcher in profiles.SelectMany(profile => ((Array)library.Field("NativeInputDeviceProfile", "Matchers", profile) ?? Array.Empty<object>()).Cast<object>()))
        {
            object Of(string field) => library.Field("NativeInputDeviceMatcher", field, matcher);
            string name = ((string[])Of("NameLiterals"))?.First() ?? "some name";
            foreach (string spelled in new[] { name, name.ToUpperInvariant() })
                foreach (ushort driver in new ushort[] { 0, 1, 4 })
                    yield return new Device(spelled, (ushort?)Of("VendorID") ?? 7, (ushort?)Of("ProductID") ?? 8, (uint?)Of("VersionNumber") ?? 9, Of("DriverType") is Enum kind ? Convert.ToUInt16(kind) : driver);
        }
    }

    static object Info(Library library, Device device)
    {
        Type type = library.Type("NativeDeviceInfo");
        object info = Activator.CreateInstance(type);
        void Set(string field, object value) => type.GetField(field).SetValue(info, value);
        Set("name", device.Name);
        Set("vendorID", device.Vendor);
        Set("productID", device.Product);
        Set("versionNumber", device.Version);
        Set("driverType", Enum.ToObject(library.Type("NativeDeviceDriverType"), device.Driver));
        return info;
    }
}
