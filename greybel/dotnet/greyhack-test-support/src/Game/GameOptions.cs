using GreyHackTestSupport.Setup;

namespace GreyHackTestSupport.Game;

internal sealed record GameOptions(
    WorkFolder WorkFolder,
    BepInExMajor Major,
    int Port,
    int TestPort,
    TimeSpan Timeout,
    GameDisplay Display,
    string? Features
);
