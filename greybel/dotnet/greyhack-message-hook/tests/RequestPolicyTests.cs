using Duplex;
using GreyHackMessageHook.Protocol;
using Typedef.Core.Tags;

namespace GreyHackMessageHook.Tests;

public class RequestPolicyTests
{
    private static readonly CreateContextRpc Context = new CreateContextRpc(
        "context-1",
        "/main.src",
        "/",
        "main",
        [],
        [],
        [],
        false,
        false,
        []
    );

    [Fact]
    public void ShouldClassifyEveryGreybelRequest()
    {
        var requests = GreyHack
            .Definition.Messages.SelectMany(messages => messages)
            .Where(message =>
                message.Sender == ReadFileRpc.MessageType.Sender
                && Tag.Find(message.Tags, Converter.PluginMessageIdTag) != null
            )
            .Select(message => message.Name);
        var classified = RequestPolicy.GetClassifiedRequests().Select(message => message.Name);

        Assert.Empty(requests.Except(classified));
    }

    [Fact]
    public void ShouldRefuseServerRequestsOutsideSinglePlayer()
    {
        var file = new ReadFileRpc("/root/assets/.greybel-assets");

        Assert.Null(RequestPolicy.FindRefusalReason(Context, true, GameMode.SinglePlayer));
        Assert.Equal(
            RequestPolicy.MultiplayerReason,
            RequestPolicy.FindRefusalReason(Context, true, GameMode.Multiplayer)
        );
        Assert.Equal(
            RequestPolicy.MultiplayerReason,
            RequestPolicy.FindRefusalReason(file, true, GameMode.Multiplayer)
        );
        Assert.Equal(
            RequestPolicy.NoGameReason,
            RequestPolicy.FindRefusalReason(Context, true, GameMode.None)
        );
    }

    [Fact]
    public void ShouldAllowBuildsInMultiplayerButNotWithoutAGame()
    {
        var build = new CreateBuildRpc("build-1", "/root", "/root/assets", false);

        Assert.Null(RequestPolicy.FindRefusalReason(build, true, GameMode.Multiplayer));
        Assert.Equal(
            RequestPolicy.NoGameReason,
            RequestPolicy.FindRefusalReason(build, true, GameMode.None)
        );
        Assert.Null(RequestPolicy.FindRefusalReason(new HealthCheckRpc(), true, GameMode.None));
    }

    [Fact]
    public void ShouldRefuseOnlyInternalBashCommandsInMultiplayer()
    {
        var terminal = new PrepareCommandServerRpc("/root", [], "root", 3, 0, false);
        var internalBash = new PrepareCommandServerRpc(
            "/root",
            [],
            "root",
            RequestPolicy.InternalBashPid,
            0,
            false
        );

        Assert.Null(RequestPolicy.FindRefusalReason(terminal, false, GameMode.Multiplayer));
        Assert.Equal(
            RequestPolicy.MultiplayerReason,
            RequestPolicy.FindRefusalReason(internalBash, false, GameMode.Multiplayer)
        );
    }

    [Fact]
    public void ShouldRefuseAnUnknownGreybelRequest()
    {
        Assert.Equal(
            RequestPolicy.UnknownRequestReason,
            RequestPolicy.FindRefusalReason(new InvalidAction(), true, GameMode.SinglePlayer)
        );
    }

    [Fact]
    public void ShouldNameTheRefusedRequestAndItsKey()
    {
        RefusedRequestRpc refusal = RequestPolicy.CreateRefusal(Context, "reason");

        Assert.Equal((int)CreateContextRpc.MessageType.Id, refusal.Request);
        Assert.Equal("context-1", refusal.Key);
        Assert.Equal("reason", refusal.Reason);
    }
}
