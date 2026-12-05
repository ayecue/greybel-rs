using System;
using System.Collections.Generic;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    /// <summary>
    /// A list of entries built and colored as the game's context menu (<c>ContextualMenu</c> and its
    /// <c>OpcionContextual</c> entries), hanging below the item it opens from as the panels of the game's tray icons
    /// do. A heading is a disabled entry. A click outside it closes it.
    /// </summary>
    public sealed class HookMenu
    {
        public const string Name = "GreybelMenu";
        public const string EntryPrefix = "GreybelMenuEntry:";

        /// <summary>Wider than the game's menu, for the names and states of runs and deploys.</summary>
        private const float MaximumWidth = 420f;

        /// <summary>Between the item and the menu, as below the game's tray icons and their panels.</summary>
        private const float Gap = 6f;

        private readonly GameObject blocker;
        private readonly GameObject owner;

        public HookMenu(RectTransform item, IReadOnlyList<(string Label, Action Press)> entries)
        {
            GameSkin skin = GameSkin.Find();
            Canvas canvas = item.GetComponentInParent<Canvas>().rootCanvas;
            Transform top = canvas.transform;

            RectTransform cover = HookStyle.CreateRect(
                top,
                Name + "Cover",
                typeof(Image),
                typeof(Button)
            );
            blocker = cover.gameObject;
            HookStyle.Stretch(cover);
            var coverImage = blocker.GetComponent<Image>();
            coverImage.color = Color.clear;
            var coverButton = blocker.GetComponent<Button>();
            coverButton.transition = Selectable.Transition.None;
            coverButton.onClick.AddListener(Close);

            Image background = HookStyle.CreateImage(top, Name, skin.MenuSprite);
            background.raycastTarget = true;
            owner = background.gameObject;
            ThemeBinding.Bind(owner, theme => background.color = theme.contextualBackground);
            HookStyle.SetColumn(owner.AddComponent<VerticalLayoutGroup>(), 0f);
            owner.AddComponent<ContentSizeFitter>().verticalFit = ContentSizeFitter
                .FitMode
                .PreferredSize;
            RectTransform root = background.rectTransform;
            root.pivot = new Vector2(1f, 1f);

            float width = skin.MenuWidth;
            foreach ((string label, Action press) in entries)
            {
                TMP_Text text = CreateEntry(root, label, press, skin);
                width = Mathf.Max(
                    width,
                    text.GetPreferredValues(label).x + 2f * skin.MenuTextStart
                );
            }
            root.sizeDelta = new Vector2(Mathf.Min(width, MaximumWidth), 0f);

            var corners = new Vector3[4];
            item.GetWorldCorners(corners);
            root.position = corners[3];
            root.anchoredPosition += new Vector2(0f, -Gap);
        }

        public bool IsOpen()
        {
            return owner != null && owner.activeSelf;
        }

        public void Close()
        {
            HookStyle.Destroy(blocker);
            HookStyle.Destroy(owner);
        }

        /// <param name="press">Null for a heading.</param>
        private TMP_Text CreateEntry(RectTransform root, string label, Action press, GameSkin skin)
        {
            Image image = HookStyle.CreateImage(
                root,
                press == null ? "Heading:" + label : EntryPrefix + label,
                skin.MenuSprite
            );
            image.raycastTarget = true;
            image.color = Color.white;
            var button = image.gameObject.AddComponent<Button>();
            button.targetGraphic = image;
            button.interactable = press != null;
            if (press != null)
            {
                button.onClick.AddListener(() =>
                {
                    Close();
                    press();
                });
            }
            var layout = image.gameObject.AddComponent<LayoutElement>();
            layout.minHeight = skin.MenuEntryHeight;
            layout.preferredHeight = skin.MenuEntryHeight;

            TextMeshProUGUI text = HookStyle.CreateText(
                image.transform,
                "Text",
                skin.MenuFontSize,
                Color.white,
                TextAlignmentOptions.Left,
                skin.MenuFont
            );
            HookStyle.Stretch(text.rectTransform);
            text.margin = new Vector4(skin.MenuTextStart, 0f, skin.MenuTextStart, 0f);
            text.enableWordWrapping = false;
            text.overflowMode = TextOverflowModes.Ellipsis;
            text.text = label;
            ThemeBinding.Bind(
                image.gameObject,
                theme =>
                {
                    ColorBlock colors = button.colors;
                    colors.normalColor = Color.clear;
                    colors.highlightedColor = theme.contextualHighlight;
                    colors.selectedColor = Color.clear;
                    colors.pressedColor = theme.contextualBackground;
                    colors.disabledColor = Color.clear;
                    colors.colorMultiplier = 1f;
                    button.colors = colors;
                    Color32 color = theme.contextualText;
                    if (press == null)
                    {
                        color.a = GameSkin.MenuDisabledAlpha;
                    }
                    text.color = color;
                }
            );
            Navigation navigation = button.navigation;
            navigation.mode = Navigation.Mode.None;
            button.navigation = navigation;
            return text;
        }
    }
}
