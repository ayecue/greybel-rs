namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// <see cref="Area"/> uses UI pixels from the text area's top left and canvas-pixel dimensions; each canvas pixel
    /// is <see cref="Scale"/> × <see cref="Scale"/> UI pixels.
    /// </summary>
    public sealed class CanvasPlacement
    {
        public readonly uint Id;
        public readonly Area Area;
        public readonly float Scale;

        /// <summary>The canvas's front buffer, which the layer rewrites at its second show from now.</summary>
        public readonly Rgba[] Pixels;

        /// <summary>Grows with every show of the layer, so a new frame has a new version.</summary>
        public readonly long Version;

        public CanvasPlacement(uint id, Area area, float scale, Rgba[] pixels, long version)
        {
            Id = id;
            Area = area;
            Scale = scale;
            Pixels = pixels;
            Version = version;
        }
    }
}
