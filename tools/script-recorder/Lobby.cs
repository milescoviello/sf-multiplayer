using System;
using Steamworks;
using UnityEngine;

/// `HostLeverHandler` with a lever that is turned, hidden and lost, and `OnlineRoom` when a match goes online.
static class Lobby
{
    static Quaternion turn;
    static bool isHost;
    static Answers told;

    delegate void AskTurn(IntPtr own, IntPtr turn);

    public static void Record(Answers answers)
    {
        told = answers;
        Engine.On("Transform::INTERNAL_get_rotation", new AskTurn((own, value) => { for (int i = 0; i < 4; i++) System.Runtime.InteropServices.Marshal.WriteInt32(value, i * 4, BitConverter.ToInt32(BitConverter.GetBytes(turn[i]), 0)); }));
        Engine.Instead(typeof(MatchmakingHandler), new Action<MatchmakingHandler, ELobbyType>(ChangeLobbyType).Method);
        Engine.Instead(typeof(MatchmakingHandler), new Func<MatchmakingHandler, bool>(get_IsHost).Method);
        answers.Row("HostLeverHandler", 60, _ => Turn());
        answers.Row("OnlineRoom.GoBack", 40, _ => GoBack());
    }

    static void ChangeLobbyType(MatchmakingHandler own, ELobbyType type) => told.Say("changes to", type);

    static bool get_IsHost(MatchmakingHandler own) => isHost;

    static void Turn()
    {
        Levels.Start();
        Objects.Tell = text => told.Say(text);
        var lobby = Objects.New<MatchmakingHandler>("lobby");
        Answers.Set(typeof(MatchmakingHandler), "_instance", lobby);
        Answers.Set(typeof(MultiplayerManager), "mMatchmakingHandler", lobby);
        isHost = Dice.Chance();
        var own = Objects.New<HostLeverHandler>("handler");
        own.lever = Objects.New("lever").transform;
        GameObject lever = own.lever.gameObject;
        turn = Quaternion.identity;
        if (Dice.Chance()) own.SetLeverActive();
        Answers.Call(own, "Start");
        for (int i = 0; i < 20; i++)
        {
            if (Dice.Chance(3)) turn = new Quaternion(Dice.Roll(9) / 8f, Dice.Roll(9) / 8f, Dice.Roll(9) / 8f, Dice.Roll(9) / 8f);
            if (Dice.Chance(8)) own.SetLeverActive();
            if (Dice.Chance(30) && lever != null) UnityEngine.Object.Destroy(lever);
            Objects.EndTheFrame();
            Answers.Call(own, "Update");
            told.Say(own.isOn, lever != null && lever.activeSelf);
            if (lever == null) break;
        }
    }

    static void GoBack()
    {
        Levels.Start();
        Objects.Tell = text => told.Say(text);
        var own = Objects.New<OnlineRoom>("room");
        GameObject[] all = Dice.Some(4, 4, at => Objects.New("object " + at));
        foreach (GameObject one in all) one.SetActive(Dice.Chance());
        own.enable = new[] { all[0], Dice.Chance(3) ? null : all[1] };
        own.disable = new[] { all[2], Dice.Chance(3) ? null : all[3] };
        own.cameraAnim = Dice.Chance(4) ? null : Objects.New<CodeStateAnimation>("camera");
        if (own.cameraAnim != null) own.cameraAnim.state1 = Dice.Chance();
        own.GoBack();
        foreach (GameObject one in all) told.Say(one, one.activeSelf);
        told.Say(own.cameraAnim == null || own.cameraAnim.state1);
    }
}
