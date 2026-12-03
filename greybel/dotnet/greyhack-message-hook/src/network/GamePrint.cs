using NetworkMessages;

namespace GreyHackMessageHook
{
    /// <summary>Hands a print to the game's own handling, as if the server had sent it.</summary>
    public static class GamePrint
    {
        /// <summary>Shows <paramref name="zipOutput"/> in terminal <paramref name="pid"/>; on Unity's main thread.</summary>
        public static void Show(PlayerClient playerClient, byte[] zipOutput, bool replace, int pid)
        {
            var message = new MessageClient(IdClient.PrintSentClientRpc, zipOutput, replace, pid);
            RelevantGameMemberTable.PlayerClientProcessReceivedData.Invoke(
                playerClient,
                new object[] { message }
            );
        }
    }
}
