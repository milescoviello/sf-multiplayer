using System;
using System.Linq;
using System.Reflection;
using InControl;
using UnityEngine;
using XInputDotNetPure;

/// Controllers, joysticks, keys and a mouse that change at random.
static class Desk
{
    const int Pads = 4;
    const int Joysticks = 4;

    static readonly string[][] Attached =
    {
        new[] { "Controller (XBOX 360 For Windows)", "Wireless Controller", "", "Some Pad of 2031" },
        new[] { "Wireless Controller", "SAILI Simulator --- XTR5.5+G2+FMS Controller" },
        new string[0],
        new[] { "My Webcam", "MotioninJoy Virtual Game Controller", "USB 2-axis 8-button gamepad  ", "Controller (Gamepad F310)" },
        new[] { "Generic   USB  Joystick  ", "Controller (Xbox One For Windows)", "Wireless Controller", "Wireless Controller" },
    };

    static uint dice;

    public static void Clear(uint seed)
    {
        dice = seed;
        LetGo();
        Engine.SetText("joystickNames", "");
        UnplugPads();
    }

    public static uint Next()
    {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        return dice;
    }

    static object Buffers() =>
        typeof(XInputDeviceManager).GetField("gamePadState", Recording.All).GetValue(InputManager.GetDeviceManager<XInputDeviceManager>());

    static readonly bool[] connected = new bool[Pads];
    static readonly uint[] buttons = new uint[Pads], triggers = new uint[Pads], left = new uint[Pads], right = new uint[Pads];
    static readonly bool[] switches = new bool[256];

    static void Switch(int place, string name)
    {
        switches[place] = !switches[place];
        Engine.SetNumber(name, switches[place] ? 1f : 0f);
    }

    static void Begin(int frame)
    {
        Engine.SetNumber("realtimeSinceStartup", (frame + 1) / 60f);
        if (frame % 150 == 0)
            Engine.SetText("joystickNames", string.Concat(Attached[frame / 150 % Attached.Length].Select(name => name + "\n").ToArray()));
    }

    public static void Change(int frame)
    {
        Begin(frame);
        for (int pad = 0; pad < Pads; pad++)
            ChangeAPad(pad);
        for (int joystick = 0; joystick < Joysticks; joystick++)
        {
            uint what = Next();
            if (what % 3 == 0)
            {
                int button = (int)(Next() % 20);
                Switch(joystick * 20 + button, $"joystick {joystick + 1} button {button}");
            }
            if ((what >> 8) % 2 == 0)
            {
                uint axis = Next() % 20, value = Next();
                float[] ends = { 0f, 1f, -1f };
                Engine.SetNumber($"joystick {joystick + 1} analog {axis}", value % 5 < 3 ? ends[value % 5] : ((int)((value >> 8) % 2001) - 1000) / 1000f);
            }
        }
        uint other = Next();
        if (other % 9 == 0)
            Switch(200, $"key {(int)KeyCode.Escape}");
        if ((other >> 8) % 9 == 0)
            Switch(201, $"key {(int)KeyCode.Menu}");
        if ((other >> 16) % 5 == 0)
            Engine.SetNumber("mouse x", ((int)(Next() % 201) - 100) / 50f);
    }

    public static void ChangeKeys()
    {
        for (int round = 0; round < 3; round++)
        {
            KeyCode[] codes = KeyInfo.KeyList[1 + Next() % 110].GetKeyCodes();
            KeyCode code = codes[Next() % codes.Length];
            bool pressed = Next() % 4 == 0;
            if (code != KeyCode.Escape)
                Engine.SetNumber($"key {(int)code}", pressed ? 1f : 0f);
        }
        uint what = Next();
        if (what % 3 == 0)
            Engine.SetNumber($"mouse button {Next() % 9}", Next() % 4 == 0 ? 1f : 0f);
        foreach (string axis in new[] { "mouse y", "mouse z" })
            if (Next() % 5 == 0)
                Engine.SetNumber(axis, ((int)(Next() % 201) - 100) / 50f);
    }

    static void ChangeAPad(int pad)
    {
        uint what = Next();
        if (what % 89 == 0)
            connected[pad] = !connected[pad];
        if ((what >> 8) % 4 == 0)
            buttons[pad] ^= 1u << (int)(Next() % 16);
        if ((what >> 12) % 6 == 0)
            triggers[pad] = Next() & 0xffff;
        if ((what >> 16) % 3 == 0)
            left[pad] = Next();
        if ((what >> 20) % 3 == 0)
            right[pad] = Next();
        if ((what >> 24) % 40 == 0)
            buttons[pad] = triggers[pad] = left[pad] = right[pad] = 0;
        SendAPad(pad);
    }

    static void SendAPad(int pad)
    {
        Engine.SetPad(pad, connected[pad] ? 1 : 0, (int)buttons[pad], (int)triggers[pad], (int)left[pad], (int)right[pad]);
        object buffer = ((Array)Buffers()).GetValue(pad);
        buffer.GetType().GetMethod("Enqueue").Invoke(buffer, new object[] { GamePad.GetState((PlayerIndex)pad) });
    }

    public static void LetGo()
    {
        Array.Clear(switches, 0, switches.Length);
        for (int joystick = 1; joystick <= Joysticks; joystick++)
        {
            for (int index = 0; index < 20; index++)
            {
                Engine.SetNumber($"joystick {joystick} button {index}", 0f);
                Engine.SetNumber($"joystick {joystick} analog {index}", 0f);
            }
        }
        foreach (KeyInfo info in KeyInfo.KeyList)
            foreach (KeyCode code in info.GetKeyCodes())
                Engine.SetNumber($"key {(int)code}", 0f);
        Engine.SetNumber($"key {(int)KeyCode.Menu}", 0f);
        for (int button = 0; button < 9; button++)
            Engine.SetNumber($"mouse button {button}", 0f);
        foreach (string axis in new[] { "mouse x", "mouse y", "mouse z" })
            Engine.SetNumber(axis, 0f);
        for (int pad = 0; pad < Pads; pad++)
            buttons[pad] = triggers[pad] = left[pad] = right[pad] = 0;
    }

    /// Nothing is held for long, so that a listener sees one control go down and up.
    public static void PressOne(int frame)
    {
        Begin(frame);
        if (Next() % 3 == 0)
            LetGo();
        uint what = Next() % 12, which = Next(), side = Next();
        if (what == 0)
        {
            KeyCode[] codes = KeyInfo.KeyList[1 + which % 110].GetKeyCodes();
            Engine.SetNumber($"key {(int)codes[side % codes.Length]}", 1f);
        }
        else if (what == 1)
            Engine.SetNumber($"mouse button {which % 9}", 1f);
        else if (what == 2)
            buttons[side % Pads] |= 1u << (int)(which % 16);
        else if (what == 3)
            left[side % Pads] = which;
        else if (what == 4)
            Engine.SetNumber($"joystick {1 + side % Joysticks} button {which % 20}", 1f);
        else if (what == 5)
            Engine.SetNumber($"joystick {1 + side % Joysticks} analog {which % 20}", (which >> 8) % 2 == 0 ? 1f : -1f);
        for (int pad = 0; pad < Pads; pad++)
            SendAPad(pad);
    }

    public static void UnplugPads()
    {
        for (int pad = 0; pad < Pads; pad++)
        {
            connected[pad] = false;
            Engine.SetPad(pad, 0, 0, 0, 0, 0);
        }
    }
}
