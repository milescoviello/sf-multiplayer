using System;
using System.Linq;
using System.Reflection;
using System.Threading;
using InControl;
using UnityEngine;

/// The library's manager as the game sets it up, with controllers that change at random.
static class Devices
{
    const int Frames = 6000;
    const int FramesInARow = 60;

    public static object Call(string name, params object[] arguments) =>
        typeof(InputManager).GetMethod(name, Recording.All).Invoke(null, arguments);

    public static void Set(string name, object value) => typeof(InputManager).GetProperty(name).SetValue(null, value, null);

    public static void Record(Recording recording)
    {
        const float LetsTheThreadAskOnlyOnce = 1e6f;
        Engine.SetNumber("fixedDeltaTime", LetsTheThreadAskOnlyOnce);
        Engine.SetNumber("timeScale", 1f);
        Desk.Clear(2463534242);
        Set("EnableXInput", true);
        Call("SetupInternal");
        Thread.Sleep(200);
        Listen(recording);
        recording.Row("platform", typeof(InputManager).GetProperty("Platform", Recording.All).GetValue(null, null), Utility.GetSystemBuildNumber());
        for (int frame = 0; frame < Frames; frame++)
        {
            Desk.Change(frame);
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
        Desk.UnplugPads();
        InputManager.Reload();
        Thread.Sleep(200);
        Listen(recording);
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
