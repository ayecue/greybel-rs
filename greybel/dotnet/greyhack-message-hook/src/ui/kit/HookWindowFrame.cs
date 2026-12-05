using System;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    public sealed class HookWindowFrame : MonoBehaviour, IPointerDownHandler
    {
        private const float TickSeconds = 0.2f;

        public Action Tick;

        public Text Title;

        /// <summary>The content and the buttons; inactive while the window is collapsed.</summary>
        public RectTransform Viewport;

        /// <summary>Called when the window is destroyed.</summary>
        public Action End;
        private float nextTick;
        private float endTime = float.MaxValue;

        public bool IsClosing()
        {
            return endTime < float.MaxValue;
        }

        /// <summary>Destroys the window after <paramref name="seconds"/> of unscaled time.</summary>
        public void EndAfter(float seconds)
        {
            endTime = Time.unscaledTime + seconds;
        }

        public void OnPointerDown(PointerEventData eventData)
        {
            transform.SetAsLastSibling();
        }

        private void Update()
        {
            if (Time.unscaledTime >= endTime)
            {
                HookStyle.Destroy(gameObject);
                return;
            }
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

        private void OnDestroy()
        {
            Action end = End;
            End = null;
            try
            {
                end?.Invoke();
            }
            catch (Exception error)
            {
                Logger.LogError("A Greybel window failed to end: " + error);
            }
        }
    }
}
