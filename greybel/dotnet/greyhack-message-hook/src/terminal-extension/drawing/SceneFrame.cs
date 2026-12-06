using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The scene as its last <c>Show</c> made it visible: what <c>SceneView</c> draws. Immutable, so displays and
    /// captures share it. Mirrors the Rust <c>SceneFrame</c>.
    /// </summary>
    public sealed class SceneFrame
    {
        public readonly long Version;
        public readonly SceneKind Kind;

        /// <summary>Position in UI pixels from the canvas region's top left; size in scene pixels.</summary>
        public readonly SceneRectangle Area;

        /// <summary>UI pixels per scene pixel.</summary>
        public readonly float Scale;

        /// <summary>Opaque.</summary>
        public readonly Rgba Background;
        public readonly SceneCamera Camera;
        public readonly LevelSettings Level;

        /// <summary>The visible objects in drawing order.</summary>
        public readonly IReadOnlyList<FrameObject> Objects;

        /// <summary>The images the objects use, resolved with the palette of the <c>Show</c>.</summary>
        public readonly IReadOnlyDictionary<uint, FrameImage> Images;

        public SceneFrame(
            long version,
            SceneKind kind,
            SceneRectangle area,
            float scale,
            Rgba background,
            SceneCamera camera,
            LevelSettings level,
            IReadOnlyList<FrameObject> objects,
            IReadOnlyDictionary<uint, FrameImage> images
        )
        {
            Version = version;
            Kind = kind;
            Area = area;
            Scale = scale;
            Background = background;
            Camera = camera;
            Level = level;
            Objects = objects;
            Images = images;
        }
    }

    public readonly struct FrameObject
    {
        public readonly uint Id;
        public readonly SceneObject Object;

        public FrameObject(uint id, SceneObject sceneObject)
        {
            Id = id;
            Object = sceneObject;
        }
    }

    /// <summary>
    /// An image as a <c>Show</c> made it visible. Only an image that changes often comes with its colors; for any
    /// other, a display resolves them straight into its texture, and the image fills them in here before its pixels
    /// change.
    /// </summary>
    public sealed class FrameImage
    {
        public readonly int Width;
        public readonly int Height;

        /// <summary>Pixels from the image's top left; null without one.</summary>
        public readonly Point Pivot;

        /// <summary>The image's <see cref="SceneImage.Version"/>, so a display uploads its texture only when it changed.</summary>
        public readonly long Version;

        /// <summary>Whether the image changes often, so that a display retains its texture as writable.</summary>
        public readonly bool IsDynamic;

        private readonly SceneImage source;
        private readonly PaletteShadeTable palette;
        private Rgba[] colors;

        public FrameImage(SceneImage source, PaletteShadeTable palette, Rgba[] colors)
        {
            Width = source.Width;
            Height = source.Height;
            Pivot = source.Pivot;
            Version = source.Version;
            IsDynamic = colors != null;
            this.source = source;
            this.palette = palette;
            this.colors = colors;
        }

        /// <summary>Row by row, top first.</summary>
        public Rgba[] GetColors()
        {
            return colors ?? source.CreateColors(palette);
        }

        /// <summary>Writes the colors, row by row, to <paramref name="target"/>, which has room for them all.</summary>
        public unsafe void WriteColors(Rgba* target)
        {
            if (colors == null)
            {
                source.ResolveInto(target, palette);
                return;
            }
            fixed (Rgba* origin = colors)
            {
                long size = (long)colors.Length * sizeof(Rgba);
                Buffer.MemoryCopy(origin, target, size, size);
            }
        }

        /// <summary>Resolves the colors before the image's pixels change.</summary>
        internal void Restore()
        {
            colors ??= source.CreateColors(palette);
        }
    }

    /// <summary>The camera of a <c>Flat</c> scene: scene point X, Y (pixels) at the scene's center, magnified Zoom times.</summary>
    public readonly struct SceneCamera
    {
        public readonly double X;
        public readonly double Y;
        public readonly double Zoom;

        public SceneCamera(double x, double y, double zoom)
        {
            X = x;
            Y = y;
            Zoom = zoom;
        }
    }

    public readonly struct LevelSettings
    {
        public static readonly LevelSettings Default = new LevelSettings(
            new LevelCamera(0, 0, 0, 0, 0, 90, 0),
            0,
            0,
            default
        );

        public readonly LevelCamera Camera;

        /// <summary>World units; 0 without a fade.</summary>
        public readonly double FadeDistance;
        public readonly byte FadeLevel;
        public readonly Rgba Flash;

        public LevelSettings(LevelCamera camera, double fadeDistance, byte fadeLevel, Rgba flash)
        {
            Camera = camera;
            FadeDistance = fadeDistance;
            FadeLevel = fadeLevel;
            Flash = flash;
        }
    }

    /// <summary>
    /// Coordinates in world units; angles in degrees. FieldOfView spans the scene width. Shift is the scene pixels
    /// the picture moves down, an off-centre projection that doesn't turn the camera.
    /// </summary>
    public readonly struct LevelCamera
    {
        public readonly double X;
        public readonly double Y;
        public readonly double Z;
        public readonly double Angle;
        public readonly double Pitch;
        public readonly double FieldOfView;
        public readonly double Shift;

        public LevelCamera(
            double x,
            double y,
            double z,
            double angle,
            double pitch,
            double fieldOfView,
            double shift
        )
        {
            X = x;
            Y = y;
            Z = z;
            Angle = angle;
            Pitch = pitch;
            FieldOfView = fieldOfView;
            Shift = shift;
        }
    }
}
