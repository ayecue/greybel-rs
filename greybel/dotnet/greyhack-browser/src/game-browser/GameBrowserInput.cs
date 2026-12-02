using GreyHackBrowser.Native;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>Passes the pointer, wheel and keyboard input of a browser window's image to its view.</summary>
    internal class GameBrowserInput
        : MonoBehaviour,
            IPointerDownHandler,
            IPointerUpHandler,
            IPointerMoveHandler,
            IDragHandler,
            ISelectHandler,
            IDeselectHandler
    {
        /// <summary>Pixels per unit of Unity's <c>Mouse ScrollWheel</c> axis.</summary>
        private const float ScrollPixels = 400f;

        private GameBrowserView view;
        private RectTransform rectangle;
        private Camera canvasCamera;
        private bool isDragging;
        private bool isFocused;

        public void Initialize(GameBrowserView browserView)
        {
            view = browserView;
            rectangle = GetComponent<RectTransform>();

            var canvas = GetComponentInParent<Canvas>();

            canvasCamera =
                canvas == null || canvas.renderMode == RenderMode.ScreenSpaceOverlay
                    ? null
                    : canvas.worldCamera;

            var graphic = GetComponent<Graphic>();

            if (graphic != null)
                graphic.raycastTarget = true;
        }

        public void OnPointerDown(PointerEventData eventData)
        {
            if (view == null)
                return;

            view.SetFocus(true);
            isFocused = true;
            EventSystem.current.SetSelectedGameObject(gameObject);
            view.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Press,
                ToButton(eventData.button)
            );
            isDragging = true;
        }

        public void OnPointerUp(PointerEventData eventData)
        {
            if (view == null)
                return;

            view.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Release,
                ToButton(eventData.button)
            );
            isDragging = false;
        }

        public void OnPointerMove(PointerEventData eventData)
        {
            if (view == null || isDragging)
                return;

            view.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Move,
                BrowserMouseButton.None
            );
        }

        /// <summary>Selects text while the left button is down.</summary>
        public void OnDrag(PointerEventData eventData)
        {
            view?.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Move,
                BrowserMouseButton.Left
            );
        }

        public void OnSelect(BaseEventData eventData)
        {
            isFocused = true;
            view?.SetFocus(true);
        }

        public void OnDeselect(BaseEventData eventData)
        {
            isFocused = false;
            view?.SetFocus(false);
        }

        private void Update()
        {
            if (view == null || view.IsDisposed)
                return;

            float scroll = Input.GetAxis("Mouse ScrollWheel");

            if (
                !Mathf.Approximately(scroll, 0f)
                && RectTransformUtility.RectangleContainsScreenPoint(
                    rectangle,
                    Input.mousePosition,
                    canvasCamera
                )
            )
            {
                view.Scroll(0, Mathf.RoundToInt(scroll * ScrollPixels));
            }
        }

        private void OnGUI()
        {
            if (view == null || !isFocused)
                return;

            var keyEvent = Event.current;

            if (keyEvent.type != EventType.KeyDown && keyEvent.type != EventType.KeyUp)
                return;

            if (
                keyEvent.type == EventType.KeyDown
                && keyEvent.keyCode == KeyCode.C
                && (keyEvent.command || keyEvent.control)
            )
                view.CopySelection();
            else
                view.FireKey(keyEvent);

            keyEvent.Use();
        }

        private void OnDestroy()
        {
            view = null;
        }

        /// <summary>The pointer's position in page pixels from the image's top left corner.</summary>
        private Vector2 ToPagePosition(PointerEventData eventData)
        {
            RectTransformUtility.ScreenPointToLocalPointInRectangle(
                rectangle,
                eventData.position,
                eventData.pressEventCamera,
                out Vector2 localPoint
            );

            var size = rectangle.rect;

            return new Vector2(localPoint.x + size.width / 2, size.height / 2 - localPoint.y);
        }

        private static BrowserMouseButton ToButton(PointerEventData.InputButton button) =>
            button switch
            {
                PointerEventData.InputButton.Left => BrowserMouseButton.Left,
                PointerEventData.InputButton.Right => BrowserMouseButton.Right,
                PointerEventData.InputButton.Middle => BrowserMouseButton.Middle,
                _ => BrowserMouseButton.None,
            };
    }
}
