using System;
using System.Linq;
using System.Runtime.InteropServices;
using UnityEngine;

/// Turns and layers of objects. The sine and cosine are those of
/// the engine, which differ from the nearest float now and then.
static partial class Objects
{
    public static bool TurnsAreReal;

    static readonly double[] SineTerms = { -1.0 / 6.0, 1.0 / 120.0, -1.0 / 5040.0, Bits(0x3ec71de3a556c734) };
    static readonly double[] CosineTerms = { 1.0 / 24.0, Bits(0xbf56c16c16c16c16), Bits(0x3efa01a01a01a019), -1.0 / 3628800.0 };
    static readonly double[] CosinesSineTerms = { -1.0 / 6.0, Bits(0x3f81111111110bb3), Bits(0xbf2a01a019e83e5c), Bits(0x3ec71de3796cde01) };
    static readonly double[] CosinesCosineTerms = { 1.0 / 24.0, Bits(0xbf56c16c16c16967), Bits(0x3efa01a019f4ec90), Bits(0xbe927e4fa17f65f6) };

    public static void BeginTheTurns()
    {
        Engine.On("Transform::INTERNAL_get_rotation", new Move((own, value) => Write(value, TurnedInTheWorld(Under(own)))));
        Engine.On("Transform::INTERNAL_CALL_TransformPoint", new Bring((own, at, value) => Write(value, PointInTheWorld(Under(own), Read(at)))));
        Engine.On("Transform::INTERNAL_set_rotation", new Move((own, value) => Under(own).Turned = Stored(InsideTheParent(Under(own), ReadTurn(value)))));
        Engine.On("Transform::INTERNAL_CALL_SetPositionAndRotation", new Bring((own, at, turned) =>
        {
            Under(own).At = Read(at);
            Under(own).Turned = Stored(ReadTurn(turned));
        }));
        Engine.On("Transform::INTERNAL_get_localRotation", new Move((own, value) => Write(value, Under(own).Turned)));
        Engine.On("Transform::INTERNAL_set_localRotation", new Move((own, value) => Under(own).Turned = Stored(ReadTurn(value))));
        Engine.On("Quaternion::INTERNAL_CALL_Internal_FromEulerRad", new Around((angles, rotation) =>
        {
            if (TurnsAreReal) Write(rotation, FromRadians(Read(angles)));
            else WriteTurn(rotation, Numbers(angles, 3), 0f);
        }));
        Engine.On("Quaternion::INTERNAL_CALL_Internal_ToEulerRad", new Around((rotation, angles) => Write(angles, ToRadians(ReadTurn(rotation)))));
        Engine.On("Transform::INTERNAL_CALL_InverseTransformPoint", new Bring((own, at, value) => Write(value, PointInside(Under(own), Read(at)))));
        Engine.On("Transform::INTERNAL_CALL_InverseTransformDirection", new Bring((own, way, value) =>
            Write(value, Turned(TurnedBack(TurnedInTheWorld(Under(own))), Read(way)))));
        Engine.On("Rigidbody::INTERNAL_CALL_AddTorque", new Push((own, turn, mode) => Spun(Engine.At(own), Read(turn), (ForceMode)mode)));
        Engine.On("Rigidbody::get_isKinematic", new Asked(own => Flag(IsHeld(own))));
        Engine.On("Rigidbody::set_isKinematic", new Switch((own, on) => StandsStill(own, on != 0)));
        Engine.On("GameObject::get_layer", new Count(own => PlaceOf(own).Layer));
        Engine.On("GameObject::set_layer", new GiveLayer((own, layer) => PlaceOf(own).Layer = layer));
    }

    delegate void GiveLayer(IntPtr own, int layer);
    delegate void Around(IntPtr angles, IntPtr rotation);

    public static Action<object, Vector3, ForceMode> Spun = TellASpin;

    public static void TellASpin(object own, Vector3 turn, ForceMode mode) =>
        Tell("turns " + NameOf(own) + " " + Text(new[] { turn.x, turn.y, turn.z }) + " " + mode);

    public static Func<IntPtr, bool> IsHeld = own => false;
    public static Action<IntPtr, bool> StandsStill = (own, on) => { };

    public static void Stand(GameObject own, Vector3 at, float degreesAcross, Vector3 scale)
    {
        Place place = PlaceOf(own);
        place.Local = at;
        place.Turned = Stored(FromRadians(new Vector3(degreesAcross * Mathf.Deg2Rad, 0f, 0f)));
        place.Scale = scale;
    }

    public static Vector3 DirectionInTheWorld(IntPtr own, Vector3 direction)
    {
        for (Place place = Under(own); place != null; place = place.Above) direction = Turned(place.Turned, direction);
        return direction;
    }

    public static void TurnTo(GameObject own, Quaternion to) => PlaceOf(own).Turned = to;

    public static Vector3 InsideTheSphere()
    {
        float z = UnityEngine.Random.Range(-1f, 1f), turn = UnityEngine.Random.Range(0f, 2f * Mathf.PI);
        float across = (float)Math.Sqrt(Minus(1f, Times(z, z))), far = (float)Math.Pow(UnityEngine.Random.value, 1f / 3f);
        return new Vector3(Times(Times(Cosine(turn), across), far), Times(Times(Sine(turn), across), far), Times(z, far));
    }

    static Quaternion InsideTheParent(Place own, Quaternion turn) =>
        ParentsTurn && own.Above != null ? Product(TurnedBack(TurnedInTheWorld(own.Above)), turn) : turn;

    static Quaternion TurnedInTheWorld(Place own) => own.Above == null ? own.Turned : Product(TurnedInTheWorld(own.Above), own.Turned);

    static Vector3 Turned(Quaternion q, Vector3 v)
    {
        float x2 = Plus(q.x, q.x), y2 = Plus(q.y, q.y), z2 = Plus(q.z, q.z);
        float xx = Times(q.x, x2), yy = Times(q.y, y2), zz = Times(q.z, z2), xy = Times(q.x, y2), xz = Times(q.x, z2), yz = Times(q.y, z2);
        float wx = Times(q.w, x2), wy = Times(q.w, y2), wz = Times(q.w, z2);
        Func<float, float, float, float, float> sum = (own, byX, byY, byZ) =>
            Plus(Plus(own, Times(byX, v.x)), Plus(Times(byY, v.y), Times(byZ, v.z)));
        return new Vector3(
            sum(v.x, -Plus(yy, zz), Minus(xy, wz), Plus(xz, wy)),
            sum(v.y, Plus(xy, wz), -Plus(xx, zz), Minus(yz, wx)),
            sum(v.z, Minus(xz, wy), Plus(yz, wx), -Plus(xx, yy)));
    }

    static Vector3[] Stretched(Place own)
    {
        Quaternion q = own.Turned;
        float x2 = Plus(q.x, q.x), y2 = Plus(q.y, q.y), z2 = Plus(q.z, q.z);
        float xx = Times(q.x, x2), yy = Times(q.y, y2), zz = Times(q.z, z2), xy = Times(q.x, y2), xz = Times(q.x, z2), yz = Times(q.y, z2);
        float wx = Times(q.w, x2), wy = Times(q.w, y2), wz = Times(q.w, z2);
        return new[]
        {
            Longer(new Vector3(Minus(1f, Plus(yy, zz)), Plus(xy, wz), Minus(xz, wy)), own.Scale.x),
            Longer(new Vector3(Minus(xy, wz), Minus(1f, Plus(xx, zz)), Plus(yz, wx)), own.Scale.y),
            Longer(new Vector3(Plus(xz, wy), Minus(yz, wx), Minus(1f, Plus(xx, yy))), own.Scale.z),
        };
    }

    static Vector3 Longer(Vector3 side, float times) => new Vector3(Times(side.x, times), Times(side.y, times), Times(side.z, times));

    static Vector3 Through(Vector3[] outer, Vector3 side)
    {
        Func<Func<Vector3, float>, float> along = part =>
            Plus(Plus(Times(part(outer[1]), side.y), Times(part(outer[2]), side.z)), Times(part(outer[0]), side.x));
        return new Vector3(along(one => one.x), along(one => one.y), along(one => one.z));
    }

    public static Matrix4x4 MatrixOf(Transform transform)
    {
        Place own = Under(Engine.Address(transform));
        Vector3[] sides = Stretched(own);
        Vector3 at = own.Local;
        for (Place above = own.Above; above != null; above = above.Above)
        {
            Vector3[] outer = Stretched(above);
            sides = sides.Select(side => Through(outer, side)).ToArray();
            Vector3 inside = Through(outer, at);
            at = new Vector3(Plus(inside.x, above.Local.x), Plus(inside.y, above.Local.y), Plus(inside.z, above.Local.z));
        }
        var made = new Matrix4x4();
        for (int i = 0; i < 4; i++) made.SetColumn(i, i < 3 ? (Vector4)sides[i] : new Vector4(at.x, at.y, at.z, 1f));
        return made;
    }

    static Vector3 PointInTheWorld(Place own, Vector3 point)
    {
        for (; own != null; own = own.Above)
        {
            point = Turned(own.Turned, new Vector3(Times(point.x, own.Scale.x), Times(point.y, own.Scale.y), Times(point.z, own.Scale.z)));
            point = new Vector3(Plus(point.x, own.Local.x), Plus(point.y, own.Local.y), Plus(point.z, own.Local.z));
        }
        return point;
    }

    static Quaternion TurnedBack(Quaternion turn) => new Quaternion(-turn.x, -turn.y, -turn.z, turn.w);

    static Vector3 PointInside(Place own, Vector3 point)
    {
        if (own.Above != null) point = PointInside(own.Above, point);
        point = Turned(TurnedBack(own.Turned), new Vector3(Minus(point.x, own.Local.x), Minus(point.y, own.Local.y), Minus(point.z, own.Local.z)));
        return new Vector3(Times(point.x, Inverse(own.Scale.x)), Times(point.y, Inverse(own.Scale.y)), Times(point.z, Inverse(own.Scale.z)));
    }

    /// The engine only estimates it, which is exact for powers of two alone.
    static float Inverse(float scale)
    {
        if ((BitConverter.ToInt32(BitConverter.GetBytes(scale), 0) & 0x7fffff) != 0) throw new NotSupportedException("a point inside of what is stretched by " + scale);
        return 1f / scale;
    }

    static double Bits(ulong bits) => BitConverter.Int64BitsToDouble(unchecked((long)bits));

    static float Times(float a, float b) => (float)((double)a * b);

    static float Plus(float a, float b) => (float)((double)a + b);

    static float Minus(float a, float b) => (float)((double)a - b);

    static Quaternion ReadTurn(IntPtr at)
    {
        float[] own = Numbers(at, 4);
        return new Quaternion(own[0], own[1], own[2], own[3]);
    }

    static void Write(IntPtr to, Quaternion value) => Marshal.Copy(new[] { value.x, value.y, value.z, value.w }, 0, to, 4);

    static Quaternion Stored(Quaternion q)
    {
        float xx = Times(q.x, q.x), yy = Times(q.y, q.y), zz = Times(q.z, q.z), ww = Times(q.w, q.w);
        float even = (float)Math.Sqrt(Plus(Plus(xx, yy), Plus(zz, ww))), odd = (float)Math.Sqrt(Plus(Plus(yy, zz), Plus(ww, xx)));
        return new Quaternion((float)((double)q.x / even), (float)((double)q.y / odd), (float)((double)q.z / even), (float)((double)q.w / odd));
    }

    static Quaternion Product(Quaternion a, Quaternion b) => new Quaternion(
        Plus(Plus(Minus(Times(a.y, b.z), Times(a.z, b.y)), Times(a.w, b.x)), Times(a.x, b.w)),
        Plus(Plus(Minus(Times(a.z, b.x), Times(a.x, b.z)), Times(a.w, b.y)), Times(a.y, b.w)),
        Plus(Plus(Minus(Times(a.w, b.z), Times(a.y, b.x)), Times(a.z, b.w)), Times(a.x, b.y)),
        Minus(Minus(Minus(Times(a.w, b.w), Times(a.x, b.x)), Times(a.z, b.z)), Times(a.y, b.y)));

    static Quaternion FromRadians(Vector3 radians)
    {
        Vector3 half = new Vector3(Times(radians.x, 0.5f), Times(radians.y, 0.5f), Times(radians.z, 0.5f));
        var x = new Quaternion(Sine(half.x), 0f, 0f, Cosine(half.x));
        var y = new Quaternion(0f, Sine(half.y), 0f, Cosine(half.y));
        var z = new Quaternion(0f, 0f, Sine(half.z), Cosine(half.z));
        return Product(Product(y, x), z);
    }

    public static void LookAlongAsTheEngineDoes(IntPtr forward, IntPtr up, IntPtr rotation) => Write(rotation, LookAlong(Read(forward), Read(up)));

    static Quaternion LookAlong(Vector3 toward, Vector3 up)
    {
        const float Shortest = 1e-5f;
        float length = Root(Squares(toward));
        if (length < Shortest) return Quaternion.identity;
        Vector3 z = Divided(toward, length), x = Across(up, z);
        float across = Root(Squares(x));
        if (across < Shortest) return OfMatrix(FromForwardTo(z));
        x = Divided(x, across);
        return OfMatrix(new[] { x, Across(z, x), z });
    }

    static float Squares(Vector3 v) => Plus(Plus(Times(v.x, v.x), Times(v.y, v.y)), Times(v.z, v.z));

    static Vector3 Divided(Vector3 v, float by) => new Vector3(Over(v.x, by), Over(v.y, by), Over(v.z, by));

    static Vector3 Across(Vector3 a, Vector3 b) => new Vector3(
        Minus(Times(a.y, b.z), Times(a.z, b.y)), Minus(Times(a.z, b.x), Times(a.x, b.z)), Minus(Times(a.x, b.y), Times(a.y, b.x)));

    static Vector3[] FromForwardTo(Vector3 to)
    {
        float along = to.z;
        Vector3 axis = Across(Vector3.forward, to);
        float share = Over(Minus(1f, along), Squares(axis));
        float byX = Times(share, axis.x), byZ = Times(share, axis.z);
        float xy = Times(axis.y, byX), xz = Times(axis.z, byX), yz = Times(axis.y, byZ);
        return new[]
        {
            new Vector3(Plus(along, Times(byX, axis.x)), Plus(xy, axis.z), Minus(xz, axis.y)),
            new Vector3(Minus(xy, axis.z), Plus(along, Times(Times(share, axis.y), axis.y)), Plus(yz, axis.x)),
            new Vector3(Plus(xz, axis.y), Minus(yz, axis.x), Plus(along, Times(byZ, axis.z))),
        };
    }

    static Quaternion OfMatrix(Vector3[] columns)
    {
        Func<int, int, float> at = (column, row) => columns[column][row];
        float trace = Plus(Plus(at(0, 0), at(1, 1)), at(2, 2));
        var found = new Quaternion();
        if (trace > 0f)
        {
            float root = Root(Plus(trace, 1f)), share = Over(0.5f, root);
            for (int i = 0; i < 3; i++) found[i] = Times(Minus(at((i + 1) % 3, (i + 2) % 3), at((i + 2) % 3, (i + 1) % 3)), share);
            found.w = Times(root, 0.5f);
        }
        else
        {
            int i = at(1, 1) > at(0, 0) ? 1 : 0;
            if (at(2, 2) > at(i, i)) i = 2;
            int j = (i + 1) % 3, k = (i + 2) % 3;
            float root = Root(Plus(Minus(Minus(at(i, i), at(j, j)), at(k, k)), 1f)), share = Over(0.5f, root);
            found[i] = Times(root, 0.5f);
            found[j] = Times(Plus(at(i, j), at(j, i)), share);
            found[k] = Times(Plus(at(i, k), at(k, i)), share);
            found.w = Times(Minus(at(j, k), at(k, j)), share);
        }
        float length = Root(Plus(Plus(Plus(Times(found.x, found.x), Times(found.y, found.y)), Times(found.z, found.z)), Times(found.w, found.w)));
        return new Quaternion(Over(found.x, length), Over(found.y, length), Over(found.z, length), Over(found.w, length));
    }

    static long Exponent(double x) => BitConverter.DoubleToInt64Bits(x) >> 52 & 0x7ff;

    static long QuarterTurns(double x, out double within)
    {
        double turns = Math.Truncate(x * (2.0 / Math.PI) + 0.5);
        double left = x - turns * Bits(0x3ff921fb54400000);
        within = left - turns * Bits(0x3dd0b4611a626331);
        if (Exponent(x) - Exponent(within) <= 15) return (long)turns;
        double head = turns * Bits(0x3dd0b4611a600000), closer = left - head;
        within = closer - (turns * Bits(0x3ba3198a2e037073) - (left - closer - head));
        return (long)turns;
    }

    static double Series(double[] terms, double squared) =>
        (terms[3] * squared + terms[2]) * (squared * squared) + (terms[1] * squared + terms[0]);

    static double SineSeries(double x, double[] terms) => Series(terms, x * x) * (x * (x * x)) + x;

    static double CosineSeries(double x, double[] terms) => Series(terms, x * x) * (x * x * (x * x)) + (1.0 - 0.5 * (x * x));

    static double ReducedSine(double x, double[] terms) =>
        Exponent(x) >= 0x3f2 ? SineSeries(x, terms) : Exponent(x) >= 0x3df ? x - x * (1.0 / 6.0) * (x * x) : x;

    static double ReducedCosine(double x, double[] terms) =>
        Exponent(x) >= 0x3f2 ? CosineSeries(x, terms) : Exponent(x) >= 0x3df ? 1.0 - x * x * 0.5 : 1.0;

    static float Sine(float radians)
    {
        double x = radians;
        if (Math.Abs(x) <= Math.PI / 4.0)
            return (float)(Exponent(x) >= 0x3f8 ? SineSeries(x, SineTerms) : Exponent(x) >= 0x3f2 ? x - x * x * x * (1.0 / 6.0) : x);
        long turns = QuarterTurns(Math.Abs(x), out double within);
        double found = (turns & 1) == 0 ? ReducedSine(within, SineTerms) : ReducedCosine(within, CosineTerms);
        return (float)((turns & 2) != 0 == x < 0.0 ? found : -found);
    }

    static float Cosine(float radians)
    {
        double x = Math.Abs((double)radians);
        if (x <= Math.PI / 4.0) return (float)CosineSeries(x, CosinesCosineTerms);
        long turns = QuarterTurns(x, out double within);
        double found = (turns & 1) == 0 ? ReducedCosine(within, CosinesCosineTerms) : ReducedSine(within, CosinesSineTerms);
        return (float)((turns + 1 & 2) == 0 ? found : -found);
    }

    static float Over(float a, float b) => (float)((double)a / b);

    static float Root(float a) => (float)Math.Sqrt(a);

    static float Squares(params float[] all)
    {
        float sum = Times(all[0], all[0]);
        for (int i = 1; i < all.Length; i++) sum = Plus(sum, Times(all[i], all[i]));
        return sum;
    }

    static float Twice(float a) => Times(a, 2f);

    /// The runtime of the scripts gives +0 where the engine keeps the sign of a zero.
    static float ArcTangent(float across, float along) => across == 0f && along > 0f ? across : (float)Math.Atan2(across, along);

    static Vector3 ToRadians(Quaternion q)
    {
        const float NearlyUpright = 0.499999f, Shortest = 1e-5f;
        float length = Root(Squares(q.x, q.y, q.z, q.w));
        q = length < Shortest ? Quaternion.identity : new Quaternion(Over(q.x, length), Over(q.y, length), Over(q.z, length), Over(q.w, length));
        float upright = Minus(Times(q.y, q.z), Times(q.w, q.x)), sideways = Plus(Times(q.w, q.z), Times(q.x, q.y));
        float xx = Times(q.x, q.x), yy = Times(q.y, q.y), zz = Times(q.z, q.z), ww = Times(q.w, q.w);
        float tilt = -ArcSine(Math.Max(-1f, Math.Min(1f, Twice(upright))));
        if (Math.Abs(upright) < NearlyUpright)
            return new Vector3(tilt, ArcTangent(Twice(Plus(Times(q.w, q.y), Times(q.x, q.z))), Plus(Minus(Minus(zz, xx), yy), ww)), ArcTangent(Twice(sideways), Plus(Minus(Minus(yy, zz), xx), ww)));
        float a = Minus(Times(q.x, q.y), Times(q.w, q.z)), b = Minus(Times(q.w, q.x), Times(q.y, q.z)), c = Plus(Times(q.y, q.z), Times(q.w, q.x));
        return new Vector3(tilt, ArcTangent(Plus(Times(a, b), Times(c, sideways)), Minus(Times(c, b), Times(a, sideways))), 0f);
    }

    static float ArcFraction(float squared)
    {
        float above = Minus(-0.013381929f, Times(squared, 0.0039613745f));
        above = Times(Plus(Times(Minus(Times(above, squared), 0.05652987f), squared), 0.1841616f), squared);
        return Over(above, Minus(1.1049696f, Times(squared, 0.8364113f)));
    }

    static float ArcSine(float share)
    {
        const float Smallest = 1f / 16384f;
        float eighth = Of(0x3f490fda), rest = Of(0x33a22168), y = Math.Abs(share), found;
        if (y < Smallest) return share;
        if (y >= 1f) found = (float)(Math.PI / 2.0);
        else if (y < 0.5f) found = Plus(Times(ArcFraction(Times(y, y)), y), y);
        else
        {
            float squared = Times(Minus(1f, y), 0.5f), root = Root(squared), cut = Of(BitConverter.ToInt32(BitConverter.GetBytes(root), 0) & -65536);
            float lost = Over(Minus(squared, Times(cut, cut)), Plus(cut, root));
            float part = Minus(Times(Twice(root), ArcFraction(squared)), Minus(rest, Twice(lost)));
            found = Minus(eighth, Minus(part, Minus(eighth, Twice(cut))));
        }
        return share < 0f ? -found : found;
    }

    static float Of(int bits) => BitConverter.ToSingle(BitConverter.GetBytes(bits), 0);
}
