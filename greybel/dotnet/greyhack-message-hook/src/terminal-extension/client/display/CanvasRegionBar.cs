using System;
using TMPro;
using UnityEngine;
using UnityEngine.UI;
using Util;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class CanvasRegionBar : IDisposable
    {
        public const float Height = 16f;
        public const string ToggleName = "GreybelCanvasToggle";

        private readonly GameObject owner;
        private readonly RectTransform root;
        private readonly TextMeshProUGUI icon;
        private readonly Image dot;

        public CanvasRegionBar(Transform parent, TMP_Text textSource, Action toggle)
        {
            UI_Theme theme = OS.GetThemeFromFile();
            owner = new GameObject(
                ToggleName,
                typeof(RectTransform),
                typeof(Image),
                typeof(Button)
            );
            root = (RectTransform)owner.transform;
            root.SetParent(parent, false);
            root.localScale = Vector3.one;
            root.sizeDelta = new Vector2(0f, Height);
            var background = owner.GetComponent<Image>();
            background.color = theme.terminalBackground;
            var button = owner.GetComponent<Button>();
            button.targetGraphic = background;
            button.onClick.AddListener(() => toggle());
            Navigation navigation = button.navigation;
            navigation.mode = Navigation.Mode.None;
            button.navigation = navigation;

            var label = new GameObject("Icon", typeof(RectTransform), typeof(TextMeshProUGUI));
            var labelRoot = (RectTransform)label.transform;
            labelRoot.SetParent(root, false);
            labelRoot.anchorMin = Vector2.zero;
            labelRoot.anchorMax = Vector2.one;
            labelRoot.offsetMin = Vector2.zero;
            labelRoot.offsetMax = Vector2.zero;
            icon = label.GetComponent<TextMeshProUGUI>();
            if (textSource != null)
            {
                icon.font = textSource.font;
            }
            icon.fontSize = 12f;
            icon.alignment = TextAlignmentOptions.Center;
            icon.color = theme.terminalText;
            icon.raycastTarget = false;

            var marker = new GameObject("UpdateMarker", typeof(RectTransform), typeof(Image));
            var markerRoot = (RectTransform)marker.transform;
            markerRoot.SetParent(root, false);
            markerRoot.anchorMin = new Vector2(1f, 0.5f);
            markerRoot.anchorMax = new Vector2(1f, 0.5f);
            markerRoot.pivot = new Vector2(1f, 0.5f);
            markerRoot.anchoredPosition = new Vector2(-6f, 0f);
            markerRoot.sizeDelta = new Vector2(6f, 6f);
            dot = marker.GetComponent<Image>();
            dot.color = Color.red;
            dot.raycastTarget = false;
        }

        public void Show(RegionFrame frame, float regionHeight, bool collapsed, bool hasHiddenFrame)
        {
            if (frame.IsEmpty())
            {
                owner.SetActive(false);
                return;
            }
            owner.SetActive(true);
            root.SetAsLastSibling();
            bool isTop = frame.Dock == DockSide.Top;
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
            icon.text = isTop != collapsed ? "▴" : "▾";
            dot.gameObject.SetActive(collapsed && hasHiddenFrame);
        }

        public void Dispose()
        {
            if (owner != null)
            {
                Object.Destroy(owner);
            }
        }
    }
}
