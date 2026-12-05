using System;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    /// <summary>Brings its window to the front on a click and runs its tick.</summary>
    public sealed class HookWindowFrame : MonoBehaviour, IPointerDownHandler
    {
        private const float TickSeconds = 0.2f;

        public Action Tick;

        public Text Title;

        /// <summary>The content and the buttons; inactive while the window is collapsed.</summary>
        public RectTransform Viewport;
        private float nextTick;

        public void OnPointerDown(PointerEventData eventData)
        {
            transform.SetAsLastSibling();
        }

        private void Update()
        {
            if (Tick == null || Time.unscaledTime < nextTick)
            {
                return;
            }
            nextTick = Time.unscaledTime + TickSeconds;
            try
            {
                Tick();
            }
            catch (Exception error)
            {
                Logger.LogError("A Greybel window failed to update: " + error);
                Tick = null;
            }
        }
    }
}
