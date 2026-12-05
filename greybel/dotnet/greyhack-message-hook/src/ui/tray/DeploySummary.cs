namespace GreyHackMessageHook
{
    /// <summary>A deploy as the tray menu lists it.</summary>
    public readonly struct DeploySummary
    {
        public DeploySummary(string sessionId, string title, string progressText)
        {
            SessionId = sessionId;
            Title = title;
            ProgressText = progressText;
        }

        public string SessionId { get; }

        public string Title { get; }

        public string ProgressText { get; }
    }
}
