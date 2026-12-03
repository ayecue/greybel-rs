using System.Diagnostics;
using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class CanvasLayerTests
{
    [Fact]
    public void MatchSharedCanvasFixtures()
    {
        foreach (JObject fixture in ReadFixture("drawing.json"))
        {
            var layer = new CanvasLayer();
            var errors = new List<(int Index, string Message)>();
            JArray commands = (JArray)fixture["commands"]!;
            for (int index = 0; index < commands.Count; index++)
            {
                try
                {
                    layer.Apply(CommandJson.Read(commands[index]));
                }
                catch (TerminalCommandException exception)
                {
                    errors.Add((index, exception.Message));
                }
            }

            var fixtureErrors =
                fixture["errors"]
                    ?.Cast<JObject>()
                    .Select(error => (error.Value<int>("index"), error.Value<string>("message")!))
                    .ToList()
                ?? new List<(int, string)>();
            Assert.Equal(fixtureErrors, errors);
            Assert.True(
                JToken.DeepEquals(fixture["placements"], CanvasFixture.Describe(layer.GetScene())),
                $"{fixture.Value<string>("name")}: {CanvasFixture.Describe(layer.GetScene())}"
            );
        }
    }

    [Fact]
    public void MatchNaiveLineAndColumnReferenceFixtures()
    {
        foreach (
            JObject fixture in ReadFixture("drawing.json")
                .Where(fixture => fixture.Value<bool?>("naive_reference") == true)
        )
        {
            var layer = new CanvasLayer();
            var reference = new CanvasLayer();
            var imageHeights = new Dictionary<uint, uint>();
            foreach (JToken json in fixture["commands"]!)
            {
                Command command = CommandJson.Read(json);
                layer.Apply(command);
                if (command is Command.Image image)
                {
                    imageHeights[image.ImageField] = image.Height;
                }
                if (command is Command.ColumnBatch columns)
                {
                    foreach (Column column in columns.Columns)
                    {
                        foreach (
                            (int y, int sourceY) in StepReferenceColumn(
                                column,
                                imageHeights[columns.Image]
                            )
                        )
                        {
                            reference.Apply(
                                new Command.Blit(
                                    columns.Canvas,
                                    columns.Image,
                                    new Area(column.X, y, 1, 1),
                                    new Area((int)column.SourceX, sourceY, 1, 1),
                                    column.Shade
                                )
                            );
                        }
                    }
                }
                else if (command is Command.LineBatch batch)
                {
                    foreach (Line line in batch.Lines)
                    {
                        foreach ((int x, int y) in TraceReferenceLine(line))
                        {
                            reference.Apply(
                                new Command.Fill(batch.Canvas, new Area(x, y, 1, 1), line.Color)
                            );
                        }
                    }
                }
                else
                {
                    reference.Apply(command);
                }
            }
            Assert.True(
                JToken.DeepEquals(
                    CanvasFixture.Describe(layer.GetScene()),
                    CanvasFixture.Describe(reference.GetScene())
                ),
                fixture.Value<string>("name")
            );
        }
    }

    [Fact]
    public void ClipHugeLinesBeforePixelWork()
    {
        var layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xffffffff, 0xff0000ff }),
            new Command.Canvas(1, new Area(0, 0, 8, 1), 256)
        );
        var watch = Stopwatch.StartNew();

        layer.Apply(
            new Command.LineBatch(1, new Line[] { new Line(-2000000000, 0, 2000000000, 0, 1) })
        );

        Assert.True(watch.Elapsed < TimeSpan.FromSeconds(1), $"huge line took {watch.Elapsed}");
    }

    [Fact]
    public void ComposeSceneAtScale()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff, 0x00000000 }),
            new Command.Canvas(1, new Area(1, 1, 2, 1), 512),
            new Command.Frame(1, new ushort[] { 0, 1 }),
            new Command.Show(1)
        );

        Assert.Equal(
            new[] { (1, 1), (2, 1), (1, 2), (2, 2) },
            CanvasFixture.FindRed(layer.GetScene(), 6, 30, false)
        );
    }

    [Fact]
    public void BlendAlphaScene()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff000080 }),
            new Command.Canvas(1, new Area(0, 0, 1, 1), 256),
            new Command.Frame(1, new ushort[] { 0 }),
            new Command.Show(1)
        );
        byte[] rgba = CanvasFixture.CreateImage(1, 25, new byte[] { 0, 0, 255, 255 });

        layer.GetScene().Compose(rgba, 1, 25, 1f, false);

        Assert.Equal(new byte[] { 128, 0, 127, 255 }, rgba.Take(4));
    }

    [Fact]
    public void MatchSharedRegionFixtures()
    {
        foreach (JObject fixture in ReadFixture("region.json"))
        {
            var layer = new CanvasLayer();
            foreach (JToken command in fixture["commands"]!)
            {
                layer.Apply(CommandJson.Read(command));
            }
            CanvasScene scene = layer.GetScene();
            float height = fixture["window"]!.Value<float>("height");
            float regionHeight = scene.GetRegionHeight(height);
            bool isTop = scene.Dock == DockSide.Top;

            Assert.Equal(fixture.Value<string>("dock"), scene.Dock.ToString());
            Assert.Equal(fixture["region"]!.Value<float>("height"), regionHeight);
            Assert.Equal(fixture["region"]!.Value<float>("y"), isTop ? 0f : height - regionHeight);
            Assert.Equal(fixture["text_area"]!.Value<float>("y"), isTop ? regionHeight : 0f);
            Assert.Equal(fixture["text_area"]!.Value<float>("height"), height - regionHeight);
        }
    }

    [Fact]
    public void MeasureRegionBelowTheLowestCanvas()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Canvas(1, new Area(0, 0, 256, 128), 512),
            new Command.Show(1)
        );

        Assert.Equal(256f, layer.GetScene().GetRegionHeight(600f));
        Assert.Equal(76f, layer.GetScene().GetRegionHeight(100f));
        Assert.Equal(0f, CanvasScene.Empty.GetRegionHeight(600f));
    }

    [Fact]
    public void ComposeAtTheBottomEdge()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Dock(DockSide.Bottom),
            new Command.Canvas(1, new Area(0, 0, 1, 2), 256),
            new Command.Frame(1, new ushort[] { 0, 0 }),
            new Command.Show(1)
        );

        Assert.Equal(
            new[] { (0, 28), (0, 29) },
            CanvasFixture.FindRed(layer.GetScene(), 2, 30, false)
        );
        Assert.Equal(
            new[] { (0, 0), (0, 1) },
            CanvasFixture.FindRed(layer.GetScene(), 2, 30, true)
        );
    }

    [Fact]
    public void ClipPlacementsToTheRegion()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Canvas(1, new Area(0, 0, 1, 40), 256),
            new Command.Frame(1, Enumerable.Repeat((ushort)0, 40).ToArray()),
            new Command.Show(1)
        );

        Assert.Equal(6, CanvasFixture.FindRed(layer.GetScene(), 1, 30, false).Length);
    }

    [Fact]
    public void ShouldReuseTheFrontBufferOfTheShowBeforeThePreviousOne()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff, 0x00ff00ff }),
            new Command.Canvas(1, new Area(0, 0, 2, 1), 256)
        );
        var placements = new List<CanvasPlacement>();
        foreach (ushort color in new ushort[] { 0, 1, 0 })
        {
            layer.Apply(new Command.Fill(1, new Area(0, 0, 1, 1), color));
            layer.Apply(new Command.Show(1));
            placements.Add(layer.GetScene().Placements[0]);
        }

        Assert.NotSame(placements[0].Pixels, placements[1].Pixels);
        Assert.Same(placements[0].Pixels, placements[2].Pixels);
        Assert.True(
            placements[0].Version < placements[1].Version
                && placements[1].Version < placements[2].Version
        );
        Assert.Equal(new[] { Rgba.FromRgba(0xff0000ff), default }, placements[2].Pixels);
    }

    [Fact]
    public void RedrawWhenTheDockSideChanges()
    {
        CanvasLayer layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Canvas(1, new Area(0, 0, 1, 1), 256)
        );

        Assert.False(layer.Apply(new Command.Dock(DockSide.Bottom)));
        layer.Apply(new Command.Show(1));
        Assert.True(layer.Apply(new Command.Dock(DockSide.Top)));
        Assert.False(layer.Apply(new Command.Dock(DockSide.Top)));
    }

    [Fact]
    public void EnforceCanvasMemoryLimit()
    {
        var layer = CanvasFixture.Draw(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Canvas(1, new Area(0, 0, 4096, 585), 256),
            new Command.Image(1, 64, 32, new ushort[2048])
        );
        Assert.Equal((uint)CanvasLayer.MemoryLimit, layer.GetMemory());

        TerminalCommandException exception = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(new Command.Canvas(2, new Area(0, 0, 1, 1), 256))
        );

        Assert.Equal(
            "canvas and image buffers would use more than 16777216 bytes",
            exception.Message
        );
    }

    [Fact]
    public void EnforceCanvasScale()
    {
        var layer = new CanvasLayer();

        TerminalCommandException zero = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(new Command.Canvas(1, new Area(0, 0, 1, 1), 0))
        );
        TerminalCommandException large = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(new Command.Canvas(1, new Area(0, 0, 1, 1), 4097))
        );

        Assert.Equal(
            "scale 0 is outside 1 to 4096 (1/256 to 16 UI pixels per canvas pixel)",
            zero.Message
        );
        Assert.Equal(
            "scale 4097 is outside 1 to 4096 (1/256 to 16 UI pixels per canvas pixel)",
            large.Message
        );
    }

    [Fact]
    public void ReportLargePatchLength()
    {
        var layer = new CanvasLayer();
        layer.Apply(new Command.Palette(new uint[] { 0xffffffff }));

        TerminalCommandException exception = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(
                new Command.Patch(1, new Area(0, 0, 2147483647, 2147483647), new ushort[] { 0 })
            )
        );

        Assert.Equal("the command has 1 pixels; 4611686014132420609 are needed", exception.Message);
    }

    /// <summary>
    /// The canvas rows of <paramref name="column"/> and their image rows, stepped as Doom's <c>R_DrawColumn</c> does:
    /// the position starts at <c>v</c> and grows by <c>dv</c> per row, its integer part wrapped at the image height.
    /// </summary>
    private static IEnumerable<(int Y, int SourceY)> StepReferenceColumn(
        Column column,
        uint imageHeight
    )
    {
        long position = column.V;
        for (long row = 0; row < column.Height; row++)
        {
            long y = column.Top + row;
            if (y >= 0 && y < 4096)
            {
                long sourceY = (position >> 16) % imageHeight;
                yield return ((int)y, (int)(sourceY < 0 ? sourceY + imageHeight : sourceY));
            }
            position += column.Dv;
        }
    }

    private static List<(int X, int Y)> TraceReferenceLine(Line line)
    {
        var points = new List<(int X, int Y)>();
        int x = line.X0;
        int y = line.Y0;
        long dx = Math.Abs((long)line.X1 - line.X0);
        long dy = Math.Abs((long)line.Y1 - line.Y0);
        int stepX =
            line.X0 < line.X1 ? 1
            : line.X0 > line.X1 ? -1
            : 0;
        int stepY =
            line.Y0 < line.Y1 ? 1
            : line.Y0 > line.Y1 ? -1
            : 0;
        if (dx >= dy)
        {
            long error = dx / 2;
            while (true)
            {
                points.Add((x, y));
                if (x == line.X1)
                {
                    break;
                }
                x += stepX;
                error -= dy;
                if (error < 0)
                {
                    y += stepY;
                    error += dx;
                }
            }
        }
        else
        {
            long error = dy / 2;
            while (true)
            {
                points.Add((x, y));
                if (y == line.Y1)
                {
                    break;
                }
                y += stepY;
                error -= dx;
                if (error < 0)
                {
                    x += stepX;
                    error += dy;
                }
            }
        }
        return points;
    }

    private static IEnumerable<JObject> ReadFixture(string name)
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", name);
        return JArray.Parse(File.ReadAllText(path)).Cast<JObject>();
    }
}
