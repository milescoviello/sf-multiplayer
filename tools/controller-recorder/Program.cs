using System.Reflection;

if (args.Length != 2)
{
    Console.Error.WriteLine("usage: ControllerRecorder GAME_DATA/Managed OUT_FOLDER");
    return 1;
}
string managed = Path.GetFullPath(args[0]);
AppDomain.CurrentDomain.AssemblyResolve += (_, wanted) =>
{
    string path = Path.Combine(managed, new AssemblyName(wanted.Name).Name + ".dll");
    return File.Exists(path) ? Assembly.LoadFrom(path) : null;
};
var library = new Library(Assembly.LoadFrom(Path.Combine(managed, "Assembly-CSharp.dll")));
File.WriteAllLines(Path.Combine(args[1], "profiles.tsv"), Profiles.Record(library));
File.WriteAllLines(Path.Combine(args[1], "matching.tsv"), Matching.Record(library));
return 0;
