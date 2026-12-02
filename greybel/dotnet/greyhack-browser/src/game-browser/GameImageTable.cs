using System;
using GreyHackBrowser.Native;
using UnityEngine;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>
    /// The game's images its web pages show, registered with Ultralight so <c>bank.imgsrc</c> shows the
    /// <c>bank</c> resource.
    /// </summary>
    internal static unsafe class GameImageTable
    {
        private static readonly string[] Ids =
        {
            "badge",
            "bank",
            "blog",
            "carwork",
            "Currency",
            "email_alter",
            "fast-food",
            "gecko",
            "hospital",
            "hotel",
            "isp",
            "manufacturer",
            "party",
            "shop_alter",
            "skull",
            "smartphone",
            "supermarket",
            "university",
        };

        private static bool isRegistered;

        /// <summary>Registers the images once per game session; Ultralight retains them while the browser pauses.</summary>
        public static void Register()
        {
            if (isRegistered)
                return;

            isRegistered = true;

            foreach (var id in Ids)
            {
                try
                {
                    if (!Register(id))
                        Plugin.Log.LogWarning($"The game has no image '{id}'");
                }
                catch (Exception exception)
                {
                    Plugin.Log.LogError($"Image '{id}' was not registered: {exception}");
                }
            }
        }

        private static bool Register(string id)
        {
            var texture = Resources.Load<Texture2D>(id);

            if (texture == null)
                texture = Resources.Load<Sprite>(id)?.texture;

            if (texture == null)
                return false;

            byte[] pixels = ToPremultipliedBgra(ReadPixels(texture), texture.width, texture.height);
            byte[] name = System.Text.Encoding.UTF8.GetBytes(id);

            fixed (byte* nameData = name)
            fixed (byte* pixelData = pixels)
            {
                return NativeMethods.greyhack_browser_register_image(
                    nameData,
                    (nuint)name.Length,
                    pixelData,
                    (uint)texture.width,
                    (uint)texture.height
                );
            }
        }

        /// <summary>Unity's bottom-up rows as premultiplied BGRA rows from the top down.</summary>
        private static byte[] ToPremultipliedBgra(Color32[] pixels, int width, int height)
        {
            var result = new byte[width * height * 4];

            for (int y = 0; y < height; y++)
            {
                int source = (height - 1 - y) * width;
                int target = y * width * 4;

                for (int x = 0; x < width; x++)
                {
                    Color32 pixel = pixels[source + x];
                    int index = target + x * 4;
                    int alpha = pixel.a;

                    result[index] = (byte)((pixel.b * alpha + 127) / 255);
                    result[index + 1] = (byte)((pixel.g * alpha + 127) / 255);
                    result[index + 2] = (byte)((pixel.r * alpha + 127) / 255);
                    result[index + 3] = (byte)alpha;
                }
            }

            return result;
        }

        /// <summary>The texture's pixels, through a render texture when the texture isn't readable.</summary>
        private static Color32[] ReadPixels(Texture2D texture)
        {
            if (texture.isReadable)
                return texture.GetPixels32();

            var renderTexture = RenderTexture.GetTemporary(
                texture.width,
                texture.height,
                0,
                RenderTextureFormat.ARGB32
            );
            var previous = RenderTexture.active;

            Graphics.Blit(texture, renderTexture);
            RenderTexture.active = renderTexture;

            var readable = new Texture2D(
                texture.width,
                texture.height,
                TextureFormat.RGBA32,
                false
            );

            readable.ReadPixels(new Rect(0, 0, texture.width, texture.height), 0, 0);
            readable.Apply();
            RenderTexture.active = previous;
            RenderTexture.ReleaseTemporary(renderTexture);

            var pixels = readable.GetPixels32();

            UnityEngine.Object.Destroy(readable);
            return pixels;
        }
    }
}
