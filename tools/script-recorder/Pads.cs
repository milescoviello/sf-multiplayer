using System;
using System.Linq;
using System.Threading;
using InControl;
using UnityEngine;
using XInputDotNetPure;

/// `XInputDeviceManager`, whose own thread asks for the state of the controllers, begun and ended at random.
static class Pads
{
    static Answers told;

    public static void Record(Answers answers)
    {
        told = answers;
        answers.Row("InControl.XInputDeviceManager", 40, _ => Ask());
        Answers.Set(typeof(InputManager), "<XInputUpdateRate>k__BackingField", 0u);
        Answers.Set(typeof(InputManager), "<XInputBufferSize>k__BackingField", 0u);
    }

    static int Next() => Dice.Roll(65536) | Dice.Roll(65536) << 16;

    static void Ask()
    {
        for (int pad = 0; pad < 4; pad++) Engine.SetPad(pad, 0, 0, 0, 0, 0);
        Answers.Set(typeof(InputManager), "<XInputUpdateRate>k__BackingField", Dice.Of(0u, 60u, 400u, 1000u));
        Answers.Set(typeof(InputManager), "<XInputBufferSize>k__BackingField", (uint)Dice.Roll(4));
        var own = new XInputDeviceManager();
        int timeStep = Answers.Get<int>(own, "timeStep");
        int size = Answers.Get<int>(own, "bufferSize");
        told.Say(timeStep, size);
        for (int i = 0; i < 6; i++)
        {
            Thread before = Of(own);
            string what = Dice.Of("StartWorker", "StartWorker", "StopWorker", "Destroy", "");
            if (what != "") Answers.Call(own, what);
            if (Dice.Chance()) ((XInputDevice)Devices(own)[Dice.Roll(4)]).Vibrate(Dice.Roll(9) / 8f, Dice.Roll(9) / 8f);
            told.Say(what, Of(own) != null, Of(own) == before, before != null && before.IsAlive);
            for (int pad = 0; pad < 4; pad++)
                if (Dice.Chance()) Engine.SetPad(pad, Dice.Roll(3), Next(), Next(), Next(), Next());
            Thread.Sleep(2 * timeStep + 20);
            for (int pad = 0; pad < 4; pad++) Tell(own, pad, size);
        }
        own.Destroy();
    }

    static Thread Of(XInputDeviceManager own) => Answers.Get<Thread>(own, "thread");

    static System.Collections.Generic.List<InputDevice> Devices(XInputDeviceManager own) =>
        Answers.Get<System.Collections.Generic.List<InputDevice>>(own, "devices");

    static void Tell(XInputDeviceManager own, int pad, int size)
    {
        GamePadState state = Enumerable.Range(0, size + 1).Select(_ => (GamePadState)Answers.Call(own, "GetState", pad)).Last();
        GamePadButtons buttons = state.Buttons;
        var all = new[] { state.DPad.Up, state.DPad.Down, state.DPad.Left, state.DPad.Right, buttons.Start, buttons.Back, buttons.LeftStick, buttons.RightStick,
            buttons.LeftShoulder, buttons.RightShoulder, buttons.A, buttons.B, buttons.X, buttons.Y };
        told.Say(state.IsConnected, state.PacketNumber, string.Concat(all.Select(button => button == ButtonState.Pressed ? "1" : "0").ToArray()),
            Touching.Text(state.ThumbSticks.Left.X, state.ThumbSticks.Left.Y, state.ThumbSticks.Right.X, state.ThumbSticks.Right.Y),
            Touching.Text(state.Triggers.Left, state.Triggers.Right), Touching.Text(Engine.Motor(pad, 0), Engine.Motor(pad, 1)));
    }
}
