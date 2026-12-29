using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using InControl;

static class Matching
{
    static readonly string[] Platforms =
    {
        "WINDOWS 10 PRO 64BIT BUILD 19045", "WINDOWS 7 SERVICE PACK 1 64BIT BUILD 7601", "MAC OS X 10.12.6",
        "LINUX 4.15 UBUNTU 18.04 64BIT", "ANDROID OS 7.0 / API-24 SHIELD ANDROID TV", "ANDROID OS 5.1 AMAZON AFTS",
        "TVOS 11.0 APPLETV5,3",
    };

    static readonly string[] OddNames =
    {
        "", "Wireless Controller", "wireless controller", "Unknown Gamepad", "XBOX something", "MadCatz pad 360",
        "My Controller", "PLAYSTATION(R)3 Controller", "PLAYSTATIONR3", "NVIDIA Controller v01.04",
        "Controller (XBOX 360 For Windows)",
    };

    static readonly FieldInfo JoystickNames = typeof(UnityInputDeviceProfile).GetField("JoystickNames", Recording.All);
    static readonly MethodInfo Matches = Question("Matches");
    static readonly MethodInfo LastResortMatches = Question("LastResortMatches");

    static MethodInfo Question(string name) =>
        typeof(NativeInputDeviceProfile).GetMethod(name, Recording.All, null, new[] { typeof(NativeDeviceInfo) }, null);

    public static void Record(Recording recording)
    {
        PropertyInfo platform = typeof(InputManager).GetProperty("Platform", Recording.All);
        var unity = UnityInputDeviceProfileList.Profiles.Select(name => (UnityInputDeviceProfile)Profiles.New(name)).ToList();
        var native = NativeInputDeviceProfileList.Profiles.Select(name => (NativeInputDeviceProfile)Profiles.New(name)).ToList();
        List<string> names = Names(unity);
        List<NativeDeviceInfo> devices = Devices(native);
        foreach (string place in Platforms)
        {
            platform.SetValue(null, place, null);
            var here = unity.Where(profile => profile.IsSupportedOnThisPlatform).ToList();
            foreach (string name in names)
            {
                var found = here.Find(profile => profile.HasJoystickName(name)) ?? here.Find(profile => profile.HasLastResortRegex(name));
                recording.Add(name + "\t" + NameOf(found) + "\n");
            }
            recording.Row("unity", place, here.Count, recording.End());
        }
        foreach (string place in Platforms.Take(3))
        {
            platform.SetValue(null, place, null);
            var here = native.Where(profile => profile.IsSupportedOnThisPlatform).ToList();
            foreach (NativeDeviceInfo device in devices)
            {
                Predicate<NativeInputDeviceProfile> Says(MethodInfo question) => profile => (bool)question.Invoke(profile, new object[] { device });
                var found = here.Find(Says(Matches)) ?? here.Find(Says(LastResortMatches));
                recording.Add($"{device.name}\t{device.vendorID}\t{device.productID}\t{device.versionNumber}\t{(int)device.driverType}\t{NameOf(found)}\n");
            }
            recording.Row("native", place, here.Count, recording.End());
        }
    }

    static string NameOf(object found) => found == null ? "-" : found.GetType().FullName;

    static List<string> Names(IEnumerable<UnityInputDeviceProfile> profiles)
    {
        var known = profiles.SelectMany(profile => (string[])JoystickNames.GetValue(profile) ?? new string[0]);
        var spelled = known.SelectMany(name => new[] { name, name.ToUpperInvariant(), name + " " });
        return OddNames.Concat(spelled).Distinct().OrderBy(name => name, StringComparer.Ordinal).ToList();
    }

    static NativeDeviceInfo Device(string name, int vendor, int product, uint version, NativeDeviceDriverType driver) =>
        new NativeDeviceInfo { name = name, vendorID = (ushort)vendor, productID = (ushort)product, versionNumber = version, driverType = driver };

    static List<NativeDeviceInfo> Devices(IEnumerable<NativeInputDeviceProfile> profiles)
    {
        var all = new List<NativeDeviceInfo>
        {
            Device("", 0, 0, 0, NativeDeviceDriverType.Unknown), Device("Gamepad", 1, 2, 3, NativeDeviceDriverType.HID),
            Device("XInput Controller", 0, 0, 0, NativeDeviceDriverType.XInput), Device("x", 0, 0, 0, NativeDeviceDriverType.XInput),
            Device("x", 0x45e, 0x2d1, 0, NativeDeviceDriverType.RawInput), Device("x", 65535, 65535, 0, NativeDeviceDriverType.HID),
        };
        var drivers = new[] { NativeDeviceDriverType.Unknown, NativeDeviceDriverType.HID, NativeDeviceDriverType.XInput };
        foreach (NativeInputDeviceMatcher own in profiles.SelectMany(profile => profile.Matchers ?? new NativeInputDeviceMatcher[0]))
        {
            string name = own.NameLiterals == null ? "some name" : own.NameLiterals[0];
            foreach (string spelled in new[] { name, name.ToUpperInvariant() })
                foreach (NativeDeviceDriverType driver in drivers)
                    all.Add(Device(spelled, own.VendorID ?? 7, own.ProductID ?? 8, own.VersionNumber ?? 9, own.DriverType ?? driver));
        }
        return all.Distinct().ToList();
    }
}
