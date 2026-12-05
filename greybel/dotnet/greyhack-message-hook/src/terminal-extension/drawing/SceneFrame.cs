using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The scene as its last <c>Show</c> made it visible: what <c>SceneView</c> draws. Immutable, so displays and
    /// captures share it. Mirrors the Rust <c>SceneFrame</c>.
    /// </summary>
    public sealed class SceneFrame
    {
        /// <summary>Grows with every <c>Show</c> of the terminal.</summary>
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

    public sealed class FrameImage
    {
        public readonly int Width;
        public readonly int Height;

        /// <summary>Pixels from the image's top left; null without one.</summary>
        public readonly Point Pivot;

        /// <summary>Row by row, top first.</summary>
        public readonly Rgba[] Colors;

        /// <summary>The image's <see cref="SceneImage.Version"/>, so a display uploads its texture only when it changed.</summary>
        public readonly long Version;

        public FrameImage(int width, int height, Point pivot, Rgba[] colors, long version)
        {
            Width = width;
            Height = height;
            Pivot = pivot;
            Colors = colors;
            Version = version;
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

    /// <summary>The camera, fade and flash of a <c>Level</c> scene.</summary>
    public readonly struct LevelSettings
    {
        /// <summary>A new scene's: at 0, 0, 0 facing +x with a 90° field of view, no fade and no flash.</summary>
        public static readonly LevelSettings Default = new LevelSettings(
            new LevelCamera(0, 0, 0, 0, 0, 90),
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

    /// <summary>The eye of a <c>Level</c> or <c>Space</c> scene: at X, Y, Z (world units) facing Angle, looking Pitch up, seeing FieldOfView across the scene's width (all in degrees).</summary>
    public readonly struct LevelCamera
    {
        public readonly double X;
        public readonly double Y;
        public readonly double Z;
        public readonly double Angle;
        public readonly double Pitch;
        public readonly double FieldOfView;

        public LevelCamera(
            double x,
            double y,
            double z,
            double angle,
            double pitch,
            double fieldOfView
        )
        {
            X = x;
            Y = y;
            Z = z;
            Angle = angle;
            Pitch = pitch;
            FieldOfView = fieldOfView;
        }
    }
}
