using System;
using System.Linq;

static class Dice
{
    static ulong state;

    public static void Begin(string script) => state = Answers.Fingerprint(script) | 1;

    static uint Next()
    {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        return (uint)(state >> 32);
    }

    public static int Roll(int sides) => (int)(Next() % (uint)sides);

    public static bool Chance(int sides = 2) => Roll(sides) == 0;

    public static T Of<T>(params T[] choices) => choices[Roll(choices.Length)];

    public static T[] Some<T>(int least, int most, Func<int, T> make) =>
        Enumerable.Range(0, least + Roll(most - least + 1)).Select(make).ToArray();
}
