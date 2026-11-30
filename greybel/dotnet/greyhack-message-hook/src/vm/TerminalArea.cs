using GreyHackMessageHook.Protocol;
using TerminalPoolSystem;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.UI;
using Vector2 = UnityEngine.Vector2;

namespace GreyHackMessageHook
{
    /// <summary>
    /// The terminal's text area in UI pixels, the size the off-screen terminal mirror draws images at: computed from
    /// the Terminal prefab's layout for a new and a maximised window (<c>uDialog.AnimMaximize</c>), and measured on
    /// open terminal windows.
    /// </summary>
    public static class TerminalArea
    {
        private const string ListName = "Scroll View";
        private static readonly Vector2 MaximizedShare = new Vector2(0.99f, 0.92f);

        public static TerminalSizeReportRpc Measure()
        {
            GameObject prefab = Object.FindObjectOfType<PoolPrefabs>().GetPrefab("Terminal");
            Vector2 defaultSize = ((RectTransform)prefab.transform).sizeDelta;
            Vector2 defaultArea = MeasureList(prefab, defaultSize);
            Vector2 maximizedArea = Vector2.zero;
            uDialog_TaskBar taskBar = Object.FindObjectOfType<uDialog_TaskBar>();
            if (taskBar != null && taskBar.transform.parent is RectTransform desktop)
            {
                maximizedArea = MeasureList(prefab, Vector2.Scale(desktop.rect.size, MaximizedShare));
            }
            Vector2 openArea = Vector2.zero;
            foreach (Terminal terminal in Object.FindObjectsOfType<Terminal>())
            {
                TerminalListAdapter list = terminal.GetComponentInChildren<TerminalListAdapter>();
                if (list == null)
                {
                    continue;
                }
                Vector2 size = ((RectTransform)list.transform).rect.size;
                if (size.x * size.y > openArea.x * openArea.y)
                {
                    openArea = size;
                }
            }
            return new TerminalSizeReportRpc(
                Mathf.RoundToInt(defaultArea.x),
                Mathf.RoundToInt(defaultArea.y),
                Mathf.RoundToInt(maximizedArea.x),
                Mathf.RoundToInt(maximizedArea.y),
                Mathf.RoundToInt(openArea.x),
                Mathf.RoundToInt(openArea.y)
            );
        }

        /// <summary>
        /// Lays out a copy of the Terminal prefab at <paramref name="windowSize"/> with only Unity's UI components, so
        /// none of the game's scripts run, and returns its text list's size.
        /// </summary>
        private static Vector2 MeasureList(GameObject prefab, Vector2 windowSize)
        {
            var owner = new GameObject("TerminalArea", typeof(RectTransform), typeof(Canvas));
            owner.SetActive(false);
            owner.transform.position = new Vector3(-100000f, -100000f, -100000f);
            ((RectTransform)owner.transform).sizeDelta = windowSize * 2f;
            owner.GetComponent<Canvas>().renderMode = RenderMode.WorldSpace;
            try
            {
                GameObject window = Object.Instantiate(prefab, owner.transform, false);
                foreach (MonoBehaviour behaviour in window.GetComponentsInChildren<MonoBehaviour>(true))
                {
                    string namespaceName = behaviour.GetType().Namespace ?? "";
                    if (!namespaceName.StartsWith("UnityEngine"))
                    {
                        Object.DestroyImmediate(behaviour);
                    }
                }
                Transform list = FindList(window.transform);
                if (list == null)
                {
                    return Vector2.zero;
                }
                RectTransform root = (RectTransform)window.transform;
                root.sizeDelta = windowSize;
                window.SetActive(true);
                owner.SetActive(true);
                LayoutRebuilder.ForceRebuildLayoutImmediate(root);
                Canvas.ForceUpdateCanvases();
                LayoutRebuilder.ForceRebuildLayoutImmediate(root);
                return ((RectTransform)list).rect.size;
            }
            finally
            {
                Object.DestroyImmediate(owner);
            }
        }

        private static Transform FindList(Transform window)
        {
            foreach (Transform child in window.GetComponentsInChildren<Transform>(true))
            {
                if (child.name == ListName)
                {
                    return child;
                }
            }
            return null;
        }
    }
}
