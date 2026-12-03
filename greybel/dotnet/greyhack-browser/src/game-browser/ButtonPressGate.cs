#nullable disable

using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>
    /// Decides which button commands press the game's web gate. A page's scripts can't be trusted with this, so a
    /// command counts only if the game loaded the page with button listeners, as it does for company pages, names a
    /// <c>.btn.btn-primary</c> element of the HTML the plugin loaded, and arrives during a real left mouse press, once
    /// per press.
    /// </summary>
    internal sealed class ButtonPressGate
    {
        /// <summary>Seconds a press may take to reach the renderer and its command to return.</summary>
        public const double PressDuration = 0.5;

        /// <summary>
        /// Runs before the page's scripts and reports presses of <c>.btn.btn-primary</c> elements with the renderer's
        /// <c>send</c>, which only this function receives. It retains the built-in functions it uses, so page scripts
        /// that replace them later can't change which button it reports.
        /// </summary>
        public const string Bootstrap =
            @"(function (send) {
    'use strict';
    var call = Function.prototype.call;
    var uncurry = function (method) { return call.bind(method); };
    var getter = function (type, name) {
        return uncurry(Object.getOwnPropertyDescriptor(type.prototype, name).get);
    };
    var addListener = uncurry(EventTarget.prototype.addEventListener);
    var targetOf = getter(Event, 'target');
    var idOf = getter(Element, 'id');
    var closest = uncurry(Element.prototype.closest);

    addListener(window, 'mousedown', function (event) {
        if (event.isTrusted !== true)
            return;

        var button = null;

        try {
            button = closest(targetOf(event), '.btn.btn-primary');
        } catch (error) {
            return;
        }

        if (button !== null)
            send('button', idOf(button));
    }, true);
})";

        private static readonly Regex StartTag = new Regex(
            @"<[a-zA-Z][^\s/>]*([^>]*)>",
            RegexOptions.Compiled
        );
        private static readonly Regex Attribute = new Regex(
            @"([^\s=/>""']+)(?:\s*=\s*(?:""([^""]*)""|'([^']*)'|([^\s>]+)))?",
            RegexOptions.Compiled
        );

        private readonly HashSet<string> ids = new HashSet<string>();
        private double? pressTime;

        /// <summary>The ids of the page's <c>.btn.btn-primary</c> elements, if the game loaded it with listeners.</summary>
        public IReadOnlyCollection<string> Ids => ids;

        public void Load(string html, bool hasListeners)
        {
            ids.Clear();
            pressTime = null;

            if (hasListeners)
                ids.UnionWith(FindButtonIds(html));
        }

        /// <summary>The player pressed the left mouse button on the page at <paramref name="time"/> seconds.</summary>
        public void RecordPress(double time) => pressTime = time;

        public bool Accept(string id, bool isTrustedInput, double time)
        {
            bool isPressed = pressTime.HasValue && time - pressTime.Value <= PressDuration;

            if (!isTrustedInput || !isPressed || !ids.Contains(id))
                return false;

            pressTime = null;
            return true;
        }

        public static IEnumerable<string> FindButtonIds(string html)
        {
            foreach (Match tag in StartTag.Matches(html))
            {
                string id = null;
                string classes = null;

                foreach (Match attribute in Attribute.Matches(tag.Groups[1].Value))
                {
                    string name = attribute.Groups[1].Value.ToLowerInvariant();
                    string value =
                        attribute.Groups[2].Success ? attribute.Groups[2].Value
                        : attribute.Groups[3].Success ? attribute.Groups[3].Value
                        : attribute.Groups[4].Value;

                    // HTML takes an attribute's first occurrence.
                    if (name == "id" && id == null)
                        id = value;
                    else if (name == "class" && classes == null)
                        classes = value;
                }

                if (classes != null && HasButtonClasses(classes) && !string.IsNullOrEmpty(id))
                    yield return id;
            }
        }

        private static bool HasButtonClasses(string classes)
        {
            bool isButton = false;
            bool isPrimary = false;

            foreach (string name in classes.Split(new[] { ' ', '\t', '\n', '\r', '\f' }))
            {
                isButton |= name == "btn";
                isPrimary |= name == "btn-primary";
            }

            return isButton && isPrimary;
        }
    }
}
