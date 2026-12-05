using System.Diagnostics;
using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class SceneLayerTests
{
    private static readonly Placement Identity = new Placement(0, 0, 0, 1, 1);
    private static readonly Point NoPivot = new Point(0, 0);

    [Fact]
    public void ShouldApplyTheSharedSceneFixtures()
    {
        foreach (JObject fixture in SceneFixture.ReadAll())
        {
            var layer = new SceneLayer();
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

            string name = fixture.Value<string>("name")!;
            var fixtureErrors =
                fixture["errors"]
                    ?.Cast<JObject>()
                    .Select(error => (error.Value<int>("index"), error.Value<string>("message")!))
                    .ToList()
                ?? new List<(int, string)>();
            Assert.True(
                fixtureErrors.SequenceEqual(errors),
                $"{name}: {string.Join("; ", errors)}"
            );
            foreach (string key in SceneFixture.Keys.Where(key => fixture[key] != null))
            {
                JToken actual = SceneFixture.Describe(layer, key, fixture[key]!);
                Assert.True(JToken.DeepEquals(fixture[key], actual), $"{name} {key}: {actual}");
            }
        }
    }

    [Fact]
    public void ShouldMatchNaiveLineAndColumnReferenceFixtures()
    {
        foreach (
            JObject fixture in SceneFixture
                .ReadAll()
                .Where(fixture => fixture.Value<bool?>("naive_reference") == true)
        )
        {
            var layer = new SceneLayer();
            var reference = new SceneLayer();
            var sourceHeights = new Dictionary<uint, uint>();
            foreach (JToken json in fixture["commands"]!)
            {
                Command command = CommandJson.Read(json);
                layer.Apply(command);
                if (command is Command.Image image)
                {
                    sourceHeights[image.ImageField] = image.Height;
                }
                if (command is Command.ColumnBatch columns)
                {
                    foreach (Column column in columns.Columns)
                    {
                        foreach (
                            (int y, int sourceY) in StepReferenceColumn(
                                column,
                                sourceHeights[columns.Source]
                            )
                        )
                        {
                            reference.Apply(
                                new Command.Blit(
                                    columns.Image,
                                    columns.Source,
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
                                new Command.Fill(batch.Image, new Area(x, y, 1, 1), line.Color)
                            );
                        }
                    }
                }
                else
                {
                    reference.Apply(command);
                }
            }
            foreach (uint id in sourceHeights.Keys)
            {
                Assert.Equal(reference.ResolveImage(id), layer.ResolveImage(id));
            }
        }
    }

    [Fact]
    public void ShouldComputeTheSharedRegionFixtures()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "region.json");
        foreach (JObject fixture in JArray.Parse(File.ReadAllText(path)).Cast<JObject>())
        {
            var layer = new SceneLayer();
            foreach (JToken command in fixture["commands"]!)
            {
                layer.Apply(CommandJson.Read(command));
            }
            RegionFrame frame = layer.GetRegionFrame();
            float height = fixture["window"]!.Value<float>("height");
            float regionHeight = frame.GetRegionHeight(height);
            bool isTop = frame.Dock == DockSide.Top;

            Assert.Equal(fixture.Value<string>("dock"), frame.Dock.ToString());
            Assert.Equal(fixture["region"]!.Value<float>("height"), regionHeight);
            Assert.Equal(fixture["region"]!.Value<float>("y"), isTop ? 0f : height - regionHeight);
            Assert.Equal(fixture["text_area"]!.Value<float>("y"), isTop ? regionHeight : 0f);
            Assert.Equal(fixture["text_area"]!.Value<float>("height"), height - regionHeight);
        }
    }

    [Fact]
    public void ShouldClipHugeLinesBeforePixelWork()
    {
        SceneLayer layer = SceneFixture.Apply(
            new Command.Palette(new uint[] { 0xffffffff, 0xff0000ff }),
            new Command.Image(1, 8, 1, false, NoPivot, new ushort[8])
        );
        var watch = Stopwatch.StartNew();

        layer.Apply(new Command.LineBatch(1, new[] { new Line(-2000000000, 0, 2000000000, 0, 1) }));

        Assert.True(watch.Elapsed < TimeSpan.FromSeconds(1), $"huge line took {watch.Elapsed}");
    }

    [Fact]
    public void ShouldReportARegionChangeAtShowDestroyAndADockChangeOfAShownScene()
    {
        var layer = new SceneLayer();

        Assert.False(
            layer.Apply(new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 4, 4), 1, 0))
        );
        Assert.False(layer.Apply(new Command.Dock(DockSide.Bottom)));
        Assert.True(layer.Apply(new Command.Show()));
        Assert.True(layer.Apply(new Command.Dock(DockSide.Top)));
        Assert.False(layer.Apply(new Command.Dock(DockSide.Top)));
        Assert.True(layer.Apply(new Command.DestroyScene()));
        Assert.True(layer.GetRegionFrame().IsEmpty());
    }

    [Fact]
    public void ShouldRetainTheShownFrameWhenObjectsChangeAfterwards()
    {
        SceneLayer layer = SceneFixture.Apply(
            new Command.Palette(new uint[] { 0xff0000ff, 0x00ff00ff }),
            new Command.Image(1, 1, 1, false, NoPivot, new ushort[] { 0 }),
            new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 4, 4), 1, 255),
            new Command.Sprite(1, 1, new Area(0, 0, 1, 1), true, NoPivot, Identity, 0),
            new Command.Show()
        );
        SceneFrame frame = layer.GetRegionFrame().Scene!;
        SceneObject firstObject = frame.Objects[0].Object;

        layer.Apply(new Command.Place(1, 512, 512));
        layer.Apply(new Command.Frame(1, new ushort[] { 1 }));
        layer.Apply(new Command.Show());
        SceneFrame next = layer.GetRegionFrame().Scene!;

        Assert.Equal(0, frame.Objects[0].Object.X);
        Assert.Equal(Rgba.FromRgba(0xff0000ff), frame.Images[1].Colors[0]);
        Assert.NotSame(firstObject, next.Objects[0].Object);
        Assert.Same(firstObject.Content, next.Objects[0].Object.Content);
        Assert.Equal(512, next.Objects[0].Object.X);
        Assert.True(next.Images[1].Version > frame.Images[1].Version);
    }

    [Fact]
    public void ShouldReportOnlyAShowThatMadeANewFrame()
    {
        SceneLayer layer = SceneFixture.Apply(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Image(1, 1, 1, false, NoPivot, new ushort[] { 0 }),
            new Command.Scene(SceneKind.Level, new SceneRectangle(0, 0, 4, 4), 1, 255)
        );

        Assert.True(layer.Apply(new Command.Show()));
        SceneFrame frame = layer.GetRegionFrame().Scene!;
        Assert.False(layer.Apply(new Command.Show()));
        Assert.False(layer.Apply(new Command.Dock(DockSide.Top)));
        Assert.False(layer.Apply(new Command.Show()));
        Assert.Same(frame, layer.GetRegionFrame().Scene);
        layer.Apply(new Command.LevelCamera(1, 0, 0, 0, 0, 90));
        Assert.True(layer.Apply(new Command.Show()));
        Assert.NotSame(frame, layer.GetRegionFrame().Scene);
    }

    [Fact]
    public void ShouldRefuseObjectsPastTheObjectLimit()
    {
        SceneLayer layer = CreateScene();
        for (uint id = 0; id < SceneLayer.ObjectLimit; id++)
        {
            layer.Apply(CreateSegment(id));
        }

        TerminalCommandException exception = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(CreateText(SceneLayer.ObjectLimit))
        );
        layer.Apply(CreateText(0));

        Assert.Equal("a terminal has at most 4096 objects", exception.Message);
    }

    [Fact]
    public void ShouldRefuseShapesPastTheTriangleLimit()
    {
        SceneLayer layer = CreateScene();
        for (uint id = 0; id < 2000; id++)
        {
            // A rectangle with an outline has 2 + 8 triangles.
            layer.Apply(
                new Command.Rectangle(
                    id,
                    new ShapeArea(0, 0, 1, 1),
                    0xff0000ff,
                    0xffffffff,
                    0.25,
                    Identity,
                    0
                )
            );
        }

        TerminalCommandException exception = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(CreateSegment(2000))
        );
        layer.Apply(CreateSegment(0));
        layer.Apply(CreateSegment(2000));

        Assert.Equal("the scene would use more than 20000 triangles", exception.Message);
    }

    [Fact]
    public void ShouldRefuseImagesScenesAndTilesPastTheMemoryLimit()
    {
        SceneLayer layer = SceneFixture.Apply(
            new Command.Palette(new uint[] { 0xff0000ff }),
            new Command.Image(0, 1024, 1024, false, NoPivot, new ushort[1024 * 1024]),
            new Command.Image(1, 1024, 1024, false, NoPivot, new ushort[1024 * 1024]),
            new Command.Image(2, 1024, 292, false, NoPivot, new ushort[1024 * 292]),
            new Command.Image(3, 585, 1, false, NoPivot, new ushort[585])
        );

        TerminalCommandException image = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(new Command.Image(4, 2, 1, false, NoPivot, new ushort[2]))
        );
        TerminalCommandException scene = Assert.Throws<TerminalCommandException>(() =>
            layer.Apply(new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 1, 1), 1, 0))
        );

        Assert.Equal(SceneLayer.MemoryLimit - 1, layer.GetMemory());
        Assert.Equal("images and the scene would use more than 16777216 bytes", image.Message);
        Assert.Equal(image.Message, scene.Message);
    }

    [Fact]
    public void ShouldNameEveryCommandAsTheRustCrateDoes()
    {
        Assert.Equal(27u, CommandLine.GetIndex(new Command.Show()));
        Assert.Equal("show", CommandLine.GetName(new Command.Show()));
        Assert.Equal(45u, CommandLine.GetIndex(new Command.DestroyObject(1)));
        Assert.Equal("destroy_object", CommandLine.GetName(new Command.DestroyObject(1)));
    }

    [Fact]
    public void ShouldInsetAShapeOutlineOrCoverItEntirely()
    {
        List<double[]> square = ShapeGeometry.CreatePolygon(
            ShapeGeometry.CreateRectangle(new ShapeArea(0, 0, 1024, 1024))
        );

        List<double[]>? inner = ShapeGeometry.Inset(square, 256);
        List<double[]>? emptyInset = ShapeGeometry.Inset(square, 512);

        Assert.NotNull(inner);
        Assert.Equal(new[] { 256.0, 256.0 }, inner![0]);
        Assert.Equal(new[] { 768.0, 768.0 }, inner[2]);
        Assert.Null(emptyInset);
    }

    [Fact]
    public void ShouldFollowTheImagePivotUnlessTheObjectHasItsOwn()
    {
        var source = new Area(2, 1, 4, 4);
        var own = new Point(0.5, 3);
        var imagePivot = new Point(4, 5.5);
        var sprite = new SpriteContent(1, source, own, false);
        var billboard = new BillboardContent(1, source, own, true, 0);

        Point pivot = sprite.GetPivot(imagePivot);

        Assert.Equal((2.0, 4.5), (pivot.X, pivot.Y));
        Assert.Same(own, sprite.GetPivot(null));
        Assert.Same(own, billboard.GetPivot(imagePivot));
    }

    private static SceneLayer CreateScene() =>
        SceneFixture.Apply(new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 8, 8), 1, 0));

    private static Command CreateSegment(uint id) =>
        new Command.Segment(id, 0, 0, 1, 0, 0xffffffff, 1, Identity, 0);

    private static Command CreateText(uint id) =>
        new Command.Text(id, "a", 8, 0xffffffff, Identity, 0);

    /// <summary>
    /// The image rows of <paramref name="column"/> and their source rows, stepped as Doom's <c>R_DrawColumn</c> does:
    /// the position starts at <c>v</c> and grows by <c>dv</c> per row, its integer part wrapped at the source height.
    /// </summary>
    private static IEnumerable<(int Y, int SourceY)> StepReferenceColumn(
        Column column,
        uint sourceHeight
    )
    {
        long position = column.V;
        for (long row = 0; row < column.Height; row++)
        {
            long y = column.Top + row;
            if (y >= 0 && y < 4096)
            {
                long sourceY = (position >> 16) % sourceHeight;
                yield return ((int)y, (int)(sourceY < 0 ? sourceY + sourceHeight : sourceY));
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
        long error = (dx >= dy ? dx : dy) / 2;
        while (true)
        {
            points.Add((x, y));
            if (dx >= dy ? x == line.X1 : y == line.Y1)
            {
                break;
            }
            if (dx >= dy)
            {
                x += stepX;
                error -= dy;
                if (error < 0)
                {
                    y += stepY;
                    error += dx;
                }
            }
            else
            {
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
}
