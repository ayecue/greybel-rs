using System;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The bar that collapses and expands the region, as the simulator's terminal draws it: a full-width band
    /// with a chevron pointing toward the region's collapse, and a red marker while a collapsed region has a new
    /// frame. The band is the terminal's background tinted toward its text color, so it stands out in every theme.
    /// </summary>
    public sealed class RegionBar : IDisposable
    {
        public const float Height = RegionLayout.BarHeightPixels;
        public const string ToggleName = "GreybelRegionToggle";

        /// <summary>The window's theme otherwise gives every button under it the game's button sprite and colors.</summary>
        private const string IgnoreThemeTag = "IgnoreTheme";
        private const float BandTint = 0.18f;
        private const float HighlightTint = 0.32f;
        private const float ChevronWidth = 10f;
        private const float ChevronHeight = 5f;
        private const float ChevronStroke = 1.5f;
        private const float MarkerSize = 6f;
        private static readonly Vector2 MarkerPosition = new Vector2(-6f, -5f);

        private readonly GameObject owner;
        private readonly RectTransform root;
        private readonly RectTransform chevron;
        private readonly Image dot;

        public RegionBar(Transform parent, Action toggle)
        {
            root = HookStyle.CreateRect(parent, ToggleName, typeof(Image), typeof(Button));
            owner = root.gameObject;
            owner.tag = IgnoreThemeTag;
            root.sizeDelta = new Vector2(0f, Height);
            var background = owner.GetComponent<Image>();
            background.color = Color.white;
            var button = owner.GetComponent<Button>();
            button.targetGraphic = background;
            button.onClick.AddListener(() => toggle());

            chevron = HookStyle.CreateRect(root, "Chevron");
            chevron.sizeDelta = new Vector2(ChevronWidth, ChevronHeight);
            Image left = CreateArm(chevron, "Left", -1f);
            Image right = CreateArm(chevron, "Right", 1f);

            dot = HookStyle.CreateImage(
                root,
                "UpdateMarker",
                HookStyle.FindSprite(HookStyle.MarkerSprite)
            );
            var markerRoot = dot.rectTransform;
            markerRoot.anchorMin = Vector2.one;
            markerRoot.anchorMax = Vector2.one;
            markerRoot.pivot = Vector2.one;
            markerRoot.anchoredPosition = MarkerPosition;
            markerRoot.sizeDelta = new Vector2(MarkerSize, MarkerSize);
            dot.color = Color.red;

            ThemeBinding.Bind(
                owner,
                theme =>
                {
                    Color text = theme.terminalText;
                    HookStyle.SetColors(
                        button,
                        Tint(theme, BandTint),
                        Tint(theme, HighlightTint),
                        Tint(theme, BandTint)
                    );
                    left.color = text;
                    right.color = text;
                }
            );
        }

        public void Show(
            RegionLayout regionLayout,
            float regionHeight,
            bool collapsed,
            bool hasFrameUpdate
        )
        {
            if (regionLayout.IsEmpty())
            {
                owner.SetActive(false);
                return;
            }
            owner.SetActive(true);
            root.SetAsLastSibling();
            bool isTop = regionLayout.Dock == DockSide.Top;
            float edge = isTop ? 1f : 0f;
            root.anchorMin = new Vector2(0f, edge);
            root.anchorMax = new Vector2(1f, edge);
            root.pivot = new Vector2(0f, edge);
            root.anchoredPosition = new Vector2(
                0f,
                collapsed ? 0f
                    : isTop ? -regionHeight
                    : regionHeight
            );
            chevron.localScale = new Vector3(1f, isTop != collapsed ? 1f : -1f, 1f);
            dot.gameObject.SetActive(collapsed && hasFrameUpdate);
        }

        public void Dispose()
        {
            if (owner != null)
            {
                Object.Destroy(owner);
            }
        }

        /// <summary>An opaque band: a transparent terminal background still gets a visible bar.</summary>
        private static Color Tint(UI_Theme theme, float amount)
        {
            Color background = theme.terminalBackground;
            Color text = theme.terminalText;
            Color color = Color.Lerp(background, text, amount);
            color.a = 1f;
            return color;
        }

        /// <summary>One stroke of an upward chevron, from a bottom corner to the apex; -1 is the left one.</summary>
        private static Image CreateArm(RectTransform chevron, string name, float side)
        {
            Image arm = HookStyle.CreateImage(chevron, name, null);
            RectTransform rect = arm.rectTransform;
            float halfWidth = ChevronWidth / 2f;
            float length = Mathf.Sqrt(halfWidth * halfWidth + ChevronHeight * ChevronHeight);
            rect.anchoredPosition = new Vector2(side * halfWidth / 2f, 0f);
            rect.sizeDelta = new Vector2(length + ChevronStroke / 2f, ChevronStroke);
            float angle = Mathf.Atan2(ChevronHeight, halfWidth) * Mathf.Rad2Deg;
            rect.localRotation = Quaternion.Euler(0f, 0f, -side * angle);
            return arm;
        }
    }
}
