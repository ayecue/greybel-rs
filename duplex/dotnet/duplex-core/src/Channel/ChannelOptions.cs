#nullable enable
namespace Duplex;

public sealed class ChannelOptions
{
    public const long DefaultMaxMessage = 64L * 1024 * 1024;

    public const int DefaultMaxQueue = 2048;

    public HealthCheck? HealthCheck { get; set; }

    public bool WithoutHealthCheck { get; set; }

    public int MaxQueue { get; set; } = DefaultMaxQueue;

    public long? MaxMessage { get; set; }

    public bool Unvalidated { get; set; }

    /// <summary>The codec of the payloads, binary by default; both peers must use the same one.</summary>
    public IPayloadCodec? Codec { get; set; }
}

internal sealed class ChannelSettings
{
    public ChannelSettings(ChannelOptions options, Flavour? flavour)
    {
        if (
            !options.WithoutHealthCheck
            && (flavour == null || !flavour.TurnsOffHealthCheck || options.HealthCheck != null)
        )
        {
            HealthCheck = options.HealthCheck ?? flavour?.HealthCheck ?? HealthCheck.Default;
        }
        MaxQueue = options.MaxQueue;
        MaxMessage = options.MaxMessage ?? flavour?.MaxMessage ?? ChannelOptions.DefaultMaxMessage;
        Validating = !options.Unvalidated;
        Codec = options.Codec ?? BinaryPayloadCodec.Instance;
    }

    public HealthCheck? HealthCheck { get; }

    public int MaxQueue { get; }

    public long MaxMessage { get; }

    public bool Validating { get; }

    public IPayloadCodec Codec { get; }
}
