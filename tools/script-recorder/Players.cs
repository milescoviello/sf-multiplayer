using System;
using System.Collections.Generic;
using System.Linq;
using InControl;
using UnityEngine;

/// `ControllerHandler`: who joins with a key or a controller and who leaves with it. And new keys for those who already play.
static class Players
{
    static readonly KeyCode[] Some =
    {
        KeyCode.W, KeyCode.LeftShift, KeyCode.Tab, KeyCode.C, KeyCode.UpArrow, KeyCode.Space, KeyCode.F, KeyCode.G,
    };

    static readonly KeyCode[] ToJoin = { KeyCode.W, KeyCode.A, KeyCode.S, KeyCode.D, KeyCode.C, KeyCode.V, KeyCode.B, KeyCode.F, KeyCode.Return };
    static readonly Key[] New = { Key.J, Key.Shift, Key.UpArrow, Key.W, Key.Space };
    static readonly InControl.Mouse[] NewOfTheMouse = { InControl.Mouse.LeftButton, InControl.Mouse.RightButton, InControl.Mouse.MiddleButton };
    static Answers told;

    public static void Record(Answers answers)
    {
        told = answers;
        Action[] undo =
        {
            Engine.Instead(typeof(Controller), new Action<Controller, bool>(SetCollision).Method),
            Engine.Instead(typeof(WinCounterUI), new Action<WinCounterUI>(RefreshWinTexts).Method),
        };
        answers.Row("ControllerHandler", 120, _ => Play());
        foreach (Action one in undo) one();
        answers.Row("KeybindingButtonHandler.SetKeybinding", 100, _ => Bind());
    }

    static void SetCollision(Controller own, bool isOn) => told.Say("collides", isOn);

    static void RefreshWinTexts(WinCounterUI own) => told.Say("refreshes the wins");

    static ControllerHandler Handler(GameObject root)
    {
        Answers.Set(typeof(ControllerHandler), "_instance", null);
        var own = (ControllerHandler)Objects.Part(root, typeof(ControllerHandler));
        GameObject prefab = Objects.New("player");
        Objects.Part(prefab, typeof(Controller));
        Objects.Part(prefab, typeof(CharacterInformation));
        Objects.Shelve(prefab);
        own.playerPrefab = prefab;
        own.colors = Enumerable.Range(0, 4).Select(at => Objects.Bare<Material>("color " + at)).ToArray();
        Objects.Send(own, "Awake");
        return own;
    }

    static void Play()
    {
        Levels.Start();
        Steam.Tell = Objects.Tell = text => { };
        PauseMenu.Keys.Clear();
        Settings.WentDown.Clear();
        GameObject root = Objects.New("GameManagement");
        var game = (GameManager)Objects.Part(root, typeof(GameManager));
        Objects.New<MultiplayerManager>("manager");
        Objects.New<WinCounterUI>("wins");
        ControllerHandler own = Handler(root);
        Objects.Send(own, "Start");
        var pads = Dice.Some(0, 3, Pad).ToList();
        InputManager.Devices = pads.AsReadOnly();
        ulong tick = 0;
        Controller.allowMouse = false;
        typeof(Controller).TypeInitializer.Invoke(null, null);
        told.Say(Controller.allowMouse);
        for (int i = 0; i < 25; i++)
        {
            tick++;
            Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", Dice.Chance(12));
            PauseMenu.Keys.Clear();
            Settings.WentDown.Clear();
            if (Dice.Chance(5)) Press(Dice.Of(Some));
            if (Dice.Chance(8)) PauseMenu.Keys.Add(-1 - Dice.Roll(3));
            if (Dice.Chance(8)) Press(Dice.Of(ToJoin));
            foreach (InputDevice pad in pads)
            {
                pad.GetControl(InputControlType.Action1).UpdateWithState(Dice.Chance(6), tick, 1f / 64f);
                pad.GetControl(InputControlType.LeftStickLeft).UpdateWithState(Dice.Chance(3), tick, 1f / 64f);
                foreach (InputControl control in pad.Controls) if (control != null) control.Commit();
            }
            Objects.Send(own, "Update");
            if (pads.Count > 0 && Dice.Chance(6)) Answers.Get<Action<InputDevice>>(typeof(InputManager), "OnDeviceDetached")(pads[Dice.Roll(pads.Count)]);
            Objects.EndTheFrame();
            Answers.Set(typeof(MatchmakingHandler), "mIsNetworkMatch", false);
            told.Say(own.players.Select(player => player.playerID + ":" + (player.PlayerActions.Device == null ? "none" : player.PlayerActions.Device.Name) + ":" + player.PlayerActions.InputType));
            told.Say(ControllerHandler.Instance.ActivePlayers.Count, game.playersAlive.Select(player => player.playerID));
        }
        Answers.Set(typeof(InputManager), "OnDeviceDetached", null);
        InputManager.Devices = new List<InputDevice>().AsReadOnly();
    }

    static void Press(KeyCode key)
    {
        Settings.WentDown.Add(key);
        PauseMenu.Keys.Add((int)key);
    }

    static InputDevice Pad(int index)
    {
        var pad = new InputDevice("pad" + index);
        pad.AddControl(InputControlType.Action1, "A");
        pad.AddControl(InputControlType.LeftStickLeft, "left");
        return pad;
    }

    static void Bind()
    {
        Levels.Start();
        Objects.Tell = text => { };
        ControllerHandler own = Handler(Objects.New("GameManagement"));
        var keys = Objects.New<KeybindingButtonHandler>("keys");
        keys.KeybindHud = Objects.New("keys");
        keys.WaitingHud = Objects.New("waiting");
        Controller[] players = Dice.Some(0, 3, at => Objects.New<Controller>("player " + at));
        foreach (Controller player in players) Answers.Set(player, "mPlayerActions", Bindings());
        own.players = players.ToList();
        for (int i = 0; i < 6; i++)
        {
            if (Dice.Chance(5)) keys.ResetBindings();
            else
            {
                keys.SetupAction(Dice.Roll(8));
                Answers.Call(keys, "SetKeybinding", Dice.Chance(3) ? new KeybindingInfo(Dice.Of(NewOfTheMouse)) : new KeybindingInfo(Dice.Of(New)), Dice.Chance());
            }
            told.Say(CharacterActions.ActionPrefs.SelectMany(pref => new[] { Settings.Preference(pref), Settings.Preference(pref + "_Alt") }));
            foreach (Controller player in players)
                if (player.PlayerActions != null)
                    foreach (PlayerAction action in player.PlayerActions.Actions) told.Say(action.Name, string.Join("|", action.Bindings.Select(binding => binding.Name).ToArray()));
        }
    }

    static CharacterActions Bindings()
    {
        switch (Dice.Roll(5))
        {
            case 0: return null;
            case 1: return CharacterActions.CreateWithControllerBindings();
            case 2: return CharacterActions.CreateWithAnyBindings();
            default: return CharacterActions.CreateWithKeyBoardMouseBindings();
        }
    }
}
