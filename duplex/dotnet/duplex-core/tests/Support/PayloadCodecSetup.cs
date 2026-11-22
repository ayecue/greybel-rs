using Duplex.Tests.Calculator;

namespace Duplex.Tests.Support;

internal static class PayloadCodecSetup
{
    /// <summary>A calculator channel with <paramref name="codec" /> and a client connection, recording each log.</summary>
    public static Transport ConnectCalculator(IPayloadCodec codec, List<string> logTexts)
    {
        var hub = new Hub(() => 0);
        var transport = new Transport(hub, new MemoryDriver());
        _ = new CalculatorChannel(
            transport,
            new FixtureSetup.Logger(logTexts),
            new ChannelOptions { WithoutHealthCheck = true, Codec = codec }
        );
        hub.RunReady();
        transport.Receive(
            TestFrames.Encode(
                Calculation.Definition.ChannelId,
                Role.Client,
                0,
                (_, encoder) =>
                    encoder.WriteControl(
                        new Control(FrameKind.Open)
                        {
                            Core = new VersionNumber(1, 0),
                            Protocol = Calculation.Definition.Version,
                            Fingerprint = Calculation
                                .Definition.GetVersion(Calculation.Definition.Version.Minor)!
                                .Fingerprint,
                        }
                    )
            )
        );
        return transport;
    }

    /// <summary>A batch of the connected client with a log of <paramref name="text" /> that <paramref name="codec" /> wrote.</summary>
    public static byte[] EncodeLog(IPayloadCodec codec, string text) =>
        TestFrames.Encode(
            Calculation.Definition.ChannelId,
            Role.Client,
            1,
            (_, encoder) =>
                encoder.WriteMessage(
                    Log.MessageType.Id,
                    null,
                    writer => codec.EncodeMessage(new Log(text), writer)
                )
        );
}
