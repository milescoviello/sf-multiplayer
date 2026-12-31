using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// The field of the chat, `TMP_InputField`, while keys go down in it. A label stands in that is laid out at the end of a
/// frame, one letter after the other in one line.
static partial class Chat
{
    struct Press
    {
        public KeyCode Key;
        public char Letter;
        public EventModifiers With;
    }

    static readonly KeyCode[] Keys =
    {
        KeyCode.Backspace, KeyCode.Delete, KeyCode.Home, KeyCode.End, KeyCode.A, KeyCode.C, KeyCode.V, KeyCode.X, KeyCode.LeftArrow,
        KeyCode.RightArrow, KeyCode.UpArrow, KeyCode.DownArrow, KeyCode.PageUp, KeyCode.PageDown, KeyCode.Return, KeyCode.Escape,
    };
    static readonly EventModifiers[] Held =
    {
        EventModifiers.None, EventModifiers.None, EventModifiers.Shift, EventModifiers.Control, EventModifiers.Control | EventModifiers.Shift,
    };
    static readonly Queue<Press> Presses = new Queue<Press>();
    static Press now;
    const float WidthOfALetter = 9.3f;
    static string clipboard = "";

    delegate byte Pop(IntPtr into);
    delegate int AskNumber(IntPtr own);
    delegate char AskLetter(IntPtr own);
    delegate IntPtr AskText();
    delegate void GiveText(IntPtr text);
    delegate int Platform();

    static void BeginToType()
    {
        Engine.On("Event::PopEvent", new Pop(into => { if (Presses.Count == 0) return 0; now = Presses.Dequeue(); return 1; }));
        Engine.On("Event::get_rawType", new AskNumber(own => (int)EventType.KeyDown));
        Engine.On("Event::get_type", new AskNumber(own => (int)EventType.KeyDown));
        Engine.On("Event::get_keyCode", new AskNumber(own => (int)now.Key));
        Engine.On("Event::get_modifiers", new AskNumber(own => (int)now.With));
        Engine.On("Event::get_character", new AskLetter(own => now.Letter));
        Engine.On("Application::get_platform", new Platform(() => (int)RuntimePlatform.WindowsPlayer));
        Engine.On("Input::get_compositionString", new AskText(() => Engine.Address("")));
        Engine.On("Input::set_imeCompositionMode", new Platform(() => 0));
        Engine.On("TouchScreenKeyboard::get_isSupported", new Flag(() => 0));
        Engine.On("GUIUtility::get_systemCopyBuffer", new AskText(() => Engine.Address(clipboard)));
        Engine.On("GUIUtility::set_systemCopyBuffer", new GiveText(text => clipboard = (string)Engine.At(text)));
        Engine.Instead(typeof(TMP_FontAsset), new Func<TMP_FontAsset, char, bool, bool>(HasCharacter).Method);
        Engine.On("Screen::get_height", new Platform(() => 1080));
        Engine.On("Input::INTERNAL_set_compositionCursorPos", new GiveText(place => { }));
        Engine.Instead(typeof(VertexHelper), new Action<VertexHelper, Mesh>(FillMesh).Method);
        Engine.Instead(typeof(TMP_InputField), new Action<TMP_InputField>(AssignPositioningIfNeeded).Method);
    }

    static bool HasCharacter(TMP_FontAsset own, char character, bool searchFallbacks) => character >= ' ' && character < 'z';

    static void AssignPositioningIfNeeded(TMP_InputField own) { }

    static void LayOut(TMP_InputField field, TMP_Text label, string text)
    {
        TMP_TextInfo info = label.textInfo;
        info.characterCount = text.Length;
        info.characterInfo = Enumerable.Range(0, text.Length + 1).Select(at => new TMP_CharacterInfo { index = (short)at, origin = at * WidthOfALetter - 30f, xAdvance = (at + 1) * WidthOfALetter - 30f }).ToArray();
        info.lineInfo = new[] { new TMP_LineInfo { firstCharacterIndex = 0, lastCharacterIndex = text.Length - 1 } };
        info.lineCount = 1;
    }

    static Press Pressed()
    {
        if (Dice.Chance()) return new Press { Letter = Dice.Of('a', 'b', ' ', '.', 'z', 'é') };
        KeyCode key = Dice.Of(Keys);
        return new Press { Key = key, With = Dice.Of(Held), Letter = key >= KeyCode.A && key <= KeyCode.Z ? (char)key : '\0' };
    }

    static void Type()
    {
        Levels.Start();
        Objects.SelectablesAreAlive = true;
        Presses.Clear();
        clipboard = Dice.Of("", "ab c", "one\ntwo");
        EventSystem.current = Objects.New<EventSystem>("events");
        TMP_InputField field = Objects.New<TMP_InputField>("field");
        var label = Objects.New<TextMeshProUGUI>("label");
        Answers.Set(label, "m_fontAsset", Objects.Bare<TMP_FontAsset>("font"));
        Answers.Set(label, "m_rectTransform", label.gameObject.transform);
        Answers.Set(label, "m_text", "");
        Answers.Set(label, "m_margin", new Vector4(2f, 0f, 3f, 0f));
        GameObject area = Objects.New("area");
        Objects.Put(area, Vector3.zero, new Vector2(64f, 20f));
        Answers.Set(field, "m_TextViewport", area.transform);
        Answers.Set(label, "m_textInfo", new TMP_TextInfo());
        Answers.Set(field, "m_TextComponent", label);
        Answers.Set(field, "m_RichText", false);
        Answers.Set(field, "m_isRichTextEditingAllowed", false);
        Answers.Set(field, "m_OnFocusSelectAll", false);
        LayOut(field, label, "\u200b");
        string laidOut = "";
        for (int i = 0; i < 120; i++)
        {
            Objects.BeginAFrame(1 / 64f, Dice.Of(1, 4, 16) / 64f);
            foreach (Press press in Dice.Some(0, 2, _ => Pressed())) Presses.Enqueue(press);
            GameObject selected = EventSystem.current.currentSelectedGameObject;
            if (selected == field.gameObject) told.Try("typing", () => field.OnUpdateSelected(new BaseEventData(EventSystem.current)));
            Presses.Clear();
            switch (Dice.Roll(12))
            {
                case 0:
                case 1:
                case 2: field.Select(); break;
                case 3: if (Dice.Chance(4)) EventSystem.current.SetSelectedGameObject(null); break;
                case 4: if (Dice.Chance(4)) field.text = Dice.Of("", "hi", "a b.c ab"); break;
            }
            Objects.GoOnWithTheRoutines();
            Answers.Call(field, "LateUpdate");
            if (field.text != laidOut)
            {
                laidOut = field.text;
                LayOut(field, label, laidOut + "\u200b");
                Answers.Call(field, "ON_TEXT_CHANGED", label);
            }
            DrawWhatChanged(field);
            Objects.EndAFrame();
            told.Say(field.isFocused, EventSystem.current.currentSelectedGameObject == field.gameObject, Answers.Get<bool>(field, "m_CaretVisible"), field.text);
            told.Say(Positions.Select(name => (object)Answers.Get<int>(field, name)).Concat(new object[] { label.rectTransform.anchoredPosition.x }).ToArray());
        }
        Objects.SelectablesAreAlive = false;
    }

    static readonly string[] Positions = { "m_StringPosition", "m_StringSelectPosition", "m_CaretPosition", "m_CaretSelectPosition" };

    static void DrawWhatChanged(TMP_InputField field)
    {
        object waiting = Answers.Get<object>(CanvasUpdateRegistry.instance, "m_GraphicRebuildQueue");
        bool hasChanged = (bool)Answers.Call(waiting, "Contains", field);
        Answers.Call(waiting, "Clear");
        if (hasChanged) Answers.Call(field, "OnFillVBO", new object[] { null });
    }

    static void FillMesh(VertexHelper own, Mesh mesh) { }
}
