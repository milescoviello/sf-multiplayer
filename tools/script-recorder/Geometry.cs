using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Poly2Tri;

/// Poly2Tri with invented points: on a grid, where they meet and lie in line, and anywhere.
static partial class Geometry
{
    static readonly double[] Tolerances = { 0.0, 1e-12, 0.01, 1.0 };
    static readonly double[] Sizes = { 1.0, 1e-7, 1e12, 1e17 };

    static Answers told;
    static Random random;

    public static void Record(Answers answers)
    {
        told = answers;
        object[] neverMadeByTheGame = { new MathUtil(), new TriangulationUtil(), new PointGenerator(), new PolygonGenerator() };
        GC.KeepAlive(neverMadeByTheGame);
        Engine.Instead(typeof(Random), new Func<Random, double>(NextDouble).Method);
        answers.Row("Random", 50, _ => RandomNumbers());
        answers.Row("Math", 3000, _ => Functions());
        answers.Row("MathUtil", 200, _ => Numbers());
        answers.Row("Point2D", 200, _ => APoint());
        answers.Row("Rect2D", 200, _ => ARectangle());
        answers.Row("FixedArray3", 100, _ => SmallArrays());
        answers.Row("TriangulationUtil", 1000, _ => Tests());
        answers.Row("TriangulationPoint", 200, _ => PointsWithEdges());
        answers.Row("Point2DList", 300, _ => AList());
        answers.Row("DelaunayTriangle", 300, _ => Triangles());
        RecordPolygons();
        RecordSets();
    }

    static double NextDouble(Random own) => (double)Answers.Call(random, "Sample");

    static void Seed() => random = new Random(Dice.Roll(1000000) - 500000);

    static double Number()
    {
        switch (Dice.Roll(4))
        {
            case 0: return Dice.Roll(9) - 4;
            case 1: return (Dice.Roll(33) - 16) / 4.0;
            case 2: return (Dice.Roll(2001) - 1000) / 700.0;
            default: return (Dice.Roll(20001) - 10000) * 0.37;
        }
    }

    static Point2D Anywhere()
    {
        double x = Number();
        return new Point2D(x, Number());
    }

    static double[] Pair(Func<double> number)
    {
        double x = number();
        return new[] { x, number() };
    }

    static Func<double> Place()
    {
        bool isOnAGrid = Dice.Chance();
        return () => isOnAGrid ? Dice.Roll(7) : Dice.Roll(1000) / 37.0;
    }

    static TriangulationPoint Tri(Func<double> number)
    {
        double[] at = Pair(number);
        return new TriangulationPoint(at[0], at[1]);
    }

    static string N(double value) => double.IsNaN(value) ? "NaN" : BitConverter.DoubleToInt64Bits(value).ToString("x16");

    static string P(Point2D point) => point == null ? "nothing" : N(point.X) + "/" + N(point.Y);

    static string All(IEnumerable<Point2D> points) => "[" + string.Join(" ", points.Select(P).ToArray()) + "]";

    static string R(Rect2D own) => N(own.MinX) + "/" + N(own.MaxX) + "/" + N(own.MinY) + "/" + N(own.MaxY);

    static string Failure(Exception failed)
    {
        while (failed is TargetInvocationException) failed = failed.InnerException;
        string name = failed.GetType().Name;
        if (failed is PointOnEdgeException edge) return name + " " + failed.Message + " " + P(edge.A) + " " + P(edge.B) + " " + P(edge.C);
        return failed.GetType() == typeof(Exception) || failed is NotImplementedException ? name + " " + failed.Message : name;
    }

    static bool Try(string what, Action act)
    {
        try
        {
            act();
            return true;
        }
        catch (Exception failed)
        {
            told.Say(what, Failure(failed));
            return false;
        }
    }

    static void RandomNumbers()
    {
        Seed();
        for (int i = 0; i < 100; i++) told.Say(N(NextDouble(null)));
    }

    static void Functions()
    {
        double x = Number(), y = Number(), share = (Dice.Roll(2001) - 1000) / 1000.0;
        told.Say(N(Math.Sin(x)), N(Math.Cos(x)), N(Math.Sin(x * 1e9)), N(Math.Cos(y * 1e-5)), N(Math.Atan2(y, x)), N(Math.Atan2(share, y)));
        told.Say(N(Math.Asin(share)), N(Math.Acos(share)));
    }

    static void Numbers()
    {
        double a = Number(), b = Dice.Chance(4) ? a : Number(), c = Number(), tolerance = Dice.Of(Tolerances);
        told.Say(MathUtil.AreValuesEqual(a, b), MathUtil.AreValuesEqual(a, b, tolerance), MathUtil.IsValueBetween(a, b, c, tolerance));
        told.Say(N(MathUtil.RoundWithPrecision(a, Dice.Roll(8) - 2)), N(MathUtil.Clamp(a, b, c)));
        double[] both = { a, b };
        MathUtil.Swap(ref both[0], ref both[1]);
        told.Say(N(both[0]), N(both[1]));
        byte[] bytes = Dice.Some(0, 9, _ => (byte)Dice.Roll(256));
        told.Say(MathUtil.Jenkins32Hash(bytes, (uint)Dice.Roll(100000)));
    }

    static void APoint()
    {
        Point2D a = Anywhere(), b = Dice.Chance(4) ? new Point2D(a) : Anywhere(), c = Anywhere();
        double s = Number(), t = Number();
        told.Say(P(new Point2D()), a.ToString(), new Point2D(s * Dice.Of(Sizes), t * Dice.Of(Sizes)).ToString(), a.Xf, a.Yf);
        told.Say(a.Equals((object)b), a.Equals(b), a.Equals(b, Dice.Of(Tolerances)), a.Equals("text"), a.CompareTo(b));
        told.Say(a < b, a > b, a <= b, a >= b);
        told.Say(N(a.Magnitude()), N(a.MagnitudeSquared()), N(a.MagnitudeReciprocal()), N(a.Dot(b)), N(a.Cross(b)));
        told.Say(N(Point2D.Dot(a, b)), N(Point2D.Cross(a, b)));
        Action<Point2D>[] changes =
        {
            own => own.Set(b), own => own.Set(s, t), own => own.Add(b), own => own.Add(s), own => own.Subtract(b),
            own => own.Subtract(s), own => own.Multiply(b), own => own.Multiply(s), own => own.Divide(b), own => own.Divide(s),
            own => own.Negate(), own => own.Normalize(), own => own.Clamp(b, c), own => own.Abs(), own => own.Reciprocal(),
            own => own.Translate(b), own => own.Translate(s, t), own => own.Scale(b), own => own.Scale(s),
            own => own.Scale(s, t), own => own.Rotate(s), own => own.RotateDegrees(s),
        };
        for (int i = 0; i < changes.Length; i++)
        {
            var own = new Point2D(a);
            changes[i](own);
            told.Say(i, P(own));
        }
        told.Say(All(new[] { Point2D.Clamp(a, b, c), Point2D.Min(a, b), Point2D.Max(a, b), Point2D.Abs(a), Point2D.Reciprocal(a) }));
        told.Say(P(Point2D.Perpendicular(a, s)), P(Point2D.Perpendicular(s, a)));
        told.Say(All(new[] { a + b, a + s, a - b, a - s, a * b, a * s, s * a, a / b, a / s, -a }));
    }

    static Rect2D Rectangle()
    {
        var own = new Rect2D();
        if (Dice.Chance(8)) return own;
        double[] x = Pair(Number), y = Pair(Number);
        if (Dice.Chance()) own.Set(x[0], x[1], y[0], y[1]);
        else
        {
            own.MinX = x[0];
            own.MaxX = x[1];
            own.MinY = y[0];
            own.MaxY = y[1];
        }
        return own;
    }

    static void ARectangle()
    {
        Rect2D a = Rectangle(), b = Rectangle();
        if (Dice.Chance(4)) b.Set(a);
        Point2D p = Anywhere();
        double s = Number(), t = Number(), tolerance = Dice.Of(Tolerances);
        told.Say(R(a), R(b), N(a.Left), N(a.Right), N(a.Top), N(a.Bottom), N(a.Width), N(a.Height), a.Empty);
        told.Say(a.Equals((object)b), a.Equals(b), a.Equals(b, tolerance), a.Equals("text"), a.IsNormalized());
        told.Say(a.Contains(p.X, p.Y), a.Contains(p), a.Contains(b), a.ContainsInclusive(p.X, p.Y), a.ContainsInclusive(p.X, p.Y, tolerance));
        told.Say(a.ContainsInclusive(p), a.ContainsInclusive(p, tolerance), a.ContainsInclusive(b), a.ContainsInclusive(b, tolerance), a.Intersects(b));
        told.Say(P(a.GetCenter()), TriangulationUtil.RectsIntersect(a, b));
        Action<Rect2D>[] changes =
        {
            own => own.Clear(), own => own.Set(b), own => own.Set(s, t, p.X, p.Y), own => own.SetSize(s, t), own => own.Normalize(),
            own => own.AddPoint(p), own => own.Inflate(s, t), own => own.Inflate(s, t, p.X, p.Y), own => own.Offset(s, t),
            own => own.SetPosition(s, t), own => told.Say(own.Intersection(a, b)), own => own.Union(a, b),
            own => { own.Left = s; own.Right = t; own.Top = p.X; own.Bottom = p.Y; },
        };
        for (int i = 0; i < changes.Length; i++)
        {
            var own = new Rect2D();
            own.Set(a);
            changes[i](own);
            told.Say(i, R(own));
        }
    }

    static void SmallArrays()
    {
        Point2D[] known = Dice.Some(4, 4, _ => new Point2D(Dice.Roll(3), 0.0));
        var points = new FixedArray3<Point2D>();
        var bits = new FixedBitArray3();
        for (int i = 0; i < 12; i++)
        {
            int at = Dice.Roll(8) == 0 ? 3 : Dice.Roll(3);
            Point2D point = Dice.Of(known);
            bool bit = Dice.Chance();
            switch (Dice.Roll(5))
            {
                case 0: Try("set", () => { points[at] = point; bits[at] = bit; }); break;
                case 1: Try("get", () => told.Say(P(points[at]), bits[at])); break;
                case 2: points.Clear(point); bits.Clear(bit); break;
                case 3: if (Dice.Chance(3)) { points.Clear(); bits.Clear(); } break;
                default: Try("fill", () => points[i % 3] = point); break;
            }
            told.Say(points.Contains(point), points.IndexOf(point), bits.Contains(bit), bits.IndexOf(bit), All(points), All((System.Collections.IEnumerable)points));
            told.Say(bits, ((System.Collections.IEnumerable)bits).Cast<bool>());
        }
    }

    static string All(System.Collections.IEnumerable points) => All(points.Cast<Point2D>());

    static void Tests()
    {
        Func<double> number = Dice.Chance() ? Place() : Number;
        Point2D[] p = Dice.Some(4, 4, _ => { double x = number(); return new Point2D(x, number()); });
        double tolerance = Dice.Of(Tolerances);
        told.Say(TriangulationUtil.SmartIncircle(p[0], p[1], p[2], p[3]), TriangulationUtil.InScanArea(p[0], p[1], p[2], p[3]), TriangulationUtil.Orient2d(p[0], p[1], p[2]));
        told.Say(TriangulationUtil.PointInBoundingBox(p[0].X, p[1].X, p[0].Y, p[1].Y, p[2]), TriangulationUtil.PointOnLineSegment2D(p[0], p[1], p[2], tolerance));
        told.Say(TriangulationUtil.PointOnLineSegment2D(p[0].X, p[0].Y, p[1].X, p[1].Y, p[3].X, p[3].Y, tolerance), N(TriangulationUtil.LI2DDotProduct(p[0], p[1])));
        Point2D crossing = Dice.Chance(3) ? null : new Point2D();
        told.Say(TriangulationUtil.LinesIntersect2D(p[0], p[1], p[2], p[3], Dice.Chance(), Dice.Chance(), Dice.Chance(), ref crossing, tolerance), P(crossing));
        crossing = Dice.Chance(3) ? null : new Point2D();
        told.Say(TriangulationUtil.LinesIntersect2D(p[0], p[1], p[2], p[3], ref crossing, tolerance), P(crossing));
        crossing = Dice.Chance(3) ? null : new Point2D();
        told.Say(TriangulationUtil.RaysIntersect2D(p[0], p[1], p[2], p[3], ref crossing), P(crossing));
    }

    static string E(TriangulationConstraint edge) => edge == null ? "nothing" : edge + " " + P(edge.EdgeStart) + " " + P(edge.EdgeEnd);

    static void PointsWithEdges()
    {
        Func<double> number = Place();
        double[] at = Pair(Number);
        double precision = Dice.Roll(9) - 1;
        told.Say(TriangulationPoint.CreateVertexCode(at[0], at[1], precision), new TriangulationPoint(at[0], at[1], precision));
        TriangulationPoint[] points = Dice.Some(5, 5, _ => Tri(number));
        for (int i = 0; i < 10; i++)
        {
            TriangulationPoint a = Dice.Of(points), b = Dice.Of(points);
            switch (Dice.Roll(5))
            {
                case 0: a.X = number(); break;
                case 1: a.Y = number(); break;
                case 2: double[] to = Pair(number); a.Set(to[0], to[1]); break;
                default: told.Say("edge", E(new DTSweepConstraint(a, b))); break;
            }
            DTSweepConstraint edge;
            told.Say(a, a.GetHashCode(), a.VertexCode, a.HasEdges, a.HasEdges ? a.Edges.Count : 0, a.Equals((object)b), a.Equals((object)(Point2D)new Point2D(a)));
            told.Say(a.HasEdge(b), a.HasEdge(null), a.GetEdge(b, out edge), E(edge), P(TriangulationPoint.ToPoint2D(a)));
        }
        var own = new TriangulationConstraint(points[0], points[1]);
        told.Say(E(own), own.ConstraintCode, TriangulationConstraint.CalculateContraintCode(points[2], points[3]));
        own.P = Dice.Of(points[0], points[2], null);
        own.Q = Dice.Of(points[1], points[3], null);
        points[0].X = number();
        told.Say(E(own));
        own.CalculateContraintCode();
        told.Say(E(own));
        Try("code", () => TriangulationConstraint.CalculateContraintCode(null, points[0]));
        Try("code", () => TriangulationConstraint.CalculateContraintCode(points[0], null));
        told.Say(Failure(new PointOnEdgeException("on the edge", points[0], points[1], points[2])));
        var line = new Edge();
        told.Say(P(line.EdgeStart), P(line.EdgeEnd));
        line.EdgeStart = points[0];
        line.EdgeEnd = points[1];
        var meeting = new EdgeIntersectInfo(line, new Edge(points[2], points[3]), points[4]);
        told.Say(All(new[] { meeting.EdgeOne.EdgeStart, meeting.EdgeOne.EdgeEnd, meeting.EdgeTwo.EdgeStart, meeting.EdgeTwo.EdgeEnd, meeting.IntersectionPoint }));
        var corner = new PolygonPoint(points[0].X, points[0].Y);
        told.Say(P(PolygonPoint.ToBasePoint(corner)), P(PolygonPoint.ToTriangulationPoint(corner)));
    }

    static string W(Point2DList.WindingOrderType order) => order == Point2DList.WindingOrderType.CCW ? "CCW" : order.ToString();

    static string L(Point2DList own) => All(own) + " " + R(own.BoundingBox) + " " + W(own.WindingOrder) + " " + N(own.Epsilon);

    static Point2DList.WindingOrderType Order() => Dice.Of(Point2DList.WindingOrderType.CW, Point2DList.WindingOrderType.CCW, Point2DList.WindingOrderType.Unknown);

    static Point2D[] Ring(Func<double> number, int least, int most) => Dice.Some(least, most, _ => { double x = number(); return new Point2D(x, number()); });

    static void AList()
    {
        Func<double> number = Place();
        Point2D[] points = Ring(number, 0, 7);
        Point2DList own = Dice.Chance() ? new Point2DList(points.ToList()) : Dice.Chance() ? new Point2DList(4) : new TriangulationPointList();
        told.Say(L(own), own.Count, own.IsReadOnly);
        for (int i = 0; i < 4; i++) Try("change", () => { Change(own, number); told.Say(L(own)); });
        Ask(own);
        double[] by = Pair(Number);
        double angle = Number();
        own.Translate(new Point2D(by[0], by[1]));
        told.Say(own);
        own.Scale(new Point2D(by[1], by[0]));
        told.Say(own);
        own.Rotate(angle);
        told.Say(own, L(new Point2DList(own)));
        Try("axis", () =>
        {
            double least, most;
            own.ProjectToAxis(new Point2D(by[0], angle), out least, out most);
            told.Say(N(least), N(most));
        });
        var errors = (Point2DList.PolygonError)(Dice.Roll(128) | (Dice.Chance() ? 0x40000000 : 0));
        told.Say(Point2DList.GetErrorString(Dice.Chance(8) ? Point2DList.PolygonError.None : errors));
        own.Clear();
        told.Say(L(own));
    }

    static void Walk(IEnumerator<TriangulationPoint> each)
    {
        for (int i = 0; i < 3; i++) told.Say(P(each.Current), P((Point2D)((System.Collections.IEnumerator)each).Current), each.MoveNext());
        each.Reset();
        told.Say(P(each.Current));
        each.Dispose();
    }

    static void Change(Point2DList own, Func<double> number)
    {
        double[] to = Pair(number);
        Point2D point = own.Count > 0 && Dice.Chance(3) ? own[Dice.Roll(own.Count)] : new Point2D(to[0], to[1]);
        int at = Dice.Roll(own.Count + 1);
        switch (Dice.Roll(13))
        {
            case 0: own.Add(point); break;
            case 1: own.Insert(at, point); break;
            case 2: told.Say(own.Remove(point)); break;
            case 3: own.RemoveAt(at); break;
            case 4: own.RemoveRange(at, Dice.Roll(3)); break;
            case 5: own[at] = point; break;
            case 6: own.WindingOrder = Dice.Of(Point2DList.WindingOrderType.CW, Point2DList.WindingOrderType.CCW); break;
            case 7: own.AddRange(new Point2DList(Ring(number, 0, 4).ToList())); break;
            case 8: own.AddRange(Ring(number, 0, 4).ToList().GetEnumerator(), Order()); break;
            case 9: own.RemoveDuplicateNeighborPoints(); break;
            case 10: own.Simplify(); break;
            case 11: own.Simplify(Dice.Of(Tolerances)); break;
            default: own.MergeParallelEdges(Dice.Of(Tolerances)); break;
        }
    }

    static void Ask(Point2DList own)
    {
        Point2D point = own.Count > 0 && Dice.Chance() ? own[Dice.Roll(own.Count)] : new Point2D(1.0, 1.0);
        told.Say(own.IndexOf(point), own.Contains(point), own.NextIndex(0), own.PreviousIndex(1), W(own.CalculateWindingOrder()), N(own.CalculateEpsilon()));
        told.Say(N(own.GetSignedArea()), N(own.GetArea()), P(own.GetCentroid()), own.IsDegenerate(), own.IsConvex(), own.IsSimple());
        told.Say((uint)own.CheckPolygon(), L(own));
        own.CalculateBounds();
        told.Say(R(own.BoundingBox));
        var copy = new Point2D[Dice.Roll(6)];
        if (copy.Length > 0) own.CopyTo(copy, Dice.Roll(copy.Length));
        told.Say(All(copy));
        IEnumerator<Point2D> each = ((IEnumerable<Point2D>)own).GetEnumerator();
        for (int i = 0; i < 4; i++)
        {
            told.Say(P(each.Current), P((Point2D)((System.Collections.IEnumerator)each).Current), each.MoveNext());
            if (Dice.Chance(5)) each.Reset();
        }
    }
}
