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
        public readonly Rgba[] Pixels;

        public CanvasPlacement(uint id, Area area, float scale, Rgba[] pixels)
        {
            Id = id;
            Area = area;
            Scale = scale;
            Pixels = pixels;
        }
    }
}
