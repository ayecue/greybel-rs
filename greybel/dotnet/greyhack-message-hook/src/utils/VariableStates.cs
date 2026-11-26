using System.Collections.Generic;
using Miniscript;

namespace GreyHackMessageHook
{
    /// <summary>The variables of <c>ContextRuntimeStateClientRpc.states</c>.</summary>
    public static class VariableStates
    {
        /// <summary>The code form of each variable of <paramref name="valMaps"/>, by its name; later maps win.</summary>
        public static Dictionary<string, string> Of(List<ValMap> valMaps)
        {
            Dictionary<string, string> states = new Dictionary<string, string>();

            foreach (var valMap in valMaps)
            {
                if (valMap == null)
                    continue;
                foreach (Value key in valMap.Keys)
                {
                    if (key == null || !valMap.map.ContainsKey(key))
                        continue;
                    Value value = valMap.map[key];
                    states[key.ToString(null)] = value == null ? "null" : value.CodeForm(null, 1);
                }
            }

            return states;
        }
    }
}
