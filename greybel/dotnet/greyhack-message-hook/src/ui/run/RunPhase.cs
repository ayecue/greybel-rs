namespace GreyHackMessageHook
{
    /// <summary>What an in-game run is doing, as its monitor and the tray menu show it.</summary>
    public enum RunPhase
    {
        Run,
        InputWait,
        Pause,
        End,
        Failure,
    }
}
