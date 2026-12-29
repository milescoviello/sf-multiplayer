using System.Collections.Generic;
using System.Linq;
using System.Threading;
using InControl;
using UnityEngine;

/// The actions of three players and of a trial set whose bindings change at random.
static class Actions
{
    const int Frames = 6000;
    const int FramesInARow = 60;
    const int FramesBetweenChanges = 7;
    const int FramesBetweenListening = 15;

    class Trial : PlayerActionSet
    {
        public readonly PlayerAction[] Own;
        public readonly PlayerOneAxisAction One;
        public readonly PlayerTwoAxisAction Two;

        public Trial()
        {
            Own = new[] { "A", "B", "C", "D" }.Select(name => CreatePlayerAction(name)).ToArray();
            One = CreateOneAxisPlayerAction(Own[0], Own[1]);
            Two = CreateTwoAxisPlayerAction(Own[0], Own[1], Own[2], Own[3]);
        }
    }

    static readonly CharacterActions[] players = new CharacterActions[3];
    static readonly List<KeyCode> ignored = new List<KeyCode> { KeyCode.LeftShift, KeyCode.RightShift, KeyCode.Tab };
    static Trial trial;

    static CharacterActions Create(int kind) =>
        kind == 0 ? CharacterActions.CreateWithControllerBindings()
        : kind == 1 ? CharacterActions.CreateWithKeyBoardMouseBindings()
        : CharacterActions.CreateWithAnyBindings();

    static int Roll(int sides) => (int)(Desk.Next() % (uint)sides);

    static KeybindingInfo AKey() => Roll(3) == 0 ? new KeybindingInfo((Mouse)(1 + Roll(15))) : new KeybindingInfo((Key)(1 + Roll(110)));

    static BindingSource ABinding()
    {
        int[] first = { 1, 100, 300, 400, 500 }, count = { 30, 11, 7, 20, 20 };
        int kind = Roll(6);
        if (kind < 2)
        {
            int group = Roll(first.Length);
            return new DeviceBindingSource((InputControlType)(first[group] + Roll(count[group])));
        }
        if (kind == 2)
        {
            Key[] keys = Enumerable.Range(0, 1 + Roll(2)).Select(_ => (Key)(1 + Roll(110))).ToArray();
            KeyCombo combo = new KeyCombo(keys);
            return new KeyBindingSource(Roll(2) == 0 ? combo : combo.AndNot((Key)(1 + Roll(12))));
        }
        if (kind == 3)
            return new MouseBindingSource((Mouse)(1 + Roll(15)));
        InputRangeType[] ranges = { InputRangeType.MinusOneToOne, InputRangeType.ZeroToOne, InputRangeType.ZeroToMinusOne };
        int start = kind == 4 ? 400 : 500;
        InputControlType control = (InputControlType)(start + Roll(20));
        return new UnknownDeviceBindingSource(new UnknownDeviceControl(control, ranges[Roll(ranges.Length)]));
    }

    static InputDevice ADevice()
    {
        int index = Roll(InputManager.Devices.Count + 1);
        return index == InputManager.Devices.Count ? null : InputManager.Devices[index];
    }

    static void Report(BindingListenOptions options, Recording recording)
    {
        options.OnBindingAdded = (own, found) => recording.Add($"bound {own.Name} {found.BindingSourceType}\n");
        options.OnBindingRejected = (own, found, reason) => recording.Add($"rejected {own.Name} {found.BindingSourceType}\n");
    }

    static void Listen(Recording recording)
    {
        int what = Roll(7);
        PlayerAction action = trial.Own[Roll(trial.Own.Length)];
        int count = action.UnfilteredBindings.Count;
        BindingSource before = count == 0 ? null : action.UnfilteredBindings[Roll(count)];
        if (what == 0)
        {
            BindingListenOptions options = new BindingListenOptions
            {
                IncludeControllers = Roll(4) != 0,
                IncludeUnknownControllers = Roll(4) != 0,
                IncludeNonStandardControls = Roll(2) == 0,
                IncludeMouseButtons = Roll(4) != 0,
                IncludeKeys = Roll(4) != 0,
                IncludeModifiersAsFirstClassKeys = Roll(2) == 0,
                MaxAllowedBindings = (uint)Roll(4),
                MaxAllowedBindingsPerType = (uint)Roll(3),
                AllowDuplicateBindingsPerSet = Roll(2) == 0,
                UnsetDuplicateBindingsOnSet = Roll(2) == 0,
                RejectRedundantBindings = Roll(2) == 0,
                OnBindingFound = (own, found) => found != new KeyBindingSource(Key.Escape),
            };
            Report(options, recording);
            if (Roll(3) == 0)
                action.ListenOptions = options;
            else
                trial.ListenOptions = options;
        }
        else if (what == 1)
            action.StopListeningForBinding();
        else if (what == 2)
            action.ListenForBindingReplacing(before);
        else if (what < 5)
            action.ListenForBinding();
        else if (what == 5)
            trial.Device = Roll(3) == 0 ? null : InputManager.Devices.FirstOrDefault(device => device.IsUnknown);
        else if (Roll(2) == 0)
        {
            saved = trial.Save();
            recording.Add($"saved {saved}\n");
        }
        else
            trial.Load(Roll(3) == 0 ? saved.Substring(0, saved.Length / 8 * 4) : saved);
    }

    static string saved = "";

    static void Change(Recording recording)
    {
        int what = Roll(13), player = Roll(players.Length);
        PlayerAction action = trial.Own[Roll(trial.Own.Length)];
        int count = action.UnfilteredBindings.Count;
        BindingSource before = count == 0 ? null : action.UnfilteredBindings[Roll(count)];
        if (what == 0)
            players[player].Device = ADevice();
        else if (what == 1)
            players[player].RebindAction((PlayerActions)Roll(8), AKey(), Roll(2) == 0);
        else if (what == 2)
            CharacterActions.SaveKeybinding((PlayerActions)Roll(8), AKey(), Roll(2) == 0);
        else if (what == 3)
            players[player].ResetKeybindingsAndClear();
        else if (what == 4)
            players[player].Enabled = Roll(4) != 0;
        else if (what == 5)
        {
            players[player].Destroy();
            players[player] = Create(player);
        }
        else if (what == 6)
            recording.Add($"added {action.AddBinding(ABinding())}\n");
        else if (what == 7)
            action.AddDefaultBinding(ABinding());
        else if (what == 8 && count > 0 && action.HasBinding(before))
            action.RemoveBinding(before);
        else if (what == 9)
            recording.Add($"inserted {action.InsertBindingAt(Roll(action.Bindings.Count + 1), ABinding())}\n");
        else if (what == 10)
        {
            BindingSource with = ABinding();
            if (count > 0 && !action.UnfilteredBindings.Contains(with))
                recording.Add($"replaced {action.ReplaceBinding(before, with)}\n");
        }
        else if (what == 11)
        {
            if (Roll(2) == 0)
                trial.Reset();
            else
                action.ClearBindings();
        }
        else if (what == 12)
        {
            trial.Two.InvertXAxis = Roll(2) == 0;
            trial.Two.InvertYAxis = Roll(2) == 0;
            trial.IncludeDevices.Clear();
            trial.ExcludeDevices.Clear();
            InputDevice device = ADevice();
            if (device != null)
                (Roll(2) == 0 ? trial.IncludeDevices : trial.ExcludeDevices).Add(device);
        }
    }

    public static void Record(Recording recording)
    {
        Desk.Clear(88675123);
        InputManager.InvertYAxis = false;
        Devices.Set("SuspendInBackground", false);
        InputManager.Reload();
        InputManager.Enabled = true;
        Thread.Sleep(200);
        for (int kind = 0; kind < players.Length; kind++)
            players[kind] = Create(kind);
        trial = new Trial();
        Report(trial.ListenOptions, recording);
        for (int frame = 0; frame < Frames; frame++)
        {
            bool isCalm = frame % 1500 >= 700 && frame % 1500 < 1200;
            if (isCalm)
                Desk.PressOne(frame);
            else
            {
                Desk.Change(frame);
                Desk.ChangeKeys();
            }
            InputManager.InvertYAxis = frame % 1000 >= 900;
            if (frame % 307 == 50 || frame % 307 == 53)
                InputManager.Enabled = frame % 307 == 53;
            if (frame % FramesBetweenChanges == 0)
                Change(recording);
            if (isCalm && frame % FramesBetweenListening == 0)
                Listen(recording);
            Devices.Call("UpdateInternal");
            Note(recording, frame);
            if (frame % FramesInARow == FramesInARow - 1)
                recording.Row(frame + 1, recording.End());
        }
    }

    static string Meta(InputDevice device) => device == InputDevice.Null ? "" : device.IsAttached ? device.Meta : "gone";

    static void Note(Recording recording, int frame)
    {
        recording.Add($"{frame} {CharacterActions.IsAnyKeybindPressed()} {CharacterActions.IsAnyKeybindPressed(ignored)} {InputManager.AnyKeyIsPressed} {string.Join(" ", trial.Own.Select(own => own.IsListeningForBinding.ToString()).ToArray())}\n");
        foreach (string pref in CharacterActions.ActionPrefs)
            recording.Add($"{CharacterActions.GetKeybindingString(pref)} {CharacterActions.GetKeybindingString(pref + "_Alt")} {CharacterActions.IsKeybindPressed(pref)}\n");
        foreach (CharacterActions own in players)
        {
            Of(recording, own);
            recording.Add($"{(int)own.InputType} {own.JumpWasPressed} {own.PunchOrFire.IsPressed} {own.PunchOrFireWithKeyBoard.WasPressed} {own.Block.IsPressed} {own.Throw.WasPressed}\n");
            foreach (TwoAxisInputControl stick in new[] { own.Movement, own.Aiming })
                OfAStick(recording, stick, ((PlayerTwoAxisAction)stick).LastInputType);
        }
        Of(recording, trial);
        OfAStick(recording, trial.Two, trial.Two.LastInputType);
        recording.Add($"{Recording.Bits(trial.One.Value)} {trial.One.WasPressed} {trial.One.UpdateTick} {(int)trial.One.LastInputType}\n");
    }

    static void OfAStick(Recording recording, TwoAxisInputControl stick, BindingSourceType last) =>
        recording.Add($"{Recording.Bits(stick.X)} {Recording.Bits(stick.Y)} {stick.State} {stick.LastState} {stick.HasChanged} {stick.UpdateTick} {(int)last}\n");

    static void Of(Recording recording, PlayerActionSet set)
    {
        recording.Add($"{(int)set.LastInputType} {set.LastInputTypeChangedTick} {(int)set.LastDeviceClass} {(int)set.LastDeviceStyle} {set.UpdateTick} {Meta(set.ActiveDevice)}\n");
        foreach (PlayerAction own in set.Actions)
        {
            recording.Add($"{own.Name} {Recording.Bits(own.Value)} {Recording.Bits(own.LastValue)} {own.WasPressed} {own.WasReleased} {own.WasRepeated} {own.HasChanged} {own.UpdateTick}");
            recording.Add($" {(int)own.LastInputType} {own.LastInputTypeChangedTick} {(int)own.LastDeviceClass} {(int)own.LastDeviceStyle} {Meta(own.ActiveDevice)} {own.UnfilteredBindings.Count}");
            foreach (BindingSource source in own.Bindings)
                recording.Add($"|{source.Name}/{source.DeviceName}");
            recording.Add("\n");
        }
    }
}
