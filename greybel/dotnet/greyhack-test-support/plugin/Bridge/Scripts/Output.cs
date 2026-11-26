using System.Text;

namespace GreyHackTestSupport.Plugin.Bridge.Scripts;

internal sealed class Output
{
    private readonly StringBuilder text = new StringBuilder();

    /// <summary>Set even by a print producing only empty lines.</summary>
    private bool hasLines;

    public void Print(string line, bool replace)
    {
        if (replace)
        {
            text.Clear();
        }
        else if (hasLines)
        {
            text.Append('\n');
        }

        text.Append(line);
        hasLines = true;
    }

    public void Clear()
    {
        text.Clear();
        hasLines = false;
    }

    public override string ToString()
    {
        return text.ToString();
    }
}
