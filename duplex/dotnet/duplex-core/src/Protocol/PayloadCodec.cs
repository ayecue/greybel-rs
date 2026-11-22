#nullable enable
using Typecast.Binary.Read;
using Typecast.Binary.Write;

namespace Duplex;

/// <summary>
/// How a channel writes and reads its payloads. Frames are duplex's binary layout whatever the codec; a codec writes
/// into a frame and reads the body of one.
/// </summary>
public interface IPayloadCodec
{
    void EncodeMessage(Message message, BinaryWriter frames);

    Message DecodeMessage(MessageType type, BinaryReader body);
}

/// <summary>The binary payloads of the members duplex-cs generates: <c>Write</c> and <c>Read</c> of messages.</summary>
public sealed class BinaryPayloadCodec : IPayloadCodec
{
    public static readonly BinaryPayloadCodec Instance = new BinaryPayloadCodec();

    private BinaryPayloadCodec() { }

    public void EncodeMessage(Message message, BinaryWriter frames) => message.Write(frames);

    public Message DecodeMessage(MessageType type, BinaryReader body) => type.Read(body);
}
