using BinaryReader = Typecast.Binary.Read.BinaryReader;
using BinaryWriter = Typecast.Binary.Write.BinaryWriter;
using DecodeException = Typecast.Binary.Errors.DecodeException;

namespace Duplex.Tests.Support;

/// <summary>Binary payloads after a marker byte, so that a test can tell which codec wrote a payload.</summary>
internal sealed class MarkerPayloadCodec : IPayloadCodec
{
    public const byte Marker = 0xa5;

    public void EncodeMessage(Message message, BinaryWriter frames)
    {
        frames.WriteByte(Marker);
        BinaryPayloadCodec.Instance.EncodeMessage(message, frames);
    }

    public Message DecodeMessage(MessageType type, BinaryReader body)
    {
        if (body.ReadByte() != Marker)
        {
            throw new DecodeException("the payload has no marker");
        }
        return BinaryPayloadCodec.Instance.DecodeMessage(type, body);
    }
}
