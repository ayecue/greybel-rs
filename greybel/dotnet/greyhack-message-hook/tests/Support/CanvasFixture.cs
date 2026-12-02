using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests.Support;

internal static class CanvasFixture
{
    public static CanvasLayer Draw(params Command[] commands)
    {
        var layer = new CanvasLayer();
        foreach (Command command in commands)
        {
            layer.Apply(command);
        }
        return layer;
    }

    public static byte[] CreateImage(int width, int height, byte[] color) =>
        Enumerable.Repeat(color, width * height).SelectMany(channel => channel).ToArray();

    public static (int X, int Y)[] FindRed(
        CanvasScene scene,
        int width,
        int height,
        bool isBottomUp
    )
    {
        byte[] rgba = CreateImage(width, height, new byte[] { 0, 0, 0, 255 });
        scene.Compose(rgba, width, height, 1f, isBottomUp);
        return Enumerable
            .Range(0, width * height)
            .Where(index => rgba[index * 4] == 255)
            .Select(index => (index % width, index / width))
            .ToArray();
    }

    public static JArray Describe(CanvasScene scene)
    {
        var result = new JArray();
        foreach (CanvasPlacement canvas in scene.Placements)
        {
            result.Add(
                new JObject
                {
                    ["x"] = canvas.Area.X,
                    ["y"] = canvas.Area.Y,
                    ["width"] = canvas.Area.Width,
                    ["height"] = canvas.Area.Height,
                    ["scale"] = canvas.Scale,
                    ["pixels"] = new JArray(
                        canvas.Pixels.Select(color =>
                            $"{color.R:x2}{color.G:x2}{color.B:x2}{color.A:x2}"
                        )
                    ),
                }
            );
        }
        return result;
    }
}
