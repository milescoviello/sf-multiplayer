using System;
using System.Collections.Generic;
using System.Linq;
using Poly2Tri;

static partial class Geometry
{
    static void RecordSets()
    {
        told.Row("PointSet", 200, _ => ASet());
        told.Row("P2T.PointSet", 200, _ => TriangulatedSet());
        told.Row("ConstrainedPointSet", 200, _ => AConstrainedSet());
        told.Row("P2T.ConstrainedPointSet", 300, TriangulatedConstrainedSet);
        told.Row("Contour", 200, _ => AContour());
        told.Row("DTSweepContext", 200, _ => AContext());
        told.Row("AdvancingFront", 200, _ => AFront());
    }

    static List<TriangulationPoint> Cloud(Func<double> number, int least, int most) => Dice.Some(least, most, _ => Tri(number)).ToList();

    static void ASet()
    {
        Func<double> number = Place();
        var own = new PointSet(Cloud(number, 1, 6));
        told.Say(L(own), own.Points.Count, own.TriangulationMode, own.Triangles == null, own.FileName, N(own.Precision), own.Initialize());
        ChangeSet(own, number);
        Walk(((IEnumerable<TriangulationPoint>)own).GetEnumerator());
        own.FileName = "file";
        own.DisplayFlipX = Dice.Chance();
        own.DisplayFlipY = Dice.Chance();
        own.DisplayRotate = (float)number();
        own.Precision = Dice.Roll(4);
        told.Say(own.FileName, own.DisplayFlipX, own.DisplayFlipY, own.DisplayRotate, N(own.Precision));
        Try("triangle", () => own.AddTriangle(null));
        Try("triangles", () => own.AddTriangles(new DelaunayTriangle[0]));
        Try("clear", () => own.ClearTriangles());
    }

    static void ChangeSet(PointSet own, Func<double> number)
    {
        for (int i = 0; i < 6; i++)
        {
            TriangulationPoint point = own.Count > 0 && Dice.Chance(3) ? own[Dice.Roll(own.Count)] : Tri(() => number() * 1.5 - 1.0);
            int at = Dice.Roll(own.Count + 1), what = Dice.Roll(12);
            Try("change " + what, () =>
            {
                switch (what)
                {
                    case 0: own.Add(point); break;
                    case 1: own.Add((Point2D)point); break;
                    case 2: own.Add(new Point2D(1.0, 2.0)); break;
                    case 3: own.Insert(at, point); break;
                    case 4: own.Insert(at, (Point2D)point); break;
                    case 5: told.Say(own.Remove(point)); break;
                    case 6: told.Say(own.Remove((Point2D)point)); break;
                    case 7: own.RemoveAt(at); break;
                    case 8: own[at] = point; break;
                    case 9: told.Say(own.AddRange(Cloud(number, 0, 3))); break;
                    case 10: own.AddRange(Ring(number, 0, 3).ToList().GetEnumerator(), Order()); break;
                    default: own.AddRange(new Point2DList(Cloud(number, 0, 3).Cast<Point2D>().ToList())); break;
                }
            });
            TriangulationPoint found;
            told.Say(L(own), own.IndexOf(point), own.Contains(point), own.TryGetPoint(point.X, point.Y, out found), P(found));
        }
        told.Say(N(own.MinX), N(own.MaxX), N(own.MinY), N(own.MaxY), R(own.Bounds));
        var copy = new TriangulationPoint[4];
        own.CopyTo(copy, Dice.Roll(4));
        told.Say(All(copy));
    }

    static void TriangulatedSet()
    {
        Func<double> number = Place();
        var own = new PointSet(Cloud(number, 1, 14));
        told.Say(L(own));
        Triangulate("set", () => P2T.Triangulate(own), own);
        if (own.Triangles != null) own.ClearTriangles();
    }

    static List<TriangulationConstraint> Edges(List<TriangulationPoint> cloud, int most) =>
        Dice.Some(0, most, _ => new TriangulationConstraint(Dice.Of(cloud.ToArray()), Dice.Of(cloud.ToArray()))).ToList();

    static string Constraints(ConstrainedPointSet own)
    {
        var all = new List<string>();
        Dictionary<uint, TriangulationConstraint>.Enumerator each = own.GetConstraintEnumerator();
        while (each.MoveNext()) all.Add(each.Current.Key + "=" + E(each.Current.Value));
        return own.GetNumConstraints() + " " + string.Join(" ", all.ToArray());
    }

    static ConstrainedPointSet Constrained(List<TriangulationPoint> cloud)
    {
        switch (Dice.Roll(3))
        {
            case 0: return new ConstrainedPointSet(cloud);
            case 1: return new ConstrainedPointSet(cloud, Edges(cloud, 3));
            default: return new ConstrainedPointSet(cloud, Dice.Some(0, 4, _ => Dice.Chance(20) ? 9 : Dice.Roll(cloud.Count)));
        }
    }

    static void AConstrainedSet()
    {
        Func<double> number = Place();
        List<TriangulationPoint> cloud = Cloud(number, 3, 6);
        ConstrainedPointSet own = null;
        if (!Try("new", () => own = Constrained(cloud))) return;
        told.Say(L(own), Constraints(own), own.TriangulationMode);
        ChangeSet(own, number);
        Try("constraints", () => told.Say(own.AddConstraints(Edges(cloud, 3)), own.AddConstraints(null)));
        Try("constraint", () => told.Say(own.AddConstraint(new TriangulationConstraint(Tri(number), Tri(number))), own.AddConstraint(null)));
        TriangulationConstraint found;
        told.Say(own.TryGetConstraint(TriangulationConstraint.CalculateContraintCode(cloud[0], cloud[1]), out found), E(found));
        told.Say(L(own), Constraints(own));
    }

    static string C(Contour own)
    {
        var below = new List<string>();
        List<Contour>.Enumerator each = own.GetHoleEnumerator();
        while (each.MoveNext()) below.Add(C(each.Current));
        return own + " " + L(own) + " " + own.GetNumHoles() + " " + own.GetNumHoles(false) + " " + own.GetNumHoles(true) + " {" + string.Join(" ", below.ToArray()) + "}";
    }

    static void AddHoles(ConstrainedPointSet own, Func<double> number)
    {
        for (int i = Dice.Roll(4); i > 0; i--)
        {
            Point2D[] shape = Dice.Chance(3) ? Star(5.0, 4.0, 3.0, 3, 6) : Shape(number);
            List<TriangulationPoint> points = shape.Select(at => new TriangulationPoint(at.X, at.Y)).ToList();
            Try("hole", () => told.Say(own.AddHole(points, "hole " + i)));
        }
    }

    static void Holes(ConstrainedPointSet own)
    {
        for (int i = 0; own.GetHole(i) != null; i++) told.Say(C(own.GetHole(i)));
        List<Contour> holes;
        told.Say(own.GetNumHoles(), own.GetActualHoles(out holes), string.Join(" ", holes.Select(hole => hole.Name).ToArray()), own.GetHole(-1) == null);
    }

    /// Poly2Tri fills its stack with these points and edges.
    const int GoesRoundForEver = 56;

    static void TriangulatedConstrainedSet(int step)
    {
        Func<double> number = Place();
        List<TriangulationPoint> cloud = Cloud(number, 3, 9);
        ConstrainedPointSet own = null;
        if (!Try("new", () => own = Constrained(cloud))) return;
        AddHoles(own, number);
        Holes(own);
        if (step == GoesRoundForEver)
        {
            told.Say("constrained", "goes round for ever");
            return;
        }
        Triangulate("constrained", () => P2T.Triangulate(own), own);
        told.Say(L(own), Constraints(own));
        Holes(own);
    }

    static void AContour()
    {
        Func<double> number = Place();
        Seed();
        ITriangulatable parent = new PointSet(Cloud(number, 3, 3)) { FileName = "parent", Precision = 3.0, DisplayFlipX = Dice.Chance(), DisplayRotate = 0.5f };
        Contour own = Dice.Chance() ? new Contour(parent) : new Contour(parent, Cloud(number, 0, 6), Order());
        own.Name = "contour";
        told.Say(C(own));
        for (int i = 0; i < 4; i++)
        {
            int at = Dice.Roll(own.Count + 1), what = Dice.Roll(9);
            Try("change " + what, () =>
            {
                switch (what)
                {
                    case 0: own.Add(Tri(number)); break;
                    case 1: own.Add(Anywhere()); break;
                    case 2: own.Insert(at, Tri(number)); break;
                    case 3: own.Insert(at, Anywhere()); break;
                    case 4: told.Say(own.Remove(own.Count > 0 ? own[0] : Tri(number))); break;
                    case 5: own[at] = Tri(number); break;
                    case 6: own.AddRange(Cloud(number, 0, 3), Order()); break;
                    case 7: own.AddRange(Ring(number, 0, 3).ToList().GetEnumerator(), Order()); break;
                    default: own.AddRange(new Point2DList(Ring(number, 0, 3).ToList())); break;
                }
            });
            told.Say(L(own));
        }
        TriangulationPoint point = Tri(number);
        told.Say(own.IndexOf(point), own.Contains(point), own.IsPointInsideContour(point), N(own.MinX), N(own.MaxX), N(own.MinY), N(own.MaxY), R(own.Bounds));
        var copy = new TriangulationPoint[4];
        own.CopyTo(copy, Dice.Roll(4));
        told.Say(All(copy));
        Walk(((IEnumerable<TriangulationPoint>)own).GetEnumerator());
        own.FileName = "other";
        own.DisplayFlipX = own.DisplayFlipY = true;
        own.DisplayRotate = 1f;
        own.Precision = 1.0;
        told.Say(own.TriangulationMode, own.FileName, own.DisplayFlipX, own.DisplayFlipY, own.DisplayRotate, N(own.Precision));
        if (own.Count < 3 || own.GetArea() > 1.0) told.Say(P(own.FindPointInContour()));
        Try("triangles", () => told.Say(own.Triangles));
        Try("prepare", () => own.Prepare(null));
        Try("add", () => own.AddTriangle(null));
        Try("add", () => own.AddTriangles(null));
        Try("clear", () => own.ClearTriangles());
    }

    static string Node(AdvancingFrontNode own, IList<DelaunayTriangle> all)
    {
        if (own == null) return "nothing";
        return P(own.Point) + " " + N(own.Value) + " " + own.HasNext + " " + own.HasPrev + " " + T(own.Triangle, all);
    }

    static void AContext()
    {
        Func<double> number = Place();
        TriangulationContext own = P2T.CreateContext(TriangulationAlgorithm.DTSweep);
        var sweep = (DTSweepContext)own;
        bool isWatched = Dice.Chance();
        if (isWatched) typeof(DTSweepContext).GetProperty("IsDebugEnabled").SetValue(own, true, null);
        told.Say(own.Algorithm, own.IsDebugEnabled, own.DebugContext == null, own.TriangulationMode, own.StepCount);
        ITriangulatable set = Dice.Chance() ? new ConstrainedPointSet(Cloud(number, 3, 8)) : new PointSet(Cloud(number, 2, 8));
        if (!Try("prepare", () => own.PrepareTriangulation(set))) return;
        told.Say(own.TriangulationMode, ReferenceEquals(own.Triangulatable, set), All(own.Points.Cast<Point2D>()), P(sweep.Head), P(sweep.Tail));
        Try("front", () => told.Say(sweep.LocateNode(sweep.Head)));
        Triangulate("context", () => P2T.Triangulate(own), set);
        told.Say(own.StepCount, own.Triangles.Count, N(sweep.Basin.width), sweep.Basin.leftHighest, sweep.EdgeEvent.Right, E(sweep.EdgeEvent.ConstrainedEdge));
        told.Say(Node(sweep.Basin.leftNode, set.Triangles), Node(sweep.Basin.bottomNode, set.Triangles), Node(sweep.Basin.rightNode, set.Triangles));
        DTSweepDebugContext seen = own.DTDebugContext;
        if (seen != null)
        {
            seen.ActivePoint = sweep.Head;
            told.Say(seen.IsDebugContext, T(seen.PrimaryTriangle, set.Triangles), T(seen.SecondaryTriangle, set.Triangles), P(seen.ActivePoint));
            told.Say(Node(seen.ActiveNode, set.Triangles), E(seen.ActiveConstraint));
        }
        Try("node", () => sweep.RemoveNode(null));
        Triangulate("constraints", () => Answers.Call(typeof(DTSweep), "FinalizationConstraints", sweep), set);
        own.Clear();
        told.Say(own.StepCount, own.Points.Count, own.Triangles.Count, seen == null || seen.PrimaryTriangle == null && seen.ActiveNode == null && seen.ActiveConstraint == null);
    }

    static void AFront()
    {
        Func<double> number = Place();
        double[] at = Dice.Some(3, 7, _ => number()).OrderBy(own => own).ToArray();
        TriangulationPoint[] points = at.Select(x => new TriangulationPoint(x, 1.0)).ToArray();
        AdvancingFrontNode[] nodes = points.Select(point => new AdvancingFrontNode(point)).ToArray();
        for (int i = 1; i < nodes.Length; i++)
        {
            nodes[i].Prev = nodes[i - 1];
            nodes[i - 1].Next = nodes[i];
        }
        var own = new AdvancingFront(nodes[0], nodes[nodes.Length - 1]);
        told.Say(own);
        for (int i = 0; i < 8; i++)
        {
            TriangulationPoint point = Dice.Chance(6) ? Tri(number) : Dice.Of(points);
            if (Dice.Chance()) Try("node", () => told.Say(Node(own.LocateNode(point), new DelaunayTriangle[0])));
            else Try("point", () => told.Say(Node(own.LocatePoint(point), new DelaunayTriangle[0])));
        }
        own.RemoveNode(nodes[1]);
    }
}
