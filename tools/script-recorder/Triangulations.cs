using System;
using System.Collections.Generic;
using System.Linq;
using Poly2Tri;

static partial class Geometry
{
    static string Bits(FixedBitArray3 own) => new string(own.Cast<bool>().Select(bit => bit ? '1' : '0').ToArray());

    static string T(DelaunayTriangle own, IList<DelaunayTriangle> all)
    {
        if (own == null) return "nothing";
        string[] neighbors = own.Neighbors.Cast<DelaunayTriangle>().Select(beside => beside == null ? "-" : all.Contains(beside) ? all.IndexOf(beside).ToString() : "?").ToArray();
        return All(own.Points) + " " + string.Join(" ", neighbors) + " " + Bits(own.EdgeIsConstrained) + " " + Bits(own.EdgeIsDelaunay) + " " + (own.IsInterior ? "in" : "out");
    }

    static void Triangles()
    {
        Func<double> number = Place();
        TriangulationPoint[] points = Dice.Some(5, 5, _ => Tri(number));
        bool isAFan = Dice.Chance();
        DelaunayTriangle[] all = Dice.Some(4, 4, at => isAFan
            ? new DelaunayTriangle(points[0], points[1 + at % 4], points[1 + (at + 1) % 4])
            : new DelaunayTriangle(Dice.Of(points), Dice.Of(points), Dice.Of(points)));
        if (Dice.Chance()) new DTSweepConstraint(Dice.Of(points), Dice.Of(points));
        for (int i = 0; i < 25; i++)
        {
            DelaunayTriangle own = Dice.Of(all), other = Dice.Of(all);
            TriangulationPoint p = Dice.Of(points), q = Dice.Of(points);
            int index = Dice.Roll(4), what = Dice.Roll(8) == 0 ? 0 : 1 + Dice.Roll(13);
            bool flag = Dice.Chance();
            Try("triangle " + what, () => ChangeTriangle(what, own, other, all, p, q, index, flag));
            told.Say(T(own, all), T(other, all), own);
            Try("index", () => told.Say(own.IndexOf(p), own.IndexCWFrom(p), own.IndexCCWFrom(p)));
            told.Say(own.Contains(p), own.EdgeIndex(p, q));
            Try("beside", () => told.Say(P(own.PointCWFrom(p)), P(own.PointCCWFrom(p)), T(own.NeighborCWFrom(p), all), T(own.NeighborCCWFrom(p), all), T(own.NeighborAcrossFrom(p), all)));
            Try("neighbor", () => told.Say(T(own.NeighborCCWFrom(p), all)));
            Try("opposite", () => told.Say(P(own.OppositePoint(other, p))));
            Try("flags", () => told.Say(own.GetConstrainedEdgeCCW(p), own.GetConstrainedEdgeCW(p), own.GetConstrainedEdgeAcross(p), own.GetDelaunayEdgeCCW(p), own.GetDelaunayEdgeCW(p), own.GetDelaunayEdgeAcross(p)));
            Try("size", () => told.Say(N(own.Area()), P(own.Centroid())));
            Try("edges", () =>
            {
                DTSweepConstraint edge;
                told.Say(own.GetEdge(index, out edge), E(edge));
                told.Say(own.GetEdgeCCW(p, out edge), E(edge));
                told.Say(own.GetEdgeCW(p, out edge), E(edge));
                told.Say(own.GetEdgeAcross(p, out edge), E(edge));
            });
        }
    }

    static void ChangeTriangle(int what, DelaunayTriangle own, DelaunayTriangle other, DelaunayTriangle[] all, TriangulationPoint p, TriangulationPoint q, int index, bool flag)
    {
        switch (what)
        {
            case 0: own.Clear(); break;
            case 1: own.ClearNeighbors(); break;
            case 2: own.ClearNeighbor(other); break;
            case 3: own.Legalize(p, q); break;
            case 4: own.MarkNeighborEdges(); break;
            case 5: own.MarkEdge(other); break;
            case 6: own.MarkEdge(all.ToList()); break;
            case 7: own.MarkConstrainedEdge(index); break;
            case 8: own.MarkConstrainedEdge(p, q); break;
            case 9: own.MarkConstrainedEdge(new DTSweepConstraint(p, q)); break;
            case 10: own.IsInterior = flag; own.EdgeIsDelaunay[index] = flag; break;
            case 11: own.SetConstrainedEdgeCCW(p, flag); own.SetConstrainedEdgeCW(q, flag); own.SetConstrainedEdgeAcross(p, !flag); break;
            case 12: own.SetDelaunayEdgeCCW(p, flag); own.SetDelaunayEdgeCW(q, flag); own.SetDelaunayEdgeAcross(p, !flag); break;
            default: own.MarkNeighbor(other); break;
        }
    }

    static void RecordPolygons()
    {
        told.Row("PolygonUtil", 400, _ => TwoPolygons());
        told.Row("SplitComplexPolygonNode", 200, _ => Nodes());
        told.Row("SplitComplexPolygon", 200, _ => Split());
        told.Row("Polygon", 200, _ => APolygon());
        told.Row("P2T.Polygon", 400, _ => TriangulatedPolygon());
        told.Row("PolygonGenerator", 30, _ => Generated());
    }

    static void TwoPolygons()
    {
        Func<double> number = Place();
        Point2D[] first = Shape(number), second = Dice.Chance(8) ? Turned(first) : Shape(number);
        var one = new Point2DList(first.ToList());
        var two = new Point2DList(second.ToList());
        told.Say(W(PolygonUtil.CalculateWindingOrder(first)), PolygonUtil.PolygonsAreSame2D(first, second), PolygonUtil.PointInPolygon2D(first, Dice.Of(second)));
        told.Say(PolygonUtil.PolygonsIntersect2D(first, one.BoundingBox, second, two.BoundingBox), new PolygonUtil().PolygonContainsPolygon(first, one.BoundingBox, second, two.BoundingBox));
        told.Say(PolygonUtil.PolygonContainsPolygon(first, one.BoundingBox, second, two.BoundingBox, false));
        List<Point2D> clipped;
        PolygonUtil.ClipPolygonToEdge2D(second[0], second[1], first, out clipped);
        told.Say(clipped == null ? "nothing" : All(clipped));
        Try("clip", () =>
        {
            PolygonUtil.ClipPolygonToPolygon(first, second, out clipped);
            told.Say(clipped == null ? "nothing" : All(clipped));
        });
        Point2DList made;
        Try("union", () => told.Say(PolygonUtil.PolygonUnion(one, two, out made), L(made)));
        Try("intersect", () => told.Say(PolygonUtil.PolygonIntersect(one, two, out made), L(made)));
        Try("subtract", () => told.Say(PolygonUtil.PolygonSubtract(one, two, out made), L(made)));
        var operations = (PolygonUtil.PolyOperation)Dice.Roll(8);
        Try("operation", () =>
        {
            Dictionary<uint, Point2DList> results;
            told.Say(PolygonUtil.PolygonOperation(operations, one, two, out results));
            foreach (uint key in new uint[] { 1, 2, 4 }) if (results.ContainsKey(key)) told.Say(key, L(results[key]));
        });
        var context = new PolygonOperationContext();
        Try("operation", () => told.Say(PolygonUtil.PolygonOperation(context)));
        context.Clear();
        Try("operation", () => told.Say(PolygonUtil.PolygonOperation(context), context.mStartingIndex, L(context.Union)));
        told.Say(context.PointInPolygonAngle(second[0], one), N(context.VectorAngle(first[0], second[0])));
    }

    static Point2D[] Shape(Func<double> number)
    {
        if (Dice.Chance(3)) return Ring(number, 2, 7);
        double[] corner = Pair(number), size = Pair(number);
        double[] far = { corner[0] + size[0] + 1.0, corner[1] + size[1] + 1.0 };
        Point2D[] points = { new Point2D(corner[0], corner[1]), new Point2D(far[0], corner[1]), new Point2D(far[0], far[1]), new Point2D(corner[0], far[1]) };
        return Dice.Chance() ? points : points.Reverse().ToArray();
    }

    static Point2D[] Turned(Point2D[] points)
    {
        int by = Dice.Roll(points.Length);
        Point2D[] turned = points.Select((_, at) => new Point2D(points[(at + by) % points.Length])).ToArray();
        return Dice.Chance() ? turned : turned.Reverse().ToArray();
    }

    static void Nodes()
    {
        Func<double> number = Place();
        SplitComplexPolygonNode[] nodes = Dice.Some(6, 6, _ => new SplitComplexPolygonNode(Tri(number)));
        for (int i = 0; i < 20; i++)
        {
            SplitComplexPolygonNode a = Dice.Of(nodes), b = Dice.Of(nodes);
            int index = Dice.Roll(4);
            switch (Dice.Roll(10))
            {
                case 0: a.RemoveConnection(b); break;
                case 1: Answers.Call(a, "RemoveConnectionByIndex", index); break;
                case 2: if (Dice.Chance(4)) a.ClearConnections(); break;
                case 3: a.Position = Tri(number); break;
                default: a.AddConnection(b); break;
            }
            told.Say(a, a.NumConnected, a == b, a != b, a.Equals((object)b), a.Equals(b), a.Equals("text"), Answers.Call(a, "IsConnectedTo", b), P(a.Position));
            Try("connection", () => told.Say(a[index]));
            Try("rightest", () => told.Say(a.GetRightestConnection(b)));
            Try("rightest", () => told.Say(a.GetRightestConnection(new Point2D(index - 1.0, 0.0))));
            told.Say(Answers.Call(a, "remainder", index - 7, 1 + index));
        }
        var empty = new SplitComplexPolygonNode();
        told.Say(empty == nodes[0], empty.Equals(empty), empty == null, null == empty, (SplitComplexPolygonNode)null == null);
    }

    static void Split()
    {
        Func<double> number = Place();
        var own = new Point2DList(Ring(number, 3, 8).ToList());
        double epsilon = Dice.Chance() ? own.Epsilon : 0.01;
        told.Say(L(own));
        Try("split", () => { foreach (Point2DList part in PolygonUtil.SplitComplexPolygon(own, epsilon)) told.Say(L(part)); });
    }

    static PolygonPoint Corner(Func<double> number)
    {
        double[] at = Pair(number);
        return new PolygonPoint(at[0], at[1]);
    }

    static string Links(Polygon own) => string.Join(" ", own.Points.Select(point => point is PolygonPoint corner ? P(corner.Previous) + "<" + P(corner.Next) : "none").ToArray());

    static void APolygon()
    {
        Func<double> number = Place();
        PolygonPoint[] corners = Dice.Some(2, 6, _ => Corner(number));
        Polygon own = null;
        if (!Try("new", () => own = Dice.Chance() ? new Polygon(corners) : new Polygon((IEnumerable<PolygonPoint>)corners.ToList()))) return;
        told.Say(L(own), Links(own), own.TriangulationMode, own.Triangles == null, own.Holes == null, own.FileName);
        for (int i = 0; i < 5; i++)
        {
            Try("change", () => ChangePolygon(own, corners, number));
            told.Say(L(own), Links(own));
        }
        TriangulationPoint point = Tri(number);
        told.Say(own.IndexOf(point), own.Contains(point), own.IsPointInside(point), N(own.MinX), N(own.MaxX), N(own.MinY), N(own.MaxY), R(own.Bounds));
        var copy = new TriangulationPoint[4];
        own.CopyTo(copy, Dice.Roll(4));
        told.Say(All(copy));
        Walk(((IEnumerable<TriangulationPoint>)own).GetEnumerator());
        own.FileName = "file";
        own.DisplayFlipX = Dice.Chance();
        own.DisplayFlipY = Dice.Chance();
        own.DisplayRotate = (float)number();
        own.Precision = number();
        told.Say(own.FileName, own.DisplayFlipX, own.DisplayFlipY, own.DisplayRotate, N(own.Precision));
        Try("triangle", () => own.AddTriangle(null));
        Try("triangles", () => own.AddTriangles(new DelaunayTriangle[0]));
        own.ClearTriangles();
    }

    static void ChangePolygon(Polygon own, PolygonPoint[] corners, Func<double> number)
    {
        switch (Dice.Roll(10))
        {
            case 0: own.Add(Corner(number)); break;
            case 1: own.Add(Tri(number)); break;
            case 2: own.Add((Point2D)Corner(number)); break;
            case 3: own.Add(new Point2D(1.5, 1.5)); break;
            case 4: own.Insert(Dice.Roll(own.Count + 1), Tri(number)); break;
            case 5: own.RemovePoint(Dice.Of(corners)); break;
            case 6: told.Say(own.Remove(Dice.Of(corners))); break;
            case 7: own.AddRange((IList<PolygonPoint>)Dice.Some(0, 3, _ => Corner(number)), Order()); break;
            case 8: own.AddRange((IList<TriangulationPoint>)Dice.Some(0, 3, _ => Tri(number)), Order()); break;
            default: own[Dice.Roll(own.Count + 1)] = Tri(number); break;
        }
    }

    static PolygonPoint[] Star(double x, double y, double size, int least, int most)
    {
        double[] far = Dice.Some(least, most, _ => size * (2 + Dice.Roll(6)) / 7.0);
        return far.Select((own, at) => new PolygonPoint(x + own * Math.Cos(2.0 * Math.PI * at / far.Length), y + own * Math.Sin(2.0 * Math.PI * at / far.Length))).ToArray();
    }

    static void Triangulate(string what, Action act, ITriangulatable own)
    {
        if (!Try(what, act)) return;
        told.Say(what, own.Triangles.Count);
        foreach (DelaunayTriangle triangle in own.Triangles) told.Say(T(triangle, own.Triangles));
    }

    static void TriangulatedPolygon()
    {
        Func<double> number = Place();
        Polygon own = null;
        bool isAStar = !Dice.Chance(4);
        PolygonPoint[] corners = isAStar ? Star(0.0, 0.0, 10.0, 3, 14) : Dice.Some(3, 7, _ => Corner(number));
        own = new Polygon(corners);
        if (isAStar && Dice.Chance(3)) own.AddHole(new Polygon(Star(0.1, 0.2, 2.0, 3, 6)));
        if (isAStar && Dice.Chance(3)) own.AddSteinerPoint(new TriangulationPoint(2.3, 0.4));
        if (isAStar && Dice.Chance(4)) own.AddSteinerPoints(new List<TriangulationPoint> { new TriangulationPoint(-2.2, 0.3), new TriangulationPoint(0.3, 2.1) });
        if (Dice.Chance(8)) own.ClearSteinerPoints();
        var set = new PolygonSet();
        if (Dice.Chance()) set = new PolygonSet(own);
        else set.Add(own);
        told.Say(L(own), own.Holes == null ? 0 : own.Holes.Count, set.Polygons.Count());
        Triangulate("polygon", () => { if (Dice.Chance()) P2T.Triangulate(own); else P2T.Triangulate(set); }, own);
        if (own.Triangles != null) own.ClearTriangles();
        P2T.Warmup();
    }

    static void Generated()
    {
        Seed();
        double scale = 1 + Dice.Roll(100);
        int count = Dice.Roll(300);
        Try("sweep", () => told.Say(L(PolygonGenerator.RandomCircleSweep(scale, count))));
        Try("sweep", () => told.Say(L(PolygonGenerator.RandomCircleSweep2(scale, count))));
        told.Say(All(PointGenerator.UniformDistribution(Dice.Roll(20), scale)));
        told.Say(All(PointGenerator.UniformGrid(1 + Dice.Roll(5), scale)));
    }
}
