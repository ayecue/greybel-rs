using System;
using UnityEngine;

namespace GreyHackMessageHook
{
    /// <summary>Colors its object from the game's theme, again whenever the player applies another theme.</summary>
    public sealed class ThemeBinding : MonoBehaviour
    {
        private Action<UI_Theme> apply;

        /// <summary>Colors <paramref name="owner"/> with the current theme at once.</summary>
        public static void Bind(GameObject owner, Action<UI_Theme> apply)
        {
            ThemeBinding binding = owner.AddComponent<ThemeBinding>();
            binding.apply = apply;
            apply(HookStyle.GetTheme());
        }

        /// <summary>Colors every bound object of Greybel's windows and menu with <paramref name="theme"/>.</summary>
        public static void ApplyAll(UI_Theme theme)
        {
            foreach (ThemeBinding binding in FindObjectsOfType<ThemeBinding>())
            {
                binding.Apply(theme);
            }
        }

        public void Apply(UI_Theme theme)
        {
            apply(theme);
        }
    }
}
