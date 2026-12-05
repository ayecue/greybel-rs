using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Turns the terminal's key events into presses and releases of a <see cref="SnapshotRecorder"/>. Grey Hack's
    /// terminal tracks one pressed key; this tracks every key from its key-down to its key-up, by Unity key code, and
    /// the keys Greybel's runtime sends as input, as the game's poll input does: a key's text while it is down, "" when
    /// it goes up.
    /// </summary>
    public sealed class TerminalKeyboard
    {
        private readonly SnapshotRecorder recorder;

        private readonly List<ActiveKey> activeKeys = new List<ActiveKey>();

        private int keyDownCode;

        private ushort? inputKey;

        public TerminalKeyboard(SnapshotRecorder recorder)
        {
            this.recorder = recorder;
        }

        /// <summary>Key code 0 identifies the character event after a key-down. Auto-repeat does not add a press.</summary>
        public void ReadKeyDown(int keyCode, string text, uint time)
        {
            if (keyCode != 0)
            {
                keyDownCode = keyCode;
            }
            else
            {
                keyCode = keyDownCode;
            }
            ushort? key = text == null ? null : TerminalKey.Parse(text);
            if (keyCode == 0 || key == null || FindActiveKey(keyCode) >= 0)
            {
                return;
            }
            activeKeys.Add(new ActiveKey(keyCode, key.Value));
            recorder.RecordPress(key.Value, time);
        }

        public void ReadKeyUp(int keyCode)
        {
            int index = FindActiveKey(keyCode);
            if (index < 0)
            {
                return;
            }
            ushort key = activeKeys[index].Key;
            activeKeys.RemoveAt(index);
            if (!IsKeyActive(key) && inputKey != key)
            {
                recorder.RecordRelease(key);
            }
        }

        /// <summary>The terminal lost focus, so it gets no key-up events.</summary>
        public void ReleaseKeys()
        {
            activeKeys.Clear();
            inputKey = null;
            recorder.ClearActiveKeys();
        }

        public void ReadInputKey(string text, uint time)
        {
            ushort? key = text.Length == 0 ? null : TerminalKey.Parse(text);
            if (key == inputKey)
            {
                return;
            }
            if (inputKey.HasValue && !IsKeyActive(inputKey.Value))
            {
                recorder.RecordRelease(inputKey.Value);
            }
            inputKey = key;
            if (key.HasValue)
            {
                recorder.RecordPress(key.Value, time);
            }
        }

        private int FindActiveKey(int keyCode)
        {
            for (int index = 0; index < activeKeys.Count; index++)
            {
                if (activeKeys[index].KeyCode == keyCode)
                {
                    return index;
                }
            }
            return -1;
        }

        private bool IsKeyActive(ushort key)
        {
            foreach (ActiveKey activeKey in activeKeys)
            {
                if (activeKey.Key == key)
                {
                    return true;
                }
            }
            return false;
        }

        private readonly struct ActiveKey
        {
            public readonly int KeyCode;

            public readonly ushort Key;

            public ActiveKey(int keyCode, ushort key)
            {
                KeyCode = keyCode;
                Key = key;
            }
        }
    }
}
