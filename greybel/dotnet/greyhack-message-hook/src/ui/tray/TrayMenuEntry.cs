namespace GreyHackMessageHook
{
    /// <summary>What a tray menu entry opens; a heading opens nothing.</summary>
    public enum TrayMenuEntryKind
    {
        About,
        Header,
        Run,
        Deploy,
    }

    public sealed class TrayMenuEntry
    {
        public TrayMenuEntry(TrayMenuEntryKind kind, string label, string id)
        {
            Kind = kind;
            Label = label;
            Id = id;
        }

        public TrayMenuEntryKind Kind { get; }

        public string Label { get; }

        /// <summary>The context id of a run, the session id of a deploy, else empty.</summary>
        public string Id { get; }
    }
}
