using UnityEngine;
using UnityEngine.EventSystems;

namespace GreyHackMessageHook
{
    /// <summary>Moves its window with the title bar.</summary>
    public sealed class HookWindowDrag : MonoBehaviour, IDragHandler
    {
        public RectTransform Window;

        public void OnDrag(PointerEventData eventData)
        {
            Canvas canvas = Window.GetComponentInParent<Canvas>();
            float scale = canvas == null ? 1f : canvas.rootCanvas.scaleFactor;
            Window.anchoredPosition += eventData.delta / scale;
        }
    }
}
