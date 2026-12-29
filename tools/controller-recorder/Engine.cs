using System.Runtime.CompilerServices;

static class Engine
{
    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern void SetNumber(string name, float value);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern void SetText(string name, string value);

    [MethodImpl(MethodImplOptions.InternalCall)]
    public static extern void SetPad(int index, int connected, int buttons, int triggers, int left, int right);
}
