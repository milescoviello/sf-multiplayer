using System;
using System.Linq;
using System.Reflection;
using System.Threading;
using InControl;
using UnityEngine;
using XInputDotNetPure;

/// The library's manager as the game sets it up, with controllers that change at random.
static class Devices
{
    const int Frames = 6000;
    const int FramesInARow = 60;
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

    static uint dice = 2463534242;

    static uint Next()
    {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        return dice;
    }

    static object Call(string name, params object[] arguments) =>
        typeof(InputManager).GetMethod(name, Recording.All).Invoke(null, arguments);

    static object Buffers() =>
        typeof(XInputDeviceManager).GetField("gamePadState", Recording.All).GetValue(InputManager.GetDeviceManager<XInputDeviceManager>());

    static void Set(string name, object value) => typeof(InputManager).GetProperty(name).SetValue(null, value, null);

    public static void Record(Recording recording)
    {
        const float LetsTheThreadAskOnlyOnce = 1e6f;
        Engine.SetNumber("fixedDeltaTime", LetsTheThreadAskOnlyOnce);
        Engine.SetNumber("timeScale", 1f);
        Set("EnableXInput", true);
        Call("SetupInternal");
        Thread.Sleep(200);
        Listen(recording);
        recording.Row("platform", typeof(InputManager).GetProperty("Platform", Recording.All).GetValue(null, null), Utility.GetSystemBuildNumber());
        for (int frame = 0; frame < Frames; frame++)
        {
            Change(frame);
            InputManager.InvertYAxis = frame >= 5000;
            Set("SuspendInBackground", frame >= 4000);
            if (frame == 3000)
                ReloadWithoutPads(recording);
            if (frame % 173 == 70)
                Call("OnLevelWasLoaded");
            if (frame % 211 == 100 || frame % 211 == 101)
                Call("OnApplicationFocus", frame % 211 == 101);
            if (frame % 307 == 50 || frame % 307 == 53)
                InputManager.Enabled = frame % 307 == 53;
            if (frame % 97 == 30)
                Adjust(frame % 10 / 10f);
            Call("UpdateInternal");
            Note(recording, frame);
            if (frame % FramesInARow == FramesInARow - 1)
                recording.Row(frame + 1, recording.End());
        }
    }

    static void Adjust(float value)
    {
        foreach (InputDevice device in InputManager.Devices.Where(device => device.IsKnown))
        {
            foreach (TwoAxisInputControl stick in new[] { device.LeftStick, device.RightStick })
            {
                stick.StateThreshold = stick.LowerDeadZone = value / 2f;
                stick.UpperDeadZone = 1f - value / 4f;
                stick.Sensitivity = value;
            }
            device.Controls[0].StateThreshold = value;
        }
    }

    static void Listen(Recording recording)
    {
        InputManager.OnDeviceAttached += device => recording.Add($"attached {device.Meta}\n");
        InputManager.OnDeviceDetached += device => recording.Add($"detached {device.Meta}\n");
    }

    static void ReloadWithoutPads(Recording recording)
    {
        for (int pad = 0; pad < Pads; pad++)
        {
            connected[pad] = false;
            Engine.SetPad(pad, 0, 0, 0, 0, 0);
        }
        InputManager.Reload();
        Thread.Sleep(200);
        Listen(recording);
    }

    static readonly bool[] connected = new bool[Pads];
    static readonly uint[] buttons = new uint[Pads], triggers = new uint[Pads], left = new uint[Pads], right = new uint[Pads];
    static readonly bool[] switches = new bool[256];

    static void Switch(int place, string name)
    {
        switches[place] = !switches[place];
        Engine.SetNumber(name, switches[place] ? 1f : 0f);
    }

    static void Change(int frame)
    {
        Engine.SetNumber("realtimeSinceStartup", (frame + 1) / 60f);
        if (frame % 150 == 0)
            Engine.SetText("joystickNames", string.Concat(Attached[frame / 150 % Attached.Length].Select(name => name + "\n").ToArray()));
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
        Engine.SetPad(pad, connected[pad] ? 1 : 0, (int)buttons[pad], (int)triggers[pad], (int)left[pad], (int)right[pad]);
        object buffer = ((Array)Buffers()).GetValue(pad);
        buffer.GetType().GetMethod("Enqueue").Invoke(buffer, new object[] { GamePad.GetState((PlayerIndex)pad) });
    }

    static void Note(Recording recording, int frame)
    {
        recording.Add($"{frame} {InputManager.ActiveDevice.Meta} {InputManager.CommandWasPressed}\n");
        foreach (InputDevice device in InputManager.Devices)
        {
            recording.Add($"{device.Name}|{device.Meta}|{device.SortOrder}|{device.LastChangeTick}|{device.AnyButton.Handle}|{device.AnyButtonWasPressed}|{device.AnyButtonWasReleased}|{device.AnyButtonIsPressed}|{(int)device.DeviceClass}|{(int)device.DeviceStyle}|{device.IsAttached}|{device.CommandIsPressed}|{device.CommandWasReleased}|{device.HasControl(InputControlType.Action1)}\n");
            foreach (TwoAxisInputControl stick in new[] { device.LeftStick, device.RightStick, device.DPad, device.Direction })
                recording.Add($"{Recording.Bits(stick.X)} {Recording.Bits(stick.Y)} {stick.State} {stick.LastState} {stick.HasChanged} {stick.UpdateTick} {Recording.Bits(stick.Angle)} {stick.WasPressed} {stick.WasReleased} {Recording.Bits(stick.LastValue.x)} {Recording.Bits(stick.LastValue.y)} {Recording.Bits(stick.LowerDeadZone)} {Recording.Bits(stick.UpperDeadZone)} {Recording.Bits(stick.Sensitivity)} {Recording.Bits(stick.StateThreshold)}\n");
            foreach (InputControl own in device.Controls)
                recording.Add($"{own.Handle} {(int)own.Target} {Recording.Bits(own.Value)} {Recording.Bits(own.LastValue)} {Recording.Bits(own.RawValue)} {own.WasPressed} {own.WasReleased} {own.WasRepeated} {own.HasChanged} {own.UpdateTick} {own.IsAnalog} {own.IsStandard} {Recording.Bits(own.LowerDeadZone)} {Recording.Bits(own.UpperDeadZone)} {Recording.Bits(own.Sensitivity)} {Recording.Bits(own.StateThreshold)}\n");
        }
    }
}
