using Duplex.Tests.Sensor;
using Typedef.Core.Tags;

namespace Duplex.Tests.Support;

internal static class TagSetup
{
    internal static IEnumerable<(string Name, object? Value)> ToPairs(IReadOnlyList<Tag> tags) =>
        tags.Select(tag => (tag.Name, tag.Value));
}
