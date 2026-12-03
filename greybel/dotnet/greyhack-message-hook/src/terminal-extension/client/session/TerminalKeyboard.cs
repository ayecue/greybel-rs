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

        /// <summary>The keys down in press order, by Unity key code.</summary>
        private readonly List<DownKey> downKeys = new List<DownKey>();

        /// <summary>The key code of the latest key-down, which a following character event belongs to.</summary>
        private int keyDownCode;

        /// <summary>The key of the runtime's input that is down.</summary>
        private ushort? inputKey;

        public TerminalKeyboard(SnapshotRecorder recorder)
        {
            this.recorder = recorder;
        }

        /// <summary>
        /// A key-down event: <paramref name="keyCode"/> is its Unity key code, 0 for the character event that follows a
        /// key's key-down, and <paramref name="text"/> what <c>poll_input</c> returns for it, or null. An auto-repeat
        /// is no new press.
        /// </summary>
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
            if (keyCode == 0 || key == null || FindDownKey(keyCode) >= 0)
            {
                return;
            }
            downKeys.Add(new DownKey(keyCode, key.Value));
            recorder.RecordPress(key.Value, time);
        }

        public void ReadKeyUp(int keyCode)
        {
            int index = FindDownKey(keyCode);
            if (index < 0)
            {
                return;
            }
            ushort key = downKeys[index].Key;
            downKeys.RemoveAt(index);
            if (!IsKeyDown(key) && inputKey != key)
            {
                recorder.RecordRelease(key);
            }
        }

        /// <summary>The terminal lost focus, so it gets no key-up events.</summary>
        public void ReleaseKeys()
        {
            downKeys.Clear();
            inputKey = null;
            recorder.ClearKeyDown();
        }

        /// <summary>A key the runtime sends as input: its text while it is down, "" when it goes up.</summary>
        public void ReadInputKey(string text, uint time)
        {
            ushort? key = text.Length == 0 ? null : TerminalKey.Parse(text);
            if (key == inputKey)
            {
                return;
            }
            if (inputKey.HasValue && !IsKeyDown(inputKey.Value))
            {
                recorder.RecordRelease(inputKey.Value);
            }
            inputKey = key;
            if (key.HasValue)
            {
                recorder.RecordPress(key.Value, time);
            }
        }

        private int FindDownKey(int keyCode)
        {
            for (int index = 0; index < downKeys.Count; index++)
            {
                if (downKeys[index].KeyCode == keyCode)
                {
                    return index;
                }
            }
            return -1;
        }

        private bool IsKeyDown(ushort key)
        {
            foreach (DownKey downKey in downKeys)
            {
                if (downKey.Key == key)
                {
                    return true;
                }
            }
            return false;
        }

        private readonly struct DownKey
        {
            /// <summary>Unity's <c>KeyCode</c>, which the key-up event carries.</summary>
            public readonly int KeyCode;

            /// <summary>The key as a snapshot's key code.</summary>
            public readonly ushort Key;

            public DownKey(int keyCode, ushort key)
            {
                KeyCode = keyCode;
                Key = key;
            }
        }
    }
}
